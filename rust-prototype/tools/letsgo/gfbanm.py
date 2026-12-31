"""Let's Go .gfbanm reader (schema/quaternion packing from Switch Toolbox gfbanim.cs / GFBANM.cs).
Returns per-bone keyframe lists of local scale / rotation (quaternion xyzw) / translation, and which
meshes the clip shows: table 3 holds one visibility track per mesh (kind 1: a fixed flag, left out of
the file when false; kinds 2 to 4: keyed flags, a bit a key)."""
import struct, math
from gfbmdl import T

def unpack_s15(u):
    sign = (u >> 14) & 1
    u &= 0x3FFF
    if sign == 0:
        u -= 0x4000
    return u

SWIZ = ((0, 3, 2, 1), (3, 0, 2, 1), (3, 2, 0, 1), (3, 2, 1, 0))
MAXV = 1 / (0x399E * math.sqrt(2.0))

def packed_quat(xv, yv, zv):
    """xv/yv/zv = the three stored ushorts in file order; returns (x, y, z, w)."""
    cq = ((zv & 0xFFFF) << 32) | ((yv & 0xFFFF) << 16) | (xv & 0xFFFF)
    extra = cq & 7
    num = cq >> 3
    B = (1 << 15) - 1
    x = unpack_s15((num >> 30) & B)
    y = unpack_s15((num >> 15) & B)
    z = unpack_s15(num & B)
    fx, fy, fz = x * MAXV, y * MAXV, z * MAXV
    q = [math.sqrt(max(0.0, 1 - fx * fx - fy * fy - fz * fz)), fx, fy, fz]
    m = SWIZ[extra & 3]
    r = [q[m[0]], q[m[1]], q[m[2]], q[m[3]]]
    if extra >> 2:
        r = [-v for v in r]
    return tuple(r)

def _union(t, type_slot, val_slot):
    kind = t.scalar(type_slot, 'B')
    return kind, (t.table(val_slot) if kind else None)

def _vec_track(kind, tt, nframes, width=3):
    """The keys of a track of `width` floats (3: a scale or translation; 1 or 3 for a material's float and colour tracks, material_anim.py)."""
    if not kind or tt is None:
        return None
    fl, sz = '<' + 'f' * width, 4 * width
    if kind == 1:   # fixed
        v = tt.struct_(0, 'f' * width)
        return [(0, v)]
    if kind == 2:   # dynamic: one per frame
        n, b = tt._vec(0)
        return [(i, struct.unpack_from(fl, tt.d, b + sz * i)) for i in range(n)]
    # framed 16 / 8
    n, fb = tt._vec(0)
    fmt = 'H' if kind == 3 else 'B'
    frames = struct.unpack_from('<%d%s' % (n, fmt), tt.d, fb) if n else ()
    m, vb = tt._vec(1)
    return [(frames[i] if i < len(frames) else i, struct.unpack_from(fl, tt.d, vb + sz * i)) for i in range(m)]

def flag_keys(kind, tt, nframes):
    """[(frame, shown)] of a keyed flag track: one a frame (kind 2) or at its own frames (3 and 4), the flags a bit a key, the lowest
    bit of the first byte first."""
    if tt is None:
        return []
    if kind == 2:
        n, b = tt._vec(0)
        frames, at, held = range(min(nframes, 8 * n)), b, n
    else:
        n, fb = tt._vec(0)
        frames = struct.unpack_from('<%d%s' % (n, 'H' if kind == 3 else 'B'), tt.d, fb) if n else ()
        held, at = tt._vec(1)
    return [(f, bool(tt.d[at + i // 8] >> (i % 8) & 1)) for i, f in enumerate(frames) if i < 8 * held]


def _rot_track(kind, tt):
    if not kind or tt is None:
        return None
    if kind == 1:
        return [(0, packed_quat(*tt.struct_(0, 'HHH')))]
    if kind == 2:
        n, b = tt._vec(0)
        return [(i, packed_quat(*struct.unpack_from('<HHH', tt.d, b + 6 * i))) for i in range(n)]
    n, fb = tt._vec(0)
    fmt = 'H' if kind == 3 else 'B'
    frames = struct.unpack_from('<%d%s' % (n, fmt), tt.d, fb) if n else ()
    m, vb = tt._vec(1)
    return [(frames[i] if i < len(frames) else i, packed_quat(*struct.unpack_from('<HHH', tt.d, vb + 6 * i))) for i in range(m)]

def _events(root):
    """The clip's timed marks, [(name, first frame, last frame)]: table 4 of a clip file holds one table per mark, field 0
    its name ('Pokemon/ButuriStart' where a physical attack lands, 'Pokemon/EffectStart' where its effect starts,
    'Pokemon/SEStart' a sound), fields 1 and 2 the frames it spans (checked over the 151 kinds' attack clips: inside the
    clip, first <= last)."""
    out = []
    try:
        t = root.table(4)
        for e in (t.tables(0) if t else []):
            name = e.string(0)
            if name:
                out.append((name, e.scalar(1, 'I'), e.scalar(2, 'I')))
    except MemoryError:
        raise
    except Exception:
        return []
    return out


def material_tracks(root, nframes):
    """{material: {value name: (kind, [(frame, value)])}}: the clip's float tracks per material (root table 2, each entry's table 2;
    a track: its name, its kind as a bone's, its data)."""
    out = {}
    table = root.table(2)
    for entry in (table.tables(0) if table else []):
        if not entry.off(2):
            continue
        tracks = {}
        for t in entry.tables(2):
            kind = t.scalar(1, 'B')
            keys = _vec_track(kind, t.table(2), nframes, 1)
            if keys:
                tracks[t.string(0)] = (kind, [(f, 0.0 if v is None else v[0]) for f, v in keys])   # a fixed 0 is left out of the file
        if tracks:
            out[entry.string(0)] = tracks
    return out


def load(d):
    root = T(d, struct.unpack_from('<I', d, 0)[0])
    cfg = root.table(0)
    frames = cfg.scalar(1, 'I') if cfg else 0
    fps = cfg.scalar(2, 'I') if cfg else 30
    bones = {}
    bl = root.table(1)
    if bl:
        for b in bl.tables(0):
            name = b.string(0)
            sk, st = _union(b, 1, 2)
            rk, rt = _union(b, 3, 4)
            tk, tt = _union(b, 5, 6)
            bones[name] = dict(scale=_vec_track(sk, st, frames), rot=_rot_track(rk, rt), trans=_vec_track(tk, tt, frames))
    # Mesh visibility: name -> shown at the clip's start; `shows`: name -> [(frame, shown)] of a track that is keyed (GOLEM's plates
    # over its sockets, BUG-5e1a7c91).
    visible, shows = {}, {}
    vl = root.table(3)
    if vl:
        for e in vl.tables(0):
            name = e.string(0)
            if not name:
                continue
            kind = e.scalar(1, 'B')
            inner = e.table(2)
            if kind == 1:
                visible[name] = bool(inner.scalar(0, 'B')) if inner else True
                continue
            keys = flag_keys(kind, inner, frames) if kind in (2, 3, 4) else []
            visible[name] = keys[0][1] if keys else True
            if keys:
                shows[name] = keys
    return dict(frames=frames, fps=fps or 30, bones=bones, visible=visible, shows=shows, events=_events(root),
                mats=material_tracks(root, frames))

def is_gfbanm(d):
    try:
        a = load(d)
        return a['frames'] > 0 and len(a['bones']) > 0
    except MemoryError:
        raise
    except Exception:
        return False
