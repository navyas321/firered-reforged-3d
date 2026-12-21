"""Three importer speed-ups that make the same files (longest-maps): the wet-cell test of a triangle (water_on, water_on_tiles), world_fit.low_samples,
and standing_glb.Glb.read. Each is held against the OLD arithmetic, written out here, on made-up meshes: the answers are equal, and the new code does
less (cells asked, numpy norm calls, struct reads), which the old code did not.
usage: python test_import_hot_spots_1221.py   (or pytest)
"""
import json
import math
import os
import random
import struct
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import numpy as np  # noqa: E402
import import_letsgo_field as f  # noqa: E402
import gf2glb  # noqa: E402
import ground_cut  # noqa: E402
import standing_glb  # noqa: E402
import world_fit  # noqa: E402


# ---- the old code, as it was before ----

def old_wet_hit(tri, wet):
    (ax, az), (bx, bz), (cx, cz) = tri
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-9:
        return False
    for x, z in wet:
        l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
        l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
        if l1 >= -1e-6 and l2 >= -1e-6 and 1 - l1 - l2 >= -1e-6:
            return True
    return False


def old_water_on_tiles(tri, wet):
    mx, mz = sum(p[0] for p in tri) / 3, sum(p[1] for p in tri) / 3
    if f.area_rules.cell_of(mx, mz) in wet:
        return True
    return old_wet_hit(tri, wet)


def old_low_samples(tri, g, head=world_fit.HEAD, step=0.1):
    HIGH = world_fit.HIGH
    ys = [v[1] - g for v in tri]
    if max(ys) <= HIGH or min(ys) >= head:
        return set()
    a, b, c = (np.array(v, dtype=float) for v in tri)
    edge = max(np.linalg.norm(b - a), np.linalg.norm(c - b), np.linalg.norm(a - c))
    n = int(max(1, min(48, math.ceil(edge / step))))
    uv = np.array([(i / n, j / n) for i in range(n + 1) for j in range(n + 1 - i)], dtype=float)
    pts = a + np.outer(uv[:, 0], b - a) + np.outer(uv[:, 1], c - a)
    h = pts[:, 1] - g
    pts = pts[(h > HIGH) & (h < head)]
    if not len(pts):
        return set()
    sx = np.floor((pts[:, 0] + 0.5) * world_fit.SUB).astype(int)
    sz = np.floor((pts[:, 2] + 0.5) * world_fit.SUB).astype(int)
    return set(zip(sx.tolist(), sz.tolist()))


class Counting(set):
    """A set that counts how many cells are asked of it."""
    asked = 0

    def __iter__(self):
        Counting.asked += len(self)
        return super().__iter__()

    def __contains__(self, k):
        Counting.asked += 1
        return super().__contains__(k)


# ---- the wet-cell test ----

def _wet_cases(rng):
    for _ in range(400):
        wet = {(rng.randint(0, 40), rng.randint(0, 40)) for _ in range(rng.choice([1, 5, 60, 400]))}
        kind = rng.choice(['small', 'big', 'half', 'sliver', 'edge'])
        x, z = rng.uniform(-2, 42), rng.uniform(-2, 42)
        if kind == 'small':
            tri = [(x + rng.uniform(0, 1.5), z + rng.uniform(0, 1.5)) for _ in range(3)]
        elif kind == 'big':
            tri = [(x + rng.uniform(-30, 30), z + rng.uniform(-30, 30)) for _ in range(3)]
        elif kind == 'half':                                             # corners on half cells: wet cells lie on edges and corners
            tri = [(rng.randint(0, 40) + rng.choice([0, 0.5]), rng.randint(0, 40) + rng.choice([0, 0.5])) for _ in range(3)]
        elif kind == 'sliver':
            tri = [(x, z), (x + 20, z + 20.0000001), (x + 10, z + 10.00000005)]
        else:                                                            # an edge a hair outside a cell: inside the 1e-6 margin and outside it
            cx, cz = rng.randint(1, 39), rng.randint(1, 39)
            e = rng.choice([0, 5e-7, 1.5e-6, -5e-7, 1e-9])
            tri = [(cx + 1 + e, cz - 3), (cx + 1 + e, cz + 3), (cx + 5, cz)]
            wet.add((cx, cz))
        yield tri, wet


def test_wet_cell_test_gives_the_old_answers():
    rng = random.Random(1221)
    yes = 0
    for tri, wet in _wet_cases(rng):
        want = old_water_on_tiles(tri, wet)
        assert f.water_on_tiles(tri, wet) == want, (tri, sorted(wet)[:5])
        c = [((p[0] - 0.0) / f.SCALE, (p[1]) / f.SCALE) for p in tri]
        mid = ((c[0][0] + c[1][0] + c[2][0]) / 3, (c[0][1] + c[1][1] + c[2][1]) / 3, 0.0, c)
        assert f.water_on(mid, 0.0, 0.0, wet) == (f.area_rules.cell_of(mid[0] * f.SCALE, mid[1] * f.SCALE) in wet or old_wet_hit(
            [(p[0] * f.SCALE, p[1] * f.SCALE) for p in c], wet))
        yes += want
    assert 60 < yes < 340                                                # both answers occur


def test_wet_cell_test_asks_few_cells_of_a_big_set():
    wet = Counting((x, z) for x in range(60) for z in range(60))
    tri = [(100.2, 100.1), (101.4, 100.2), (100.5, 101.3)]              # far from the water: nothing asked of it but the middle
    Counting.asked = 0
    assert not f.water_on_tiles(tri, wet)
    assert Counting.asked < 60
    Counting.asked = 0
    assert f.water_on_tiles([(10.2, 10.1), (11.4, 10.2), (10.5, 11.3)], wet)
    assert Counting.asked < 60


# ---- low_samples ----

def _tris(rng):
    for _ in range(600):
        kind = rng.choice(['small', 'big', 'tall', 'whole', 'flat'])
        x, y, z = rng.uniform(0, 30), rng.uniform(0, 3), rng.uniform(0, 30)
        if kind == 'small':
            tri = [(x + rng.uniform(0, .6), y + rng.uniform(0, 1.2), z + rng.uniform(0, .6)) for _ in range(3)]
        elif kind == 'big':
            tri = [(x + rng.uniform(0, 9), y + rng.uniform(-1, 3), z + rng.uniform(0, 9)) for _ in range(3)]
        elif kind == 'tall':
            tri = [(x, y, z), (x + 0.3, y, z), (x + 0.15, y + rng.uniform(0.5, 2.5), z)]
        elif kind == 'whole':                                            # edges of whole tenths and tiles: the lattice size sits on a whole number
            k = rng.choice([0.3, 0.5, 1.0, 2.0, 4.8, 0.1, 0.7, 3.0])
            tri = [(x, y, z), (x + k, y, z), (x, y + 0.6, z + k)]
        else:
            tri = [(x, y, z), (x + 1, y, z), (x, y, z + 1)]
        yield tri, rng.choice([0.0, 0.5, y - 0.3])


def test_low_samples_gives_the_old_samples():
    rng = random.Random(7)
    some = 0
    for tri, g in _tris(rng):
        want = old_low_samples(tri, g)
        got = world_fit.low_samples(tri, g)
        assert got == want, (tri, g)
        some += bool(want)
    assert some > 150


def test_low_samples_takes_floats_and_numpy_floats_alike():
    tri = [(np.float32(1.0), np.float32(0.4), np.float32(2.0)), (np.float32(2.5), np.float32(0.9), np.float32(2.0)), (1.5, 0.5, 3.0)]
    assert world_fit.low_samples(tri, 0.0) == old_low_samples(tri, 0.0)


def test_low_samples_does_not_call_the_numpy_norm_for_a_plain_triangle(monkeypatch=None):
    calls = []
    real = np.linalg.norm
    np.linalg.norm = lambda *a, **k: calls.append(1) or real(*a, **k)
    try:
        world_fit.low_samples([(1.0, 0.4, 2.0), (1.77, 0.9, 2.31), (1.5, 0.5, 3.07)], 0.0)
    finally:
        np.linalg.norm = real
    assert not calls


# ---- Glb.read ----

def _glb(path, rng):
    """A file with a float VEC3 accessor (stride 12), another at an offset with stride 16, uint32 / uint16 / uint8 scalars."""
    pos = [tuple(rng.uniform(-50, 50) for _ in range(3)) for _ in range(40)]
    b = bytearray()
    views, accs = [], []

    def add(data, comp_type, typ, count, stride=None):
        while len(b) % 4:
            b.append(0)
        views.append(dict(buffer=0, byteOffset=len(b), byteLength=len(data), **({'byteStride': stride} if stride else {})))
        b.extend(data)
        accs.append(dict(bufferView=len(views) - 1, componentType=comp_type, type=typ, count=count))
    add(b''.join(struct.pack('<3f', *p) for p in pos), 5126, 'VEC3', 40)
    add(b''.join(struct.pack('<3f', *p) + b'\0\0\0\0' for p in pos), 5126, 'VEC3', 40, stride=16)
    add(struct.pack('<40I', *range(1000, 1040)), 5125, 'SCALAR', 40)
    add(struct.pack('<40H', *range(60000, 60040)), 5123, 'SCALAR', 40)
    add(bytes(range(200, 240)), 5121, 'SCALAR', 40)
    add(struct.pack('<3f', 1, 2, 3), 5126, 'VEC3', 1)                    # short: the old loop
    js = json.dumps(dict(asset=dict(version='2.0'), buffers=[dict(byteLength=len(b))], bufferViews=views, accessors=accs,
                         scenes=[dict(nodes=[])], nodes=[]), separators=(',', ':')).encode()
    js += b' ' * (-len(js) % 4)
    bn = bytes(b) + b'\0' * (-len(b) % 4)
    with open(path, 'wb') as fh:
        fh.write(struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(bn)))
        fh.write(struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(bn), 0x004E4942) + bn)


def _old_read(g, i):
    off, stride, comp, fmt, count = g._at(i)
    return [struct.unpack_from('<%d%s' % (comp, fmt), g.bin, off + k * stride) for k in range(count)]


def test_glb_read_gives_what_struct_gave_and_reads_a_file_region_once():
    with tempfile.TemporaryDirectory() as tmp:
        p = os.path.join(tmp, 't.glb')
        _glb(p, random.Random(3))
        g = standing_glb.Glb(p)
        for i in range(6):
            got = g.read(i)
            assert got == _old_read(g, i) and all(type(a) is type(b) for r, s in zip(got, _old_read(g, i)) for a, b in zip(r, s))
        real, calls = struct.unpack_from, []
        standing_glb.struct.unpack_from = lambda *a: calls.append(1) or real(*a)
        try:
            for _ in range(5):
                g.read(0)
                g.read(2)
        finally:
            standing_glb.struct.unpack_from = real
        assert not calls                                                 # read again: nothing is parsed again
        pos = g.read(0)
        g.write_positions(0, [(1.0, 2.0, 3.0)] * 40)
        assert g.read(0) == [(1.0, 2.0, 3.0)] * 40 and pos != g.read(0)  # a write is seen by the next read


# ---- ground_cut.walls_that_go ----

def old_walls_that_go(tris, covered, flat=0.65):
    n = len(tris)
    steep = [ground_cut._normal_y(t) < flat for t in tris]
    edges = {}
    for i, t in enumerate(tris):
        keys = [ground_cut._key(p) for p in t]
        for a in range(3):
            e = tuple(sorted((keys[a], keys[(a + 1) % 3])))
            edges.setdefault(e, []).append(i)
    parent = list(range(n))

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x
    for e, who in edges.items():
        walls = [i for i in who if steep[i]]
        for other in walls[1:]:
            parent[find(other)] = find(walls[0])
    faces = {}
    for i in range(n):
        if steep[i]:
            faces.setdefault(find(i), []).append(i)
    gone = set()
    for members in faces.values():
        shared = {}
        for e, who in edges.items():
            if any(i in members for i in who):
                for j in who:
                    if not steep[j]:
                        shared.setdefault(j, []).append(max(e[0][1], e[1][1]))
        if not shared:
            continue
        top_edge = max(max(v) for v in shared.values())
        tops = [j for j, v in shared.items() if max(v) >= top_edge - 1e-6]
        if tops and all(covered(tris[j]) for j in tops):
            gone.update(members)
    return gone


def test_walls_that_go_gives_the_old_set():
    rng = random.Random(5)
    nonempty = 0
    for _ in range(120):
        pts = [(rng.randint(0, 5), rng.choice([0, 0, 1, 2, 3]), rng.randint(0, 5)) for _ in range(14)]     # a small soup on a lattice: many shared edges
        tris = [[rng.choice(pts) for _ in range(3)] for _ in range(rng.randint(5, 40))]
        tris = [t for t in tris if len({tuple(p) for p in t}) == 3]
        cover = set(rng.sample(range(len(tris)), len(tris) // 2 + 1)) if tris else set()
        covered = lambda t, tris=tris, cover=cover: any(t is tris[i] for i in cover)
        want = old_walls_that_go(tris, covered)
        assert ground_cut.walls_that_go(tris, covered) == want
        nonempty += bool(want)
    assert nonempty > 10


def test_walls_that_go_does_not_ask_each_face_of_every_edge():
    # a row of separate walls (each with a top): the cost grows with the number of edges, not faces x edges
    tris, k = [], 1500
    for i in range(k):
        x = i * 3
        tris += [[(x, 0, 0), (x + 1, 0, 0), (x, 2, 0)], [(x + 1, 0, 0), (x + 1, 2, 0), (x, 2, 0)], [(x, 2, 0), (x + 1, 2, 0), (x, 2, 1)]]
    asked = []
    gone = ground_cut.walls_that_go(tris, lambda t: asked.append(1) or True)
    assert len(gone) == 2 * k and len(asked) <= 2 * k
    import time
    t0 = time.perf_counter()
    ground_cut.walls_that_go(tris * 1, lambda t: True)
    assert time.perf_counter() - t0 < 0.5          # 0.02 s now, 2.3 s before


# ---- gf2glb.squares_near ----

def test_squares_near_gives_the_old_list_in_the_old_order():
    from fractions import Fraction as F
    rng = random.Random(11)
    kinds = [lambda: F(rng.randint(-40, 40), rng.choice([1, 2, 3, 4, 7, 8, 10])), lambda: F(rng.uniform(-10, 10))]
    for _ in range(300):
        squares = []
        for _ in range(rng.randint(0, 60)):
            a, b, c, d = (rng.choice(kinds)() for _ in range(4))
            squares.append((min(a, b), max(a, b), min(c, d), max(c, d)))
        xz = [(rng.choice([float(rng.choice(kinds)()), rng.uniform(-10, 10)]), rng.choice([float(rng.choice(kinds)()), rng.uniform(-10, 10)])) for _ in range(3)]
        want = [sq for sq in squares if sq[0] < max(c[0] for c in xz) and sq[1] > min(c[0] for c in xz)
                and sq[2] < max(c[1] for c in xz) and sq[3] > min(c[1] for c in xz)]
        got = gf2glb.squares_near(squares, gf2glb.square_bounds(squares), xz)
        assert got == want and all(a is b for a, b in zip(got, want))
    assert gf2glb.squares_near([], gf2glb.square_bounds([]), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]) == []


def test_squares_near_asks_few_squares_exactly():
    from fractions import Fraction as F
    squares = [(F(i, 3), F(i + 1, 3), F(0), F(1, 3)) for i in range(300)]

    class Counting(F):
        asked = 0

        def __lt__(self, o):
            Counting.asked += 1
            return F.__lt__(self, o)

        def __gt__(self, o):
            Counting.asked += 1
            return F.__gt__(self, o)
    squares = [tuple(Counting(v) for v in sq) for sq in squares]
    Counting.asked = 0
    got = gf2glb.squares_near(squares, gf2glb.square_bounds(squares), [(10.0, 0.1), (10.2, 0.1), (10.1, 0.2)])
    assert len(got) == 1 and Counting.asked < 20


f32 = standing_glb.f32


# ---- standing_glb._set_down ----
# the old function and the old write, as they were

def old_write_positions(self, i, pos):
    off, stride, comp, fmt, count = self._at(i)
    assert (comp, fmt, count) == (3, 'f', len(pos))
    for k, p in enumerate(pos):
        struct.pack_into('<3f', self.bin, off + k * stride, *p)
    a = self.j['accessors'][i]
    if 'min' in a:
        a['min'] = [min(standing_glb.f32(p[c]) for p in pos) for c in range(3)]
        a['max'] = [max(standing_glb.f32(p[c]) for p in pos) for c in range(3)]



def old_set_down(g, pieces, every, moves):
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
        old_write_positions(g, ai, new)


def _soup(rng):
    """A Glb with a 40-vertex position accessor (with min and max), the vertex keys of some triangles, pieces and moves."""
    import copy
    tmp = tempfile.mkdtemp()
    path = os.path.join(tmp, 's.glb')
    _glb(path, rng)
    g = standing_glb.Glb(path)
    g.j['accessors'][0]['min'], g.j['accessors'][0]['max'] = [0, 0, 0], [0, 0, 0]
    every = [tuple((0, rng.randrange(40)) for _ in range(3)) for _ in range(30)]
    pieces = []
    for _ in range(rng.randint(1, 6)):
        verts = [(0, rng.randrange(40)) for _ in range(rng.randint(1, 8))]
        pieces.append(dict(foot=verts[0], follows=0, card=rng.random() < 0.3, verts=verts))
    for i, p in enumerate(pieces):
        if rng.random() < 0.3:
            p['foot'] = None
            p['follows'] = rng.randrange(len(pieces)) if pieces[0]['foot'] is not None else 0
    pieces[0]['foot'] = pieces[0]['foot'] or pieces[0]['verts'][0]
    moves = {i: ((rng.choice([-0.3, 0.17, 1e-9, 2.5]), rng.choice([None, 0.5, standing_glb.f32(1.7)]))) for i, p in enumerate(pieces) if p['foot'] is not None and rng.random() < 0.8}
    return g, copy.deepcopy(g), every, pieces, moves


def test_set_down_writes_the_old_bytes():
    rng = random.Random(21)
    moved = 0
    for _ in range(80):
        g, h, every, pieces, moves = _soup(rng)
        before = bytes(g.bin)
        old_set_down(h, pieces, every, moves)
        standing_glb._set_down(g, pieces, every, moves)
        assert bytes(g.bin) == bytes(h.bin)
        assert g.j['accessors'] == h.j['accessors']
        moved += bytes(g.bin) != before
    assert moved > 40


def test_set_down_does_not_pack_every_vertex_one_by_one():
    rng = random.Random(22)
    g, h, every, pieces, moves = _soup(rng)
    real, calls = struct.pack_into, []
    standing_glb.struct.pack_into = lambda *a: calls.append(1) or real(*a)
    try:
        standing_glb._set_down(g, pieces, every, moves)
    finally:
        standing_glb.struct.pack_into = real
    assert not calls


if __name__ == '__main__':
    for n, fn in sorted(globals().items()):
        if n.startswith('test_'):
            fn()
            print('ok', n)
