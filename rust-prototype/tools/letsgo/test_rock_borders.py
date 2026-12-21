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


def test_a_map_that_is_not_sevii_is_eased_toward_the_neighbours_rock_not_set_to_the_walked_cells_level():
    maps, made, grid = pair(sevii=False)
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    assert 0.27 < rock(grid, 1) and abs(rock(grid, 1) - 3.0) <= imp.ROCK_STEP + 0.01, rock(grid, 1)      # kanto-steps


def test_a_neighbour_whose_rock_is_not_at_that_level_either_leaves_it():
    maps, made, grid = pair(theirs_rock=0.3)
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    assert abs(rock(grid, 1) - 0.27) < 0.01


# kanto-steps: two blocked cells across a border of two Kanto maps that stand over ROCK_STEP apart are eased over the cells a player sees (a walked cell within 8)

def kanto(rows=24):
    col = ''.join('.' if z == 2 else 'X' for z in range(rows))
    inner = lambda z: ('.' if z <= 4 else 'X') * (W - 1)       # a rock mass: walked ground only in the first rows
    a = rows_map('a', [c + inner(z) for z, c in enumerate(col)], [dict(direction='left', map='b', offset=0)])
    b = rows_map('b', [inner(z) + c for z, c in enumerate(col)], [dict(direction='right', map='a', offset=0)])
    gb = flat(W, rows, 3.0)
    ga = flat(W, rows, 3.0)['grid']
    for z in range(rows):
        if z != 2:
            for j in range(RES):
                for i in range(RES):
                    ga[z * RES + j][i] = 5.0           # A's rock stands 2.0 over B's
    return {'a': a, 'b': b}, {'b': gb}, ga


def test_the_rock_steps_a_player_sees_are_eased_and_those_far_from_every_walked_cell_are_not():
    maps, made, grid = kanto()
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    near = [abs(rock(grid, z) - 3.0) for z in (0, 1, 3, 4, 5)]
    assert max(near) <= imp.ROCK_STEP + 0.01, near
    assert abs(rock(grid, 14) - 5.0) < 0.01 and abs(rock(grid, 20) - 5.0) < 0.01, 'more than 8 cells from the walked cell: left'


def test_a_rock_step_under_the_limit_or_beside_a_neighbour_not_made_is_left():
    maps, made, grid = kanto()
    small = [row[:] for row in grid]
    for j in range(len(small)):
        for i in range(RES):
            if small[j][i] == 5.0:
                small[j][i] = 3.4
    imp.settle_borders(maps['a'], small, RES, maps, made, log=QUIET)
    assert abs(rock(small, 4) - 3.4) < 0.01
    imp.settle_borders(maps['a'], grid, RES, maps, {}, log=QUIET)
    assert abs(rock(grid, 4) - 5.0) < 0.01
