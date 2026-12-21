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
    assert imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET) > 0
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
    assert imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET) == 0 and grid == before      # a ledge: no seam to ease
    maps, made, grid = strips()
    before = [row[:] for row in grid]
    assert imp.settle_borders(maps['a'], grid, RES, maps, {}, log=QUIET) == 0 and grid == before      # R1: a neighbour not made is never read
    maps, made, grid = strips(theirs=3.5 + 8.5)      # Route 24 to Route 25: a drop of 8.5 is the ground itself, not a seam to fit
    before = [row[:] for row in grid]
    assert imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET) == 0 and grid == before


def test_a_step_already_within_the_limit_is_left_alone():
    maps, made, grid = strips(theirs=3.5 + 0.2)
    before = [row[:] for row in grid]
    assert imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET) == 0 and grid == before


def test_the_levelling_after_it_keeps_the_border_and_leaves_no_riser():
    maps, made, grid = strips()
    imp.settle_borders(maps['a'], grid, RES, maps, made, log=QUIET)
    imp.level_walkable(maps['a'], grid, RES, log=QUIET)
    assert max(steps(maps, made, grid)) <= imp.CENTRE_STEP + 0.005
    assert not imp.riser_pairs(maps['a'], grid, RES)
