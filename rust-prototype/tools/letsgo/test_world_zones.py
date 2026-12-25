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
        origin, w, h = zones.frame(source.box(root, name, folder, where[name]))
        frames[name] = dict(area=folder, origin=origin, width=w, height=h)
    assert where['town'] == {'pack': 'area01/town_00'} and where['house'] == {'room': 'h01/house_00'}
    assert zones.joins(frames)['town'] == [dict(to='road', side='north', offset=[0, -4])]
    warps = source.warps(root)
    assert warps['town'] == [dict(at=(1250.0, 190.0), yaw=0.0, size=(100.0, 50.0), to='house', arrive=(200.0, 250.0), face=180.0)]
    assert warps['road'] == [] and len(warps['house']) == 2
    grids = {'town': ['#####', '#####', '.....'], 'house': ['.....'] * 3 + ['     ']}
    origins = {k: frames[k]['origin'] for k in frames}
    walked = lambda zone, x, z: on(grids[zone])(x, z)  # noqa: E731
    assert zones.doors(['town'], warps, origins, walked)['town'] == [
        {'id': 'town:door:0', 'cells': [[2, 2]], 'dir': 'north', 'to': 'house', 'arrive': [2, 2], 'face': 'north'}]
    assert zones.doors(['house'], warps, origins, walked)['house'] == [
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
    assert zones.doors(['town'], warps, {'town': [0, 0], 'house': [0, 0]}, walked)['town'][0]['dir'] == 'north'


def block(x, z, w, h):
    return {(i, j) for i in range(x, x + w) for j in range(z, z + h)}


def test_where_two_boxes_overlap_a_cell_is_in_the_zone_that_has_floor_on_it():
    frames = {'west': area(0, 0, 10, 8), 'east': area(8, 0, 10, 8)}
    given = zones.own(frames, {'west': block(0, 0, 10, 8), 'east': block(10, 0, 8, 8)})
    assert given == {'west': set(), 'east': set()}, 'nothing has floor twice'
    assert zones.joins(frames)['west'] == [dict(to='east', side='east', offset=[8, 0])]


def test_a_cell_with_floor_in_both_is_in_the_one_it_lies_deeper_in():
    frames = {'west': area(0, 0, 10, 8), 'east': area(8, 0, 10, 8)}
    given = zones.own(frames, {'west': block(0, 0, 10, 8), 'east': block(8, 0, 10, 8)})
    assert given['west'] == {(9, z) for z in range(8)} and given['east'] == {(8, z) for z in range(8)}
    rooms = {k: dict(v, joins=False) for k, v in frames.items()}
    assert zones.own(rooms, {'west': block(0, 0, 10, 8), 'east': block(8, 0, 10, 8)}) == {'west': set(), 'east': set()}


def test_a_warp_that_names_a_neighbour_of_the_zone_it_arrives_in_leads_to_that_zone():
    boxes = {'a': area(0, 0, 4, 4), 'b': area(4, 0, 4, 4), 'r': area(0, 0, 4, 4, 'h')}
    warp = dict(to='a', arrive=(550.0, 150.0))
    assert zones.arrived(warp, boxes) == 'b'
    assert zones.arrived(dict(to='a', arrive=(150.0, 150.0)), boxes) == 'a'
    rooms = {'g1': dict(area(0, 0, 4, 4, 'g'), joins=False), 'g2': dict(area(20, 0, 4, 4, 'g'), joins=False)}
    assert zones.arrived(dict(to='g1', arrive=(2150.0, 150.0)), rooms) == 'g2', 'rooms of one folder lie in one frame'
    assert zones.door_cells([2.5, 2.0], [1.0, 0.0], on(HOUSE)) == ([[2, 2]], None), 'a trigger with no depth'


def test_a_trigger_whose_middle_cell_is_a_wall_takes_the_walked_cell_it_reaches_into():
    assert zones.door_cells([2.3, 0.5], [1.0, 0.5], on(['...#..'] * 2)) is not None
    assert zones.door_cells([3.3, 0.5], [1.0, 0.5], on(['...#..'] * 2)) == ([[2, 0]], None)


def test_a_door_that_stands_past_its_own_zones_box_is_made_in_the_zone_that_holds_it():
    boxes = {'gate': area(0, 0, 4, 4, 'a'), 'road': area(4, 0, 4, 4, 'a'), 'room': area(0, 0, 4, 4, 'h')}
    warps = {'gate': [dict(at=(550.0, 190.0), size=(100.0, 50.0), yaw=0.0, to='room', arrive=(150.0, 150.0), face=0.0)]}
    grids = {'gate': ['....'] * 4, 'road': ['####', '####', '....', '....'], 'room': ['....'] * 4}
    origins = {k: v['origin'] for k, v in boxes.items()}
    out = zones.doors(['gate', 'road', 'room'], warps, origins, lambda n, x, z: on(grids[n])(x, z), boxes)
    assert out['gate'] == [] and out['road'][0]['id'] == 'gate:door:0' and out['road'][0]['cells'] == [[1, 2]]


def test_a_way_that_lies_in_the_water_is_still_a_way():
    warps = {'cave': [dict(at=(150.0, 120.0), size=(100.0, 50.0), yaw=0.0, to='below', arrive=(150.0, 150.0), face=0.0)]}
    frames = {'cave': [0, 0], 'below': [0, 0]}
    dry = lambda n, x, z: False  # noqa: E731
    wet = lambda n, x, z: 0 <= x < 3 and 0 <= z < 3  # noqa: E731
    with pytest.raises(zones.WorldError):
        zones.doors(['cave'], warps, frames, dry)
    way = zones.doors(['cave'], warps, frames, dry, surfed=wet)['cave'][0]
    assert way['cells'] == [[1, 0], [1, 1]] and way['dir'] is None and way['arrive'] == [1, 1]


def test_vermilion_s_dock_is_under_the_open_sky_though_let_s_go_numbers_it_as_a_room():
    from world.read import light_keys
    sets = {name: dict(directed=[dict(toward=[0, -1, 0])], shadow=dict(toward=[0, -1, 0])) for name in ('default', 'room', 'dungeon')}
    assert light_keys('room', sets, 't006r0301')['light'] == 'default'      # the ship lay under a black sky by day
    assert light_keys('room', sets, 't006r0302')['light'] == 'room' and light_keys('room', sets)['light'] == 'room'


HINGED = ['############', '############', '............']      # a house front over open ground


def test_a_door_whose_box_stands_at_the_leafs_hinge_is_the_cell_one_is_set_down_before():
    """Pewter (9,31): Let's Go's box of a one-leaf door stands at the hinge, on the line between two cells; the doorway is the cell to its west,
    where the way back sets one down. RED walked into the wall beside the door."""
    assert zones.door_cells([9.1, 1.5], [0.5, 0.5], on(HINGED), front=(-0.6, 1.0)) == ([[8, 2]], 'north')
    assert zones.door_cells([7.0, 1.5], [0.5, 0.5], on(HINGED), front=(0.0, 1.0)) == ([[7, 2]], 'north'), 'a way back set down on the line moves nothing'


def test_a_hinge_box_that_touches_a_cells_middle_by_its_edge_still_takes_the_doorway_beside_it():
    """Cerulean, Vermilion, the hotel: a box a quarter into its cell held that cell by its edge, while the way back sets one down half a cell west."""
    assert zones.door_cells([9.25, 1.5], [0.5, 0.5], on(HINGED), front=(-0.5, 1.0)) == ([[8, 2]], 'north')
    assert zones.door_cells([9.25, 1.5], [0.5, 0.5], on(HINGED), front=(-0.1, 1.0)) == ([[9, 2]], 'north'), 'a two-leaf door is set down in line'


def test_a_door_into_a_wing_with_no_way_out_of_its_own_takes_the_way_back_of_the_room_one_arrives_in():
    """Pewter's museum, the side door: it names a zone that has no warp at all, and sets one down in the hall's grid. RED entered beside the door."""
    boxes = {'town': area(0, 0, 12, 3, 't'), 'hall': area(0, 0, 12, 12, 'h'), 'wing': area(20, 0, 4, 4, 'h')}
    warps = {'town': [dict(at=(910.0, 150.0), size=(50.0, 50.0), yaw=180.0, to='wing', arrive=(350.0, 350.0), face=0.0)],
             'hall': [dict(at=(350.0, 450.0), size=(50.0, 50.0), yaw=0.0, to='town', arrive=(850.0, 250.0), face=0.0)]}
    origins = {name: box['origin'] for name, box in boxes.items()}
    walked = lambda name, x, z: on(HINGED)(x, z) if name == 'town' else True
    out = zones.doors(['town', 'hall', 'wing'], warps, origins, walked, boxes)
    assert out['town'][0]['cells'] == [[8, 2]]


def test_a_drawn_door_that_stands_on_the_line_between_two_cells_is_walked_into_from_both():
    """A Mart's door leaf stands on a cell line (town002's shop: 36.0) and one of the two cells was the way in: the doorway seen lay half a cell
    beside the cell one walked into."""
    town = ['##########', '..........']
    front = (0.0, 0.6)
    assert zones.door_cells([5.0, 0.9], [0.5, 0.55], on(town), front=front, drawn=True) == ([[4, 1], [5, 1]], 'north')
    assert zones.door_cells([5.0, 0.9], [0.5, 0.55], on(['##########', '.....#....']), front=front, drawn=True) == ([[4, 1]], 'north'), 'a wall stays'
    assert zones.door_cells([5.5, 0.9], [0.5, 0.55], on(town), front=front, drawn=True) == ([[5, 1]], 'north'), 'a door in a cell is that cell'
    assert len(zones.door_cells([5.0, 0.9], [0.5, 0.55], on(town), front=front)[0]) == 1, 'a way with no door drawn is as it was'
    # a box at the leaf's hinge: the leaf's middle is where the way back sets one down
    assert zones.door_cells([5.37, 0.9], [0.5, 0.55], on(town), front=(-0.47, 0.6), drawn=True) == ([[4, 1], [5, 1]], 'north')
