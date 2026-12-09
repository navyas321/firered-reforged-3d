"""Brilliant Diamond's animation clips (0.18.0, the importer starts; design 0.18.0-bd-importer-start.md, rules BD-1 to BD-12).

Pure Python, standard library only, so its tests need no game file and no Unity package. Written from the facts notes
(research bdsp-m0-facts.md section 5 and bdsp-m1-m4-facts.md section 2), not from any outside code.

What the game's files hold: every Pokemon clip is a Unity 2019.4 Mecanim "muscle clip" of generic Transform bindings,
with three stores that together number the curves 0..N-1 in this order: streamed, dense, constant.
- m_StreamedClip.data (uint32 words): frames of (time float32, key count n, n keys of (curve index, a, b, c, d)). A key
  begins a segment of its curve that runs to that curve's next key; inside it value = ((a*dt + b)*dt + c)*dt + d, dt = t - key time.
  The first frame is at -FLT_MAX with every curve keyed (a = b = c = 0: the value before the clip); the last is at +inf with no keys.
- m_DenseClip: m_FrameCount frames of m_CurveCount values, frame-major, from m_BeginTime at m_SampleRate (linear between).
- m_ConstantClip.data: one value per curve.
- m_ClipBindingConstant.genericBindings, in order, expand to consecutive curves: typeID 4 (Transform), attribute 1 position
  (3 curves), 2 quaternion (4), 3 scale (3), 4 Euler degrees (3). `path` is the CRC32 of the Transform's path under the prefab root.

The input is the clip's type tree as a plain dict (UnityPy's read_typetree), so a test can hand it a tiny made-up clip.
"""
import bisect
import math
import re
import struct
import zlib

FLT_BIG = 1e30                      # the streamed store's first frame is at -FLT_MAX (-3.4028e38), not -inf
ATTR_COUNT = {1: 3, 2: 4, 3: 3, 4: 3}
ATTR_NAME = {1: 'pos', 2: 'rot', 3: 'scale', 4: 'euler'}
TRANSFORM = 4
# BD-4: the order the three Euler angles are applied in: x first, then y, then z (q = qz * qy * qx). Found from the data
# (the order whose posed boxes agree with the game's own per-motion boxes), NOT from Unity's documentation (z, x, y).
# A real-file check re-runs the six-order study (design rule BD-4).
EULER_ORDER = 'xyz'

# BD-3: the nine clips. glTF clip name -> the game's codes, first present wins. Idle, Walk, Run, Attack, Hurt, Faint are
# what models.rs plays; Special is the second attack as Let's Go's files carry it; Land the landing; FieldIdle a field wait.
ROLES = (
    ('Idle', ('ba10_waitA01',)),
    ('Walk', ('fi20_walk01',)),
    ('Run', ('fi21_run01',)),
    ('Attack', ('ba20_buturi01', 'ba21_tokusyu01')),
    ('Special', ('ba21_tokusyu01', 'ba20_buturi01')),
    ('Hurt', ('ba30_damageS01',)),
    ('Faint', ('ba41_down01',)),
    ('Land', ('ba01_landA01', 'ba01_land01', 'ba01_landB01', 'ba01_landC01')),
    ('FieldIdle', ('fi01_wait01', 'kw01_wait01')),
)
ROLE_NAMES = tuple(n for n, _ in ROLES)
# Roles every kind must have for the game to play it (M0: all 493 have these, 16 lack only Faint).
REQUIRED = ('Idle', 'Walk', 'Run', 'Attack', 'Hurt')

CLIP_NAME = re.compile(r'^pm\d{4}_\d{2}(?:_\d{2})?_(?P<code>.+)$')


class ClipError(ValueError):
    """A clip whose data does not have the layout the facts notes describe."""


def crc_path(path):
    """The binding hash of a Transform path under the prefab root ('Origin/Waist/Spine1')."""
    return zlib.crc32(path.encode('utf-8'))


def clip_code(name):
    """'pm0152_00_00_ba10_waitA01' -> 'ba10_waitA01' (the pm number, form and shiny digits taken off)."""
    m = CLIP_NAME.match(name)
    return m.group('code') if m else name


def clip_owner(name):
    """'pm0152_00_00_ba10_waitA01' -> 'pm0152_00_00': the pm number, form and shiny digits, which name the model the clip was made for. Raises
    ClipError on a name outside the game's pattern (CLIP_NAME)."""
    m = CLIP_NAME.match(name)
    if not m:
        raise ClipError('clip %r is not named pmNNNN_FF[_SS]_<code>' % name)
    return name[:m.start('code') - 1]


def _floats(words):
    n = len(words)
    return struct.unpack('<%df' % n, struct.pack('<%dI' % n, *words)) if n else ()


def walk_streamed(words):
    """The streamed blob as {curve index: [(time, a, b, c, d), ...]} in time order. Raises ClipError if the walk does
    not end exactly at the blob's end (the layout check the facts notes ran on all 9,896 streamed clips)."""
    fl = _floats(words)
    keys = {}
    i, n = 0, len(words)
    last_t = None
    while i < n:
        if i + 2 > n:
            raise ClipError('streamed blob ends inside a frame header')
        t, count = fl[i], words[i + 1]
        i += 2
        if last_t is not None and t < last_t:
            raise ClipError('streamed frame times go backwards')
        last_t = t
        if i + 5 * count > n:
            raise ClipError('streamed blob ends inside a frame')
        for _ in range(count):
            keys.setdefault(words[i], []).append((t, fl[i + 1], fl[i + 2], fl[i + 3], fl[i + 4]))
            i += 5
    if i != n:
        raise ClipError('streamed walk did not end at the blob end')
    return keys


class Clip:
    """One decoded clip. `tt` is the AnimationClip type tree (a dict)."""

    def __init__(self, tt):
        self.name = tt['m_Name']
        mc = tt['m_MuscleClip']
        self.start, self.stop = float(mc['m_StartTime']), float(mc['m_StopTime'])
        self.loop = bool(mc['m_LoopTime'])
        self.rate = float(tt['m_SampleRate'])
        if self.rate <= 0 or self.stop < self.start:
            raise ClipError('clip %s has no usable rate or length' % self.name)
        cd = mc['m_Clip']['data']
        st, de, co = cd['m_StreamedClip'], cd['m_DenseClip'], cd['m_ConstantClip']
        self.ns = int(st.get('curveCount', 0))
        self.nd = int(de.get('m_CurveCount', 0))
        self.const = [float(v) for v in (co.get('data') or [])]
        self.nc = len(self.const)
        self.dense = [float(v) for v in (de.get('m_SampleArray') or [])]
        self.d_frames = int(de.get('m_FrameCount', 0))
        self.d_rate = float(de.get('m_SampleRate') or self.rate)
        self.d_begin = float(de.get('m_BeginTime', 0.0))
        if self.nd and len(self.dense) < self.d_frames * self.nd:
            raise ClipError('dense store shorter than its frame and curve counts')
        by_curve = walk_streamed(list(st.get('data') or []))
        if by_curve and max(by_curve) >= self.ns:
            raise ClipError('a streamed key names a curve beyond the streamed count')
        self.keys = [by_curve.get(c, []) for c in range(self.ns)]
        self.key_t = [[k[0] for k in ks] for ks in self.keys]
        self.bindings = []          # (path hash, kind, first curve, curve count)
        c = 0
        for g in tt['m_ClipBindingConstant']['genericBindings']:
            if g['typeID'] == TRANSFORM and g['attribute'] in ATTR_COUNT:
                m = ATTR_COUNT[g['attribute']]
                self.bindings.append((g['path'], ATTR_NAME[g['attribute']], c, m))
            else:
                # not a Transform (one clip of kind 319 animates a renderer's material): one curve, kept unread
                m = 1
                self.bindings.append((g['path'], 'other:%d/%d' % (g['typeID'], g['attribute']), c, m))
            c += m
        self.curves = c
        if c != self.ns + self.nd + self.nc:
            raise ClipError('bindings expand to %d curves, the three stores hold %d' % (c, self.ns + self.nd + self.nc))

    @property
    def frame_count(self):
        return int(round((self.stop - self.start) * self.rate)) + 1

    def times(self):
        """Sample times at the clip's own rate, the last one on the clip's end."""
        n = self.frame_count
        return [min(self.stop, self.start + f / self.rate) for f in range(n)]

    def value(self, c, t):
        if c < self.ns:
            ks = self.keys[c]
            if not ks:
                return 0.0
            j = max(0, bisect.bisect_right(self.key_t[c], t) - 1)
            t0, a, b, cc, d = ks[j]
            if t0 < -FLT_BIG:
                return d
            dt = t - t0
            return ((a * dt + b) * dt + cc) * dt + d
        c -= self.ns
        if c < self.nd:
            x = (t - self.d_begin) * self.d_rate
            f0 = max(0, min(self.d_frames - 1, int(math.floor(x))))
            f1 = min(self.d_frames - 1, f0 + 1)
            fr = min(1.0, max(0.0, x - f0))
            v0, v1 = self.dense[f0 * self.nd + c], self.dense[f1 * self.nd + c]
            return v0 + (v1 - v0) * fr
        return self.const[c - self.nd]

    def sample(self, t):
        """{path hash: {'pos': (x, y, z), 'rot': (x, y, z, w) unit length, 'euler': degrees, 'scale': (x, y, z)}} at t,
        in Unity's own left-handed space. Bindings that are not Transforms are skipped."""
        out = {}
        for path, kind, c, m in self.bindings:
            if kind.startswith('other'):
                continue
            v = tuple(self.value(c + k, t) for k in range(m))
            if kind == 'rot':
                norm = math.sqrt(sum(x * x for x in v)) or 1.0
                v = tuple(x / norm for x in v)
            out.setdefault(path, {})[kind] = v
        return out

    def unresolved(self, known_hashes):
        """Binding path hashes that name no node of the prefab (the facts: 71 of 450,440, in kinds 116, 201, 319, 384)."""
        return sorted({p for p, kind, _, _ in self.bindings if not kind.startswith('other') and p not in known_hashes})


# ---- the left-handed to right-handed turn, once (BD-2) ----

def conv_pos(v):
    return (-v[0], v[1], v[2])


def conv_quat(q):
    return (q[0], -q[1], -q[2], q[3])


def qmul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz)


def euler_quat(e, order=EULER_ORDER):
    """Euler degrees to a quaternion, the rotations applied in `order` ('xyz': x first)."""
    q = (0.0, 0.0, 0.0, 1.0)
    for ch in order:
        ax = 'xyz'.index(ch)
        h = math.radians(e[ax]) / 2.0
        v = [0.0, 0.0, 0.0]
        v[ax] = math.sin(h)
        q = qmul((v[0], v[1], v[2], math.cos(h)), q)
    return q


# ---- choosing the nine clips ----

def pick_roles(clips_by_code):
    """{role: (code, clip)} by the first code of each role that is present, and the list of roles that have none.
    `clips_by_code`: {code: Clip}. Never raises for a missing role: 16 kinds have no faint clip (BD-3)."""
    chosen, missing = {}, []
    for role, codes in ROLES:
        for code in codes:
            if code in clips_by_code:
                chosen[role] = (code, clips_by_code[code])
                break
        else:
            missing.append(role)
    return chosen, missing


# ---- sampling a clip into glTF tracks ----

def gltf_tracks(clip, node_of_hash, origin_node=None, rest_origin_xz=(0.0, 0.0), euler_order=EULER_ORDER):
    """The clip as glTF animation tracks: ({node: {'translation': [...], 'rotation': [...], 'scale': [...]}}, times).
    node_of_hash: {path hash: node index} of the skeleton. Hashes that name no node are left out.
    Origin's travel across the ground (x, z) is taken out so the model walks in place (as Let's Go's importer does, BD-6);
    the game moves it. A quaternion track is kept in one hemisphere so LINEAR interpolation never takes the long way."""
    times = clip.times()
    tracks = {}
    for t in times:
        for h, ch in clip.sample(t).items():
            ni = node_of_hash.get(h)
            if ni is None:
                continue
            tr = tracks.setdefault(ni, {})
            if 'pos' in ch:
                p = conv_pos(ch['pos'])
                if ni == origin_node:
                    p = (rest_origin_xz[0], p[1], rest_origin_xz[1])
                tr.setdefault('translation', []).append(p)
            if 'rot' in ch:
                tr.setdefault('rotation', []).append(conv_quat(ch['rot']))
            elif 'euler' in ch:
                tr.setdefault('rotation', []).append(conv_quat(euler_quat(ch['euler'], euler_order)))
            if 'scale' in ch:
                tr.setdefault('scale', []).append(tuple(ch['scale']))
    for tr in tracks.values():
        if 'rotation' in tr:
            fixed = [tr['rotation'][0]]
            for q in tr['rotation'][1:]:
                if sum(a * b for a, b in zip(q, fixed[-1])) < 0:
                    q = tuple(-x for x in q)
                fixed.append(q)
            tr['rotation'] = fixed
    return tracks, [t - clip.start for t in times]


def is_constant(values, tol=1e-7):
    """A channel that does not change over the clip is written as one key."""
    return all(max(abs(a - b) for a, b in zip(v, values[0])) < tol for v in values)


def travel_speed(clip, origin_hash):
    """Origin's travel across the ground in the clip's own units per second (x, z only): kept for `clip_speed`."""
    a = clip.sample(clip.start).get(origin_hash, {}).get('pos')
    b = clip.sample(clip.stop).get(origin_hash, {}).get('pos')
    if not a or not b:
        return 0.0
    return math.hypot(b[0] - a[0], b[2] - a[2]) / max(1e-6, clip.stop - clip.start)
