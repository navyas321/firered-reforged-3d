"""Let's Go .gfbanm reader (schema/quaternion packing from Switch Toolbox gfbanim.cs / GFBANM.cs).
Returns per-bone keyframe lists of local scale / rotation (quaternion xyzw) / translation, and which
meshes the clip shows: table 3 holds one visibility track per mesh (kind 1: a fixed flag, left out of
the file when false)."""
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

def _vec_track(kind, tt, nframes):
    if not kind or tt is None:
        return None
    if kind == 1:   # fixed
        v = tt.struct_(0, 'fff')
        return [(0, v)]
    if kind == 2:   # dynamic: one per frame
        n, b = tt._vec(0)
        return [(i, struct.unpack_from('<fff', tt.d, b + 12 * i)) for i in range(n)]
    # framed 16 / 8
    n, fb = tt._vec(0)
    fmt = 'H' if kind == 3 else 'B'
    frames = struct.unpack_from('<%d%s' % (n, fmt), tt.d, fb) if n else ()
    m, vb = tt._vec(1)
    return [(frames[i] if i < len(frames) else i, struct.unpack_from('<fff', tt.d, vb + 12 * i)) for i in range(m)]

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
    # Mesh visibility: name -> shown (a fixed flag). Other track kinds (keyed flags) count as shown.
    visible = {}
    vl = root.table(3)
    if vl:
        for e in vl.tables(0):
            name = e.string(0)
            if not name:
                continue
            kind = e.scalar(1, 'B')
            inner = e.table(2)
            visible[name] = bool(inner.scalar(0, 'B')) if kind == 1 and inner else True
    return dict(frames=frames, fps=fps or 30, bones=bones, visible=visible)

# Root field 2: the material tracks (D-310, E1). One table per material of the model: field 0 its name, field 1 its
# switch tracks, field 2 its value tracks, field 3 its colour tracks. A track: field 0 the parameter's name, field 1
# its kind, field 2 its data: kind 1 one fixed value (field 0); kind 2 one value per frame (field 0, a vector); kind 3
# frames as 16-bit numbers (field 0) with their values (field 1); kind 4 the same with 8-bit frames. Every clip lists
# every parameter of every material; almost all are fixed. Read off the files themselves over all 209 Pokemon packs
# (no switch or colour track is ever anything but fixed there).

def _keys(t, kind, fmt, size):
    """[(frame, value)] of one track's data table `t` (fmt: 'B' switch, 'f' value, 'fff' colour)."""
    if t is None:
        return []
    def vals(slot):
        n, b = t._vec(slot)
        if fmt == 'fff':
            return [struct.unpack_from('<fff', t.d, b + 12 * i) for i in range(n)]
        if fmt == 'B':
            return list(t.d[b:b + n])
        return list(struct.unpack_from('<%df' % n, t.d, b)) if n else []
    if kind == 1:
        if fmt == 'fff':
            return [(0, t.struct_(0, 'fff') or (0.0, 0.0, 0.0))]
        return [(0, t.scalar(0, fmt))]
    if kind == 2:
        return list(enumerate(vals(0)))
    if kind in (3, 4):
        n, fb = t._vec(0)
        frames = struct.unpack_from('<%d%s' % (n, 'H' if kind == 3 else 'B'), t.d, fb) if n else ()
        return list(zip(frames, vals(1)))
    return []

def material_tracks(d):
    """{material: {parameter: (kind, [(frame, value)])}} of the clip's value tracks (field 2 of each material)."""
    root = T(d, struct.unpack_from('<I', d, 0)[0])
    out = {}
    ma = root.table(2)
    if ma is None:
        return out
    for m in ma.tables(0):
        tr = {}
        if m.off(2):
            for t in m.tables(2):
                kind = t.scalar(1, 'B')
                tr[t.string(0)] = (kind, _keys(t.table(2), kind, 'f', 4))
        out[m.string(0)] = tr
    return out

def visibility_tracks(d):
    """{mesh: (kind, [(frame, byte)])}, every visibility track as stored (kind 1 a fixed flag; the other kinds' bytes are
    given as stored, their packing not read)."""
    root = T(d, struct.unpack_from('<I', d, 0)[0])
    out = {}
    vl = root.table(3)
    if vl is None:
        return out
    for e in vl.tables(0):
        kind = e.scalar(1, 'B')
        out[e.string(0)] = (kind, _keys(e.table(2), kind, 'B', 1))
    return out

def triggers(d):
    """[(name, start frame, end frame, {parameter: value})] of the clip's triggers (root field 4). A parameter's field 1
    is its kind: 4 a string (System/SetBoolParameter's Parameter), else a 32-bit integer (its Value: the low byte the
    flag)."""
    root = T(d, struct.unpack_from('<I', d, 0)[0])
    if not root.off(4) or root.table(4) is None:
        return []
    out = []
    for e in root.table(4).tables(0):
        ps = {}
        if e.off(3):
            for p in e.tables(3):
                t = p.table(2)
                v = None
                if t is not None and t.off(0):
                    v = t.string(0) if p.scalar(1, 'B') == 4 else t.scalar(0, 'i')
                ps[p.string(0)] = v
        out.append((e.string(0), e.scalar(1, 'I'), e.scalar(2, 'I'), ps))
    return out

def is_gfbanm(d):
    try:
        a = load(d)
        return a['frames'] > 0 and len(a['bones']) > 0
    except Exception:
        return False
