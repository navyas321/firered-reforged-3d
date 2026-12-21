"""A made rock's faces under a placed building's own plan are cut away (Cape Brink: the rock of cell (11, 14) held the house's roof corner), by the importer's fine grid
(world_fit.SUB to a cell), so the open corner of an L-shaped house keeps its rock. Made-up faces, no game file."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fence_run
import world_fit
from test_cut_over_cells import read_tris
from test_over_neighbour import glb

ROCK = 'sevii_cliff_1'
IS_ROCK = lambda own: own.startswith('sevii_') and not own.startswith('sevii_floor')
ROOF = 'bldg_roof'


def tris(path):
    return [t for t in read_tris(path) if t[0] != t[1]]


def plan_of(roof_tris):
    """The plan world_fit.building_plan gives for roof triangles of a building material."""
    import scenery_kinds
    mat = next(m for m in ('roof01_area04', 'bldg_roof', 'wall01_01_area04') if scenery_kinds.kind(m) == 'building')
    return world_fit.building_plan([('n', mat, t) for t in roof_tris])


def quad(x0, x1, z0, z1, y):
    return [((x0, y, z0), (x1, y, z0), (x1, y, z1)), ((x0, y, z0), (x1, y, z1), (x0, y, z1))]


def over(v, marked):
    sub = world_fit.SUB
    return (int((v[0] + 0.5) * sub // 1), int((v[2] + 0.5) * sub // 1)) in marked


def test_a_rock_under_a_roof_corner_is_cut_where_the_roof_lies_and_stays_elsewhere():
    # the rock top of cell (11, 14) (x 10.5..11.5, z 13.5..14.5); a roof whose corner reaches 0.25 into it (x from 10.75, z from 14.25)
    roof = quad(10.75, 12.0, 14.25, 15.5, 2.0)
    marked = plan_of(roof)
    path = glb(ROCK, quad(10.5, 11.5, 13.5, 14.5, 2.5))
    n = fence_run.cut_samples(path, marked, IS_ROCK)
    got = tris(path)
    assert n and got
    cx = lambda t: (sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3)
    assert not any(10.75 + 1e-6 < cx(t)[0] and 14.25 + 1e-6 < cx(t)[1] for t in got), 'what is left has nothing in the roof corner'
    assert any(cx(t)[0] < 10.75 for t in got) and any(cx(t)[1] < 14.25 for t in got), 'and the rest of the cell stays'


def test_an_l_shaped_building_over_a_rock_slab_keeps_the_slab_in_its_open_corner():
    # an L: its plan is x 0..4, z 0..1 and x 0..1, z 0..4; its open corner is x 1..4, z 1..4. A rock slab 4 x 4 lies under it all.
    # (the building's floor is part of its plan since the cut is limited by height: inside the walls the lowest is the floor, so all the rock above it goes)
    roof = quad(0.0, 4.0, 0.0, 1.0, 2.0) + quad(0.0, 1.0, 1.0, 4.0, 2.0) + quad(0.0, 4.0, 0.0, 1.0, 0.0) + quad(0.0, 1.0, 1.0, 4.0, 0.0)
    marked = plan_of(roof)
    path = glb(ROCK, quad(0.0, 4.0, 0.0, 4.0, 0.5))
    fence_run.cut_samples(path, marked, IS_ROCK)
    got = tris(path)
    area = lambda t: abs((t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2])) / 2
    left = sum(area(t) for t in got)
    assert abs(left - 9.0) < 0.3, f'the slab keeps the open corner (3 x 3 = 9 of 16), got {left}'
    assert all(min(v[0] for v in t) >= 1.0 - 0.3 or min(v[2] for v in t) >= 1.0 - 0.3 for t in got)
    assert any(v[0] > 3.5 and v[2] > 3.5 for t in got for v in t), 'the far corner of the open part is still there'


def test_a_rock_that_no_building_lies_over_stays_whole():
    roof = quad(10.75, 12.0, 14.25, 15.5, 2.0)
    path = glb(ROCK, quad(10.5, 11.5, 12.0, 14.25, 2.5))      # ends where the roof begins
    before = tris(path)
    assert fence_run.cut_samples(path, plan_of(roof), IS_ROCK) == 0
    assert tris(path) == before


def test_rock_under_an_eave_stays_up_to_the_eaves_underside_and_is_cut_above_it():
    # Cape Brink: a roof's eave (underside 1.57, top 2.0) over rock that reaches 2.45; the wall stands further in (z from 14.5). Over the eave the rock keeps standing under the roof.
    eave = quad(10.5, 11.5, 13.5, 14.5, 1.57) + quad(10.5, 11.5, 13.5, 14.5, 2.0)
    marked = plan_of(eave)
    assert all(abs(y - 1.57) < 1e-9 for y in marked.values()), 'the plan holds the eave\'s underside as the lowest point'
    top = quad(10.5, 11.5, 13.5, 14.5, 2.45)
    face = [((10.6, 0.0, 14.0), (11.4, 0.0, 14.0), (11.4, 2.45, 14.0)), ((10.6, 0.0, 14.0), (11.4, 2.45, 14.0), (10.6, 2.45, 14.0))]      # a cliff's face: one tall quad
    path = glb(ROCK, top + face)
    assert fence_run.cut_samples(path, marked, IS_ROCK) > 0
    got = tris(path)
    ys = [v[1] for t in got for v in t]
    assert ys and max(ys) <= 1.57 + 1e-6, 'nothing of the rock stands above the eave\'s underside'
    assert any(abs(v[1] - 1.57) < 1e-6 for t in got for v in t), 'the face is clipped at that height, not dropped whole'
    assert any(v[1] == 0.0 for t in got for v in t)


def test_rock_inside_the_walls_is_cut_whole_down_to_the_floor():
    # a floor at 0.0, walls, a roof at 2.0: the lowest over every sample inside is the floor, so all the rock above it goes
    roof = quad(0.0, 3.0, 0.0, 3.0, 2.0) + quad(0.0, 3.0, 0.0, 3.0, 0.0)
    marked = plan_of(roof)
    path = glb(ROCK, quad(0.5, 2.5, 0.5, 2.5, 1.0) + [((1.0, 0.0, 1.0), (2.0, 0.0, 1.0), (2.0, 1.5, 1.0))])
    fence_run.cut_samples(path, marked, IS_ROCK)
    assert not tris(path), 'nothing of the rock is left inside the building'


def test_a_wall_adds_its_foot_to_the_plan():
    import scenery_kinds
    mat = next(m for m in ('wall01_01_area04', 'bldg_roof', 'roof01_area04') if scenery_kinds.kind(m) == 'building')
    wall = ((1.0, 0.2, 1.0), (2.0, 0.2, 1.0), (2.0, 2.5, 1.0))
    plan = world_fit.building_plan([('n', mat, wall)])
    assert plan and set(plan.values()) == {0.2}
