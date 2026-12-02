"""Stride speed of a made model's clips: how fast the ground must pass under the model for a planted foot to stay put.

Reads a made .glb (its skeleton and Idle / Walk / Run clips; no game is started). The made models play their clips
in place (the Origin bone's travel is taken out, char2glb.in_place), so a foot that is planted travels BACKWARD
relative to the body at exactly the speed the ground passes. For each foot bone this finds the frames where the foot
is planted (down at its lowest, the sole level) and the backward speed of the foot along the model's forward axis (+z)
over them: that is the clip's STRIDE SPEED. The speed the importer recorded (`clip_speed`, the Origin bone's travel in
the source clip) is compared with it.

    python -I tools/letsgo/stride_speed.py <models folder or slice-models.json> [--keys a,b] [--report out.json]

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

    def subtree(self, node):
        out, todo = {node}, [node]
        while todo:
            for c in self.nodes[todo.pop()].get('children', []):
                out.add(c)
                todo.append(c)
        return out

    def skin_data(self):
        """(joint node list, inverse bind [J,4,4], positions [V,3], joints [V,4], weights [V,4]) of the first skinned mesh
        primitives, concatenated."""
        if hasattr(self, '_skin'):
            return self._skin
        pos, jts, wts, joints, ibm = [], [], [], None, None
        for n in self.nodes:
            if 'skin' not in n or 'mesh' not in n:
                continue
            skin = self.j['skins'][n['skin']]
            if joints is None:
                joints = skin['joints']
                ibm = accessor(self.j, self.b, skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
            elif skin['joints'] != joints:
                continue
            for prim in self.j['meshes'][n['mesh']]['primitives']:
                at = prim['attributes']
                if 'JOINTS_0' not in at or 'WEIGHTS_0' not in at:
                    continue
                pos.append(accessor(self.j, self.b, at['POSITION']))
                jts.append(accessor(self.j, self.b, at['JOINTS_0']).astype(int))
                wts.append(accessor(self.j, self.b, at['WEIGHTS_0']))
        if joints is None or not pos:
            self._skin = None
        else:
            self._skin = (joints, ibm, np.vstack(pos), np.vstack(jts), np.vstack(wts))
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

    def foot_paths(self, clip):
        """{point name: positions [N,3] in the model's frame, metres, over one cycle} of the sole points of every foot."""
        dur, tracks = self.clips[clip]
        sk = self.skin_data()
        times = np.arange(SAMPLES) * dur / SAMPLES
        out = {}
        if sk is None:
            return dur, times, out
        joints, ibm, pos, jts, wts = sk
        picks = {}
        for f in self.feet():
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


def planted_masks(paths):
    """{point: bool mask of its frames} where a sole point is planted: within PLANT_TOL_M of the lowest any point of its
    foot reaches over the cycle, and its foot does rise and fall."""
    low, high = {}, {}
    for name, p in paths.items():
        foot = name.split('#')[0]
        low[foot] = min(low.get(foot, 1e9), float(p[:, 1].min()))
        high[foot] = max(high.get(foot, -1e9), float(p[:, 1].max()))
    out = {}
    for name, p in paths.items():
        foot = name.split('#')[0]
        m = p[:, 1] <= low[foot] + PLANT_TOL_M
        if high[foot] - low[foot] >= MIN_FOOT_LIFT_M and 3 <= m.sum() <= SAMPLES * 0.9:
            out[name] = m
    return out


def _back_speed(p, dur):
    """Backward speed (m/s) of a point along the model's forward axis +z at every frame (the clip is a loop)."""
    dt = dur / SAMPLES
    return -(np.roll(p, -1, axis=0) - np.roll(p, 1, axis=0))[:, 2] / (2 * dt)


def analyse(paths, dur):
    """Stride speed (m/s): the median, over the frames where a sole point is planted, of its backward speed along +z (the
    median is the speed that leaves the least slide). None when nothing is planted or the speed is under MIN_STRIDE.
    Second value: the median per foot."""
    speeds, per = [], {}
    for name, m in planted_masks(paths).items():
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
    for name, m in planted_masks(paths).items():
        back = _back_speed(paths[name], dur)
        over = np.where(m, np.abs(ground - rate * back), 0.0) * (dt / rate)
        for s0 in range(n):
            totals.append(over[(s0 + np.arange(steps)) % n].sum())
    return 100.0 * float(np.mean(totals)) if totals else None


def start_phase(paths, dur):
    """The moment (seconds into the clip) a walk starts from standing: a frame where a foot has just been planted (its
    stance begins), the one where the most points land."""
    n = SAMPLES
    masks = planted_masks(paths)
    best, best_score = 0, -1
    for k in range(n):
        score = sum(1 for m in masks.values() if m[k] and not m[k - 1])
        if score > best_score:
            best, best_score = k, score
    return round(best * dur / n, 4)


def measure_glb(path):
    """What the importers write into a made model's data: {'stride_speed': [0, walk, run] m/s, 'plant_start_s': [0, walk,
    run]}. A clip with no planted foot (a flier, a crawler, no clip) has 0: the game then keeps the recorded clip_speed."""
    rig = Rig(path)
    speed, start = [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]
    for i, clip in ((1, 'Walk'), (2, 'Run')):
        if clip in rig.clips and rig.feet():
            dur, _, paths = rig.foot_paths(clip)
            stride, _ = analyse(paths, dur)
            if stride:
                speed[i] = round(stride, 4)
                start[i] = start_phase(paths, dur)
    return dict(stride_speed=speed, plant_start_s=start)


def import_fields(path, label=''):
    """measure_glb for an importer: a model whose clips cannot be read is imported without the two fields (the game then
    plays its recorded clip speeds), and says so."""
    try:
        return measure_glb(path)
    except Exception as e:  # one model must not stop the import of the others
        print('%s: stride speed not measured (%s)' % (label, str(e)[:100] or type(e).__name__), flush=True)
        return {}


def gait_for(walk, run, pace):
    """The clip and playback rate for a movement at `pace` (cells, metres, a second) from the two stride speeds (0 =
    none): (clip index 1 Walk / 2 Run, rate, listed). Mirrors src/gait.rs. The clip whose rate is inside RATE_LO..RATE_HI
    and nearer 1; if neither is inside, the nearer to 1 at its true rate up to RATE_EDGE, and `listed` is True."""
    cands = [(c, pace / s) for c, s in ((1, walk), (2, run)) if s > 0]
    if not cands:
        return 1, 1.0, False
    inside = [c for c in cands if RATE_LO <= c[1] <= RATE_HI]
    if inside:
        clip, rate = min(inside, key=lambda c: abs(math.log(c[1])))
        return clip, rate, False
    clip, rate = min(cands, key=lambda c: abs(math.log(c[1])))
    return clip, min(rate, RATE_EDGE), True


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


def main(argv):
    root = argv[0]
    mf = root if root.endswith('.json') else os.path.join(root, 'slice-models.json')
    entries = json.load(open(mf))
    models_dir = os.path.dirname(mf)
    keys = None
    if '--keys' in argv:
        keys = set(argv[argv.index('--keys') + 1].split(','))
    rows = table(models_dir, entries, keys)
    for r in rows:
        r.pop('_paths', None)
        print(r['key'], r['clip'], 'rec', r['recorded'], 'stride', None if r['stride'] is None else round(r['stride'], 3), r.get('note', ''))
    if '--report' in argv:
        json.dump(rows, open(argv[argv.index('--report') + 1], 'w'), indent=1, default=float)


if __name__ == '__main__':
    main(sys.argv[1:])
