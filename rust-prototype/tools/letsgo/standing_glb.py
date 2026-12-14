"""C39: the standing pieces of a made scene file (a tree, hedge or boulder: scenery_kinds.standing_pieces), read as the game places the file,
and a fill's thing set down on the ground piece by piece. One reading for the census (float_census.py) and the importer's fills
(import_letsgo_field.py place_fills), so both measure the same point with the same arithmetic.

A mesh node's world matrix is the product of its nodes' matrices from the scene's root (world_fit.node_matrix, world_fit.mat_mul), and a
vertex's world place is the matrix times its file position, as world_fit.glb_triangles computes it. A piece's foot is on the ground `g` (the
height grid's at the foot's world place) when its world height is `on_ground(m, g)`: the height the file can hold nearest to it, the matrix's
y scale times the 32-bit file height (g - the matrix's y offset) / that scale, plus the offset. Standard library only.
"""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import scenery_kinds  # noqa: E402
import world_fit  # noqa: E402

I4 = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]


def f32(v):
    """A number as the file keeps it (a 32-bit float)."""
    return struct.unpack('<f', struct.pack('<f', v))[0]


def on_ground(m, g):
    """The world height of a vertex the file holds on the ground height `g` under the world matrix `m` (no turn out of the level: m[1][0] and
    m[1][2] are 0): m[1][1] * f32((g - m[1][3]) / m[1][1]) + m[1][3]."""
    return m[1][1] * f32((g - m[1][3]) / m[1][1]) + m[1][3]


def world(m, p):
    """A file position `p` placed by the matrix `m`, exactly as world_fit.glb_triangles places it."""
    x, y, z = p
    return tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3))


class Glb:
    """A scene file's JSON and its binary chunk."""

    def __init__(self, path):
        b = open(path, 'rb').read()
        n = struct.unpack_from('<I', b, 12)[0]
        self.j = json.loads(b[20:20 + n])
        start = 20 + n + 8
        self.bin = bytearray(b[start:start + struct.unpack_from('<I', b, 20 + n)[0]])
        self.shader_of = {mt.get('name', ''): ((mt.get('extras') or {}).get('lg') or {}).get('shader') for mt in self.j.get('materials', [])}

    def _at(self, i):
        a = self.j['accessors'][i]
        v = self.j['bufferViews'][a['bufferView']]
        comp = {'SCALAR': 1, 'VEC3': 3}[a['type']]
        fmt = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
        size = struct.calcsize(fmt)
        return v.get('byteOffset', 0) + a.get('byteOffset', 0), v.get('byteStride', size * comp), comp, fmt, a['count']

    def read(self, i):
        off, stride, comp, fmt, count = self._at(i)
        return [struct.unpack_from('<%d%s' % (comp, fmt), self.bin, off + k * stride) for k in range(count)]

    def write_positions(self, i, pos):
        off, stride, comp, fmt, count = self._at(i)
        assert (comp, fmt, count) == (3, 'f', len(pos))
        for k, p in enumerate(pos):
            struct.pack_into('<3f', self.bin, off + k * stride, *p)
        a = self.j['accessors'][i]
        if 'min' in a:
            a['min'] = [min(f32(p[c]) for p in pos) for c in range(3)]
            a['max'] = [max(f32(p[c]) for p in pos) for c in range(3)]

    def save(self, path):
        js = json.dumps(self.j, separators=(',', ':')).encode('utf-8')
        js += b' ' * (-len(js) % 4)
        bn = bytes(self.bin) + b'\0' * (-len(self.bin) % 4)
        with open(path, 'wb') as f:
            f.write(struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(bn)))
            f.write(struct.pack('<II', len(js), 0x4E4F534A) + js)
            f.write(struct.pack('<II', len(bn), 0x004E4942) + bn)

    def mesh_nodes(self, tops=None, parent=I4):
        """[(node index path, node name path, world matrix)] of every node that holds a mesh, under `tops` (the scene's roots)."""
        nodes = self.j['nodes']
        tops = self.j['scenes'][self.j.get('scene', 0)]['nodes'] if tops is None else tops
        out = []
        stack = [(t, parent, (), '') for t in reversed(tops)]
        while stack:
            i, par, path, names = stack.pop()
            nd = nodes[i]
            m = world_fit.mat_mul(par, world_fit.node_matrix(nd))
            path, names = path + (i,), names + '/' + nd.get('name', '')
            if 'mesh' in nd:
                out.append((path, names, m))
            for c in reversed(nd.get('children', [])):
                stack.append((c, m, path, names))
        return out

    def pieces(self, node, m):
        """(scenery_kinds.standing_pieces of a mesh node's standing triangles, {vertex key: world place}, [every triangle's keys]); a vertex
        key is (POSITION accessor, vertex index). Its crowns hang from the trunks the file names (mesh extras `lg_crowns`)."""
        mesh = self.j['meshes'][self.j['nodes'][node]['mesh']]
        tris, places, every = [], {}, []
        for p in mesh['primitives']:
            ai = p['attributes']['POSITION']
            pos = self.read(ai)
            idx = [k[0] for k in self.read(p['indices'])] if 'indices' in p else list(range(len(pos)))
            mat = self.j['materials'][p['material']].get('name', '') if 'material' in p else ''
            lg = mat.split('|')[0]
            standing = scenery_kinds.standing_piece(lg) is not None
            for t in range(0, len(idx) - 2, 3):
                keys = tuple((ai, idx[t + q]) for q in range(3))
                every.append(keys)
                if standing:
                    for k in keys:
                        if k not in places:
                            places[k] = world(m, pos[k[1]])
                    tris.append((lg, self.shader_of.get(mat), keys))
        # The tree each crown part hangs from, as gf2glb.convert decided it from the file (mesh extras `lg_crowns`, gf2glb.owner_runs: runs
        # of the vertex numbers of the POSITION accessor every primitive shares).
        owner = {}
        for ai in {k[0] for t in tris for k in t[2]}:
            for first, count, trunk in (mesh.get('extras') or {}).get('lg_crowns', []):
                for v in range(first, first + count):
                    owner[(ai, v)] = (ai, trunk)
        return scenery_kinds.standing_pieces(tris, places.__getitem__, owner), places, every


def seat_fill(thing, point, ground, out):
    """A fill's thing (a scene file made with every foot at height 0, gf2glb `stand`) placed at `point` (x, z[, scale]): (the file to place,
    the placement's height) so that each piece's foot stands on `ground(x, z)` (the grid's height at the foot's world place) as the census
    reads it (`on_ground`); a card of a trunkless tree (`card`) is not set on it: it moves by the ground change at its foot against the placement and
    keeps its height over the ground. The placement's height is the first piece's ground; a piece whose ground differs is moved within a copy of the thing
    written to `out` (its parts and the crowns that hang from it, by the change of its foot; the foot's own height given exactly), else the
    thing itself is placed."""
    x, z = point[0], point[1]
    k = point[2] if len(point) > 2 else 1.0
    g = Glb(thing)

    def placed(ty):
        node = dict(name='fill', translation=[x, ty, z], children=list(g.j['scenes'][g.j.get('scene', 0)]['nodes']))
        if k != 1.0:
            node['scale'] = [k, k, k]
        g.j['nodes'].append(node)
        try:
            got = []
            for path, _, m in g.mesh_nodes(tops=[len(g.j['nodes']) - 1]):
                pieces, places, every = g.pieces(path[-1], m)
                got.append((path[-1], m, pieces, places, every))
            return got
        finally:
            g.j['nodes'].pop()
    first = None
    for _, _, pieces, places, _ in placed(0.0):
        for p in pieces:
            if p['foot'] is not None:
                fx, _, fz = places[p['foot']]
                first = ground(fx, fz)
                break
        if first is not None:
            break
    if first is None:
        return thing, ground(x, z)
    moved = False
    for node, m, pieces, places, every in placed(first):
        # Each piece's foot: the file height it needs (`on_ground`) against the one it has.
        want = {}
        for i, p in enumerate(pieces):
            if p['foot'] is not None:
                fx, fy, fz = places[p['foot']]
                want[i] = f32((ground(fx, fz) - m[1][3]) / m[1][1])
        # A card of a trunkless tree mesh is not seated by its foot (scenery_kinds.standing_seats): its file height is its height over the thing's
        # lowest ground, so it moves by the ground change at its foot against the placement (`want`), and no vertex of it is set exactly.
        if all(want[i] == (0.0 if p['card'] else g.read(p['foot'][0])[p['foot'][1]][1]) for i, p in enumerate(pieces) if p['foot'] is not None):
            continue
        moved = True
        # The parts (triangles joined by a vertex) a piece's vertices are in move with it, as gf2glb.standing_seats moves them.
        parent = {}

        def find(a):
            while parent.setdefault(a, a) != a:
                parent[a] = parent[parent[a]]
                a = parent[a]
            return a
        for t in every:
            parent[find(t[1])] = find(t[0])
            parent[find(t[2])] = find(t[0])
        files = {}
        dy, exact = {}, {}
        for i, p in enumerate(pieces):
            own = i if p['foot'] is not None else p['follows']
            fk = pieces[own]['foot']
            pos = files.setdefault(fk[0], g.read(fk[0]))
            d = want[own] if pieces[own]['card'] else want[own] - pos[fk[1]][1]
            for v in p['verts']:
                dy.setdefault(find(v), d)
            if p['foot'] is not None and not p['card']:
                for v in p['verts']:
                    if v[0] == fk[0] and files[v[0]][v[1]][1] == pos[fk[1]][1]:
                        exact[v] = want[i]
        for ai in {t[0][0] for t in every}:
            pos = files.setdefault(ai, g.read(ai))
            new = []
            for vi, (px, py, pz) in enumerate(pos):
                key = (ai, vi)
                if key in exact:
                    py = exact[key]
                elif find(key) in dy:
                    py = f32(py + dy[find(key)])
                new.append((px, py, pz))
            g.write_positions(ai, new)
    if not moved:
        return thing, first
    g.save(out)
    return out, first
