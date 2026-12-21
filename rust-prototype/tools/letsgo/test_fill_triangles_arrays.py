"""Import clock 1.3.1: the standing triangles of a map's fills were built one Python tuple at a time for every place (Viridian Forest: hundreds of trees on a thing of thousands of
triangles), a second time for the cave-gate step, then turned into an array again by the way step. They are built once, as arrays, with each vertex v * scale + place in doubles: the
very numbers, the very order, so the same fills are dropped and the same gate cells found. Made-up things (the map's thing cache is seeded), no game files."""
import os
import random
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402
import terrain  # noqa: E402
import test_fills_on_ways_arrays as ways  # noqa: E402


def things():
    rnd = random.Random(5)
    out = {}
    for name, n in (('a', 40), ('b', 7), ('empty', 0)):
        out[name] = np.array([[(rnd.uniform(-1, 1), rnd.uniform(0, 2.4), rnd.uniform(-1, 1)) for _ in range(3)] for _ in range(n)], dtype=float).reshape(-1, 3, 3)
    return out


def sources():
    return [('a', [(3.0, 0.1, 4.0, 1.0), (5.0, 0.0, 2.0, (1.2, 1.6, 1.2)), (6.4, 0.3, 7.0, 0.9)]), ('b', [(2.0, 0.2, 2.0, (0.7, 0.7, 0.7))]), ('empty', [(1.0, 0.0, 1.0, 1.0)]),
            ('a', [(9.0, 0.05, 3.0, 1.1)])]


def old_triangles(srcs, held):
    """What fill_triangles gave before: one tuple per vertex, per place."""
    out = []
    for tmp, places in srcs:
        for x, y, z, k in places:
            kx, ky, kz = k if isinstance(k, (tuple, list)) else (k, k, k)
            out += [((round(x), round(z)), [(v[0] * kx + x, v[1] * ky + y, v[2] * kz + z) for v in tri]) for tri in held[tmp].tolist()]
    return out


def seeded():
    held = things()
    imp._THING_TRIS.update(held)
    return held


def test_the_arrays_hold_the_numbers_the_per_vertex_code_made():
    held = seeded()
    try:
        want = old_triangles(sources(), held)
        got = imp.fill_triangle_arrays(sources(), False)
        assert len(got) == len(want) and got.tris.shape == (len(want), 3, 3)
        assert got.as_list() == want
        assert imp.fill_triangles(sources(), False) == want
        assert len(imp.fill_triangle_arrays([], False)) == 0
    finally:
        for name in held:
            imp._THING_TRIS.pop(name, None)


def test_the_ways_step_and_the_gate_step_give_the_same_cells_from_the_arrays():
    held = seeded()
    try:
        srcs = sources()
        as_list = imp.fill_triangles(srcs, False)
        arrays = imp.fill_triangle_arrays(srcs, False)
        _, others = ways.scene()
        plain = terrain.GridGround(1, ways.GRID)
        wayset = {(4, 4), (5, 4), (6, 7), (9, 5), (3, 4), (2, 2)}
        for ground in (plain, plain.frozen()):
            want = imp.fills_on_ways(ways.FM, ground, wayset, others, as_list)
            assert want, 'the made-up scene drops fills'
            assert imp.fills_on_ways(ways.FM, ground, wayset, others, arrays) == want
            assert imp.fills_on_ways(ways.FM, ground, wayset, [], arrays) == imp.fills_on_ways(ways.FM, ground, wayset, [], as_list)
        op = dict(axis=2, lat=(2.0, 7.0), depth=(1.0, 8.0), front=8.5, sign=-1)
        for floor in (-0.2, 0.0, 0.3):
            want = imp.fills_in_gate_openings(as_list, [(op, floor)])
            assert want and want != {c for c, _ in as_list}, 'the opening takes some fills and not all'
            assert imp.fills_in_gate_openings(arrays, [(op, floor)]) == want
        assert imp.fills_in_gate_openings(arrays, []) == set()
    finally:
        for name in held:
            imp._THING_TRIS.pop(name, None)


def test_a_map_builds_its_fill_triangles_once():
    """The map's code asks for the arrays once and hands them to both steps (the cave-gate step read the files' triangles and built the places again)."""
    src = open(imp.__file__, encoding='utf-8').read()
    assert src.count('= fill_triangle_arrays(sources, cave)') == 1      # today's code: two calls of fill_triangles(sources, cave) there
    assert 'fill_triangles(sources, cave)' not in src.replace('def fill_triangles(sources, cave)', '')
