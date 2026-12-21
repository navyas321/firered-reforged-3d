"""The seam blend is for the walk (BUG-3ef82d8b, BUG-37debd39): where no one can walk across a border the ground keeps the map's own level and
the step stands at the seam. Saffron Connection's east edge against Route 8: blended over every row it made a ruled grass ribbon 3 tiles wide and
20 long (a rise of 0.165 per quad, just under the cliff limit); only the walk rows (and a one-cell gap between two of them) keep the blend."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import seam_blend  # noqa: E402

RES = 4


def saffron_east():
    col = {z: 'X' for z in range(40)}
    col.update({16: 'p', 18: 'p', 19: '.', 20: '.', 21: '.', 23: '.'})
    fm = {'id': 'saffron_connection', 'tiles': [''.join('.' * 47 + col[z]) for z in range(40)],
          'connections': [{'direction': 'right', 'offset': 10, 'map': 'route8'}]}
    r8 = {0: 'X', 1: 'X', 2: 'X', 3: 'X', 4: 'X', 5: 'X', 6: 'p', 7: 'X', 8: '.', 9: '.', 10: '.', 11: '.', 12: 'X', 13: '.'}
    maps = {'route8': {'tiles': [''.join(r8.get(z, 'X') + '.' * 71) for z in range(20)]}}
    return fm, maps


def residuals_of(fm):
    c = fm['connections'][0]
    r = lambda z: 1.93 if z < 16 else 1.43 if z < 20 else 0.93      # Route 8's 4.84 / 4.34 / 3.84 less the road's 2.91
    return [(c, [(z + d, r(z)) for z in range(10, 30) for d in (-0.375, -0.125, 0.125, 0.375)])]


def test_a_walk_row_keeps_its_residual_and_a_blocked_row_takes_none():
    fm, maps = saffron_east()
    out = seam_blend.walk_residuals(fm, maps, residuals_of(fm), RES)
    at = dict(out[0][1])
    assert len(out[0][1]) == 80 and out[0][0] is fm['connections'][0]
    assert at[23.125] == 0.93                          # a walk row keeps its residual
    assert at[22.125] == 0.93 and at[17.125] == 1.43   # one blocked cell between two walk rows is bridged
    assert at[26.125] == 0.0 and at[12.125] == 0.0     # a blocked row takes none
    assert at[24 - 0.375] == 0.93 and at[24 - 0.125] == 0.0   # one sample past the walk row, then none
    assert at[15.375] == 1.43 and at[15.125] == 0.0   # and one sample before it


def test_the_verge_stays_level_and_the_walk_row_still_meets_route_8():
    fm, maps = saffron_east()
    out = seam_blend.walk_residuals(fm, maps, residuals_of(fm), RES)
    grid = [[2.91] * 192 for _ in range(160)]
    seam_blend.blend_edges(fm, grid, RES, out)
    assert grid[26 * 4 + 1][191] == 2.91 and grid[26 * 4 + 1][180] == 2.91    # the verge stays level (the blend made 3.84 and 2.95)
    assert grid[23 * 4 + 1][191] == 3.84                                       # the walk row still meets Route 8


def test_a_longer_blocked_run_between_walk_rows_is_not_bridged():
    fm, maps = saffron_east()
    rows = [list(r) for r in fm['tiles']]
    for z in (20, 21, 22):                      # three blocked cells between z 19 and z 23
        rows[z][47] = 'X'
    fm['tiles'] = [''.join(r) for r in rows]
    at = dict(seam_blend.walk_residuals(fm, maps, residuals_of(fm), RES)[0][1])
    assert at[21.125] == 0.0 and at[23.125] == 0.93


def test_a_blocked_row_is_filtered_by_its_cell_pair_whatever_the_model_holds_there():
    # The filter is by cell pair (the design's choice 7b): a row open on this side but blocked on the neighbour's is a blocked row too.
    fm, maps = saffron_east()
    maps['route8']['tiles'][13] = 'X' + maps['route8']['tiles'][13][1:]      # Route 8's z 23 row closes
    at = dict(seam_blend.walk_residuals(fm, maps, residuals_of(fm), RES)[0][1])
    assert at[23.125] == 0.0
