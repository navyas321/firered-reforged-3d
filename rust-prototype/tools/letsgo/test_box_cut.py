"""A made rock's faces inside a placed building's box are cut away (Cape Brink: the rock of cell (11, 14) held the house's roof corner). Made-up faces, no game file."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fence_run
from test_cut_over_cells import read_tris
from test_over_neighbour import glb

ROCK = 'sevii_cliff_1'
IS_ROCK = lambda own: own.startswith('sevii_') and not own.startswith('sevii_floor')
BOX = (10.75, 12.0, 14.25, 15.5, 2.57)      # the house's footprint and its top


def tris(path):
    return [t for t in read_tris(path) if t[0] != t[1]]


def inside(v, box=BOX):
    return box[0] + 1e-6 < v[0] < box[1] - 1e-6 and box[2] + 1e-6 < v[2] < box[3] - 1e-6


def test_a_rock_top_and_a_rock_wall_inside_a_building_box_are_cut_away_and_the_rest_stays():
    # the top of cell (11, 14): x 10.5..11.5, z 13.5..14.5 at height 2.5; a cliff face along x at z 14.4 (inside the box's z), x 10.5..11.5
    top = [((10.5, 2.5, 13.5), (11.5, 2.5, 13.5), (11.5, 2.5, 14.5)), ((10.5, 2.5, 13.5), (11.5, 2.5, 14.5), (10.5, 2.5, 14.5))]
    wall = [((10.5, 0.9, 14.4), (11.5, 0.9, 14.4), (11.5, 2.5, 14.4)), ((10.5, 0.9, 14.4), (11.5, 2.5, 14.4), (10.5, 2.5, 14.4))]
    path = glb(ROCK, top + wall)
    n = fence_run.cut_boxes(path, [BOX], IS_ROCK)
    got = tris(path)
    assert n and got
    assert not any(inside(v) for t in got for v in t), 'no corner of what is left lies inside the building'
    assert any(v[2] < 14.25 + 1e-6 for t in got for v in t) and any(abs(v[2] - 13.5) < 1e-6 for t in got for v in t), 'the part outside stays'
    assert all(abs(v[1] - 2.5) < 1e-6 or abs(v[1] - 0.9) < 1e-6 or 0.9 < v[1] < 2.5 for t in got for v in t)
    # what is left of the wall (z 14.4 is inside the box's z range for x 10.75..11.5): only x 10.5..10.75 stays
    wall_left = [t for t in got if all(abs(v[2] - 14.4) < 1e-6 for v in t)]
    assert wall_left and all(v[0] <= 10.75 + 1e-6 for t in wall_left for v in t)


def test_a_rock_whose_box_only_touches_a_building_stays_whole():
    top = [((10.5, 2.5, 13.0), (11.5, 2.5, 13.0), (11.5, 2.5, 14.25)), ((10.5, 2.5, 13.0), (11.5, 2.5, 14.25), (10.5, 2.5, 14.25))]      # ends where the box begins (z 14.25)
    path = glb(ROCK, top)
    before = tris(path)
    assert fence_run.cut_boxes(path, [BOX], IS_ROCK) == 0
    assert tris(path) == before
