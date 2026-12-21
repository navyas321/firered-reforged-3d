"""Import clock 1.3.1: `body_box_cells` (a building's body-box measure for the low pieces, and rule P's for props) walked every triangle's sample points one by
one and asked the ground in plain code for each. On a ground that answers many places at once it takes the same cells in arrays. Made-up map, no game files."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import terrain  # noqa: E402

W, H = 14, 12
FM = dict(tiles=[''.join('X' if (x * 7 + z * 3) % 11 == 0 else ('W' if (x + z * 5) % 13 == 0 else '.') for x in range(W)) for z in range(H)])


def made_up(seed, n):
    rnd = random.Random(seed)
    grid = [[rnd.uniform(0.0, 1.2) for _ in range(W * 4)] for _ in range(H * 4)]
    tris = []
    for _ in range(n):
        ox, oz, oy = rnd.uniform(-1, W), rnd.uniform(-1, H), rnd.uniform(0, 2.5)
        size = rnd.choice((0.05, 0.3, 1.0, 3.5, 6.0))
        tris.append(tuple((ox + rnd.uniform(0, size), oy + rnd.uniform(0, 1.6), oz + rnd.uniform(0, size)) for _ in range(3)))
    return grid, tris


def test_the_cells_are_the_plain_codes_cells():
    for seed in range(6):
        grid, tris = made_up(seed, 300)
        frozen = terrain.GridGround(4, grid).frozen()
        for dy, free, fm in ((0.0, (), FM), (0.3, {(3, 3), (4, 5)}, FM), (-0.2, (), None)):
            want = area_rules._body_box_cells_py(tris, terrain.GridGround(4, grid), dy, fm, free)
            assert area_rules.body_box_cells(tris, frozen, dy, fm, free) == want
            assert area_rules.body_box_cells(iter(tris), frozen, dy, fm, free) == want
        assert want, 'the made-up map holds cells'


def test_a_frozen_ground_is_asked_in_arrays_not_point_by_point():
    grid, tris = made_up(11, 200)

    class Counting(terrain.FrozenGridGround):
        calls = 0

        def __call__(self, x, z):
            Counting.calls += 1
            return super().__call__(x, z)
    ground = Counting(4, grid)
    plain = area_rules._body_box_cells_py(tris, ground, 0.0, FM, ())
    assert Counting.calls > 1000, 'the plain code asks the ground for every point'
    Counting.calls = 0
    assert area_rules.body_box_cells(tris, ground, 0.0, FM, ()) == plain
    assert Counting.calls == 0


def test_no_triangles_no_cells():
    grid, _ = made_up(1, 1)
    assert area_rules.body_box_cells([], terrain.GridGround(4, grid).frozen(), 0.0, FM) == set()


def test_a_placed_buildings_box_cells_are_the_same_in_arrays():
    grid, tris = made_up(5, 400)
    parts = [dict(key=(0, i), tris=[('wall01', t) for t in tris[i::4]], kind='building') for i in range(4)]
    parts.append(dict(key=(0, 9), tris=[('walk01', tris[0])], kind='building'))
    plain = terrain.GridGround(4, grid)
    for k, kx, kz, dst in ((1.0, 1.0, 1.0, (5.0, 6.0)), (0.9, 1.0, 0.85, (7.5, 3.0))):
        want = area_rules.placed_box_cells(parts, (3.0, 4.0), dst, k, plain, FM, free=((2, 2),), kx=kx, kz=kz)
        got = area_rules.placed_box_cells(parts, (3.0, 4.0), dst, k, plain.frozen(), FM, free=((2, 2),), kx=kx, kz=kz)
        assert got == want and got[0], (got, want)
