"""The last word on a border another map meets (D-1273: Viridian to Route 22 stood 0.89 apart at the cell centres, the limit is 0.25).
One `soften_edges` pass moves a border centre only 0.81 of the way (the weight of its rows), so a step of 0.89 left 0.41; `settle_borders` repeats it
until every pair is within the limit, and the importer calls it after every other height pass of the map."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import terrain, import_letsgo_field as imp, world_fit  # noqa: E402

RES = 4
QUIET = lambda *x: None


def rows_map(mid, rows, connections):
    w = len(rows[0])
    return dict(id=mid, tiles=rows, cells=[0] * (w * len(rows)), behaviors=[0] * (w * len(rows)), warps=[], connections=connections, props=[])


def flat(width, height, v):
    return dict(res=RES, width=width, height=height, grid=[[v] * (width * RES) for _ in range(height * RES)])


def strips(rows_a=None, theirs=4.39, mine=3.5):
    """A (6 wide, 8 tall, flat at `mine`) with B on its left edge (flat at `theirs`): the maps, B's made file and A's grid."""
    rows_a = rows_a or ['......'] * 8
    a = rows_map('a', rows_a, [dict(direction='left', map='b', offset=0)])
    b = rows_map('b', ['......'] * 8, [dict(direction='right', map='a', offset=0)])
    grid = [[mine] * (6 * RES) for _ in range(8 * RES)]
    return {'a': a, 'b': b}, {'b': flat(6, 8, theirs)}, grid


def steps(maps, made, grid):
    """The centre step across each border pair both walkable, no ledge."""
    a, b = maps['a'], maps['b']
    return [abs(terrain.sample(RES, grid, *ca) - terrain.sample(RES, made['b']['grid'], *cb))
            for ca, cb, both in world_fit.shared_edge(a, b, a['connections'][0]) if both]


def test_one_pass_leaves_a_step_over_the_limit_and_settle_borders_closes_it():
    maps, made, grid = strips()
    one = [row[:] for row in grid]
    imp.soften_edges(maps['a'], one, RES, maps, made, log=QUIET)
    assert max(steps(maps, made, one)) > imp.CENTRE_STEP + 0.05, 'a single pass leaves a step over the limit'
    assert imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)[0] > 0
    assert max(steps(maps, made, grid)) <= imp.CENTRE_STEP + 0.005, steps(maps, made, grid)


def test_viridian_to_route_22_at_the_shipped_levels_ends_within_the_limit():
    """The real two maps (world.json) with their shipped levels: Viridian's border at 3.50, Route 22's own ground at 4.39 (the 1.2.1 rows 16 to 18 stood
    0.89, 0.85 and 0.59 apart); Route 22 is made after Viridian, so it is the one eased."""
    import register_areas
    maps = register_areas.world()
    v, r = maps['viridian'], maps['route22']
    made = {'viridian': flat(len(v['tiles'][0]), len(v['tiles']), 3.5)}
    grid = [[4.39] * (len(r['tiles'][0]) * RES) for _ in range(len(r['tiles']) * RES)]
    c = [c for c in r['connections'] if c['map'] == 'viridian'][0]
    imp.settle_borders(r, grid, RES, maps, made, log=QUIET)
    worst = max(abs(terrain.sample(RES, grid, *ca) - terrain.sample(RES, made['viridian']['grid'], *cb))
                for ca, cb, both in world_fit.shared_edge(r, v, c) if both and r['tiles'][ca[1]][ca[0]] != 'L' and v['tiles'][cb[1]][cb[0]] != 'L')
    assert worst <= imp.CENTRE_STEP + 0.005, worst


def test_a_ledge_a_neighbour_not_made_and_a_drop_of_the_ground_itself_are_left_alone():
    maps, made, grid = strips(rows_a=['L.....'] * 8)
    before = [row[:] for row in grid]
    assert imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)[0] == 0 and grid == before      # a ledge: no seam to ease
    maps, made, grid = strips()
    before = [row[:] for row in grid]
    assert imp.settle_borders(maps['a'], grid, RES, maps, {}, log=QUIET)[0] == 0 and grid == before      # R1: a neighbour not made is never read
    maps, made, grid = strips(theirs=3.5 + 8.5)      # Route 24 to Route 25: a drop of 8.5 is the ground itself, not a seam to fit
    before = [row[:] for row in grid]
    assert imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)[0] == 0 and grid == before


def test_a_step_under_what_one_sees_is_left_alone_and_one_over_it_is_levelled():
    # route-seams-height-steps (decided 12-21; was "a step within the limit is left alone": the 0.25 was the walk's pop, no other reason stood in the
    # decisions, and 0.07 to 0.17 at a border one walks is seen). Under SEAM_VISIBLE (0.05) it is the blend's rounding and stays.
    maps, made, grid = strips(theirs=3.5 + 0.04)
    before = [row[:] for row in grid]
    assert imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)[0] == 0 and grid == before
    maps, made, grid = strips(theirs=3.5 + 0.2)
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    assert max(steps(maps, made, grid)) <= 0.01


def test_the_levelling_after_it_keeps_the_border_and_leaves_no_riser():
    maps, made, grid = strips()
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    imp.level_walkable(maps['a'], grid, RES, log=QUIET)
    assert max(steps(maps, made, grid)) <= imp.CENTRE_STEP + 0.005
    assert not imp.riser_pairs(maps['a'], grid, RES)


def cell_height(grid, x, z):
    return terrain.sample(RES, grid, x, z)


def test_a_ledge_or_water_cell_inside_the_band_keeps_its_ground_and_the_walkable_border_still_closes():
    """The easing never moves a ledge, stairs or water cell in the three-cell band (their levels were set by their own rules)."""
    rows = ['......'] * 8
    rows[3] = '.L....'       # a ledge cell one in from the border
    rows[5] = '..W...'       # a water cell two in
    maps, made, grid = strips(rows_a=rows)
    before = [r[:] for r in grid]
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    for (cx, cz) in ((1, 3), (2, 5)):
        for j in range(cz * RES, (cz + 1) * RES):
            for i in range(cx * RES, (cx + 1) * RES):
                assert grid[j][i] == before[j][i], ((cx, cz), i, j)
    walk = [(0, z) for z in (0, 1, 2, 4, 6, 7)]
    assert all(abs(cell_height(grid, x, z) - 4.39) <= imp.CENTRE_STEP + 0.01 for x, z in walk)


def test_the_easing_reaches_three_cells_in_and_its_slope_stays_under_the_walks_limit():
    maps, made, grid = strips(theirs=3.5 + 1.0)      # the largest step the rule takes: 1.0
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    imp.level_walkable(maps['a'], grid, RES, log=QUIET)
    for z in range(8):
        row = [cell_height(grid, x, z) for x in range(6)]
        assert all(abs(a - b) <= 0.3 + 1e-6 for a, b in zip(row, row[1:])), row      # the walk's pop limit
        assert abs(row[5] - 3.5) < 0.02, row      # three cells in the ground is the map's own again (the far side of a 6-wide map)
        assert abs(row[4] - 3.5) < 0.07, row      # SEAM_LEVEL: a step of 1.0 is eased all the way, not to 0.25, so level_walkable carries 0.06 of it one cell further


def test_a_pair_still_over_the_limit_is_named_never_left_silent():
    """A narrow map (3 wide) with a high neighbour on its left and a low one on its right: the two easings meet in the same cells."""
    a = rows_map('a', ['...'] * 6, [dict(direction='left', map='b', offset=0), dict(direction='right', map='c', offset=0)])
    b = rows_map('b', ['...'] * 6, [dict(direction='right', map='a', offset=0)])
    c = rows_map('c', ['...'] * 6, [dict(direction='left', map='a', offset=0)])
    maps = {'a': a, 'b': b, 'c': c}
    made = {'b': flat(3, 6, 4.5), 'c': flat(3, 6, 2.5)}
    grid = [[3.5] * (3 * RES) for _ in range(6 * RES)]
    lines = []
    moved, left = imp.settle_borders(a, grid, RES, maps, made, log=lines.append)
    remaining = imp.borders_left(a, grid, RES, maps, made)
    assert left == remaining
    for other, cell, step in remaining:
        assert any(f'border step left: a {list(cell)} to {other}' in l for l in lines), (lines, remaining)
    if not remaining:
        assert not any('border step left' in l for l in lines)


def test_a_row_over_the_largest_step_between_two_eased_rows_is_not_moved():
    """Rows at steps 0.9 / 1.05 / 0.9: the 1.05 row is a drop of the ground itself; the interpolation between its two eased neighbours does not move it."""
    maps, made, grid = strips()
    made['b']['grid'] = [[3.5 + 0.9] * (6 * RES) for _ in range(8 * RES)]
    for j in range(3 * RES, 4 * RES):
        made['b']['grid'][j] = [3.5 + 1.05] * (6 * RES)
    before = [r[:] for r in grid]
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    mid = 3
    for j in range(mid * RES + 1, (mid + 1) * RES - 1):
        assert grid[j][0:RES] == before[j][0:RES], j      # the row of the 1.05 step: unchanged at the border's samples
    assert abs(cell_height(grid, 0, 2) - 4.4) < 0.3      # the neighbours were eased


def test_a_border_the_rule_moved_goes_on_to_level_instead_of_stopping_at_the_walks_limit():
    """Six pairs of the 1.3.0 line stood at 0.249 to 0.251: the rule stopped at the limit (0.25). The borders it moved end level (under SEAM_LEVEL, a rounding)."""
    for theirs in (3.5 + 0.89, 3.5 + 0.4, 3.5 - 0.6):
        maps, made, grid = strips(theirs=theirs)
        imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
        assert max(steps(maps, made, grid)) <= 0.01, (theirs, steps(maps, made, grid))


def test_what_holds_the_ground_still_holds_it_while_the_border_is_levelled():
    """A ledge cell in the band is never moved; a border under SEAM_VISIBLE is rounding and is left; a drop over SEAM_EASE_MAX is left."""
    rows = ['......'] * 8
    rows[3] = '.L....'
    maps, made, grid = strips(rows_a=rows, theirs=3.5 + 0.6)
    ledge_before = [grid[j][i] for j in range(3 * RES, 4 * RES) for i in range(RES, 2 * RES)]
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    assert [grid[j][i] for j in range(3 * RES, 4 * RES) for i in range(RES, 2 * RES)] == ledge_before
    assert max(steps(maps, made, grid)) <= 0.01
    maps, made, grid = strips(theirs=3.5 + 0.04)
    before = [row[:] for row in grid]
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    assert grid == before, 'a step under what one sees is the blend\'s rounding, not this rule (route-seams-height-steps)'
