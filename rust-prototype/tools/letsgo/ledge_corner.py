"""pewter-ledge-corner (1.3.1): a run of Let's Go's cliff (a node `cliff01_0N`, the faces made of `cliff01_com`) that ends short of the next run is closed.

The model draws a cliff as a profile (a cross-section of 5 to 8 points from the foot to the lip, 0.3 to 0.5 tall) swept along a path. Where the path turns (Pewter's
west wall `pewter_6.glb`: the north-south run at x 25.8, z up to 30.5, turns east at z 31.5, the east-west run starting at x 26.5) the two pieces stop 0.5 to
1.2 apart and the corner is open. This module finds the END RINGS of the pieces (the boundary edges across the profile), pairs two that face each other
(a straight gap of 0.3 to 1.5, or two runs that turn: their lines meet) and makes the triangles that carry each run's cross-section to the line where they meet:
the corner is a MITRE (the two runs' same-height points meet on the line of the corner), a straight gap is closed from both rings to the middle.
The triangles are written as one more source of the map's `<map>_fills.glb` (glb_merge), in the file's own units, with the material of the profile segment they
carry on and its picture mapping carried along. Nothing is named by map. Standard library only."""
import glb_stage
import copy
import json
import math
import re
import struct

import glb_merge

CLIFF_NODE = re.compile(r'cliff01_0\d$')
FACE_MATERIAL = 'cliff01_com'
KEY = 0.005               # tiles: two vertices closer than this (each way) are the same point
RING_RISE = 0.3           # a ring rises at least this (tiles) and has at least RING_POINTS points
RING_POINTS = 4
EDGE_RUN, EDGE_RISE = 0.35, 0.02      # a profile edge runs at most EDGE_RUN sideways and rises at least EDGE_RISE
TRACE_MIN = 0.05          # a ring whose points spread less than this sideways has no direction
GAP_MIN, GAP_MAX = 0.3, 1.5
RING_Y_TOL = 0.1          # the two rings' points at one place in the profile differ by at most this in height
SIDE_TOL = 0.6            # straight: how far sideways one ring may lie from the other
FACING = -0.9             # straight: the two outward directions' dot product at most this
CORNER_DOT = 0.35         # a corner: the two outward directions are this near a right angle (|dot| at most this)


def _sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def _dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def _norm(a):
    n = math.sqrt(_dot(a, a)) or 1.0
    return tuple(x / n for x in a)


def _key(v):
    return (round(v[0] / KEY), round(v[1] / KEY), round(v[2] / KEY))


# A vertex is a tuple: x y z (tiles, in the map's frame), nx ny nz, u v, u1 v1, r g b a. A triangle is (primitive index, (V, V, V)).

def _chain_affine(j, node):
    """The (scale, shift) per axis that takes the mesh node's vertex numbers to tiles, from the translations and scales of its ancestors; None when one has a rotation or a matrix."""
    parent = {c: i for i, nd in enumerate(j['nodes']) for c in nd.get('children', [])}
    s, t = [1.0] * 3, [0.0] * 3
    k = node
    while k is not None:
        nd = j['nodes'][k]
        if 'rotation' in nd or 'matrix' in nd:
            return None
        ns, nt = nd.get('scale', [1.0] * 3), nd.get('translation', [0.0] * 3)
        s = [s[a] * ns[a] for a in range(3)]
        t = [t[a] * ns[a] + nt[a] for a in range(3)]
        k = parent.get(k)
    return s, t


def read_cliff(path):
    """(j, b, mesh index, mesh node, affine, [(primitive, (V, V, V))]) of the first node `cliff01_0N` that holds a mesh and whose faces are `cliff01_com` ones; None when the file has none."""
    j, b = glb_merge.read(path)
    for ni, nd in enumerate(j.get('nodes', [])):
        if 'mesh' not in nd or not CLIFF_NODE.search(nd.get('name', '')):
            continue
        aff = _chain_affine(j, ni)
        if aff is None:
            continue
        mesh = j['meshes'][nd['mesh']]
        att = None
        tris = []
        for pi, p in enumerate(mesh['primitives']):
            if not (j['materials'][p['material']].get('name') or '').startswith(FACE_MATERIAL) or 'indices' not in p:
                continue
            a = p['attributes']
            vals = {k: glb_merge.accessor_values(j, b, a[k])[0] for k in ('POSITION', 'NORMAL', 'TEXCOORD_0', 'TEXCOORD_1', 'COLOR_0') if k in a}
            wc = j['accessors'][a['COLOR_0']]['type'] == 'VEC4' if 'COLOR_0' in a else True
            idx = glb_merge.accessor_values(j, b, p['indices'])[0]
            att = att or tuple(sorted(a))

            def vert(i):
                pos = tuple(vals['POSITION'][3 * i + c] * aff[0][c] + aff[1][c] for c in range(3))
                nor = tuple(vals['NORMAL'][3 * i:3 * i + 3]) if 'NORMAL' in vals else (0.0, 1.0, 0.0)
                uv = tuple(vals['TEXCOORD_0'][2 * i:2 * i + 2]) if 'TEXCOORD_0' in vals else (0.0, 0.0)
                uv1 = tuple(vals['TEXCOORD_1'][2 * i:2 * i + 2]) if 'TEXCOORD_1' in vals else (0.0, 0.0)
                col = tuple(vals['COLOR_0'][(4 if wc else 3) * i:(4 if wc else 3) * i + (4 if wc else 3)]) if 'COLOR_0' in vals else (1.0, 1.0, 1.0, 1.0)
                if len(col) == 3:
                    col += (1.0,)
                return pos + nor + uv + uv1 + col
            for t in range(0, len(idx) - 2, 3):
                tris.append((pi, (vert(idx[t]), vert(idx[t + 1]), vert(idx[t + 2]))))
        if tris:
            return j, b, nd['mesh'], ni, aff, tris
    return None


def pieces(tris):
    """The piece number of each triangle: triangles that share a vertex position are one piece."""
    parent = {}

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    for _, t in tris:
        ks = [_key(v) for v in t]
        for k in ks:
            parent.setdefault(k, k)
        for k in ks[1:]:
            parent[find(k)] = find(ks[0])
    ids = {}
    return [ids.setdefault(find(_key(t[0])), len(ids)) for _, t in tris]


def rings(tris):
    """The end rings of the cliff pieces: boundary edges that run across the profile (short sideways, rising), joined into chains that rise by RING_RISE over
    at least RING_POINTS points. Each: dict(piece, pts=[V by height], segs=[(primitive, triangle) of the segment i..i+1], n=(x, z) the horizontal direction out of the piece)."""
    piece = pieces(tris)
    edges = {}
    for ti, (_, t) in enumerate(tris):
        for e in range(3):
            a, b = t[e], t[(e + 1) % 3]
            edges.setdefault(frozenset((_key(a), _key(b))), []).append((ti, a, b))
    graph = {}
    for k, inc in edges.items():
        if len(inc) != 1:
            continue
        ti, a, b = inc[0]
        run = math.hypot(a[0] - b[0], a[2] - b[2])
        if run <= EDGE_RUN and abs(a[1] - b[1]) >= EDGE_RISE:
            ka, kb = _key(a), _key(b)
            graph.setdefault(ka, {})[kb] = (ti, a, b)
            graph.setdefault(kb, {})[ka] = (ti, a, b)
    out, seen = [], set()
    for start in sorted(graph):
        if start in seen or len(graph[start]) != 1:
            continue
        chain, k = [start], start
        seen.add(k)
        while True:
            nxt = [c for c in graph[k] if c not in seen]
            if len(nxt) != 1 or len(graph[k]) > 2:
                break
            k = nxt[0]
            seen.add(k)
            chain.append(k)
        if len(chain) < 2:      # pewter-key-stop: its one neighbour is a junction an earlier walk took: no edge to read
            continue
        verts = {}
        segs = []
        for c0, c1 in zip(chain, chain[1:]):
            ti, a, b = graph[c0][c1]
            verts[c0] = a if _key(a) == c0 else b
            verts[c1] = b if _key(b) == c1 else a
            segs.append((ti, c0, c1))
        pts = [verts[c] for c in chain]
        if len(pts) < RING_POINTS or abs(pts[-1][1] - pts[0][1]) < RING_RISE or any(abs(p[1] - q[1]) < 1e-6 for p, q in zip(pts, pts[1:])):
            continue
        ys = [p[1] for p in pts]
        if not (all(y1 < y2 for y1, y2 in zip(ys, ys[1:])) or all(y1 > y2 for y1, y2 in zip(ys, ys[1:]))):
            continue
        if ys[0] > ys[-1]:
            pts.reverse()
            segs = [(ti, c1, c0) for ti, c0, c1 in reversed(segs)]
        mx, mz = sum(p[0] for p in pts) / len(pts), sum(p[2] for p in pts) / len(pts)
        sxx = sum((p[0] - mx) ** 2 for p in pts)
        szz = sum((p[2] - mz) ** 2 for p in pts)
        sxz = sum((p[0] - mx) * (p[2] - mz) for p in pts)
        ang = 0.5 * math.atan2(2 * sxz, sxx - szz)
        d = (math.cos(ang), math.sin(ang))
        spread = math.sqrt(max(sum(((p[0] - mx) * d[0] + (p[2] - mz) * d[1]) ** 2 for p in pts) / len(pts), 0.0))
        if spread < TRACE_MIN:
            continue
        n = (-d[1], d[0])
        inside = 0.0
        for ti, _, _ in segs:
            for v in tris[ti][1]:
                inside += (v[0] - mx) * n[0] + (v[2] - mz) * n[1]
        if inside > 0:
            n = (-n[0], -n[1])
        out.append(dict(piece=piece[segs[0][0]], pts=pts, segs=[(tris[ti][0], tris[ti][1], c) for ti, c, _ in segs], n=n))
    return out


def _meet(r1, r2):
    """How the two rings meet: ('straight', None) or ('corner', [the mitre point of each profile point: (x, y, z)]); None when they do not."""
    if len(r1['pts']) != len(r2['pts']) or any(abs(p[1] - q[1]) > RING_Y_TOL for p, q in zip(r1['pts'], r2['pts'])):
        return None
    n1, n2 = r1['n'], r2['n']
    dot = n1[0] * n2[0] + n1[1] * n2[1]
    c1 = (sum(p[0] for p in r1['pts']) / len(r1['pts']), sum(p[2] for p in r1['pts']) / len(r1['pts']))
    c2 = (sum(p[0] for p in r2['pts']) / len(r2['pts']), sum(p[2] for p in r2['pts']) / len(r2['pts']))
    d = (c2[0] - c1[0], c2[1] - c1[1])
    if dot <= FACING:
        along = d[0] * n1[0] + d[1] * n1[1]
        side = abs(d[0] * -n1[1] + d[1] * n1[0])
        if GAP_MIN <= along <= GAP_MAX and side <= SIDE_TOL:
            return 'straight', [tuple((p[a] + q[a]) / 2 for a in range(3)) for p, q in zip(r1['pts'], r2['pts'])]
        return None
    if abs(dot) <= CORNER_DOT:
        det = -n1[0] * n2[1] + n2[0] * n1[1]
        if abs(det) < 0.5:
            return None
        mids = []
        for p, q in zip(r1['pts'], r2['pts']):
            rx, rz = q[0] - p[0], q[2] - p[2]
            t = (-rx * n2[1] + n2[0] * rz) / det
            s = (n1[0] * rz - n1[1] * rx) / det
            if not (-0.05 <= t <= GAP_MAX and -0.05 <= s <= GAP_MAX):
                return None
            mids.append((p[0] + t * n1[0], (p[1] + q[1]) / 2, p[2] + t * n1[1]))
        if not all(GAP_MIN <= math.hypot(m[0] - p[0], m[2] - p[2]) + math.hypot(m[0] - q[0], m[2] - q[2]) <= 2 * GAP_MAX for m, p, q in zip(mids, r1['pts'], r2['pts'])):
            return None
        return 'corner', mids
    return None


def _uv_at(tri, p):
    """The picture mapping of triangle `tri` carried (in its plane) to point p."""
    a, b, c = tri
    e1, e2, w = _sub(b[:3], a[:3]), _sub(c[:3], a[:3]), _sub(p, a[:3])
    g11, g12, g22 = _dot(e1, e1), _dot(e1, e2), _dot(e2, e2)
    det = g11 * g22 - g12 * g12
    if abs(det) < 1e-12:
        return a[6:8]
    s = (_dot(w, e1) * g22 - _dot(w, e2) * g12) / det
    t = (_dot(w, e2) * g11 - _dot(w, e1) * g12) / det
    return (a[6] + s * (b[6] - a[6]) + t * (c[6] - a[6]), a[7] + s * (b[7] - a[7]) + t * (c[7] - a[7]))


def _strip(ring, mids):
    """The triangles that carry `ring` to the points `mids`: [(primitive, (V, V, V))], wound as the ring's own triangles are."""
    out = []
    for i, (prim, tri, c0) in enumerate(ring['segs']):
        a, b = ring['pts'][i], ring['pts'][i + 1]
        nrm = _norm(tuple(sum(v[3 + k] for v in tri) for k in range(3)))

        def corner(p, like):
            return tuple(p) + like[3:6] + tuple(_uv_at([v for v in tri], p)) + like[8:10] + like[10:14]
        va, vb = a, b
        ma, mb = corner(mids[i], a), corner(mids[i + 1], b)
        for trio in ((va, vb, mb), (va, mb, ma)):
            geo = _cross(_sub(trio[1][:3], trio[0][:3]), _sub(trio[2][:3], trio[0][:3]))
            if _dot(geo, nrm) < 0:
                trio = (trio[0], trio[2], trio[1])
            if _dot(geo, geo) > 1e-12:
                out.append((prim, trio))
    return out


def bridge(tris):
    """[(primitive, (V, V, V))]: the triangles that close every gap between two end rings of the cliff pieces `tris` (see the module); [] when there is none."""
    rs = rings(tris)
    cand = []
    for i in range(len(rs)):
        for j in range(i + 1, len(rs)):
            m = _meet(rs[i], rs[j])
            if m:
                c1 = rs[i]['pts'][0]
                c2 = rs[j]['pts'][0]
                cand.append((math.hypot(c1[0] - c2[0], c1[2] - c2[2]), i, j, m))
    used, out = set(), []
    for _, i, j, (how, mids) in sorted(cand, key=lambda c: c[:3]):
        if i in used or j in used:
            continue
        used.update((i, j))
        out += _strip(rs[i], mids) + _strip(rs[j], mids)
    return out


def write(src_path, out_path):
    """Writes the bridge of `src_path`'s cliff pieces as a glb in the file's own frame and returns its triangle count (0 and no file when there is no gap)."""
    got = read_cliff(src_path)
    if got is None:
        return 0
    j, b, mi, ni, aff, tris = got
    new = bridge(tris)
    if not new:
        return 0
    w = copy.deepcopy(j)
    blob = bytearray()
    views = []

    def view(data):
        while len(blob) % 4:
            blob.append(0)
        views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(data)))
        blob.extend(data)
        return len(views) - 1
    for img in w.get('images', []):          # the pictures come along
        v = j['bufferViews'][img['bufferView']]
        img['bufferView'] = view(bytes(b[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]))
    accessors = []

    def accessor(values, width, kind, comp=5126, minmax=False):
        data = struct.pack('<%d%s' % (len(values) * width, 'f' if comp == 5126 else 'I'), *[c for r in values for c in r]) if width > 1 else \
            struct.pack('<%dI' % len(values), *values)
        a = dict(bufferView=view(data), componentType=comp, count=len(values), type=kind)
        if minmax:
            a['min'] = [min(r[c] for r in values) for c in range(width)]
            a['max'] = [max(r[c] for r in values) for c in range(width)]
        accessors.append(a)
        return len(accessors) - 1
    inv = lambda p: tuple((p[c] - aff[1][c]) / aff[0][c] for c in range(3))
    prims = []
    old = j['meshes'][mi]['primitives']
    for pi in sorted({p for p, _ in new}):
        vs = [v for p, t in new if p == pi for v in t]
        att = {}
        att['POSITION'] = accessor([inv(v[:3]) for v in vs], 3, 'VEC3', minmax=True)
        att['NORMAL'] = accessor([v[3:6] for v in vs], 3, 'VEC3')
        if 'TEXCOORD_0' in old[pi]['attributes']:
            att['TEXCOORD_0'] = accessor([v[6:8] for v in vs], 2, 'VEC2')
        if 'TEXCOORD_1' in old[pi]['attributes']:
            att['TEXCOORD_1'] = accessor([v[8:10] for v in vs], 2, 'VEC2')
        if 'COLOR_0' in old[pi]['attributes']:
            wide = j['accessors'][old[pi]['attributes']['COLOR_0']]['type'] == 'VEC4'
            att['COLOR_0'] = accessor([v[10:14] if wide else v[10:13] for v in vs], 4 if wide else 3, 'VEC4' if wide else 'VEC3')
        idx = accessor(list(range(len(vs))), 1, 'SCALAR', 5125)
        prims.append(dict(attributes=att, indices=idx, material=old[pi]['material'], mode=4))
    parent = {c: i for i, nd in enumerate(j['nodes']) for c in nd.get('children', [])}
    chain, k = [], ni
    while k is not None:
        chain.append(k)
        k = parent.get(k)
    chain.reverse()
    nodes = []
    for depth, k in enumerate(chain):
        nd = {key: v for key, v in j['nodes'][k].items() if key not in ('children', 'mesh')}
        nd['name'] = 'cliff_bridge' if k == ni else nd.get('name', 'n%d' % depth)
        if k == ni:
            nd['mesh'] = 0
        else:
            nd['children'] = [depth + 1]
        nodes.append(nd)
    w.update(nodes=nodes, meshes=[dict(name='cliff_bridge', primitives=prims)], accessors=accessors, bufferViews=views, scenes=[dict(nodes=[0])], scene=0)
    w['buffers'] = [dict(byteLength=len(blob))]
    for key in ('animations', 'skins', 'cameras'):
        w.pop(key, None)
    while len(blob) % 4:
        blob.append(0)
    js = json.dumps(w, separators=(',', ':')).encode()
    js += b' ' * ((4 - len(js) % 4) % 4)
    data = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(blob)) + struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(blob), 0x004E4942) + bytes(blob)
    glb_stage.put(out_path, data)
    return len(new)


def has_cliff(path):
    """Whether the file names a node `cliff01_0N` (only its JSON chunk is read)."""
    with open(path, 'rb') as f:
        head = f.read(20)
        if len(head) < 20:
            return False
        return re.search(rb'"name":"cliff01_0\d"', f.read(struct.unpack_from('<I', head, 12)[0])) is not None


def sources(paths, work, mid):
    """([(file, [(0, 0, 0, 1.0)])] for glb_merge, the triangle count): the bridge of each of `paths` that has a gap, written in `work`."""
    import os
    out, total = [], 0
    for k, p in enumerate(paths):
        if not has_cliff(p):
            continue
        dst = os.path.join(work, 'cliffbridge_%s_%d.glb' % (mid, k))
        n = write(p, dst)
        if n:
            out.append((dst, [(0.0, 0.0, 0.0, 1.0)]))
            total += n
    return out, total
