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


if __name__ == '__main__':
    for n, fn in sorted(globals().items()):
        if n.startswith('test_'):
            fn()
            print('ok', n)
