"""2.0.0, the world's reader: zones, their grids' places, joins and doors (world/zones.py, world/source.py), on made-up files."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from world import madeup, source, zones  # noqa: E402


def test_a_zone_reaches_every_cell_its_box_reaches_into():
    assert zones.frame((1000.0, -4000.0, 3100.0, 0.0)) == ([10, -40], 21, 40)
    assert zones.frame((-80.0, -150.0, 1270.0, 908.0)) == ([-1, -2], 14, 12)
    assert zones.frame((999.9999, 0.0001, 2000.0001, 500.0)) == ([10, 0], 10, 5), 'a hair over a line is on it'


def area(x, z, w, h, name='a'):
    return dict(area=name, origin=[x, z], width=w, height=h)


def test_two_zones_of_an_area_that_share_an_edge_are_joined_both_ways():
    out = zones.joins({'town': area(10, 0, 21, 22), 'road': area(12, -40, 19, 40), 'far': area(31, -40, 5, 5), 'room': area(10, -40, 21, 40, 'b')})
    assert out['town'] == [dict(to='road', side='north', offset=[2, -40])]
    assert out['road'] == [dict(to='town', side='south', offset=[-2, 40]), dict(to='far', side='east', offset=[19, 0])]
    assert out['room'] == [], 'another area'


def test_grids_that_overlap_stop_the_run():
    with pytest.raises(zones.WorldError, match='overlap'):
        zones.joins({'a': area(0, 0, 4, 4), 'b': area(3, 3, 4, 4)})


def on(rows):
    return lambda x, z: 0 <= z < len(rows) and 0 <= x < len(rows[z]) and rows[z][x] == '.'


HOUSE = ['#####',       # a house front over open ground
         '#####',
         '.....']


def test_a_trigger_on_a_house_front_is_walked_into_from_below():
    assert zones.door_cells([2.5, 1.9], [1.0, 0.5], on(HOUSE)) == ([[2, 2]], 'north')


def test_a_mat_past_the_floors_edge_is_walked_out_of_southward_two_cells_wide():
    room = ['.....'] * 3 + ['     ']
    assert zones.door_cells([2.0, 3.0], [1.0, 0.5], on(room)) == ([[1, 2], [2, 2]], 'south')


def test_a_trigger_wholly_on_walked_ground_is_stepped_on():
    assert zones.door_cells([2.0, 0.4], [1.0, 0.5], on(['.....'] * 2)) == ([[1, 0], [2, 0]], None)


def test_a_side_door_is_thin_in_x():
    assert zones.door_cells([4.9, 1.5], [0.5, 1.0], on(['....#'] * 3)) == ([[3, 1]], 'east')


def test_a_trigger_with_no_walked_cell_near_is_none():
    assert zones.door_cells([2.0, 2.0], [1.0, 0.5], on(['#####'] * 5)) is None


def test_facing_is_from_south_turning_east():
    assert [zones.facing(d) for d in (0, 90, 180, 270, -90, 359)] == ['south', 'east', 'north', 'west', 'west', 'south']


def test_an_arrival_on_a_blocked_cell_goes_to_the_walked_cell_beside_it():
    assert zones.nearest_walked([2, 1], on(HOUSE)) == [2, 2]
    assert zones.nearest_walked([2, 2], on(HOUSE)) == [2, 2]
    assert zones.nearest_walked([2, 0], on(HOUSE), reach=1) is None


def made(tmp_path):
    town = dict(folder='area01', box=(1000, 0, 1500, 300), lists={4: [madeup.warp(1250, 190, 'house', (200, 250), face=180)]})
    road = dict(folder='area01', box=(1000, -400, 1500, 0))
    house = dict(folder='h01', room=True, box=(0, 0, 500, 400),
                 lists={4: [madeup.warp(200, 300, 'town', (1250, 250)), madeup.warp(0, 0, 'nowhere_made', (0, 0))]})
    return madeup.romfs(str(tmp_path), {'town': town, 'road': road, 'house': house})


def test_made_up_files_are_read_to_zones_their_join_and_their_doors(tmp_path):
    root = made(tmp_path)
    frames, where = {}, {}
    for name in ('town', 'road', 'house'):
        folder, where[name] = source.locate(root, name)
        origin, w, h = zones.frame(source.box(root, name, folder))
        frames[name] = dict(area=folder, origin=origin, width=w, height=h)
    assert where['town'] == {'pack': 'area01/town_00'} and where['house'] == {'room': 'h01/house_00'}
    assert zones.joins(frames)['town'] == [dict(to='road', side='north', offset=[0, -4])]
    warps = source.warps(root)
    assert warps['town'] == [dict(at=(1250.0, 190.0), yaw=0.0, size=(100.0, 50.0), to='house', arrive=(200.0, 250.0), face=180.0)]
    assert warps['road'] == [] and len(warps['house']) == 2
    grids = {'town': ['#####', '#####', '.....'], 'house': ['.....'] * 3 + ['     ']}
    origins = {k: frames[k]['origin'] for k in frames}
    walked = lambda zone, x, z: on(grids[zone])(x, z)  # noqa: E731
    assert zones.doors('town', warps, origins, walked) == [
        {'id': 'town:door:0', 'cells': [[2, 2]], 'dir': 'north', 'to': 'house', 'arrive': [2, 2], 'face': 'north'}]
    assert zones.doors('house', warps, origins, walked) == [
        {'id': 'house:door:0', 'cells': [[1, 2], [2, 2]], 'dir': 'south', 'to': 'town', 'arrive': [2, 2], 'face': 'south'}], \
        'the warp to a zone that is not made is left out'


def test_a_zone_with_no_box_in_the_files_is_named(tmp_path):
    with pytest.raises(zones.WorldError, match='elsewhere: 0 zone boxes'):
        source.locate(made(tmp_path), 'elsewhere')


def test_the_side_one_comes_from_is_where_the_way_back_sets_one_down():
    # a trigger deeper than wide on a house front: its shape says east or west, the way back says from the south
    assert zones.door_cells([2.4, 1.95], [0.5, 0.8], on(HOUSE), front=(-0.4, 0.95)) == ([[2, 2]], 'north')
    # stairs: walked cells under the trigger, come to from the west
    assert zones.door_cells([4.5, 1.5], [0.5, 0.8], on(['.....'] * 3), front=(-2.0, 0.0)) == ([[4, 1]], None)
    assert zones.door_cells([5.0, 1.5], [0.8, 0.5], on(['.....'] * 3), front=(-2.0, 0.0)) == ([[4, 1]], 'east')


def test_the_way_back_is_the_warp_of_the_other_zone_that_leads_here_nearest_to_where_one_arrives():
    def w(at, to, arrive):
        return dict(at=at, size=(50.0, 80.0), yaw=0.0, to=to, arrive=arrive, face=0.0)

    warps = {'town': [w((240.0, 195.0), 'house', (100.0, 150.0))],
             'house': [w((900.0, 900.0), 'town', (40.0, 40.0)), w((100.0, 190.0), 'town', (200.0, 290.0)), w((100.0, 150.0), 'else', (0.0, 0.0))]}
    assert zones.way_back('town', warps['town'][0], warps) == warps['house'][1]
    assert zones.way_back('road', warps['town'][0], warps) is None
    walked = lambda zone, x, z: on(HOUSE if zone == 'town' else ['.....'] * 3)(x, z)  # noqa: E731
    assert zones.doors('town', warps, {'town': [0, 0], 'house': [0, 0]}, walked)[0]['dir'] == 'north'
