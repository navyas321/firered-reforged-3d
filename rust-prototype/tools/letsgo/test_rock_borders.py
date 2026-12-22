"""ruin-valley-step: a blocked cell on a Sevii map's border whose neighbour across the border is blocked too stands at the level of the walked cell that ends its run
(FireRed's own elevation, both maps' opening cells at 3), not at the Let's Go model's ground under the rock (Water Path 0.27 beside Ruin Valley's 3.0)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import terrain, import_letsgo_field as imp  # noqa: E402
from test_seam_settle import RES, QUIET, rows_map, flat  # noqa: E402

W, H = 6, 12
SEVII = 'MAPSEC_ONE_ISLAND'


def pair(sevii=True, theirs_rock=3.0):
    col_a = ''.join('.' if z == 5 else 'X' for z in range(H))
    a = rows_map('a', [c + '.' * (W - 1) for c in col_a], [dict(direction='left', map='b', offset=0)])
    b = rows_map('b', ['.' * (W - 1) + c for c in col_a], [dict(direction='right', map='a', offset=0)])
    if sevii:
        a['region_section'] = b['region_section'] = SEVII
    gb = flat(W, H, 3.0)
    for z in range(H):
        if z != 5:
            for j in range(RES):
                for i in range(RES):
                    gb['grid'][z * RES + j][(W - 1) * RES + i] = theirs_rock
    ga = flat(W, H, 3.0)['grid']
    for z in range(H):
        if z != 5:
            for j in range(RES):
                for i in range(RES):
                    ga[z * RES + j][i] = 0.27
    return {'a': a, 'b': b}, {'b': gb}, ga


def rock(grid, z):
    return terrain.sample(RES, grid, 0, z)


def test_the_blocked_border_cells_take_the_level_of_the_walked_cell_that_ends_their_run():
    maps, made, grid = pair()
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    assert all(abs(rock(grid, z) - 3.0) < 0.05 for z in (0, 1, 3, 4, 6, 8, 11)), [round(rock(grid, z), 2) for z in range(H)]
    assert abs(rock(grid, 5) - 3.0) < 0.05


def test_a_map_that_is_not_sevii_keeps_its_own_ground():
    # kanto-steps: rock equally high on both sides of the border is not moved, though the walk stands far over it
    maps, made, grid = pair(sevii=False, theirs_rock=0.27)
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    assert abs(rock(grid, 1) - 0.27) < 0.01


def test_a_map_that_is_not_sevii_takes_the_made_neighbours_height_where_they_differ():
    # kanto-steps: two neighbouring maps give their shared border one height
    maps, made, grid = pair(sevii=False, theirs_rock=1.6)
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    assert all(abs(rock(grid, z) - 1.6) < 0.01 for z in (0, 1, 3, 4, 6, 8, 11))


def test_a_neighbour_whose_rock_is_not_at_that_level_either_leaves_it():
    maps, made, grid = pair(theirs_rock=0.3)
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    assert abs(rock(grid, 1) - 0.27) < 0.01
