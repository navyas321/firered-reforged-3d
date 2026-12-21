"""The shore rule's ground fill: a filled quad is the ground beside it, closed to it, and never lies over ground that is there already.

The wet rules (W1, wet_rules.plan / harbour_rules.write_walk) write `<map>_wet.glb`: a quad for each walkable cell Let's Go's water covers, in the
NAME of the ground beside it but a plain material, a picture rate in place of the model's own, no vertex tint and no second picture set. Beside
the area's ground (FieldGroundShader01, tinted, its pictures from the model's own frame) it drew a second green, a hard straight edge, a picture out of
step, a strip of sand lying 0.004 over the grass, and between the ground's own edge and the cell line a strip with nothing in it (Pallet Town: 0.4 sq tiles).
`dress(wet, grounds)` mends the written file, the one rule for every map that has one (never a map's name):

  S1  every kept triangle takes the ground's own look: the ground material copied whole (shader, pictures, cloud), and per vertex the ground triangle's
      TEXCOORD_0, TEXCOORD_1 and COLOR_0 where the vertex stands (a vertex outside every triangle of that material takes the nearest one's plane);
  S2  a vertex on the filled area's outer edge within STITCH (a quarter tile) of the ground's own boundary edge, and within STEP in height of it, goes onto that edge: no hole
      between two dry cells at one level or at a step under 0.25; a step of STEP or more is left (the bank's, W8);
  S3  a triangle whose samples (its middle, its corners and the middles of its sides, a hair in) all lie over ground of the files at its height (from UNDER above
      it to OVER under it) is not written: nothing lies over the ground it repeats, and what is under the ground is never seen.
Ground = a triangle of a material whose Let's Go extras say kind 1 (the field ground shader); cards, cliffs and standing pieces are not.
Standard library, the importer's readers and writers (glb_merge, harbour_rules, wet_rules, world_fit)."""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import glb_merge  # noqa: E402
import harbour_rules  # noqa: E402
import wet_rules  # noqa: E402
import world_fit  # noqa: E402

KIND_GROUND = 1
KIND_CLIFF = 2      # a cliff or bank wall's own top (its grass or stone lip) is a surface one walks on too: it closes and covers, it gives no look
STITCH = 0.25       # tiles: a filled area's outer vertex this near the ground's own boundary edge goes onto it
STEP = 0.25         # tiles: a height difference of this or more is a step (a bank face's), never closed by a slanted quad
UNDER = 0.3         # tiles: ground this far over a quad or less is the quad's own level (a deck higher than that is another level, and the quad is the way under it)
OVER = 0.05         # tiles: a quad this far over ground that covers it is lying over it
EPS = 1e-6


def read_prims(path):
    """[dict(name, lg, pos, uv0, uv1, col)] per primitive of a file, in the file's world (node matrices applied); pos is a list of triangles' corners in order,
    uv0 / uv1 / col lists of the same length or None. `lg` is the material's Let's Go extras or None."""
    j, b, start = harbour_rules._read(path)
    out = {}
    order = []
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd:
            for pi, p in enumerate(j['meshes'][nd['mesh']]['primitives']):
                at = p['attributes']
                pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in wet_rules._rows(j, b, start, at['POSITION'])]
                get = lambda k: wet_rules._rows(j, b, start, at[k]) if k in at else None
                u0, u1, col = get('TEXCOORD_0'), get('TEXCOORD_1'), get('COLOR_0')
                idx = [k[0] for k in wet_rules._rows(j, b, start, p['indices'])] if 'indices' in p else list(range(len(pos)))
                mat = j['materials'][p['material']] if 'material' in p else {}
                key = (id(p), mat.get('name', ''))
                prim = out.get(key)
                if prim is None:
                    prim = out[key] = dict(name=mat.get('name', ''), lg=(mat.get('extras') or {}).get('lg'), material=p.get('material'), pos=[], uv0=[] if u0 else None,
                                           uv1=[] if u1 else None, col=[] if col else None, path=path)
                    order.append(key)
                for k in idx:
                    prim['pos'].append(pos[k])
                    if u0:
                        prim['uv0'].append(tuple(u0[k]))
                    if u1:
                        prim['uv1'].append(tuple(u1[k]))
                    if col:
                        prim['col'].append(tuple(col[k]))
        for c in nd.get('children', []):
            stack.append((c, m))
    return [out[k] for k in order]


def _bary(p, a, b, c):
    d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
    if abs(d) < 1e-12:
        return None
    l1 = ((b[2] - c[2]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[2] - c[2])) / d
    l2 = ((c[2] - a[2]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[2] - c[2])) / d
    return l1, l2, 1 - l1 - l2


class Ground:
    """The ground of the files: its triangles by material name, with the pictures they carry, and what covers a point."""

    def __init__(self, files):
        self.tris = []       # (name, (a, b, c), uv0 or None, uv1 or None, col or None, path, material index)
        self.source = {}     # name -> (path, material index): where to copy the material from
        for path in files:
            if not path or not os.path.exists(path):
                continue
            for prim in read_prims(path):
                kind = (prim['lg'] or {}).get('kind')
                if kind not in (KIND_GROUND, KIND_CLIFF):
                    continue
                if kind == KIND_GROUND:
                    self.source.setdefault(prim['name'], (path, prim['material']))
                for t in range(0, len(prim['pos']) - 2, 3):
                    sl = slice(t, t + 3)
                    tri = tuple(prim['pos'][sl])
                    ux, uy, uz = (tri[1][i] - tri[0][i] for i in range(3))
                    vx, vy, vz = (tri[2][i] - tri[0][i] for i in range(3))
                    nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
                    up = abs(ny) / (math.sqrt(nx * nx + ny * ny + nz * nz) + 1e-12) >= 0.5      # a wall is no surface to stand on, but it ends the ground
                    self.tris.append((prim['name'] if kind == KIND_GROUND and up else None if up else False, tri, prim['uv0'] and prim['uv0'][sl], prim['uv1'] and prim['uv1'][sl], prim['col'] and prim['col'][sl]))
        self.grid = {}
        for n, tri in enumerate(self.tris):
            xs = [v[0] for v in tri[1]]
            zs = [v[2] for v in tri[1]]
            for cx in range(int(math.floor(min(xs))), int(math.floor(max(xs))) + 1):
                for cz in range(int(math.floor(min(zs))), int(math.floor(max(zs))) + 1):
                    self.grid.setdefault((cx, cz), []).append(n)
        self._edges = None

    def containing(self, x, z):
        """[(triangle number, its height at (x, z), barycentric)] of the triangles over the point."""
        out = []
        for n in self.grid.get((int(math.floor(x)), int(math.floor(z))), ()):
            if self.tris[n][0] is False:
                continue
            a, b, c = self.tris[n][1]
            w = _bary((x, 0, z), a, b, c)
            if w and min(w) >= -EPS:
                out.append((n, w[0] * a[1] + w[1] * b[1] + w[2] * c[1], w))
        return out

    def boundary(self):
        """The ground's boundary edges ((x, z), (x, z), (ya, yb)): an edge of one triangle only (corners to 1e-4)."""
        if self._edges is None:
            count = {}
            for name, tri, *_ in self.tris:
                if name is False:
                    continue
                for k in range(3):
                    p, q = tri[k], tri[(k + 1) % 3]
                    kp, kq = (round(p[0], 3), round(p[2], 3)), (round(q[0], 3), round(q[2], 3))
                    key = (kp, kq) if kp <= kq else (kq, kp)
                    e = count.setdefault(key, [0, p, q])
                    e[0] += 1
            self._edges = [((p[0], p[2]), (q[0], q[2]), (p[1], q[1])) for c, p, q in count.values() if c == 1 and (p[0], p[2]) != (q[0], q[2])]
        return self._edges

    def nearest_look(self, name, x, z, y):
        """(uv0, uv1, col) of the ground of material `name` at (x, z): the triangle over the point nearest `y` in height, else the one whose middle is nearest
        (its plane carried out). None when the files have no ground of that name."""
        best = None
        for n, yy, w in self.containing(x, z):
            if self.tris[n][0] == name and (best is None or abs(yy - y) < best[0]):
                best = (abs(yy - y), n, w)
        if best is None:
            near = None
            for n, tri in enumerate(self.tris):
                if tri[0] != name:
                    continue
                a, b, c = tri[1]
                d = math.hypot((a[0] + b[0] + c[0]) / 3 - x, (a[2] + b[2] + c[2]) / 3 - z)
                if near is None or d < near[0]:
                    near = (d, n)
            if near is None:
                return None
            a, b, c = self.tris[near[1]][1]
            w = _bary((x, 0, z), a, b, c)
            if w is None:
                return None
            best = (0, near[1], w)
        _, n, w = best
        _, _, u0, u1, col = self.tris[n]
        mix = lambda rows: tuple(sum(w[k] * rows[k][r] for k in range(3)) for r in range(len(rows[0])))
        c = mix(col) if col else None
        if c:
            lo = [min(v[r] for v in col) for r in range(4)]
            hi = [max(v[r] for v in col) for r in range(4)]
            c = tuple(min(max(c[r], lo[r]), hi[r]) for r in range(4))
        return (mix(u0) if u0 else None, mix(u1) if u1 else None, c)


def _closest_on_edge(p, e):
    (ax, az), (bx, bz) = e[0], e[1]
    dx, dz = bx - ax, bz - az
    ll = dx * dx + dz * dz
    t = 0.0 if ll < 1e-12 else max(0.0, min(1.0, ((p[0] - ax) * dx + (p[2] - az) * dz) / ll))
    return t, (ax + t * dx, az + t * dz)


def stitch(tris, ground):
    """S2 on a list of triangles (lists of three [x, y, z]): the outer-edge vertices go onto the ground's boundary within STITCH and STEP. Returns how many moved."""
    count = {}
    for t in tris:
        for k in range(3):
            p, q = t[k], t[(k + 1) % 3]
            kp, kq = (round(p[0], 3), round(p[2], 3)), (round(q[0], 3), round(q[2], 3))
            key = (kp, kq) if kp <= kq else (kq, kp)
            count[key] = count.get(key, 0) + 1
    # An outer edge has nothing across it. An edge counted once may only be a T-junction (a cell's side cut finer than its neighbour's), so each such
    # edge is tried with a point a hair to either side of its middle and of its two quarters: it is outer when one side has no triangle.
    index = {}
    for t in tris:
        for cx in range(int(math.floor(min(v[0] for v in t))), int(math.floor(max(v[0] for v in t))) + 1):
            for cz in range(int(math.floor(min(v[2] for v in t))), int(math.floor(max(v[2] for v in t))) + 1):
                index.setdefault((cx, cz), []).append(t)

    def lies_on(x, z):
        for t in index.get((int(math.floor(x)), int(math.floor(z))), ()):
            w = _bary((x, 0, z), t[0], t[1], t[2])
            if w and min(w) >= -1e-9:
                return True
        return False
    outer = set()
    for (kp, kq), n in count.items():
        if n != 1:
            continue
        dx, dz = kq[0] - kp[0], kq[1] - kp[1]
        ln = math.hypot(dx, dz)
        if ln < 1e-9:
            continue
        nx, nz = -dz / ln * 0.01, dx / ln * 0.01
        pts = [(kp[0] + dx * f, kp[1] + dz * f) for f in (0.25, 0.5, 0.75)]
        if any(not lies_on(px + sx * nx, pz + sx * nz) for px, pz in pts for sx in (1, -1)):
            outer.update((kp, kq))
    edges = ground.boundary()
    moved = {}
    for t in tris:
        for v in t:
            key = (round(v[0], 3), round(v[2], 3))
            if key in outer and key not in moved:
                best = None
                for e in edges:
                    t_, q = _closest_on_edge(v, e)
                    d = math.hypot(q[0] - v[0], q[1] - v[2])
                    y = e[2][0] + t_ * (e[2][1] - e[2][0])
                    if d <= STITCH and abs(y - v[1]) < STEP and (best is None or d < best[0]):
                        best = (d, q, y)
                moved[key] = best
    n = 0
    for t in tris:
        for v in t:
            best = moved.get((round(v[0], 3), round(v[2], 3)))
            if best and best[0] > 1e-9:
                v[0], v[1], v[2] = best[1][0], best[2], best[1][1]
                n += 1
    return n


def covered(t, ground):
    """S3: the triangle's samples over ground at its height or above (none more than OVER under... the ground may be above, any amount), every one."""
    mid = [sum(v[k] for v in t) / 3 for k in range(3)]
    samples = [mid] + [[mid[k] + (v[k] - mid[k]) * 0.97 for k in range(3)] for v in t] + [[mid[k] + ((t[i][k] + t[(i + 1) % 3][k]) / 2 - mid[k]) * 0.97 for k in range(3)] for i in range(3)]
    hits = 0
    for s in samples:
        if any(-UNDER <= s[1] - gy <= OVER for _, gy, _ in ground.containing(s[0], s[2])):
            hits += 1
    return hits == len(samples)


def dress(path, grounds, log=None):
    """Mend the filled-ground file `path` in place against the ground of `grounds` (files). Returns dict(looked, stitched, dropped, left); the file is taken
    away when nothing is left."""
    ground = Ground(grounds)
    prims = read_prims(path)
    kept = []            # (name, [three corners] as lists)
    dropped = 0
    for prim in prims:
        for t in range(0, len(prim['pos']) - 2, 3):
            kept.append((prim['name'], prim['lg'], prim['path'], prim['material'], [list(v) for v in prim['pos'][t:t + 3]]))
    moved = stitch([k[4] for k in kept], ground) if ground.tris else 0
    keep = []
    for k in kept:
        if ground.tris and covered(k[4], ground):
            dropped += 1
        else:
            keep.append(k)
    if not keep:
        os.remove(path)
        return dict(looked=0, stitched=moved, dropped=dropped, left=0)
    out = glb_merge.Out()
    by = {}
    for k in keep:
        by.setdefault(k[0], []).append(k)
    prims_out = []
    looked = 0
    for name, items in sorted(by.items()):
        src = ground.source.get(name)
        pos, nrm, a0, a1, col, idx = [], [], [], [], [], []
        look_ok = src is not None
        for _, _, _, _, tri in items:
            for v in tri:
                lk = ground.nearest_look(name, v[0], v[2], v[1]) if src else None
                if lk is None:
                    look_ok = False
                pos.append(tuple(v))
                nrm.append((0.0, 1.0, 0.0))
                a0.append(lk[0] if lk else None)
                a1.append(lk[1] if lk else None)
                col.append(lk[2] if lk else None)
        base_prim = next(pr for pr in prims if pr['name'] == name)
        if look_ok:
            j, b = glb_merge.read(src[0])
            material = wet_rules._copy_material(out, j, b, src[1])
            looked += len(items)
        else:
            j, b = glb_merge.read(base_prim['path'])
            material = wet_rules._copy_material(out, j, b, base_prim['material'])
        # the original winding: two triangles of a quad the way write_walk laid them
        idx = list(range(len(pos)))
        at = dict(POSITION=wet_rules._acc(out, pos, 'VEC3', 5126, 34962, True), NORMAL=wet_rules._acc(out, nrm, 'VEC3', 5126, 34962))
        if look_ok and all(x is not None for x in a0):
            at['TEXCOORD_0'] = wet_rules._acc(out, a0, 'VEC2', 5126, 34962)
        elif base_prim['uv0']:
            at['TEXCOORD_0'] = wet_rules._acc(out, [(p[0], p[2]) for p in pos] if False else [tuple(u) for u in (base_prim['uv0'] * (len(pos) // max(1, len(base_prim['uv0']) or 1) + 1))[:len(pos)]], 'VEC2', 5126, 34962)
        if look_ok and all(x is not None for x in a1):
            at['TEXCOORD_1'] = wet_rules._acc(out, a1, 'VEC2', 5126, 34962)
        if look_ok and all(x is not None for x in col):
            at['COLOR_0'] = wet_rules._acc(out, col, 'VEC4', 5126, 34962)
        prims_out.append(dict(attributes=at, indices=wet_rules._acc(out, [(k,) for k in idx], 'SCALAR', 5125, 34963), material=material, mode=4))
    out.j['meshes'].append(dict(primitives=prims_out))
    out.j['nodes'].append(dict(name='harbour_walk', mesh=0))
    out.j['scenes'][0]['nodes'].append(0)
    out.save(path)
    left = sum(len(v) for v in by.values())
    if log:
        log('shore ground: %d filled triangle(s) wear the ground beside them, %d vertex(es) closed to its edge, %d lying over ground not written' % (looked, moved, dropped))
    return dict(looked=looked, stitched=moved, dropped=dropped, left=left)


def info(path):
    """The manifest numbers of a written file (harbour_rules.write_walk's): meshes, materials, images."""
    j, _ = glb_merge.read(path)
    return dict(meshes=1, materials=len(j.get('materials', [])), images=len(j.get('images', [])), skipped=[])
