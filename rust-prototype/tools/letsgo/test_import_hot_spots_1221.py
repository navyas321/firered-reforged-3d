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


def old_low_samples(tri, g, head=world_fit.WALK_TOP, step=0.1):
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


def steps(fn, *args):
    """The lines `fn` runs, its generators' too: the work it does, the same however busy the machine is."""
    import sys
    seen, source = [0], fn.__code__.co_filename

    def inside(frame, event, arg):
        seen[0] += event == 'line' or event == 'call'
        return inside

    before = sys.gettrace()
    sys.settrace(lambda frame, event, arg: inside(frame, event, arg) if frame.f_code.co_filename == source else None)
    try:
        fn(*args)
    finally:
        sys.settrace(before)
    return seen[0]


def separate_walls(k):
    """A row of `k` separate walls, each with a top."""
    tris = []
    for i in range(k):
        x = i * 3
        tris += [[(x, 0, 0), (x + 1, 0, 0), (x, 2, 0)], [(x + 1, 0, 0), (x + 1, 2, 0), (x, 2, 0)], [(x, 2, 0), (x + 1, 2, 0), (x, 2, 1)]]
    return tris


def test_walls_that_go_does_not_ask_each_face_of_every_edge():
    # the work grows with the number of edges, not faces x edges
    k = 1500
    tris = separate_walls(k)
    asked = []
    gone = ground_cut.walls_that_go(tris, lambda t: asked.append(1) or True)
    assert len(gone) == 2 * k and len(asked) <= 2 * k
    grown = lambda fn: steps(fn, separate_walls(200), lambda t: True) / steps(fn, separate_walls(50), lambda t: True)
    assert grown(ground_cut.walls_that_go) < 6          # four times the walls, about four times the work
    assert grown(old_walls_that_go) > 9                 # the measure tells the two apart: the old one's is nearer sixteen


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



# ---- round 3: the placement in arrays, the kinds of a part by its materials, the raised strips by centres, the open cut's float prefilter ----
import area_rules  # noqa: E402
import terrain  # noqa: E402
import scenery_kinds  # noqa: E402

NAMES = ['grass01', 'grass_s1', 'bldg_a', 'tile1', 'bridge1', 'streetlamp', 'sea1', 'tree01', 'fence01', 'road01', 'wall01']


def _grid(rng, w=14, h=11, res=4):
    return [[round(rng.uniform(-0.3, 2.5), 3) for _ in range(w * res)] for _ in range(h * res)]


def _parts(rng, n_parts=4):
    parts = []
    for i in range(n_parts):
        tris = []
        for _ in range(rng.choice([0, 1, 5, 40, 200])):
            x, z = rng.uniform(0, 12), rng.uniform(0, 9)
            size = rng.choice([0.05, 0.4, 1.5, 4.0])
            y = rng.uniform(-0.5, 3.5)
            tris.append((rng.choice(NAMES), tuple((x + rng.uniform(0, size), y + rng.uniform(-1, 1) * rng.choice([0.1, 1.0, 3.0]), z + rng.uniform(0, size)) for _ in range(3))))
        parts.append(dict(key=(0, i), tris=tris, kind=rng.choice(['building', 'door', 'prop'])))
    return parts


def _bits(a):
    return np.ascontiguousarray(np.asarray(a, dtype=float)).view(np.int64)


def test_grid_ground_many_gives_the_float_sample_gives():
    rng = random.Random(31)
    for res in (2, 4):
        grid = _grid(rng, 9, 7, res)
        ground = terrain.GridGround(res, grid)
        fro = ground.frozen()
        xs = np.array([rng.uniform(-3, 12) for _ in range(3000)] + [0.0, -0.5, 8.499999, 8.5, 20.0, -9.0, 0.125, 6.875])
        zs = np.array([rng.uniform(-3, 10) for _ in range(3000)] + [0.0, -0.5, 6.499999, 6.5, -4.0, 30.0, 0.125, 5.875])
        got = fro.many(xs, zs)
        want = [terrain.sample(res, grid, x, z) for x, z in zip(xs.tolist(), zs.tolist())]
        assert (_bits(got) == _bits(want)).all()
        assert [ground(x, z) for x, z in zip(xs.tolist()[:50], zs.tolist()[:50])] == want[:50]


def _measures():
    for tall, both in ((False, False), (True, False), (False, True)):
        for strict in (False, True):
            yield tall, both, strict


def test_placed_samples_in_arrays_give_the_old_sets_and_dy():
    rng = random.Random(32)
    was = area_rules.STRICT_PLACED
    try:
        for case in range(24):
            grid = _grid(rng)
            plain = terrain.GridGround(4, grid)
            fro = plain.frozen()
            parts = _parts(rng)
            if not any(p['tris'] for p in parts):
                continue
            src, dst = (rng.uniform(0, 12), rng.uniform(0, 9)), (rng.uniform(0, 12), rng.uniform(0, 9))
            k, kx, kz = rng.choice([1.0, 0.85, 0.9]), rng.choice([1.0, 0.95, 0.85]), rng.choice([1.0, 0.9])
            low = rng.choice([None, 0.1])
            walk = rng.choice([None, lambda x, z: (int(x) + int(z)) % 3 != 0])
            for tall, both, strict in _measures():
                area_rules.STRICT_PLACED = strict
                old = area_rules._placed_samples_py(parts, src, dst, k, plain, low, kx, kz, tall, both, walk)
                new = area_rules._placed_samples(parts, src, dst, k, fro, low, kx, kz, tall, both, walk)
                assert new == old
                for a, b in zip(new, old):          # (the cells and the samples of each are sets: what reads them (counts, unions, sorted cells) does not depend on their order)
                    if isinstance(a, dict):
                        assert set(a) == set(b) and all(a[c] == b[c] for c in a)
    finally:
        area_rules.STRICT_PLACED = was


def test_placed_samples_in_arrays_ask_the_ground_in_arrays_and_sample_only_what_counts():
    rng = random.Random(33)
    grid = _grid(rng)
    plain = terrain.GridGround(4, grid)
    fro = plain.frozen()
    parts = _parts(rng, 6)
    for p in parts:
        p['tris'] = p['tris'] * 3
    calls = {'scalar': 0, 'low_old': 0, 'low_new': 0}

    class Counted(terrain.GridGround):
        def __call__(self, x, z):
            calls['scalar'] += 1
            return super().__call__(x, z)
    real = world_fit.low_samples
    try:
        world_fit.low_samples = lambda *a, **k: calls.__setitem__('low_old', calls['low_old'] + 1) or real(*a, **k)
        area_rules._placed_samples_py(parts, (3.0, 3.0), (5.0, 4.0), 1.0, Counted(4, grid), None, 1.0, 1.0)
        scalar_old = calls['scalar']
        calls['scalar'] = 0
        world_fit.low_samples = lambda *a, **k: calls.__setitem__('low_new', calls['low_new'] + 1) or real(*a, **k)
        area_rules._placed_samples(parts, (3.0, 3.0), (5.0, 4.0), 1.0, fro, None, 1.0, 1.0)
    finally:
        world_fit.low_samples = real
    assert scalar_old > 100 and calls['low_old'] > 100
    assert calls['scalar'] == 0                      # a frozen ground is asked by `many`, never place by place
    assert calls['low_new'] < calls['low_old'] / 2   # only the triangles that stand between HIGH and HEAD are sampled


def test_sill_dy_in_arrays_gives_the_old_lift():
    rng = random.Random(34)
    for case in range(40):
        grid = _grid(rng)
        plain = terrain.GridGround(4, grid)
        parts = _parts(rng)
        allv = [v[1] for p in parts for _, tri in p['tris'] for v in tri]
        if not allv:
            continue
        low = min(allv) if rng.random() < 0.7 else min(allv) - 0.2
        src, dst = (rng.uniform(0, 12), rng.uniform(0, 9)), (rng.uniform(0, 12), rng.uniform(0, 9))
        k = rng.choice([1.0, 0.9, 0.85])
        walk = rng.choice([None, lambda x, z: (int(x * 2) + int(z)) % 2 == 0, lambda x, z: True, lambda x, z: False])
        got = area_rules.sill_dy(parts, src, dst, k, plain.frozen(), low, walk)
        assert got == area_rules.sill_dy(parts, src, dst, k, plain, low, walk)


def test_the_arrays_of_a_part_are_bounded_and_follow_a_changed_list():
    rng = random.Random(35)
    parts = _parts(rng, 8)
    for p in parts:
        p['tris'] = p['tris'] or [('grass01', ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0)))]
    cap, held = area_rules._TRI_CAP, area_rules._TRI_HELD
    try:
        area_rules._TRI_ARRAYS.clear()
        area_rules._TRI_HELD = 0
        area_rules._TRI_CAP = 120
        for p in parts * 3:
            area_rules._tri_arrays(p['tris'])
            assert area_rules._TRI_HELD <= max(120, len(p['tris']))      # (a part bigger than the cap is held alone)
        tris = parts[0]['tris']
        a = area_rules._tri_arrays(tris)
        assert area_rules._tri_arrays(tris) is a
        tris.append(('grass01', ((0.0, 0.0, 0.0), (2.0, 0.0, 0.0), (0.0, 0.0, 2.0))))      # the list grew: its arrays are made again
        assert len(area_rules._tri_arrays(tris)[2]) == len(tris)
    finally:
        area_rules._TRI_CAP, area_rules._TRI_HELD = cap, held
        area_rules._TRI_ARRAYS.clear()


def test_a_part_with_numpy_floats_is_measured_by_the_plain_code():
    tri = ('grass01', tuple((np.float32(1.5), np.float32(0.5), np.float32(2.5)) for _ in range(3)))
    assert area_rules._tri_arrays([tri]) is None


def old_part_kind(p, cave):
    if scenery_kinds.is_door_node(p['path']):
        return 'door'
    if p['tris'] and all(scenery_kinds.is_statue_stone(p['path'], n) for n, _ in p['tris']):
        return 'prop'
    if cave and scenery_kinds.is_sign_node(p['path']) and not all(scenery_kinds.is_building_sign(n) for n, _ in p['tris']):
        return 'sign'
    count = {}
    for name, _ in p['tris']:
        k = scenery_kinds.kind(name, cave)
        if k == 'rock' and cave:
            k = 'wall'
        count[k] = count.get(k, 0) + 1
    if count.get('bridge') and count['bridge'] * 2 >= len(p['tris']):
        return 'bridge'
    standing = {k: n for k, n in count.items() if k in scenery_kinds.STANDING or k == 'wall'}
    if standing:
        return max(standing, key=standing.get)
    if count.get('ladder'):
        return 'ladder'
    if f.re.search(r'_gate\d+_group', p.get('path') or ''):
        return 'building'
    for k in ('water', 'walk'):
        if k in count:
            return k
    return 'rock' if count.get('rock', 0) > count.get('ground', 0) + count.get('paving', 0) else 'ground'


def test_part_kind_by_materials_gives_the_old_kind():
    rng = random.Random(36)
    names = NAMES + ['stone_statue1', 'stone01', 'bldg_sign', None, '', 'cliff01', 'ladder01', 'rock01', 'sea2', 'grass_s2']
    paths = ['a/b', 'town_obj/doorway_01', 'x/signboard_1/y', 'road023_00_statue_group/stone', 'zone_gate01_group/roof', 'a/ladder_b', 'plain']
    seen = set()
    for _ in range(4000):
        tris = [(rng.choice(names), ((0.0, 0.0, 0.0),) * 3) for _ in range(rng.choice([0, 1, 2, 3, 7, 30]))]
        p = dict(path=rng.choice(paths), tris=tris)
        for cave in (False, True):
            got = area_rules.part_kind(p, cave)
            assert got == old_part_kind(p, cave)
            seen.add(got)
    assert len(seen) >= 8


def old_raised_strips(parts):
    out = set()
    others = [p for p in parts if p['kind'] in ('ground', 'paving')]
    for p in parts:
        if p['kind'] != 'ground':
            continue
        ys = [v[1] for _, tri in p['tris'] for v in tri]
        x0, x1, z0, z1 = p['bbox']
        if min(x1 - x0, z1 - z0) < area_rules.RAISED_WIDTH:
            continue
        if any((n or '').startswith(area_rules.RAISED_LAWN) for n, _ in p['tris']):
            continue
        if max(ys) - min(ys) > area_rules.SHEET_FLAT or (x1 - x0) * (z1 - z0) > area_rules.RAISED_PLAN:
            continue
        near = []
        for q in others:
            if q is p:
                continue
            qx0, qx1, qz0, qz1 = q['bbox']
            if qx1 < x0 - area_rules.RAISED_RING or qx0 > x1 + area_rules.RAISED_RING or qz1 < z0 - area_rules.RAISED_RING or qz0 > z1 + area_rules.RAISED_RING:
                continue
            for _, tri in q['tris']:
                cx, cz = sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3
                if x0 - area_rules.RAISED_RING <= cx <= x1 + area_rules.RAISED_RING and z0 - area_rules.RAISED_RING <= cz <= z1 + area_rules.RAISED_RING:
                    near.append(sum(v[1] for v in tri) / 3)
        if not near:
            continue
        near.sort()
        if area_rules.RAISED_MIN <= min(ys) - near[len(near) // 2] <= area_rules.RAISED_MAX:
            out.add(p['key'])
    return out


def _strip_world(rng):
    parts = []
    for i in range(14):
        x, z = rng.uniform(0, 10), rng.uniform(0, 10)
        w, d = rng.choice([0.3, 0.8, 1.4]), rng.choice([0.3, 0.8, 1.4])
        y = rng.choice([0.0, 0.3, 0.45, 0.8])
        flat = rng.random() < 0.8
        tris = []
        for _ in range(rng.choice([1, 2, 6])):
            tris.append((rng.choice(['grass_x', 'tile_x', 'grass01_com_a'] if rng.random() < 0.1 else ['soil1', 'tile_x', 'stone1']),
                         tuple((x + rng.uniform(0, w), y + (0 if flat else rng.uniform(0, 0.6)), z + rng.uniform(0, d)) for _ in range(3))))
        xs = [v[0] for _, t in tris for v in t]
        zs = [v[2] for _, t in tris for v in t]
        parts.append(dict(key=(0, i), kind=rng.choice(['ground', 'ground', 'paving', 'prop']), tris=tris, bbox=(min(xs), max(xs), min(zs), max(zs))))
    return parts


def test_raised_strips_by_centres_give_the_old_keys():
    rng = random.Random(37)
    found = 0
    for _ in range(300):
        parts = _strip_world(rng)
        got = area_rules.raised_strips(parts)
        assert got == old_raised_strips(parts)
        found += bool(got)
    assert found > 10


def old_cut_outside_squares(xz, squares):
    from fractions import Fraction as F
    xz = [(F(x), F(z)) for x, z in xz]
    squares = [tuple(F(v) for v in sq) for sq in squares]
    one, zero = F(1), F(0)
    pieces = [[(one, zero, zero), (zero, one, zero), (zero, zero, one)]]
    changed = False
    keep, area = gf2glb._keep_side, gf2glb._poly_area
    for x0, x1, z0, z1 in squares:
        nxt = []
        for poly in pieces:
            inside = keep(keep(keep(keep(poly, xz, lambda x, z: x - x0), xz, lambda x, z: x1 - x), xz, lambda x, z: z - z0), xz, lambda x, z: z1 - z)
            if len(inside) < 3 or area(inside, xz) == 0:
                nxt.append(poly)
                continue
            changed = True
            rest = poly
            for out_f, in_f in ((lambda x, z: x0 - x, lambda x, z: x - x0), (lambda x, z: x - x1, lambda x, z: x1 - x),
                                (lambda x, z: z0 - z, lambda x, z: z - z0), (lambda x, z: z - z1, lambda x, z: z1 - z)):
                part = keep(rest, xz, out_f)
                if len(part) >= 3 and area(part, xz) > 0:
                    nxt.append(part)
                rest = keep(rest, xz, in_f)
                if len(rest) < 3:
                    break
        pieces = nxt
    if not changed:
        return [[(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)]], False
    return [[tuple(float(w) for w in ws) for ws in poly] for poly in pieces], True


def _cut_cases(rng):
    for _ in range(600):
        kind = rng.choice(['loose', 'touch', 'lattice', 'inside', 'tiny'])
        if kind == 'lattice':
            tri = [(float(rng.randint(0, 6) * 50), float(rng.randint(0, 6) * 50)) for _ in range(3)]
            sqs = [(float(a * 50), float((a + rng.randint(1, 2)) * 50), float(b * 50), float((b + rng.randint(1, 2)) * 50)) for a, b in ((rng.randint(0, 6), rng.randint(0, 6)) for _ in range(rng.randint(1, 4)))]
        else:
            x, z = rng.uniform(0, 300), rng.uniform(0, 300)
            sz = {'loose': 80, 'touch': 60, 'inside': 40, 'tiny': 0.01}[kind]
            tri = [(x + rng.uniform(0, sz), z + rng.uniform(0, sz)) for _ in range(3)]
            sqs = []
            for _ in range(rng.randint(1, 5)):
                a, b = x + rng.uniform(-sz, sz * 1.5), z + rng.uniform(-sz, sz * 1.5)
                if kind == 'touch' and rng.random() < 0.7:        # a square that only touches a corner or an edge of the triangle
                    corner = rng.choice(tri)
                    a, b = rng.choice([(corner[0], corner[1]), (corner[0] - 7.0, corner[1] - 3.0)])
                    sqs.append(rng.choice([(a, a + 5.0, b, b + 5.0), (a - 5.0, a, b - 5.0, b), (corner[0], corner[0] + 9.0, corner[1] - 9.0, corner[1])]))
                else:
                    sqs.append((a, a + rng.uniform(0.001, 50), b, b + rng.uniform(0.001, 50)))
        yield tri, sqs


def test_open_cut_with_a_float_prefilter_gives_the_old_pieces_exactly():
    rng = random.Random(38)
    cut = 0
    for tri, sqs in _cut_cases(rng):
        got = gf2glb.cut_outside_squares(tri, sqs)
        assert got == old_cut_outside_squares(tri, sqs)
        cut += got[1]
    assert cut > 100


def test_open_cut_asks_the_exact_arithmetic_only_of_squares_that_may_touch():
    rng = random.Random(39)
    counts = {'old': 0, 'new': 0}
    real = gf2glb._keep_side
    try:
        for tag, fn in (('old', old_cut_outside_squares), ('new', gf2glb.cut_outside_squares)):
            gf2glb._keep_side = lambda *a, _t=tag: counts.__setitem__(_t, counts[_t] + 1) or real(*a)
            for tri, sqs in _cut_cases(random.Random(40)):
                fn(tri, sqs)
    finally:
        gf2glb._keep_side = real
    assert counts['old'] > 1000 and counts['new'] < counts['old'] * 0.75

if __name__ == '__main__':
    for n, fn in sorted(globals().items()):
        if n.startswith('test_'):
            fn()
            print('ok', n)


def test_low_samples_many_gives_the_points_low_samples_gives_triangle_by_triangle():
    # route16-long: the same sample points as the one-triangle function, over many triangles in arrays; edges of whole tenths (the lattice size sits on a
    # whole number: the scalar function decides there), triangles at the edges of the band and wholly out of it, grounds of every height
    import random
    import numpy as np
    import world_fit
    rnd = random.Random(16)
    tris, gs = [], []
    for i in range(1500):
        sc = rnd.choice([0.05, 0.3, 1.0, 3.0, 9.0])
        x, z = rnd.uniform(-40, 40), rnd.uniform(-40, 40)
        if i % 5 == 0:
            ex = rnd.choice([0.1, 0.2, 0.3, 0.7, 1.0, 2.9, 4.8])     # whole-tenth edges
            tri = [(x, rnd.uniform(0, 3), z), (x + ex, rnd.uniform(0, 3), z), (x, rnd.uniform(0, 3), z + ex)]
        else:
            tri = [(x + rnd.uniform(-sc, sc), rnd.uniform(-1, 4), z + rnd.uniform(-sc, sc)) for _ in range(3)]
        g = rnd.choice([0.0, 0.25, 1.0, rnd.uniform(-1, 3)])
        if i % 7 == 0:
            tri = [(a, g + rnd.choice([world_fit.HIGH, world_fit.HEAD, 0.5]), c) for a, _, c in tri]      # exactly on the band's edges
        top, bottom = max(v[1] for v in tri) - g, min(v[1] for v in tri) - g
        if top > world_fit.HIGH and bottom < world_fit.HEAD:
            tris.append(tri)
            gs.append(g)
    assert len(tris) > 500
    sx, sz = world_fit.low_samples_many(np.array(tris, dtype=float), np.array(gs, dtype=float))
    want = set()
    for t, g in zip(tris, gs):
        want |= world_fit.low_samples(t, g)
    assert set(zip(sx.tolist(), sz.tolist())) == want
    # triangle by triangle too (a point two triangles share is told twice, never lost): the counts per triangle add up
    n = 0
    for t, g in zip(tris, gs):
        a, b = world_fit.low_samples_many(np.array([t], dtype=float), np.array([g], dtype=float))
        assert set(zip(a.tolist(), b.tolist())) == world_fit.low_samples(t, g)
        n += len(a)
    assert n == len(sx)
