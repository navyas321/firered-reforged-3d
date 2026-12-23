"""rooms step: the floor cover of a candidate piece held every one of its triangles against every cell asked about (a Power Plant group of 48 cells and the ring
round it). Each triangle is now held against the cells its own box reaches."""
import random

import import_letsgo_rooms as rooms


def test_a_triangle_is_asked_only_about_the_cells_its_box_reaches():
    cells = [(x, z) for x in range(20) for z in range(20)]
    held = set(cells)
    assert sorted(rooms.cells_under(3.2, 3.4, 7.0, 7.1, cells, held)) == [(3, 7)]
    assert sorted(rooms.cells_under(2.5, 3.5, 0.0, 0.0, cells, held)) == [(2, 0), (3, 0), (4, 0)], 'a box on a cell line reaches both sides of it'
    assert rooms.cells_under(40.0, 41.0, 0.0, 1.0, cells, held) == []
    rnd = random.Random(1)
    for _ in range(500):
        a, lo = rnd.uniform(-3, 22), rnd.uniform(-3, 22)
        b, hi = a + rnd.choice((0.0, 0.3, 4.0, 30.0)), lo + rnd.choice((0.0, 0.3, 4.0, 30.0))
        for some in (cells, cells[:7]):
            want = [c for c in some if not (c[0] + 0.5 < a - 1e-6 or c[0] - 0.5 > b + 1e-6 or c[1] + 0.5 < lo - 1e-6 or c[1] - 0.5 > hi + 1e-6)]
            assert sorted(rooms.cells_under(a, b, lo, hi, some, set(some))) == sorted(want), (a, b, lo, hi)


def test_the_cover_is_what_it_was(monkeypatch):
    rooms.raster_cover.centre = (0.0, 0.0)
    u = rooms.UNIT

    def tri(*p):
        return (0, (0, 1, 2), {0: [(x * u, 0.0, z * u) for x, z in p]}, None)
    cells = [(x, z) for x in range(30) for z in range(30)]
    got = rooms.raster_cover([tri((-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5)), tri((0.5, -0.5), (0.5, 0.5), (-0.5, 0.5))], 4.0, 5.0, 1.0, 1.0, cells)
    assert got[(4, 5)] == 1.0 and sum(got.values()) == 1.0
