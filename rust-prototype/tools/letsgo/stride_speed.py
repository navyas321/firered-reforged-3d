"""Stride speed of a made model's clips: how fast the ground must pass under the model for a planted foot to stay put.

Reads a made .glb (its skeleton and Idle / Walk / Run clips; no game is started). The made models play their clips
in place (the Origin bone's travel is taken out, char2glb.in_place), so a foot that is planted travels BACKWARD
relative to the body at exactly the speed the ground passes. For each foot bone this finds the frames where the foot
is planted (down at its lowest, the sole level) and the backward speed of the foot along the model's forward axis (+z)
over them: that is the clip's STRIDE SPEED. The speed the importer recorded (`clip_speed`, the Origin bone's travel in
the source clip) is compared with it.

    python -I tools/letsgo/stride_speed.py <models folder or slice-models.json> [--keys a,b] [--report out.json]

THE STANCE RULE (0.17.1; the one definition the metric, the stride speed, the warp and the foot plan all go through, `foot_stances`):
a foot is planted only in its clip's STANCE, the one stretch of each cycle in which the foot is carried backward by the ground. A frame
is in the stance when ALL of these hold:
  height    most of the foot's sole points are within PLANT_TOL_M of the lowest the foot reaches over the cycle;
  vertical  the sole's vertical speed is at most STANCE_VY_FRAC of the foot's greatest vertical speed (it is neither rising nor falling);
  phase     the sole is not being carried FORWARD (its backward speed is at least -STANCE_BACK_SLACK of the stance's own median speed):
            a swing foot that skims the ground is low and level too, but it travels forward, so it is not planted.
Of the frames that pass, every run of between STANCE_MIN_FRAC and STANCE_MAX_FRAC of the cycle is a stance (a loop of two steps has two;
a gap of STANCE_GAP frames or less inside a run is closed; the height vote is among the sole points that reach the ground). Slide is measured over the stance only: a sole point is
planted on a frame when its foot is in the stance and the point is near the foot's lowest. Before 0.17.1 height alone decided, so a
skimming swing counted as planted and its forward travel was added to the slide.

Also importable: `stride(glb_path, clip)` -> dict, `slide_cm(...)`, `start_phase(...)`.
"""
import json
import math
import os
import struct
import sys

import numpy as np

# A foot is a bone named ...Foot... that is not an effect locator (Eff..., loc_...).
FOOT_WORDS = ('Foot',)
# The helper node char2glb puts under a scaled joint (BL-3241, char2glb.HELPER_SUFFIX) is never a joint of its own.
HELPER_SUFFIX = '__scale'
# Planted: the foot's height within this fraction of its own travel (and at least PLANT_MIN_M) above its lowest.
PLANT_TOL_M = 0.012    # a sole point is planted within this of the lowest point of any foot over the cycle
SOLE_BAND_M = 0.03     # the vertices of a foot that count as its sole: within this of its lowest in the bind pose
SAMPLES = 120          # per cycle
FLIER_LOW_M = 0.25     # a foot whose lowest sole point stays above this (metres) through the whole clip never stands on the ground
# The playback the game allows without a word (design rule 4).
RATE_LO, RATE_HI, RATE_EDGE = 0.6, 2.5, 3.0
# FireRed's own step speeds in cells a second: 16 ticks a step (a walk), 8 ticks (a run), at 59.73 ticks a second.
TICKS_HZ = 59.7275
WALK_CELLS_S = TICKS_HZ / 16.0
RUN_CELLS_S = TICKS_HZ / 8.0
# A planted foot may slide this far (cm) over one tile step and still be said to stand: the bound the report states.
SLIDE_BOUND_CM = 6.0


def load_glb(path):
    b = open(path, 'rb').read()
    n = struct.unpack('<I', b[12:16])[0]
    j = json.loads(b[20:20 + n])
    off = 20 + n
    binary = b''
    if off + 8 <= len(b):
        m, _ = struct.unpack('<II', b[off:off + 8])
        binary = b[off + 8:off + 8 + m]
    return j, binary


_CT = {5120: 'b', 5121: 'B', 5122: 'h', 5123: 'H', 5125: 'I', 5126: 'f'}
_NC = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}


def accessor(j, b, i):
    a = j['accessors'][i]
    v = j['bufferViews'][a['bufferView']]
    nc = _NC[a['type']]
    dt = np.dtype({5120: 'i1', 5121: 'u1', 5122: '<i2', 5123: '<u2', 5125: '<u4', 5126: '<f4'}[a['componentType']])
    stride = v.get('byteStride') or dt.itemsize * nc
    base = v.get('byteOffset', 0) + a.get('byteOffset', 0)
    out = np.ndarray((a['count'], nc), dt, b, base, (stride, dt.itemsize)).astype(np.float64)
    if a.get('normalized') and dt.kind in 'iu':
        out /= float(np.iinfo(dt).max)
    return out


def quat_matrix(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


class Rig:
    def __init__(self, path):
        self.j, self.b = load_glb(path)
        self.nodes = self.j['nodes']
        self.parent = {}
        for i, n in enumerate(self.nodes):
            for c in n.get('children', []):
                self.parent[c] = i
        self.names = [n.get('name', '') for n in self.nodes]
        self.clips = {}
        for an in self.j.get('animations', []):
            tracks = {}
            for ch in an['channels']:
                s = an['samplers'][ch['sampler']]
                tracks[(ch['target']['node'], ch['target']['path'])] = (accessor(self.j, self.b, s['input'])[:, 0], accessor(self.j, self.b, s['output']))
            dur = max((t[-1] for t, _ in tracks.values()), default=0.0)
            self.clips[an['name']] = (dur, tracks)

    def feet(self):
        return [i for i, n in enumerate(self.names)
                if any(w in n for w in FOOT_WORDS) and not n.startswith(('Eff', 'loc_', 'Cam')) and not n.endswith(HELPER_SUFFIX) and i in self.parent]

    def hands(self):
        """The fore paws of a four-legged kind are bones named Hand (air_stretches keeps those that reach the ground)."""
        return [i for i, n in enumerate(self.names)
                if 'Hand' in n and not n.startswith(('Eff', 'loc_', 'Cam')) and not n.endswith(HELPER_SUFFIX) and i in self.parent]

    def named(self, word):
        """The joints whose name holds `word` (toes and legs: where a kind's Foot bone takes no step)."""
        return [i for i, n in enumerate(self.names)
                if word in n and not n.startswith(('Eff', 'loc_', 'Cam')) and not n.endswith(HELPER_SUFFIX) and i in self.parent]

    def subtree(self, node):
        out, todo = {node}, [node]
        while todo:
            for c in self.nodes[todo.pop()].get('children', []):
                out.add(c)
                todo.append(c)
        return out

    def skin_data(self):
        """(joint node list, inverse bind [J,4,4], positions [V,3], joints [V,4], weights [V,4]) of every skinned mesh,
        concatenated: each skin's joints are listed after the ones before it. Brilliant Diamond's models have a skin for each mesh (hair, feelers, body): reading the first
        alone left their feet out."""
        if hasattr(self, '_skin'):
            return self._skin
        pos, jts, wts, joints, ibm, base = [], [], [], [], [], {}
        for n in self.nodes:
            if 'skin' not in n or 'mesh' not in n:
                continue
            k = n['skin']
            if k not in base:
                skin = self.j['skins'][k]
                base[k] = len(joints)
                joints.extend(skin['joints'])
                ibm.append(accessor(self.j, self.b, skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1))
            for prim in self.j['meshes'][n['mesh']]['primitives']:
                at = prim['attributes']
                if 'JOINTS_0' not in at or 'WEIGHTS_0' not in at:
                    continue
                pos.append(accessor(self.j, self.b, at['POSITION']))
                jts.append(accessor(self.j, self.b, at['JOINTS_0']).astype(int) + base[k])
                wts.append(accessor(self.j, self.b, at['WEIGHTS_0']))
        if not pos:
            self._skin = None
        else:
            self._skin = (joints, np.vstack(ibm), np.vstack(pos), np.vstack(jts), np.vstack(wts))
        return self._skin

    def sole_points(self, foot, per_foot=6):
        """Vertices of the model that stand on the ground at this foot: weighted to the foot bone or the bones under it
        (toes), and among the lowest of them in the bind pose (within SOLE_BAND_M): a few of them, spread front to back.
        Returns (indices, joint slot lists) or None."""
        sk = self.skin_data()
        if sk is None:
            return None
        joints, ibm, pos, jts, wts = sk
        under = self.subtree(foot)
        slots = [k for k, nd in enumerate(joints) if nd in under]
        if not slots:
            return None
        weight = (wts * np.isin(jts, slots)).sum(1)
        mine = np.where(weight >= 0.6)[0]
        if len(mine) == 0:
            return None
        h = pos[mine, 1]
        low = mine[h <= h.min() + SOLE_BAND_M]
        order = low[np.argsort(pos[low, 2])]
        pick = order[np.linspace(0, len(order) - 1, min(per_foot, len(order))).astype(int)]
        return sorted(set(pick.tolist()))

    def _local(self, node, tracks, t):
        n = self.nodes[node]
        out = []
        for path, default in (('translation', [0, 0, 0]), ('rotation', [0, 0, 0, 1]), ('scale', [1, 1, 1])):
            d = n.get(path, default)
            k = tracks.get((node, path))
            if k is not None:
                ts, vs = k
                if len(ts) == 1:
                    d = vs[0]
                else:
                    i = int(min(max(np.searchsorted(ts, t, side='right') - 1, 0), len(ts) - 2))
                    f = (t - ts[i]) / (ts[i + 1] - ts[i]) if ts[i + 1] > ts[i] else 0.0
                    f = min(max(f, 0.0), 1.0)
                    a, c = vs[i], vs[i + 1]
                    if path == 'rotation':
                        if np.dot(a, c) < 0:
                            c = -c
                        d = a * (1 - f) + c * f
                        d = d / np.linalg.norm(d)
                    else:
                        d = a * (1 - f) + c * f
            out.append(d)
        m = np.eye(4)
        m[:3, :3] = quat_matrix(out[1]) * np.asarray(out[2])[None, :]
        m[:3, 3] = out[0]
        return m

    def world(self, node, tracks, t, cache=None):
        if cache is None:
            cache = {}
        if node in cache:
            return cache[node]
        m = self._local(node, tracks, t)
        if node in self.parent:
            m = self.world(self.parent[node], tracks, t, cache) @ m
        cache[node] = m
        return m

    def foot_paths(self, clip, bones=None):
        """{point name: positions [N,3] in the model's frame, metres, over one cycle} of the sole points of every foot."""
        dur, tracks = self.clips[clip]
        sk = self.skin_data()
        times = np.arange(SAMPLES) * dur / SAMPLES
        out = {}
        if sk is None:
            return dur, times, out
        joints, ibm, pos, jts, wts = sk
        picks = {}
        for f in (self.feet() if bones is None else bones):
            pts = self.sole_points(f)
            if pts:
                picks[f] = pts
        if not picks:
            return dur, times, out
        used = sorted({v for pts in picks.values() for v in pts})
        index = {v: i for i, v in enumerate(used)}
        hom = np.hstack([pos[used], np.ones((len(used), 1))])
        res = np.zeros((SAMPLES, len(used), 3))
        for ti, t in enumerate(times):
            cache = {}
            skinm = np.stack([self.world(nd, tracks, t, cache) @ ibm[k] for k, nd in enumerate(joints)])
            acc = np.zeros((len(used), 4))
            for c in range(jts.shape[1]):
                acc += wts[used, c, None] * np.einsum('nij,nj->ni', skinm[jts[used, c]], hom)
            res[ti] = acc[:, :3]
        for f, pts in picks.items():
            for v in pts:
                out['%s#%d' % (self.names[f], v)] = res[:, index[v], :]
        return dur, times, out


MIN_STRIDE = 0.1       # m/s: below this the 'planted' feet are in fact shuffling or in the air (a flier, a crawler)
MIN_FOOT_LIFT_M = 0.005  # a foot that never rises or falls is not a foot (a camera target named ...Foot)
STANCE_VY_FRAC = 0.25    # stance: the sole's vertical speed is within this share of the foot's greatest vertical speed
STANCE_BACK_SLACK = 0.1  # stance: the sole is not carried forward faster than this share of the stance's own backward speed
STANCE_MIN_FRAC = 0.05   # a stance lasts at least this share of the cycle (a run's stance is 7 to 15 frames of 120) ...
STANCE_MAX_FRAC = 0.9    # ... and at most this (a foot planted all the time never walks)
STANCE_GAP = 2           # a gap of this many frames or fewer inside a stance (a noisy frame) is closed


def _back_speed(p, dur):
    """Backward speed (m/s) of a point along the model's forward axis +z at every frame (the clip is a loop)."""
    dt = dur / SAMPLES
    return -(np.roll(p, -1, axis=0) - np.roll(p, 1, axis=0))[:, 2] / (2 * dt)


def foot_stance(sole_heights, sole_mean, dur):
    """The stance of ONE foot (see the header): a bool mask of the cycle's SAMPLES frames, or None when the foot has none.
    `sole_heights` is [points, SAMPLES] (the height of each sole point), `sole_mean` [SAMPLES, 3] the middle of the sole."""
    n = SAMPLES
    low, high = float(sole_heights.min()), float(sole_heights.max())
    if high - low < MIN_FOOT_LIFT_M or low > FLIER_LOW_M:
        return None   # a foot that never comes near the ground (a flier's) has no stance
    dt = dur / n
    y = sole_mean[:, 1]
    vy = (np.roll(y, -1) - np.roll(y, 1)) / (2 * dt)
    level = np.abs(vy) <= STANCE_VY_FRAC * max(float(np.abs(vy).max()), 1e-9)
    # the height vote is taken among the sole points that reach the ground at all (a sloped or clawed sole has points that never do)
    near = sole_heights <= low + PLANT_TOL_M
    reach = (near.sum(axis=1) >= 3) & (near.sum(axis=1) <= 0.9 * n)
    if not reach.any():
        return None
    down = np.mean(near[reach], axis=0) >= 0.5
    back = _back_speed(sole_mean, dur)
    cand = down & level
    going_back = back[cand & (back > 0)]
    if going_back.size == 0:
        return None
    cand = cand & (back >= -STANCE_BACK_SLACK * float(np.median(going_back)))
    for first, length in stance_runs(~cand):   # close a stray frame or two inside a stance
        if length <= STANCE_GAP and not cand.all():
            cand[(first + np.arange(length)) % n] = True
    mask = np.zeros(n, dtype=bool)
    for first, length in stance_runs(cand):   # every run inside the limits is a stance (a loop of two steps has two)
        if STANCE_MIN_FRAC * n <= length <= STANCE_MAX_FRAC * n:
            mask[(first + np.arange(length)) % n] = True
    return mask if mask.any() else None


def foot_stances(paths, dur):
    """{foot name: stance mask} for the feet of `paths` that have one: THE definition of where a foot is planted."""
    feet = {}
    for name in paths:
        feet.setdefault(name.split('#')[0], []).append(name)
    out = {}
    for foot, names in feet.items():
        m = foot_stance(np.array([paths[k][:, 1] for k in names]), np.mean([paths[k] for k in names], axis=0), dur)
        if m is not None:
            out[foot] = m
    return out


def planted_masks(paths, dur):
    """{point: bool mask of its frames} where a sole point is planted: its foot is in its stance (`foot_stances`) and the point is
    within PLANT_TOL_M of the lowest the foot reaches. `dur` is the clip's length in seconds."""
    stances = foot_stances(paths, dur)
    low = {}
    for name, p in paths.items():
        foot = name.split('#')[0]
        low[foot] = min(low.get(foot, 1e9), float(p[:, 1].min()))
    out = {}
    for name, p in paths.items():
        foot = name.split('#')[0]
        if foot not in stances:
            continue
        m = stances[foot] & (p[:, 1] <= low[foot] + PLANT_TOL_M)
        if 3 <= m.sum() <= SAMPLES * 0.9:
            out[name] = m
    return out


def analyse(paths, dur):
    """Stride speed (m/s): the median, over the frames where a sole point is planted, of its backward speed along +z (the
    median is the speed that leaves the least slide). None when nothing is planted or the speed is under MIN_STRIDE.
    Second value: the median per foot."""
    speeds, per = [], {}
    for name, m in planted_masks(paths, dur).items():
        v = _back_speed(paths[name], dur)[m]
        speeds.extend(v.tolist())
        per.setdefault(name.split('#')[0], []).extend(v.tolist())
    if not speeds:
        return None, {}
    stride = float(np.median(speeds))
    return (stride if stride >= MIN_STRIDE else None), {k: float(np.median(v)) for k, v in per.items()}


def slide_cm(paths, dur, ground, rate, length=1.0):
    """How far a planted foot slides over the ground in ONE tile step (`length` metres), in centimetres. The model moves
    over the ground at `ground` m/s and the clip plays at `rate`; a sole point's speed over the ground is ground - rate *
    (its backward speed in the clip); it is summed over the point's planted frames inside the step (the step covers
    length / ground seconds, rate * that of the clip), for a step starting at every frame of the cycle, and the mean
    over points and starts is the answer."""
    n = SAMPLES
    dt = dur / n
    steps = max(1, int(round(length / ground * rate / dt)))
    totals = []
    for name, m in planted_masks(paths, dur).items():
        back = _back_speed(paths[name], dur)
        over = np.where(m, np.abs(ground - rate * back), 0.0) * (dt / rate)
        for s0 in range(n):
            totals.append(over[(s0 + np.arange(steps)) % n].sum())
    return 100.0 * float(np.mean(totals)) if totals else None


# --- the warp: a clip's own time against walk phase (0.18.0, "the feet don't slide") ---------------------------------------------
# A clip's planted foot does not travel back at one speed through its stance (it eases in and out), so no single playback rate holds
# it still: at the rate that is right on average it slides, by up to 33 cm over a tile step. The WARP plays the clip at a speed that
# changes through the cycle, so the foot's speed over the ground is the same all the way through each stance: where the foot is
# planted the clip is played at (stride / the foot's backward speed there) of its mean rate, and the swing takes up the rest of the
# cycle (the stance is `foot_stances`, the same one the slide is measured over: a skimming swing is not in it, so its frames are free
# time the planted frames can take). Only the timing inside a cycle changes; the overall rate (the cycle's length at a pace) stays. The curve is a list of
# [phase, clip fraction] knots (both 0 to 1, both rising, from [0, 0] to [1, 1]) that the game plays the clip through (src/gait.rs).
WARP_SEGMENTS = 60     # knots of the written curve (per cycle)
WARP_GAIN_MIN = 0.15   # the least and the most a frame's own share of the cycle is scaled by (the foot's pace near its landing and lift)
WARP_GAIN_MAX = 3.0
WARP_WORTH = 0.85      # a clip is played through its warp only if that brings it under the bound or takes 15 percent off its slide


def warp_gains(paths, dur):
    """The curve as one number per frame of the cycle: the phase the frame is given, as a multiple of its own share (1 / SAMPLES)
    of the cycle; the mean is 1. It is the one that slides least, by `slide_cm_warped`'s own measure: a frame of gain g costs, per
    sole point planted there, |stride * g - the point's backward speed| (the foot's speed over the ground is that, over g), so a frame
    with planted points takes the gain at which the median point stands still, as far as the cycle's time allows; the frames where
    nothing is planted take what is left. None when the clip has no planted foot."""
    stride, _ = analyse(paths, dur)
    if not stride:
        return None
    n = SAMPLES
    at = [[] for _ in range(n)]
    for name, m in planted_masks(paths, dur).items():
        v = _back_speed(paths[name], dur)
        for k in np.where(m)[0]:
            at[k].append(v[k] / stride)   # the gain at which this point stands still
    xs = [np.sort(np.array(a)) for a in at]
    free = [k for k in range(n) if not at[k]]
    lo, hi = WARP_GAIN_MIN, WARP_GAIN_MAX

    def planted_gain(mu):
        """Each planted frame's gain when time costs `mu` a unit (mu > 0: time is short; mu < 0: there is plenty)."""
        g = np.zeros(n)
        for k in range(n):
            x = xs[k]
            if len(x) == 0:
                continue
            m = int(math.ceil((len(x) - mu) / 2.0 - 1e-9))
            g[k] = lo if m <= 0 else (hi if m > len(x) else min(max(x[m - 1], lo), hi))
        return g

    g = planted_gain(0.0)
    f = len(free)
    total = float(g.sum())
    if f and total + f * lo <= n <= total + f * hi:
        g[free] = (n - total) / f
        return g * (n / float(g.sum()))
    # not enough time for the median feet (or too much): the price of time moves until the cycle is exactly full. The price at which it
    # is full is a step of the total (frames change their gain one point at a time), so the frames standing at that step are given a
    # share of it, which fills the cycle exactly.
    top = float(max(len(x) for x in xs)) + 1.0
    sign = 1.0 if total + f * lo > n else -1.0
    edge = lo if sign > 0 else hi

    def whole(mu):
        g = planted_gain(mu)
        if f:
            g[free] = edge
        return g

    a, b = 0.0, sign * top
    for _ in range(80):
        mid = (a + b) / 2.0
        if (float(whole(mid).sum()) > n) == (sign > 0):
            a = mid
        else:
            b = mid
    g_hi, g_lo = whole(a), whole(b)   # the price just before and just after the step: more time used, less
    t_hi, t_lo = float(g_hi.sum()), float(g_lo.sum())
    share = 0.0 if abs(t_hi - t_lo) < 1e-9 else min(max((n - t_lo) / (t_hi - t_lo), 0.0), 1.0)
    return g_lo + share * (g_hi - g_lo)


def warp_knots(gains, segments=WARP_SEGMENTS):
    """[[phase, clip fraction], ...] from `warp_gains`: the phase at each of `segments` + 1 evenly spaced moments of the clip."""
    n = len(gains)
    phase = np.concatenate([[0.0], np.cumsum(gains) / float(np.sum(gains))])   # phase at frame k's start, k = 0..n
    out = []
    for i in range(segments + 1):
        k = i * n / float(segments)
        lo = int(math.floor(k))
        hi = min(lo + 1, n)
        ph = phase[lo] + (phase[hi] - phase[lo]) * (k - lo)
        out.append([round(float(ph), 5), round(k / n, 5)])
    out[0], out[-1] = [0.0, 0.0], [1.0, 1.0]
    return out


def gains_of_knots(knots, n=SAMPLES):
    """The per-frame gains (as `warp_gains`) a written curve stands for: its phase per frame of the clip, times SAMPLES."""
    ph = np.array([k[0] for k in knots])
    cf = np.array([k[1] for k in knots])
    at = np.interp(np.arange(n + 1) / float(n), cf, ph)
    return np.diff(at) * n


def slide_cm_warped(paths, dur, ground, rate, gains, length=1.0):
    """`slide_cm` for a clip played through a warp (`gains` per frame, mean 1; all ones is the clip as it is): a frame lasts its own
    time times its gain over the rate, and the foot's speed over the ground at it is ground - rate * (its backward speed) / gain."""
    n = SAMPLES
    dt = dur / n
    total_t = length / ground
    starts = np.concatenate([[0.0], np.cumsum(gains) / float(np.sum(gains))])[:-1]
    totals = []
    for name, m in planted_masks(paths, dur).items():
        back = _back_speed(paths[name], dur)
        for i in range(n):
            s0 = int(np.searchsorted(starts, i / float(n), side='right') - 1)   # a step starts at every moment of the cycle, not of the clip
            left, acc, k = total_t, 0.0, max(s0, 0)
            while left > 1e-12:
                kk = k % n
                span = min(left, dt * gains[kk] / rate)
                if m[kk]:
                    acc += abs(ground - rate * back[kk] / gains[kk]) * span
                left -= span
                k += 1
            totals.append(acc)
    return 100.0 * float(np.mean(totals)) if totals else None


# --- foot planting: the planted foot's ankle held where it came down (0.18.0, try 2) -------------------------------------------------
# For the legs of a wild Pokemon's walk that slide even through the warp, the game holds each planted foot's ankle where it came down
# while the body goes past, by turning the leg's two bones (hip -> knee -> ankle; `Rig.leg_chains`), blended in over RAMP_S at foot-down
# and out at lift-off. This is the same arithmetic done on the clip's own paths, so the slide can be measured through it.
RAMP_S = 0.05          # seconds: about 3 frames at 60 fps
STRETCH_MAX = 0.05     # a leg is never asked to reach further than its rest length (it is not stretched; a foot that cannot be held lags)


def leg_chains(rig):
    """[(hip node, knee node, ankle node)] for each foot bone that is the child of a knee that is the child of a hip bone."""
    out = []
    for f in rig.feet():
        k = rig.parent.get(f)
        h = rig.parent.get(k) if k is not None else None
        if k is not None and h is not None:
            out.append((h, k, f))
    return out


def node_path(rig, clip, node):
    """The position of a node's origin in the model's frame at each of the clip's SAMPLES frames."""
    dur, tracks = rig.clips[clip]
    times = np.arange(SAMPLES) * dur / SAMPLES
    return np.array([rig.world(node, tracks, t)[:3, 3] for t in times])


def stance_runs(mask):
    """[(first frame, length)] of the runs of True in a cycle (a run may wrap past the last frame)."""
    n = len(mask)
    if mask.all():
        return [(0, n)]
    out, k = [], 0
    start = next((i for i in range(n) if mask[i] and not mask[i - 1]), None)
    if start is None:
        return []
    i = start
    while i < start + n:
        if mask[i % n]:
            j = i
            while j < start + n and mask[j % n]:
                j += 1
            out.append((i % n, j - i))
            i = j
        else:
            i += 1
    return out


def foot_plan(rig, clip, paths, dur):
    """What the importer writes for the clip's planted feet: for each leg the names of its hip, knee and ankle bones and the frames
    (first, length, of SAMPLES) of its stance: the foot's stance of `foot_stances`, the same one the slide is measured over and the warp
    is made from (a sole skimming the ground on its way forward is not in it). [] when no leg has one."""
    stride, _ = analyse(paths, dur)
    if not stride:
        return []
    stances = foot_stances(paths, dur)
    out = []
    for hip, knee, foot in leg_chains(rig):
        stance = stances.get(rig.names[foot])
        if stance is None:
            continue
        runs = [(a, b) for a, b in stance_runs(stance) if b >= 4]
        if runs:
            out.append(dict(hip=rig.names[hip], knee=rig.names[knee], foot=rig.names[foot], stance=[list(r) for r in runs]))
    return out


def planted_paths(paths, rig, clip, plan, dur, ground, rate, gains):
    """`paths` (sole points) as they move when each planned leg's ankle is held where it came down during its stance (horizontally; the
    clip's own height), with the lock blended in and out over RAMP_S, and the leg's reach kept to its rest length. Returns (new paths,
    report): the report has, per leg, the number of frames the leg could not reach the held ankle ('short') and the worst stretch
    (always 0: a leg is not stretched) and the worst knee flip (the angle in degrees between the solved knee side and the clip's)."""
    n = SAMPLES
    dt = dur / n
    out = {k: v.copy() for k, v in paths.items()}
    report = dict(short=0, frames=0, stretch=0.0, flip_deg=0.0)
    names = {rig.names[i]: i for i in range(len(rig.names))}
    for leg in plan:
        H, K, A = (node_path(rig, clip, names[leg[w]]) for w in ('hip', 'knee', 'foot'))
        # what is held is the foot's sole (the middle of its sole points), not the ankle bone: a foot rolling over its sole turns about it
        R = np.mean([paths[nme] for nme in paths if nme.split('#')[0] == leg['foot']], axis=0)
        l1, l2 = float(np.mean(np.linalg.norm(K - H, axis=1))), float(np.mean(np.linalg.norm(A - K, axis=1)))
        reach = (l1 + l2) * (1.0 + 0.0)
        moved = np.zeros((n, 3))
        for first, length in leg['stance']:
            # real seconds since foot-down at each frame of the stance, and to lift-off
            t = np.zeros(length + 1)
            for j in range(length):
                t[j + 1] = t[j] + dt * gains[(first + j) % n] / rate
            for j in range(length):
                k = (first + j) % n
                w = min(1.0, t[j] / RAMP_S, (t[length] - t[j]) / RAMP_S)
                w = max(w, 0.0)
                held_sole = np.array([R[first][0], R[k][1], R[first][2] - ground * t[j]])
                held = A[k] + (held_sole - R[k])   # the ankle that puts the sole there
                rel = held - H[k]
                d = float(np.linalg.norm(rel))
                report['frames'] += 1
                if d > reach:
                    held = H[k] + rel * (reach / d)
                    report['short'] += 1
                    d = reach
                moved[k] = (held - A[k]) * w
                # the knee the two bones make for the held ankle, on the side the clip bends it
                u = (held - H[k]) / max(d, 1e-9)
                perp = (K[k] - H[k]) - u * float(np.dot(K[k] - H[k], u))
                if np.linalg.norm(perp) > 1e-6:
                    pole = perp / np.linalg.norm(perp)
                    a = (l1 * l1 - l2 * l2 + d * d) / (2 * max(d, 1e-9))
                    knee = H[k] + u * a + pole * math.sqrt(max(l1 * l1 - a * a, 0.0))
                    clip_side = (K[k] - (H[k] + A[k]) / 2)
                    solved_side = knee - (H[k] + A[k] + moved[k]) / 2
                    if np.linalg.norm(clip_side) > 1e-6 and np.linalg.norm(solved_side) > 1e-6:
                        cosv = float(np.dot(clip_side, solved_side) / (np.linalg.norm(clip_side) * np.linalg.norm(solved_side)))
                        report['flip_deg'] = max(report['flip_deg'], math.degrees(math.acos(max(-1.0, min(1.0, cosv)))))
        for nme in out:
            if nme.split('#')[0] == leg['foot']:
                out[nme] = out[nme] + moved
    return out, report


def choose_warp(paths, dur, bound=SLIDE_BOUND_CM):
    """What the importer writes for a clip: the knots of its warp when the clip, at the rate that is right on average, slides over
    `bound` over a tile step AND the warp brings it under the bound or takes WARP_WORTH off it; else None (a clip that stands as it is is not touched)."""
    stride, _ = analyse(paths, dur)
    if not stride:
        return None
    base = slide_cm_warped(paths, dur, stride, 1.0, np.ones(SAMPLES))
    if base is None or base <= bound:
        return None
    gains = warp_gains(paths, dur)
    if gains is None:
        return None
    knots = warp_knots(gains)
    after = slide_cm_warped(paths, dur, stride, 1.0, gains_of_knots(knots))
    worth = after is not None and (after <= bound or after <= WARP_WORTH * base)
    return dict(knots=knots, dur=round(float(dur), 5), slide_before=round(base, 2), slide_after=round(after, 2)) if worth else None


def start_phase(paths, dur):
    """The moment (seconds into the clip) a walk starts from standing: a frame where a foot has just been planted (its
    stance begins), the one where the most points land."""
    n = SAMPLES
    masks = planted_masks(paths, dur)
    best, best_score = 0, -1
    for k in range(n):
        score = sum(1 for m in masks.values() if m[k] and not m[k - 1])
        if score > best_score:
            best, best_score = k, score
    return round(best * dur / n, 4)


# follower-gait (BUG-5e1a7b55): src/gait.rs plays no walking clip more than CYCLES_MAX times a second; where a clip has a flight long
# enough, the foot down stands and the flight is played slower (a bound).
CYCLES_MAX = 3.0
AIR_MIN = 0.10          # the least share of a clip off the ground for the game to bound it
AIR_STRETCH_MIN = 0.05  # a shorter moment off the ground is not written
HAND_NEAR_M = 0.03      # a Hand counts as a limb where its sole comes this near the lowest foot


def air_stretches(feet_paths, hand_paths):
    """[[start, end]] (fractions of the clip; end past 1 goes round) in which no limb touches the ground, by height alone: every foot's,
    and every ground-reaching hand's, sole is more than PLANT_TOL_M above the lowest it gets."""
    def soles(paths):
        by = {}
        for name, p in paths.items():
            by.setdefault(name.split('#')[0], []).append(p[:, 1])
        return [np.min(np.array(v), axis=0) for v in by.values()]
    feet = soles(feet_paths)
    if not feet:
        return []
    ground = min(float(y.min()) for y in feet)
    limbs = feet + [y for y in soles(hand_paths) if float(y.min()) <= ground + HAND_NEAR_M]
    air = np.logical_and.reduce([y > y.min() + PLANT_TOL_M for y in limbs])
    n = len(air)
    if air.all():
        return []
    return [[round(first / n, 4), round((first + length) / n, 4)] for first, length in stance_runs(air) if length >= AIR_STRETCH_MIN * n]


def air_share(stretches, knots=None):
    """The share of the walk's phase the stretches take: through the clip's curve (clip_warp's (phase, fraction) knots) where it has one."""
    def phase(f):
        if not knots:
            return f
        whole = math.floor(f)
        return whole + float(np.interp(f - whole, [k[1] for k in knots], [k[0] for k in knots]))
    return sum(phase(b) - phase(a) for a, b in stretches)


def bounds_at(pace, dur, stride, air):
    """Whether the game bounds a clip of length `dur`, measured stride `stride` and air share `air` at `pace` (src/gait.rs `plan`)."""
    if not dur or not stride or air < AIR_MIN:
        return False
    rate = pace / stride
    if rate / dur <= CYCLES_MAX + 1e-3 or rate > RATE_TRUE_MAX + 1e-3:
        return False
    flight = 1.0 / CYCLES_MAX - (1.0 - air) * dur / rate
    return flight > 0 and air * dur / flight >= RATE_LO


# A step found by a toe, a leg or a paw is taken only this near the game's own figure.
OTHER_BAND = 0.25


def measure_glb(path, recorded=None, least=0.0):
    """What the importers write into a made model's data: {'stride_speed': [0, walk, run] m/s, 'plant_start_s': [0, walk,
    run], and 'clip_warp' [null, {dur, knots}, {dur, knots}] only for a clip that slides over the bound as it is}. A clip with no planted foot (a flier, a crawler, no clip) has 0: the game then keeps the recorded clip_speed."""
    rig = Rig(path)
    speed, start, warp, edge = [0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [None, None, None], [0.0, 0.0, 0.0]
    length, air, shares = [0.0, 0.0, 0.0], [None, None, None], {}
    measured = {}
    for i, clip in ((1, 'Walk'), (2, 'Run')):
        if clip in rig.clips:
            length[i] = round(float(rig.clips[clip][0]), 4)
        if clip in rig.clips:
            stride = None
            # The feet first. Where they take no step, Brilliant Diamond's kinds (`least`) are asked at their toes, legs and
            # fore paws, whose figure is taken only beside the game's own (within OTHER_BAND).
            for n, bones in enumerate((rig.feet(), rig.named('Toe'), rig.named('Leg'), rig.hands())):
                if n and not (least and recorded and recorded[i]):
                    break
                if not bones:
                    continue
                dur, _, paths = rig.foot_paths(clip, bones)
                stride, _ = analyse(paths, dur)
                # `least`: a figure under this share of the one the game records is no foot's step (a fin's tip, a tail's): left out.
                if stride and recorded and stride < least * recorded[i]:
                    stride = None
                if stride and n and abs(stride / recorded[i] - 1.0) > OTHER_BAND:
                    stride = None
                if stride:
                    break
            if stride:
                speed[i] = round(stride, 4)
                start[i] = start_phase(paths, dur)
                w = choose_warp(paths, dur)
                if w:
                    warp[i] = dict(dur=w['dur'], knots=w['knots'])
                measured[clip] = (dur, paths, stride, gains_of_knots(w['knots']) if w else None)
                hands = rig.foot_paths(clip, rig.hands())[2] if rig.hands() else {}
                # (where the step was found at the toes, legs or fore paws, the Foot bones still stand on the ground: a body with a
                # planted hind foot is not in the air)
                air[i] = air_stretches({**rig.foot_paths(clip)[2], **paths}, hands)
                shares[clip] = air_share(air[i], w['knots'] if w else None)
                if i == 2:   # Run only: its pace is FireRed's own run; a wild Pokemon's Walk pace is its roam speed, which is not known here
                    edge[i] = choose_rate_edge(paths, dur, RUN_CELLS_S, stride) or 0.0
    out = dict(stride_speed=speed, plant_start_s=start)
    if any(length):
        out['clip_s'] = length   # [0, Walk's, Run's] seconds: how many times a second a clip goes round at a rate (gait.rs plan)
    if measured:
        out['clip_air'] = air    # [None, Walk's, Run's]: the stretches with every limb off the ground (gait.rs Bound)
    hop = choose_hop_over(measured, edges=edge, recorded=recorded, airs=shares)
    if hop:
        out['hop_over'] = round(hop, 3)   # the lowest FireRed pace this kind's feet cannot keep: the game hops it there and above (gait.rs hops)
    if any(edge):
        out['clip_rate'] = edge   # [0, 0, Run's]: the highest rate the Run clip may be played at (gait.rs choose_edged)
    if any(warp):
        out['clip_warp'] = warp   # [None, Walk's, Run's]: the clips that slide are played through their curve (gait.rs)
    return out


def import_fields(path, label='', recorded=None, least=0.0):
    """measure_glb for an importer: a model whose clips cannot be read is imported without the two fields (the game then
    plays its recorded clip speeds), and says so. `recorded` = the entry's clip_speed [Idle, Walk, Run] (see choose_hop_over)."""
    try:
        return measure_glb(path, recorded=recorded, least=least)
    except MemoryError:
        raise
    except Exception as e:  # one model must not stop the import of the others
        print('%s: stride speed not measured (%s)' % (label, str(e)[:100] or type(e).__name__), flush=True)
        return {}


RATE_TRUE_MAX = 10.0    # the fastest true rate whose slide the tool measures (foot_slide.py states none beyond it)


def choose_rate_edge(paths, dur, pace, stride, bound=SLIDE_BOUND_CM, slide=None):
    """The highest playback rate (`clip_rate`) a clip may be played at, when the game's usual cap RATE_EDGE holds it back wrongly: the clip's
    true rate (pace / stride, what choose plays when it is not capped) is above RATE_EDGE (up to RATE_TRUE_MAX, the most whose slide is
    measured), the foot slides over `bound` at RATE_EDGE and stands (within `bound` and less) at the true rate. Otherwise None: the clip
    plays as it did. The edge is the true rate rounded up to three places, so at this pace the clip is not capped. `slide(paths, dur, ground,
    rate)` is slide_cm unless a test stands one in."""
    slide = slide or slide_cm
    if not stride or not pace or pace <= 0:
        return None
    true = pace / stride
    if not RATE_EDGE < true <= RATE_TRUE_MAX:
        return None
    at_edge, at_true = slide(paths, dur, pace, RATE_EDGE), slide(paths, dur, pace, true)
    if at_edge is None or at_true is None or at_edge <= bound or at_true > bound or at_true >= at_edge:
        return None
    return math.ceil(true * 1000) / 1000


def gait_for(walk, run, pace, edges=None):
    """The clip and playback rate for a movement at `pace` (cells, metres, a second) from the two stride speeds (0 =
    none): (clip index 1 Walk / 2 Run, rate, listed). Mirrors src/gait.rs. The clip whose rate is inside RATE_LO..RATE_HI
    and nearer 1; if neither is inside, the nearer to 1 at its true rate up to RATE_EDGE, and `listed` is True."""
    cands = [(c, pace / s) for c, s in ((1, walk), (2, run)) if s > 0]
    if not cands:
        return 1, 1.0, False
    edge_of = lambda clip: max(RATE_EDGE, (edges or [0, 0, 0])[clip] or 0)   # a written edge lifts the clip's cap, never lowers it
    inside = [c for c in cands if RATE_LO <= c[1] <= RATE_HI]
    if inside:
        clip, rate = min(inside, key=lambda c: abs(math.log(c[1])))
        return clip, rate, False
    clip, rate = min(cands, key=lambda c: abs(math.log(c[1])))
    return clip, min(rate, edge_of(clip)), True


def choose_hop_over(clips, bound=SLIDE_BOUND_CM, edges=None, slide=None, recorded=None, airs=None):
    """The lowest of FireRed's two paces (WALK_CELLS_S, RUN_CELLS_S) at which the clip the game plays is held below its true rate (the cap
    RATE_EDGE, or the written `edges`) and its feet slide over `bound` there: a pace the feet cannot keep. The game then hops the kind on its
    standing clip at that pace and above (gait::hops). None when there is none. `clips` = {'Walk': (dur, paths, stride[, gains]), 'Run': ...}:
    `gains` is the clip's time curve (clip_warp) when it has one, which the slide is measured through. `slide(paths, dur, ground, rate)` is
    slide_cm unless a test stands one in. `recorded` = the entry's clip_speed [Idle, Walk, Run]: the game takes it as a clip's stride where the clip
    has no measured one (models.rs stride_speeds), so the clip it plays at a pace is chosen from it too; a clip picked on a recorded speed has no
    planted foot to measure and is left alone."""
    rec = (list(recorded or []) + [0, 0, 0])[:3]
    def stride_of(name):
        return (clips.get(name) or (0, 0, 0))[2] or 0
    for pace in (WALK_CELLS_S, RUN_CELLS_S):
        clip, rate, listed = gait_for(stride_of('Walk') or rec[1] or 0, stride_of('Run') or rec[2] or 0, pace, edges=edges)
        data = clips.get('Walk' if clip == 1 else 'Run')
        if not listed or not data or not data[2] or rate >= pace / data[2] - 1e-6:
            continue
        dur, paths, _stride = data[:3]
        if slide:
            s = slide(paths, dur, pace, rate)
        elif len(data) > 3 and data[3] is not None:
            s = slide_cm_warped(paths, dur, pace, rate, data[3])
        else:
            s = slide_cm(paths, dur, pace, rate)
        # (a clip the game bounds at this pace stands its foot there: nothing to hop for)
        if s is not None and s > bound and not bounds_at(pace, dur, _stride, (airs or {}).get('Walk' if clip == 1 else 'Run', 0)):
            return pace
    return None


def clip_rows(path, recorded, key=''):
    """One row per walking clip of a made model."""
    rig = Rig(path)
    rows = []
    for clip, rec in (('Walk', recorded[1]), ('Run', recorded[2])):
        if clip not in rig.clips or not rig.feet():
            rows.append(dict(key=key, clip=clip, recorded=rec, stride=None, note='no feet' if clip in rig.clips else 'no clip'))
            continue
        dur, _, paths = rig.foot_paths(clip)
        stride, per = analyse(paths, dur)
        rows.append(dict(key=key, clip=clip, recorded=rec, stride=stride, duration=dur, feet=per,
                         start=start_phase(paths, dur) if stride else 0.0, _paths=paths))
    return rows


def table(models_dir, entries, keys=None):
    out = []
    for e in entries:
        if keys and e['key'] not in keys:
            continue
        p = os.path.join(models_dir, e['file'].replace('models/', '', 1)) if not os.path.isabs(e['file']) else e['file']
        if not os.path.exists(p):
            continue
        out.extend(clip_rows(p, (e.get('clip_speed') or [0, 0, 0]) + [0, 0, 0], e['key']))
    return out


# What measure_glb writes into a manifest entry: a measure written again drops them first.
MEASURED_FIELDS = ('stride_speed', 'plant_start_s', 'hop_over', 'clip_rate', 'clip_warp', 'clip_s', 'clip_air')


def write_again(manifest, keys=None):
    """Every Pokemon entry (or `keys`) of the manifest measured again from its made model, and written into it; no game file is read and no
    model is made. Returns how many entries were written."""
    entries = json.load(open(manifest, encoding='utf-8'))
    folder, done = os.path.dirname(manifest), 0
    for e in entries:
        p = os.path.join(folder, e['file'].replace('models/', '', 1)) if not os.path.isabs(e['file']) else e['file']
        if (keys is not None and e['key'] not in keys) or not e.get('dex') or not os.path.exists(p):
            continue
        made = import_fields(p, e['key'], recorded=e.get('clip_speed'))
        if not made:
            continue
        for k in MEASURED_FIELDS:
            e.pop(k, None)
        e.update(made)
        done += 1
    with open(manifest + '.tmp', 'w', encoding='utf-8') as f:
        json.dump(entries, f, indent=2)
    os.replace(manifest + '.tmp', manifest)
    return done


def main(argv):
    root = argv[0]
    mf = root if root.endswith('.json') else os.path.join(root, 'slice-models.json')
    entries = json.load(open(mf))
    models_dir = os.path.dirname(mf)
    keys = None
    if '--keys' in argv:
        keys = set(argv[argv.index('--keys') + 1].split(','))
    if '--write' in argv:      # python -I stride_speed.py <assets/models> --write [--keys a,b]
        print('%d entries measured again' % write_again(mf, keys))
        return
    rows = table(models_dir, entries, keys)
    for r in rows:
        r.pop('_paths', None)
        print(r['key'], r['clip'], 'rec', r['recorded'], 'stride', None if r['stride'] is None else round(r['stride'], 3), r.get('note', ''))
    if '--report' in argv:
        json.dump(rows, open(argv[argv.index('--report') + 1], 'w'), indent=1, default=float)


if __name__ == '__main__':
    main(sys.argv[1:])
