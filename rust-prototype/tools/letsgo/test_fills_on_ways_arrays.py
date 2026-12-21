"""Import clock 1.3.1: `fills_on_ways` sampled every triangle of every fill (and of the other scenes) one at a time, twice, asking the ground in plain code each time
(Viridian Forest's trees: most of the map's fill meshes step). On a ground that answers many places at once the triangles are sampled together; each triangle's samples are the
same set made by the same inserts, so the fills it drops are the same, ties included. Made-up scene, no game files."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402
import terrain  # noqa: E402
import world_fit  # noqa: E402

W, H = 12, 10
FM = dict(tiles=[''.join('X' if (x + 2 * z) % 9 == 0 else '.' for x in range(W)) for z in range(H)], warps=[dict(at=(3, 3))])
GRID = [[0.03 * ((x * 5 + z * 3) % 6) for x in range(W + 2)] for z in range(H + 2)]


def tree(x, z, k=1.0):
    """A made-up fill thing placed at (x, z): a trunk box and a crown, as triangles."""
    out = []
    for (x0, x1, z0, z1, y0, y1) in ((-0.15, 0.15, -0.15, 0.15, 0.0, 1.2), (-0.6, 0.6, -0.6, 0.6, 1.0, 1.9), (-0.9, 0.9, -0.2, 0.2, 0.3, 2.4)):
        for a, b, c in (((x0, y1, z0), (x1, y1, z0), (x1, y1, z1)), ((x0, y0, z0), (x1, y1, z0), (x0, y1, z0)), ((x1, y0, z1), (x1, y1, z0), (x1, y1, z1)),
                        ((x0, y0, z1), (x1, y0, z1), (x1, y1, z1)), ((x0, y0, z0), (x0, y0, z1), (x0, y1, z1))):
            out.append([(v[0] * k + x, v[1] * k + 0.0, v[2] * k + z) for v in (a, b, c)])
    return out


def scene():
    rnd = random.Random(2)
    fills = []
    for i in range(14):
        x, z = round(rnd.uniform(1, W - 2)), round(rnd.uniform(1, H - 2))
        for t in tree(float(x), float(z), 1.0 + 0.1 * (i % 3)):
            fills.append(((x, z), t))
    for x, z in ((5, 5), (5, 5), (6, 5)):      # fills on one cell with the same samples: ties
        for t in tree(float(x), float(z)):
            fills.append(((x + 20 * len(fills) % 7, z), t))
    others = [[(2.0, 0.0, 6.0), (4.5, 1.5, 6.0), (2.0, 1.5, 6.4)], [(7.0, 0.2, 2.0), (8.0, 0.2, 2.0), (7.5, 1.2, 2.3)]]
    return fills, others


def test_the_fills_dropped_are_the_same_with_the_ground_in_arrays():
    fills, others = scene()
    ways = {(4, 4), (5, 4), (6, 7), (9, 5)}
    plain = terrain.GridGround(1, GRID)
    want = imp.fills_on_ways(FM, plain, ways, others, fills)
    assert want, 'the made-up scene drops fills'
    assert imp.fills_on_ways(FM, plain.frozen(), ways, others, fills) == want
    assert imp.fills_on_ways(FM, plain.frozen(), set(), [], fills) == imp.fills_on_ways(FM, plain, set(), [], fills)


def test_the_triangles_are_not_sampled_one_call_each():
    fills, others = scene()
    plain = terrain.GridGround(1, GRID)
    real, calls = world_fit.low_samples, []
    world_fit.low_samples = lambda *a, **k: calls.append(1) or real(*a, **k)
    try:
        imp.fills_on_ways(FM, plain, set(), others, fills)
        assert len(calls) == 2 * (len(fills) + len(others))
        calls.clear()
        imp.fills_on_ways(FM, plain.frozen(), set(), others, fills)
        assert not calls
    finally:
        world_fit.low_samples = real


def test_split_samples_are_the_sets_low_samples_makes():
    import numpy as np
    rnd = random.Random(8)
    tris, gs = [], []
    for _ in range(400):
        ox, oz, oy = rnd.uniform(0, 8), rnd.uniform(0, 5), rnd.uniform(-0.3, 2.5)
        size = rnd.choice((0.05, 0.3, 1.0, 2.5, 4.0))
        tris.append(tuple((ox + rnd.uniform(0, size), oy + rnd.uniform(0, 1.8), oz + rnd.uniform(0, size)) for _ in range(3)))
        gs.append(rnd.uniform(-0.1, 0.3))
    for head in (world_fit.HEAD, 1e9):
        pick = [i for i, (t, g) in enumerate(zip(tris, gs)) if not (max(v[1] - g for v in t) <= world_fit.HIGH or min(v[1] - g for v in t) >= head)]
        got = world_fit.low_samples_split(np.array([tris[i] for i in pick], dtype=float), np.array([gs[i] for i in pick]), head)
        for i, (sx, sz) in zip(pick, got):
            old = world_fit.low_samples(tris[i], gs[i], head)
            new = set(zip(sx.tolist(), sz.tolist()))
            assert new == old and list(new) == list(old), i
