"""C39: the standing pieces of a made scene file (a tree, hedge or boulder: scenery_kinds.standing_pieces), read as the game places the file,
and a fill's thing set down on the ground piece by piece. One reading for the census (float_census.py) and the importer's fills
(import_letsgo_field.py place_fills), so both measure the same point with the same arithmetic.

A mesh node's world matrix is the product of its nodes' matrices from the scene's root (world_fit.node_matrix, world_fit.mat_mul), and a
vertex's world place is the matrix times its file position, as world_fit.glb_triangles computes it. A piece's foot is on the ground `g` (the
height grid's at the foot's world place) when its world height is `on_ground(m, g)`: the height the file can hold nearest to it, the matrix's
y scale times the 32-bit file height (g - the matrix's y offset) / that scale, plus the offset. Standard library only.
"""
import hashlib
import json
import os
import struct
import glb_stage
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
        b = glb_stage.read(path)
        self.digest = hashlib.blake2b(b, digest_size=16).digest()      # of the bytes read: what a result made from this file alone is kept by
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
        """The values of accessor `i`, one tuple per element. Kept per file (this Glb's own, dropped with it) until write_positions changes the bytes: the
        callers read the list and never change it; seat_fill read a foot's whole accessor once per piece."""
        memo = self.__dict__.setdefault('_memo', {})
        if i not in memo:
            memo[i] = self._read(i)
        return memo[i]

    def _read(self, i):
        off, stride, comp, fmt, count = self._at(i)
        if count < 8:
            return [struct.unpack_from('<%d%s' % (comp, fmt), self.bin, off + k * stride) for k in range(count)]
        import numpy as _np
        # the same values from one strided view (a float32 or integer widens to the same Python float or int that struct gives)
        dt = _np.dtype('<' + {'f': 'f4', 'I': 'u4', 'H': 'u2', 'B': 'u1'}[fmt])
        need = off + (count - 1) * stride + comp * dt.itemsize
        if off < 0 or stride < 0 or need > len(self.bin):
            return [struct.unpack_from('<%d%s' % (comp, fmt), self.bin, off + k * stride) for k in range(count)]   # raises as before
        arr = _np.ndarray((count, comp), dtype=dt, buffer=self.bin, offset=off, strides=(stride, dt.itemsize))
        rows = arr.tolist()
        del arr
        return list(map(tuple, rows))

    def write_positions(self, i, pos):
        self.__dict__.pop('_memo', None)
        off, stride, comp, fmt, count = self._at(i)
        assert (comp, fmt, count) == (3, 'f', len(pos))
        for k, p in enumerate(pos):
            struct.pack_into('<3f', self.bin, off + k * stride, *p)
        a = self.j['accessors'][i]
        if 'min' in a:
            a['min'] = [min(f32(p[c]) for p in pos) for c in range(3)]
            a['max'] = [max(f32(p[c]) for p in pos) for c in range(3)]

    def read_array(self, i):
        """The values of a POSITION accessor as a (count, 3) float64 array (a copy: the caller may change it)."""
        import numpy as np
        return np.array(self.read(i), dtype=float).reshape(-1, 3)

    def write_array(self, i, arr):
        """write_positions for a (count, 3) float64 array: the same bytes (each value rounded to a 32-bit float), the accessor's min and max as f32 gives them."""
        import numpy as np
        off, stride, comp, fmt, count = self._at(i)
        assert (comp, fmt, count) == (3, 'f', len(arr))
        a32 = np.asarray(arr, dtype='<f4')
        if not np.isfinite(a32).all():
            return self.write_positions(i, [tuple(float(x) for x in row) for row in arr])      # struct's own refusal of a value too big for 32 bits
        self.__dict__.pop('_memo', None)
        np.ndarray((count, 3), dtype='<f4', buffer=self.bin, offset=off, strides=(stride, 4))[:] = a32
        a = self.j['accessors'][i]
        if 'min' in a:
            a['min'] = a32.min(axis=0).astype(float).tolist()
            a['max'] = a32.max(axis=0).astype(float).tolist()

    def own_mesh(self, mi):
        """A copy of mesh `mi` with copies of its POSITION accessors (the rest shared): the index of the new mesh. Its vertices keep their
        numbers, so the crowns its extras name (`lg_crowns`) still hang from the same trunks."""
        mesh = json.loads(json.dumps(self.j['meshes'][mi]))
        made = {}
        for p in mesh['primitives']:
            ai = p['attributes']['POSITION']
            if ai not in made:
                off, stride, comp, fmt, count = self._at(ai)
                data = b''.join(bytes(self.bin[off + k * stride:off + k * stride + 12]) for k in range(count))
                self.bin += b'\0' * (-len(self.bin) % 4)
                self.j['bufferViews'].append(dict(buffer=0, byteOffset=len(self.bin), byteLength=len(data)))
                self.bin += data
                acc = {k: v for k, v in self.j['accessors'][ai].items() if k != 'byteOffset'}
                acc['bufferView'] = len(self.j['bufferViews']) - 1
                self.j['accessors'].append(acc)
                made[ai] = len(self.j['accessors']) - 1
                self.j['buffers'][0]['byteLength'] = len(self.bin)
            p['attributes']['POSITION'] = made[ai]
        self.j['meshes'].append(mesh)
        return len(self.j['meshes']) - 1

    def save(self, path):
        js = json.dumps(self.j, separators=(',', ':')).encode('utf-8')
        js += b' ' * (-len(js) % 4)
        bn = bytes(self.bin) + b'\0' * (-len(self.bin) % 4)
        glb_stage.write(path, struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(bn)) + struct.pack('<II', len(js), 0x4E4F534A) + js
                        + struct.pack('<II', len(bn), 0x004E4942) + bn)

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
        mesh_i = self.j['nodes'][node]['mesh']
        held = self.__dict__.get('_static') if self.__dict__.get('_shared') else None      # a file held to place the same thing again and again (`share`): what the mesh alone says is made once
        st = held.get(mesh_i) if held is not None else None
        if st is None:
            mesh = self.j['meshes'][mesh_i]
            tris, vkeys, every, seen = [], [], [], set()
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
                            if k not in seen:
                                seen.add(k)
                                vkeys.append(k)
                        tris.append((lg, self.shader_of.get(mat), keys))
            # The tree each crown part hangs from, as gf2glb.convert decided it from the file (mesh extras `lg_crowns`, gf2glb.owner_runs: runs
            # of the vertex numbers of the POSITION accessor every primitive shares).
            owner = {}
            for ai in {k[0] for t in tris for k in t[2]}:
                for first, count, trunk in (mesh.get('extras') or {}).get('lg_crowns', []):
                    for v in range(first, first + count):
                        owner[(ai, v)] = (ai, trunk)
            st = (tris, vkeys, every, owner)
            if held is not None:
                held[mesh_i] = st
        tris, vkeys, every, owner = st
        places = {k: world(m, self.read(k[0])[k[1]]) for k in vkeys}
        return scenery_kinds.standing_pieces(tris, places.__getitem__, owner), places, every

    def share(self):
        """Hold this file to be read by many placements (`seat_fill`): what a mesh says by itself (its triangles' keys, its crown owners) is kept per mesh. The file is then
        never written: a placement that moves pieces works on `private()`."""
        self.__dict__['_shared'] = True
        self.__dict__.setdefault('_static', {})
        return self

    def private(self):
        """A copy of this file that may be changed (the shared one never is)."""
        import copy
        g = Glb.__new__(Glb)
        g.j, g.bin, g.shader_of = copy.deepcopy(self.j), bytearray(self.bin), self.shader_of
        return g


def _set_down(g, pieces, every, moves):
    """Moves pieces of one mesh node in place: `moves` {piece index: (d, foot)}, d the change of the piece's file height and `foot` the file
    height its foot is given exactly (with every vertex of the piece at the foot's own height), or None (a card, moved by d alone). The parts
    (triangles joined by a vertex) a piece's vertices are in move with it, as gf2glb.standing_seats moves them, and so do the crowns that hang
    from it (`follows`); a part two pieces hold moves with the first."""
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
        if own not in moves:
            continue
        d, foot = moves[own]
        fk = pieces[own]['foot']
        pos = files.setdefault(fk[0], g.read(fk[0]))
        for v in p['verts']:
            dy.setdefault(find(v), d)
        if p['foot'] is not None and foot is not None:
            for v in p['verts']:
                if v[0] == fk[0] and files[v[0]][v[1]][1] == pos[fk[1]][1]:
                    exact[v] = foot
    # Only the vertices that move are visited (the keys of the triangles, the roots that move and the exact feet), each asked of the union-find once;
    # the file's heights change in one array and are written whole (write_array: the bytes pack_into gave, every vertex).
    import numpy as np
    candidates = {}
    for key in list(parent):
        candidates.setdefault(key[0], []).append(key)
    for key in list(dy) + list(exact):
        candidates.setdefault(key[0], []).append(key)
    for ai in {t[0][0] for t in every}:
        arr = g.read_array(ai)
        rows, deltas, sets = [], [], {}
        for key in dict.fromkeys(candidates.get(ai, ())):
            if key in exact:
                sets[key[1]] = exact[key]
            else:
                d = dy.get(find(key))
                if d is not None:
                    rows.append(key[1])
                    deltas.append(d)
        if rows:
            r = np.array(rows, dtype=np.int64)
            arr[r, 1] = (arr[r, 1] + np.array(deltas, dtype=float)).astype('<f4').astype(float)
        if sets:
            arr[np.array(list(sets), dtype=np.int64), 1] = np.array(list(sets.values()), dtype=float)
        g.write_array(ai, arr)


def seat_fill(thing, point, ground, out, held=None):
    """A fill's thing (a scene file made with every foot at height 0, gf2glb `stand`) placed at `point` (x, z[, scale]): (the file to place,
    the placement's height) so that each piece's foot stands on `ground(x, z)` (the grid's height at the foot's world place) as the census
    reads it (`on_ground`); a card of a trunkless tree (`card`) is not set on it: it moves by the ground change at its foot against the placement and
    keeps its height over the ground. The placement's height is the first piece's ground; a piece whose ground differs is moved within a copy of the thing
    written to `out` (its parts and the crowns that hang from it, by the change of its foot; the foot's own height given exactly), else the
    thing itself is placed."""
    x, z = point[0], point[1]
    k = point[2] if len(point) > 2 else 1.0
    ky = point[3] if len(point) > 3 else 1.0      # a mound's stretch upward (BUG-b63569f9)
    if held is not None and thing not in held:
        held[thing] = Glb(thing).share()
    g = held[thing] if held is not None else Glb(thing)      # `held`: {file: its Glb}, one per thing a map places on many cells, never changed

    def placed(ty):
        node = dict(name='fill', translation=[x, ty, z], children=list(g.j['scenes'][g.j.get('scene', 0)]['nodes']))
        if k != 1.0 or ky != 1.0:
            node['scale'] = [k, k * ky, k]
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
        if held is not None and g is held.get(thing):
            g = g.private()      # (the pieces and the places stay the shared file's: the same numbers)
        moves = {}
        for i, p in enumerate(pieces):
            if p['foot'] is not None:
                moves[i] = (want[i], None) if p['card'] else (want[i] - g.read(p['foot'][0])[p['foot'][1]][1], want[i])
        _set_down(g, pieces, every, moves)
    if not moved:
        return thing, first
    g.save(out)
    return out, first


def seat_again(path, before, after):
    """BUG-d0c5aab6: a fills file (glb_merge: one node at the scene's root for each placement) set down again where the height grid changed
    under it after it was seated: the wet rules' W1 raises the samples of a walkable cell Let's Go's water covers after the import seated the
    fills (seat_fill) on the grid as it was, and a foot whose bilinear read takes one of those samples stood off the grid as written, up to
    0.14 tile (0.20.5's Fuchsia City: 4 fill boulders by the raised cells). Each piece whose foot's height `before(x, z)` and `after(x, z)`
    differ moves as seat_fill moves it: a foot set on `after` (on_ground), a card by the change at its foot; the parts and crowns with it. A
    placement whose meshes other placements draw too (one thing placed on many cells) gets its own copy of them first, so only it moves.
    Returns the number of pieces moved; the file is written only when one is."""
    import collections
    g = Glb(path)
    nodes = g.j['nodes']
    uses = collections.Counter(nd['mesh'] for nd in nodes if 'mesh' in nd)
    count = 0
    for top in g.j['scenes'][g.j.get('scene', 0)]['nodes']:
        under = g.mesh_nodes(tops=[top])
        plan = []
        for path_, _, m in under:
            pieces, places, _ = g.pieces(path_[-1], m)
            moves = {}
            for i, p in enumerate(pieces):
                if p['foot'] is None:
                    continue
                x, _, z = places[p['foot']]
                old, new = before(x, z), after(x, z)
                if old == new:
                    continue
                want = f32((new - m[1][3]) / m[1][1])
                if p['card']:
                    moves[i] = (want - f32((old - m[1][3]) / m[1][1]), None)
                else:
                    fy = g.read(p['foot'][0])[p['foot'][1]][1]
                    if want != fy:
                        moves[i] = (want - fy, want)
            if moves:
                plan.append((path_[-1], m, moves))
        if not plan:
            continue
        mine = collections.Counter(nodes[p[-1]]['mesh'] for p, _, _ in under)
        copies = {}
        for mi, n in mine.items():
            if uses[mi] > n:
                copies[mi] = g.own_mesh(mi)
                uses[mi] -= n
                uses[copies[mi]] = n
        for p, _, _ in under:
            if nodes[p[-1]]['mesh'] in copies:
                nodes[p[-1]]['mesh'] = copies[nodes[p[-1]]['mesh']]
        for node, m, moves in plan:
            pieces, _, every = g.pieces(node, m)
            _set_down(g, pieces, every, moves)
            count += len(moves)
    if count:
        g.save(path)
    return count
