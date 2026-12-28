"""A rock cell a walk touches does not lie level with that walk unless its own drop shows it: FireRed draws a rim one cell thick as cliff
(four_island (6,6), (6,9)), and flat at the walk's height it read as open ground (BUG-5e1a7bd7)."""
import made_ground
import make_zone
from test_ledge_foot_rock import Pieces
from test_made_ground import a_fall_beside_a_lawn, rock_zone

# the rock column's far end walks higher, so that the patch is no lid of its own (rock_field stands such a one already)
RIM = dict(zone='z', kind='route', cells=['.##'] * 3 + ['.#.'], walls=[' rt'] * 3 + [' r '], floor=['s  '] * 3 + ['s s'], floor_kinds={'s': 'sand'},
           heights=[[31] * 3] * 3 + [[31, 31, 181]])


def test_a_ridge_one_cell_wide_between_two_walks_stands_as_rock_on_both_sides():
    heights = [[31] * 3, [131] * 3, [181] * 3]
    zone = dict(kind='route', cells=['.#.'] * 3, walls=[' r '] * 3, floor=['g g'] * 3, floor_kinds={'g': 'grass'}, heights=heights)
    _, faces = made_ground.rock_field(dict(zone))
    assert faces[1, 0] == (0.81, 'rock') and faces[1, 1][0] == 1.31 and faces[1, 2][0] == 1.81, faces
    sides = [s for s in made_ground.sides(zone, {'r': 1.0}) if s['cell'] == (1, 0) and s['turn'] in (90, 270)]
    assert {s['line'] for s in sides} == {1.0, 2.0} and all(s['rock'] and s['lean'] >= 0.2 for s in sides), sides


def test_a_rim_one_cell_wide_at_a_top_s_edge_stands():
    _, faces = made_ground.rock_field(dict(RIM))
    assert faces[1, 0] == faces[1, 1] == (0.81, 'rock'), faces


def test_a_rim_that_its_own_drop_shows_stays():
    water = dict(rock_zone(['.#~'], [[181, 181, 0]]))
    lower = rock_zone(['.#.'], [[181, 181, 81]])
    assert made_ground.rock_field(water)[1][1, 0][0] == 1.81
    assert made_ground.rock_field(lower)[1][1, 0][0] == 1.81
    assert {f[0] for f in made_ground.rock_field(a_fall_beside_a_lawn())[1].values()} == {1.81}


def test_a_band_to_the_sea_is_no_rim():
    _, faces = made_ground.rock_field(rock_zone(['.####~'], [[131] * 5 + [0]]))
    assert [faces[x, 0] for x in (1, 2, 3, 4)] == [(1.31, 'grass')] * 4, faces


def test_a_standing_rim_takes_no_loose_rock():
    made, _ = make_zone.made_blocked([dict(cell=[1, 1], what='wall')], dict(RIM), Pieces(), lambda line: None)
    assert [p['model'] for p in made] == []
