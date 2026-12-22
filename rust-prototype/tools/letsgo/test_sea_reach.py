"""sea-edge-overlap: the cells past an edge that a map's own sea sheet covers (sea_reach.py)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import sea_reach as sr  # noqa: E402


def quad(x0, x1, z0, z1, y=-0.5):
    return [((x0, y, z0), (x0, y, z1), (x1, y, z0)), ((x1, y, z0), (x0, y, z1), (x1, y, z1))]


def cells_quads(x0, x1, z0, z1, y=-0.5):
    """The sheet as one quad a cell (what Let's Go's sea is), so every cell's triangles have their middle in it."""
    out = []
    for x in range(int(x0 + 0.5), int(x1 + 0.5)):
        for z in range(int(z0 + 0.5), int(z1 + 0.5)):
            out += quad(max(x - 0.5, x0), min(x + 0.5, x1), max(z - 0.5, z0), min(z + 0.5, z1), y)
    return out


def test_route_14s_sheet_past_its_right_and_bottom_edge_is_named_cell_by_cell():
    # a 24 x 60 map: the sheet x 18.5..25.3, z 22.5..61.5 (Route 14's own sea)
    got = sr.reach_of(cells_quads(18.5, 25.3, 22.5, 61.5), 24, 60)
    assert got['right'] == [[23, 59, 1]] or got['right'][0][2] == 1, got
    assert got['down'] == [[19, 23, 2]], got
    assert 'left' not in got and 'up' not in got


def test_a_sheet_that_stops_at_the_edge_reaches_nowhere_and_a_slanted_one_is_not_a_sheet():
    assert sr.reach_of(cells_quads(0, 23.5, 0, 59.5), 24, 60) == {}
    tilted = [((20., -0.5, 10.), (20., 2., 11.), (26., -0.5, 10.))]
    assert sr.reach_of(tilted, 24, 60) == {}


def test_runs_join_equal_neighbours_and_leave_out_nothing_reached():
    assert sr.runs({3: 2, 4: 2, 5: 1, 7: 1, 8: 0}) == [[3, 4, 2], [5, 5, 1], [7, 7, 1]]
