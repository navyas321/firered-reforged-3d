"""The seam blend (WR-7) of a map whose edge is met by several neighbours, each along part of it (BUG-ddda6afb).
A neighbour's residual is blended in where its own cells are and falls to nothing past them; it used to stand at its end cell's full value along
the whole rest of the edge, so a second neighbour was met over the first one's cells with the sum of all their residuals (Water Path's three
neighbours: Green Path met at a step of 2.6)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import terrain, import_letsgo_field as imp  # noqa: E402

RES = 4


def rows_map(mid, rows, connections):
    w = len(rows[0])
    return dict(id=mid, tiles=rows, cells=[0] * (w * len(rows)), behaviors=[0] * (w * len(rows)), warps=[], connections=connections, props=[])


def flat(width, height, v):
    return dict(res=RES, width=width, height=height, grid=[[v] * (width * RES) for _ in range(height * RES)])


def edge_world():
    """A, 6 wide and 30 tall, with three neighbours on its left edge, 8 rows each, at heights 1, -1 and 0, with gaps between them."""
    spans = [('b1', 0, 1.0), ('b2', 11, -1.0), ('b3', 22, 0.0)]
    a = rows_map('a', ['......'] * 30, [dict(direction='left', map=n, offset=o) for n, o, _ in spans])
    maps = {'a': a}
    made = {}
    for n, o, v in spans:
        maps[n] = rows_map(n, ['..'] * 8, [dict(direction='right', map='a', offset=-o)])
        made[n] = flat(2, 8, v)
    return a, maps, made, spans


def levelled(a, maps, made, **kw):
    grid = [[0.0] * (6 * RES) for _ in range(30 * RES)]
    offset, residuals = imp.edge_level(a, grid, RES, maps, made, log=lambda *x: None)
    grid = [[round(v + offset, 3) for v in row] for row in grid]
    imp.blend_edges(a, grid, RES, residuals)
    return grid


def test_each_neighbour_is_met_over_its_own_cells_by_its_own_residual_alone():
    a, maps, made, spans = edge_world()
    grid = levelled(a, maps, made)
    for n, o, v in spans:
        for z in range(o, o + 8):
            seen = terrain.sample(RES, grid, -0.5 + 0.5 / RES, z)
            assert abs(seen - v) < 0.08, (n, z, seen, v)     # the neighbour's height at the edge (today the three residuals add: up to 1.6 off)


def test_a_residual_falls_to_nothing_past_the_cells_of_its_connection_and_never_stands_in_full():
    a, maps, made, spans = edge_world()
    offset, residuals = imp.edge_level(a, [[0.0] * (6 * RES) for _ in range(30 * RES)], RES, maps, made, log=lambda *x: None)
    c, cells = next((c, cells) for c, cells in residuals if c['map'] == 'b1')
    end = cells[-1][0]
    at = lambda z: imp.blend_at(a, [(c, cells)], 0.0, z)
    assert abs(at(end)) > 0.5                                  # at its last cell: its own residual
    assert at(end + 0.5) == at(end)                            # the end cell's outer half stays in full (its corner is met as before)
    assert abs(at(end + 2)) < abs(at(end)) * 0.6               # on its way down
    assert at(end + 3.5) == 0.0 and at(end + 10) == 0.0       # three rows past its last cell's outer edge and beyond: nothing
