"""The cell table of an added place (added_cells.py): FireRed's own cells, made up here, to the zone file's floor, heights and walls."""
import pytest

import json
import os

import added_cells
import arenas
import made_ground
import make_zone

GRASS, SAND, STAIRS, ICE, THIN, LADDER, PIT, DROP_SOUTH = 0x02, 0x21, 0x2A, 0x23, 0x26, 0x61, 0x66, 0x3B


def place(tiles, behaviours, metatiles=None, elevations=None, tilesets=('primary/general', 'secondary/sevii_islands_123')):
    w = len(tiles[0])
    words = [(metatiles or {}).get((i % w, i // w), 1) | ((elevations or {}).get((i % w, i // w), 3) << 12) for i in range(w * len(tiles))]
    return {'id': 'made_up', 'tiles': list(tiles), 'behaviors': [behaviours.get((i % w, i // w), 0) for i in range(w * len(tiles))],
            'cells': words, 'tilesets': list(tilesets)}


def zone(rows, kind='route'):
    return {'zone': 'made_up', 'kind': kind, 'cells': list(rows), 'width': len(rows[0]), 'height': len(rows), 'spots': []}


def kind_of(table, x, z):
    return table['floor_kinds'].get(table['floor'][z][x])


def test_a_stair_that_runs_on_past_a_way_out_lies_and_is_no_rock():
    # FireRed's way up to MOLTRES: rock stairs (0x2A) nobody walks on, north of the arrow warp
    stair = {(1, 0): 0x2A, (1, 1): 0x2A}
    got = added_cells.table(place(['...', '...', '...'], stair), dict(zone(['###', '###', '#.#']), walls=['rrr', 'rrr', 'r r']))
    assert [kind_of(got, 1, z) for z in (0, 1)] == ['stairs', 'stairs']
    assert got['walls'] == ['r r', 'r r', 'r r']


def test_a_sand_behaviour_is_sand_and_a_ledge_drops_one_step():
    # north: grass, tall grass, sand, a ladder; a ledge across, broken by rock stairs; south: ice, thin ice, a pit
    rows = ['.....', 'vv.vv', '.....', '....#', '~~~~~']
    fm = place(['     ', '     ', '     ', '    X', 'WWWWW'],
               {(1, 0): GRASS, (2, 0): SAND, (3, 0): LADDER, (2, 1): STAIRS, **{(x, 1): DROP_SOUTH for x in (0, 1, 3, 4)},
                (0, 2): ICE, (1, 2): THIN, (2, 2): PIT}, metatiles={(3, 2): 692})
    got = added_cells.table(fm, zone(rows))
    assert [kind_of(got, x, 0) for x in range(5)] == ['grass', 'tallgrass', 'sand', 'ladder', 'grass']
    assert [kind_of(got, x, 2) for x in range(5)] == ['ice', 'thin_ice', 'pit', 'plank', 'grass']
    assert kind_of(got, 2, 1) == 'stairs' and got['floor'][3][4] == ' '
    north, south = got['heights'][0][0], got['heights'][2][0]
    assert got['heights'][0] == [north] * 5 and got['heights'][2] == [south] * 5
    assert north - south == 50      # one step
    assert got['heights'][1][2] == (north + south) // 2      # the stairs climb between them
    assert got['heights'][1][0] == north      # a ledge's cell is the high ground's, its drop on its low side
    assert south > 0 and got['heights'][4] == [0] * 5      # land lies one bank over its water
    assert got['heights'][3][4] == south      # a shut cell takes the walked level beside it, never a hole


def test_stairs_with_no_ledge_climb_a_whole_step_and_a_path_stays_a_path():
    rows = ['##.##', '##.##', '##.##']
    fm = place(['XX XX'] * 3, {(2, 1): STAIRS})
    got = added_cells.table(fm, dict(zone(rows, 'cave'), floor=['  f  ', '  f  ', '  p  '], floor_kinds={'f': 'ground', 'p': 'path'}))
    assert [row[2] for row in got['heights']] == [100, 50, 0]
    assert [kind_of(got, 2, z) for z in range(3)] == ['cave', 'stairs', 'path']
    assert got['walls'] == ['rr rr'] * 3
    assert [row[0] for row in got['heights']] == [100, 50, 0]      # rock beside the way takes its level


def test_ledges_that_ask_for_a_level_above_itself_raise_nothing():
    rows = ['...', 'v.^', '...']
    fm = place(['   '] * 3, {(0, 1): DROP_SOUTH, (2, 1): 0x3A}, elevations={(1, 1): 4, **{(x, 2): 5 for x in range(3)}})
    got = added_cells.table(fm, zone(rows))
    assert len(got['heights']) == 3 and 'walls' not in got


def test_a_zone_takes_its_table_and_its_people_stand_on_it():
    fm = place(['  '] * 3, {(0, 1): DROP_SOUTH, (1, 1): DROP_SOUTH})
    born = dict(zone(['..', 'vv', '..']), spots=[{'id': 'made_up:person:0', 'cell': [1, 0], 'at': [1.5, 0.0, 0.5]}])
    got = added_cells.applied(fm, born)
    assert got['heights'] == [[50, 50], [50, 50], [0, 0]] and got['cells'] == born['cells']
    assert got['spots'][0]['at'] == [1.5, 0.5, 0.5] and born['spots'][0]['at'] == [1.5, 0.0, 0.5]


def test_a_ladder_that_only_goes_up_has_no_opening():
    fm = dict(place(['   '], {(0, 0): LADDER, (2, 0): LADDER}), id='made_cave_b1f',
              warps=[dict(at=[0, 0], map='made_cave_1f'), dict(at=[2, 0], map='made_cave_b2f')])
    got = added_cells.table(fm, zone(['...'], 'cave'))
    assert [kind_of(got, x, 0) for x in (0, 2)] == ['ladder_up', 'ladder']


def test_a_shut_cell_takes_the_walked_level_and_a_rock_in_the_sea_the_water_s():
    """One Island: the shut cells nearer the sea than the lawn took the sea's height, one rock mass on two bases."""
    got = added_cells.table(place(['    '], {}), zone(['.##~']))['heights'][0]
    assert got[1] == got[2] == got[0] > got[3], got
    got = added_cells.table(place(['    '], {}), zone(['.~#~']))['heights'][0]
    assert got[2] == got[1] == got[3] < got[0], got


def test_a_waterfall_s_cells_are_falling_water_not_lawn():
    """Cape Brink: FireRed's nine waterfall cells were made as walked grass between the two pools."""
    got = added_cells.table(place(['...', '...', '...'], {(x, 1): 0x13 for x in range(3)}), zone(['~~~', '...', '~~~']))
    assert [kind_of(got, x, 1) for x in range(3)] == ['waterfall'] * 3


def _fall():
    """A pool under high land, a fall of one cell into a lower pool, and a flight of stairs that sets the high land over the low."""
    rows = ['.......', '.~~~.#.', '##.###.', '.~~~.#.', '.......']
    fm = place(['       '] * 5, {(6, 1): STAIRS, (6, 2): STAIRS, (6, 3): STAIRS, (2, 2): 0x13},
               elevations={(x, z): 4 for z in (0, 1) for x in range(7)})
    return added_cells.table(fm, zone(rows))


def test_a_pool_above_a_fall_keeps_its_own_shore_s_level():
    got = _fall()
    high, low = got['heights'][0][0], got['heights'][4][0]
    assert (high, low) == (181, 31)
    assert [got['heights'][1][2], got['heights'][3][2]] == [high - 31, low - 31]


def test_a_fall_runs_from_the_upper_water_to_the_lower():
    got = _fall()
    assert got['heights'][2][2] == (got['heights'][1][2] + got['heights'][3][2]) // 2


def test_firereds_flower_beds_are_named_for_the_maker():
    """Sevii had no flower at all: FireRed's `f` tiles came out as plain lawn (R15)."""
    fm = dict(place(['.f.f', 'XfXX'], {}), tiles=['.f.f', 'XfXX'])
    got = added_cells.table(fm, zone(['....', '#.##']))
    assert got['flowers'] == [[1, 0], [3, 0], [1, 1]]
    assert 'flowers' not in added_cells.table(place(['....'], {}), zone(['....']))


def test_a_puddle_lies_on_sand():
    got = added_cells.table(place(['...'], {(1, 0): 0x16}), zone(['...']))
    assert kind_of(got, 1, 0) == 'sand'


def test_a_rock_in_the_sea_stands_in_the_water_by_itself():
    """Nine coasts: every sea rock stood on a square raft of lawn with a brown edge; its cell was land."""
    got = added_cells.applied(place(['X.W', 'XXW'], {(1, 1): 0x15, (2, 0): 0x15, (2, 1): 0x15}), dict(zone(['#.~', '##~']), walls=['w  ', 'ww ']))
    assert got['searocks'] == [[1, 1]]
    assert got['heights'][1][1] == got['heights'][1][2] < got['heights'][0][1]
    view = __import__('made_water').under_rocks(got)
    assert view['cells'] == ['#.~', '#~~'] and got['cells'] == ['#.~', '##~']


def test_a_hot_springs_floor_is_sunk_so_that_bathers_stand_in_it():
    """Ember Spa: the bathers stood on top of the water with dry shoes."""
    got = added_cells.applied(place(['...'], {(1, 0): 0x28}), dict(zone(['...']), spots=[{'cell': [1, 0], 'at': [1.5, 0, 0.5]}]))
    assert got['bath'] == [[1, 0]] and got['heights'] == [[0, -added_cells.BATH, 0]]
    assert got['spots'][0]['at'][1] == -added_cells.BATH / 100


def test_a_cave_s_mouth_wears_the_ground_that_leads_into_it():
    """Tanoby's gates stand on sand: the door cell has no kind of its own and lay as a square of the route's lawn in each mouth."""
    sand, door = 0x21, 0x60
    got = added_cells.table(place(['...', '...'], {(1, 0): door, (0, 1): sand, (1, 1): sand, (2, 1): sand}), zone(['#.#', '...']))
    assert got['floor_kinds'][got['floor'][0][1]] == 'sand'
    plain = added_cells.table(place(['...', '...'], {(1, 0): door}), zone(['#.#', '...']))
    assert plain['floor_kinds'][plain['floor'][0][1]] == 'grass', 'on lawn it stays lawn'


def test_a_sand_edge_tile_takes_sand_and_never_a_third_ground():
    """Treasure Beach: FireRed's edges between sand and lawn were laid as path, hard brown squares in the grass (BUG-5e1a7bc6)."""
    was = dict(zone(['...']), floor_kinds={'p': 'path'}, floor=['ppp'])
    got = added_cells.table(place(['...'], {}, metatiles={(0, 0): 0x1E5, (1, 0): 0x1E6, (2, 0): 0x1E7}), was)
    assert [got['floor_kinds'][c] for c in got['floor'][0]] == ['sand'] * 3
    road = added_cells.table(place(['...'], {}, metatiles={(0, 0): 0xDC}), was)
    assert road['floor_kinds'][road['floor'][0][0]] == 'path', 'a path stays one'


def test_two_joined_places_meet_level_where_one_walks_across():
    """Cape Brink stood at 0.31 and Two Island's sand at 1.81 across their seam: one walked up a wall that hid him."""
    a = {'cells': ['~~~', '#.#'], 'heights': [[0, 0, 0], [31, 31, 31]], 'joins': [{'to': 'b', 'side': 'south', 'offset': [0, 2]}],
         'spots': [{'cell': [1, 1], 'at': [1.5, 0.31, 1.5]}]}
    b = {'cells': ['#.#', '#.#'], 'heights': [[181] * 3, [81] * 3], 'joins': [{'to': 'a', 'side': 'north', 'offset': [0, -2]}], 'spots': []}
    zones = {'a': a, 'b': b}
    assert added_cells.levelled(zones) == {'a'}
    assert zones['a']['heights'] == [[0, 0, 0], [181, 181, 181]] and zones['a']['spots'][0]['at'] == [1.5, 1.81, 1.5]
    assert zones['b'] == b, 'the higher place is as it was'
    assert added_cells.levelled(zones) == set()
    pool = {'cells': ['#####', '#~..#', '#####'], 'heights': [[31] * 5, [31, 0, 31, 31, 31], [31] * 5], 'joins': [{'to': 'c', 'side': 'east', 'offset': [5, 0]}], 'spots': []}
    pool['cells'][1] = '#~...'
    high = {'cells': ['###', '..#', '###'], 'heights': [[81] * 3] * 3, 'joins': [], 'spots': []}
    zones = {'p': pool, 'c': high}
    assert added_cells.levelled(zones) == {'p'} and zones['p']['heights'][1] == [81, 50, 81, 81, 81], 'a pool goes up with its land'


def test_a_rock_in_the_sea_stays_at_the_water_s_level_when_its_shore_is_lifted():
    """BUG-5e1a7c4f: Green Path's great sea rock touches the cliff on land; the seam's lift took it up with the land, and a square of lawn
    stood out of the water under it."""
    a = {'cells': ['~~~~~', '~##~~', '~~#..'], 'heights': [[0] * 5, [0, 0, 0, 0, 0], [0, 0, 81, 31, 31]],
         'joins': [{'to': 'b', 'side': 'east', 'offset': [5, 0]}], 'spots': []}
    a['heights'][2][2] = 81      # the cliff at the shore
    b = {'cells': ['..', '..', '..'], 'heights': [[81, 81]] * 3, 'joins': [], 'spots': []}
    zones = {'a': a, 'b': b}
    assert added_cells.levelled(zones) == {'a'}
    assert zones['a']['heights'][1][1:3] == [0, 0], 'both rocks of the block stand in the water'
    assert zones['a']['heights'][2][2:] == [131, 81, 81], 'the cliff and the walked land are lifted'


def test_a_shut_pool_lies_at_one_height_a_bank_under_its_lowest_walk(monkeypatch):
    """A pool's cells are shut, so each took the highest walk beside it, as rock does: one pool at two heights, level with its floor."""
    monkeypatch.setattr(added_cells, '_walked_heights', lambda *a: {(0, 0): 100, (3, 0): 50})
    got = added_cells.table(place(['    '], {}), dict(zone(['.##.']), pools=[[1, 0], [2, 0]]))
    assert got['heights'][0][1:3] == [50 - added_cells.BANK] * 2


def test_a_pond_walked_through_is_a_hollow_with_its_water_under_the_lawn():
    """Four Island: FireRed's small ponds (MB_PUDDLE) lay as flat panes on the lawn (BUG-5e1a7bba)."""
    got = added_cells.applied(place(['...'], {(1, 0): 0x16}), dict(zone(['...']), spots=[{'cell': [1, 0], 'at': [1.5, 0, 0.5]}]))
    # BUG-5e1a7bc1: a pond is waded with feet wet, not sat in: its floor lies a little under the lawn, not at the spa's depth, or the near
    # bank stands up to RED's knees; the water over that floor (make_zone.SPA_DEPTH) still lies under the lawn
    assert got['heights'] == [[0, -added_cells.PUDDLE_DEPTH, 0]] and 0.08 < added_cells.PUDDLE_DEPTH / 100 <= 0.12 < added_cells.BATH / 100
    assert got['spots'][0]['at'][1] == -added_cells.PUDDLE_DEPTH / 100
    assert 'bath' not in got, 'its water lies over the sunk floor, under the lawn, not at the rim'



def test_a_walk_nothing_comes_to_at_the_edge_takes_the_height_of_the_rock_it_lies_in():
    """Mt. Ember's way up to MOLTRES: four cells FireRed draws walked at the top edge, joined to nothing, lay at 0 and pulled the rock about
    them down: the way out stood as an upright slab before open sky."""
    rows = ['##.##', '#####', '#...#', '#.###', '#...#']
    fm = place(['XX XX', 'XXXXX', 'X   X', 'X XXX', 'X   X'], {(1, 3): STAIRS})
    fm['warps'] = [{'at': [1, 4], 'map': 'below'}]
    got = added_cells.table(fm, zone(rows, 'cave'))
    upper = got['heights'][2][2]
    assert upper > got['heights'][4][2] and got['heights'][0] == [upper] * 5 and got['heights'][1] == [upper] * 5
    # on a side another map joins, the walk goes on there: it keeps its own height
    fm['connections'] = [{'direction': 'north', 'map': 'beyond'}]
    assert added_cells.table(fm, zone(rows, 'cave'))['heights'][0][2] == 0


def test_a_walk_pocket_nothing_comes_to_takes_the_height_of_the_ground_about_it():
    """One Island right of the upper steps: one walked cell shut in behind the bank lay at 0, the rock and lawn about it took that, and
    FireRed's bank faced nothing (BUG-5e1a7bc1)."""
    rows = ['######', '####.#', '######', '......', 'vvvvvv', '......']
    fm = place(['XXXXXX', 'XXXX X', 'XXXXXX', '      ', '      ', '      '], {(x, 4): DROP_SOUTH for x in range(6)})
    born = dict(zone(rows), spots=[{'id': 'made_up:person:0', 'cell': [0, 3], 'at': [0.5, 0.0, 3.5]}])
    got = added_cells.table(fm, born)['heights']
    assert got[1][4] == got[3][4] > got[5][4], 'the pocket lies as the walk about it, not at the foot of the drop'
    assert set(got[0] + got[1] + got[2]) == {got[3][0]}
    assert added_cells.table(fm, dict(born, kind='cave'))['heights'][1][4] == 0, 'a cave keeps its inner pockets'


def test_the_ground_under_an_earth_bank_lies_low_up_to_the_banks_own_cell():
    """Two Island (39,12): FireRed draws the bank on one row and trees on the low ground below it; the trees lay high and the drop behind them."""
    rows = ['.....', '####.', '####.', '####.', '.....']
    fm = place(['    ' + ' '] + ['XXXX '] * 3 + ['     '], {(4, 2): 0x2A}, metatiles={(x, 1): 180 for x in range(4)})
    got = added_cells.table(fm, zone(rows))['heights']
    high, low = got[0][0], got[4][0]
    assert high > low and got[1][:3] == [high] * 3, 'the face\'s own cell is the high ground\'s'
    assert got[2][:3] == [low] * 3 and got[3][:3] == [low] * 3, 'what stands below the bank is on the low ground'


# The ladders up that FireRed's warps lead from where a map's name has no floor number (BUG-5e1a7bda): (map, where to, FireRed's metatile).
UNNUMBERED_LADDERS_UP = (
    ('dotted_hole_sapphire_room', 'dotted_hole_1f', 0x297), ('navel_rock_fork', 'navel_rock_summit_path_2f', 0x297),
    ('navel_rock_fork', 'navel_rock_b1f', 0x296), ('navel_rock_summit_path_5f', 'navel_rock_summit', 0x297),
    ('navel_rock_base_path_b1f', 'navel_rock_fork', 0x297), ('navel_rock_base', 'navel_rock_base_path_b11f', 0x337),
    ('icefall_cave_1f', 'icefall_cave_entrance', 0x296), ('lost_cave_room1', 'lost_cave_entrance', 0x297),
)


def _ladder(name, to, metatile):
    fm = dict(place(['   '], {(1, 0): LADDER}, metatiles={(1, 0): metatile}), id=name, warps=[dict(at=[1, 0], map=to)])
    return kind_of(added_cells.table(fm, zone(['...'], 'cave')), 1, 0)


@pytest.mark.parametrize('name, to, metatile', UNNUMBERED_LADDERS_UP)
def test_fire_red_s_tile_says_a_ladder_goes_up_where_a_name_has_no_floor(name, to, metatile):
    assert _ladder(name, to, metatile) == 'ladder_up'


def test_a_ladder_down_stays_down_and_floor_numbers_go_before_the_tile():
    assert [_ladder('navel_rock_b1f', 'navel_rock_fork', tile) for tile in (0x285, 0x2AF)] == ['ladder', 'ladder']
    assert _ladder('made_cave_1f', 'made_cave_b1f', 0x297) == 'ladder'


def test_a_walk_one_flight_joins_lies_one_flight_under_the_ground_that_flight_goes_up_to():
    """BUG-5e1a7bf9, Mt. Ember: the terrace's only way is a flight up to ground that other flights raise. It lay at 0, down a pit."""
    stairs = {(2, 1): 0x2A, (0, 1): 0x2A, (0, 3): 0x2A}
    rows = ['...', '.#.', '.#.', '.##', '.##']
    got = added_cells.table(place(['...'] * 5, stairs), zone(rows))['heights']
    summit, mid, lawn, terrace = got[0][0], got[2][0], got[4][0], got[2][2]
    assert lawn == 0 and 0 < mid < summit, got
    assert summit - terrace == summit - mid, got      # one flight's climb under it, as the lawn's other flight


def test_a_fir_at_the_edge_of_a_lawn_over_a_cliff_lies_at_the_lawn_and_is_no_pit():
    """BUG-5e1a7bfb, Five Isle Meadow: the fir took the height of the walk below the cliff and stood in a square hole."""
    rows, walls = ['...', '##.', '##.', '###', '...'], ['   ', 'tt ', 'tt ', 'rrr', '   ']
    heights = {(x, z): 81 for x in range(3) for z in range(3)}

    heights.update({(x, z): 31 for x in range(3) for z in (3, 4)})
    heights.update({(1, 1): 31, (1, 2): 31})
    added_cells._lawn_pits(rows, walls, heights)
    assert [heights[1, 1], heights[1, 2]] == [81, 81]
    assert [heights[x, 3] for x in range(3)] == [31] * 3      # the cliff's rock is left to the rock's own rules


def test_a_cave_s_pale_ground_is_a_paler_floor_and_the_dotted_hole_s_is_icy():
    """BUG-5e1a7c22: FireRed lays a broad pale ring round the gem's stone, and the Sapphire Room's floor is the same dry stone as the floors over it."""
    def kinds(name, tileset, metatiles, kind='cave'):
        made = place(['.....'], {}, metatiles, tilesets=('primary/general', tileset))
        got = added_cells.table(dict(made, id=name), zone(['.....'], kind))
        return [kind_of(got, x, 0) for x in range(5)]
    plain = {(x, 0): 0x281 for x in range(5)}
    assert kinds('mt_ember_ruby_path_b5f', 'secondary/mt_ember', {**plain, (1, 0): 0x2F4, (3, 0): 0x300}) == ['cave', 'pale', 'cave', 'pale', 'cave']
    assert kinds('dotted_hole_sapphire_room', 'secondary/navel_rock', {**plain, (1, 0): 0x346, (3, 0): 0x2F4}) == ['cave', 'pale', 'cave', 'pale', 'cave']
    # one pale tile alone in a place is a fleck of its floor (the Ember Spa draws it as its neighbours): no patch of another stone
    assert kinds('kindle_road_ember_spa', 'secondary/mt_ember', {**plain, (1, 0): 0x2FC}) == ['cave'] * 5
    assert kinds('navel_rock_fork', 'secondary/navel_rock', plain) == ['cave'] * 5      # Navel Rock's own halls stay as they are
    assert kinds('mt_ember_exterior', 'secondary/mt_ember', {**plain, (1, 0): 0x2F4}, 'route') == ['grass'] * 5


def test_the_yellow_patch_of_the_lost_cave_s_reward_rooms_is_sand():
    """BUG-5e1a7c2c: FireRed draws a soft patch of yellow sand, three by three of its cave's tiles, in the middle of the floor; ours was grey."""
    block = (0x2F3, 0x2F4, 0x2F5, 0x2FB, 0x2FC, 0x2FD, 0x303, 0x304, 0x305)
    made = place(['.' * 11], {}, {(x, 0): (0x2D9, *block, 0x2D9)[x] for x in range(11)}, tilesets=('primary/general', 'secondary/cave'))
    got = added_cells.table(dict(made, id='lost_cave_room13'), zone(['.' * 11], 'cave'))
    assert [kind_of(got, x, 0) for x in range(11)] == ['cave'] + ['sand'] * 9 + ['cave']


def test_altering_cave_s_sand_patch_is_fire_red_s_own_sand():
    """BUG-5e1a7c2c: FireRed draws one patch of rippled sand in Altering Cave with the Rock Tunnel tiles; unnamed, it was plain floor and three
    muddy rectangles of litter stood about where it lies."""
    made = place(['.....'], {}, {(x, 0): (0x281, 0x2F4, 0x2FC, 0x300, 0x281)[x] for x in range(5)}, tilesets=('primary/general', 'secondary/rock_tunnel'))
    got = added_cells.table(dict(made, id='altering_cave'), zone(['.....'], 'cave'))
    assert [kind_of(got, x, 0) for x in range(5)] == ['cave', 'sand', 'sand', 'sand', 'cave']


def test_icefall_s_growth_tiles_are_a_floor_kind_of_their_own():
    """BUG-5e1a7c4b: FireRed draws a yellow-green growth on Icefall 1F's floor (Seafoam's tiles), walked as the rest: laid as plain ice it was lost."""
    made = place(['.....'], {}, {(x, 0): (0x281, 0x2F3, 0x2FC, 0x305, 0x281)[x] for x in range(5)}, tilesets=('primary/general', 'secondary/seafoam_islands'))
    got = added_cells.table(dict(made, id='icefall_cave_1f'), zone(['.....'], 'cave'))
    assert [kind_of(got, x, 0) for x in range(5)] == ['cave', 'growth', 'growth', 'growth', 'cave']


def test_the_middle_of_fire_red_s_path_block_is_the_path_and_no_pale_sand():
    """Three Isle Port: FireRed draws one sandy ground, ours was brown dirt beside pale sand with a stepped cut (BUG-5e1a7c26): 0xD9 is
    the middle of its path's three by three."""
    was = dict(zone(['...']), floor_kinds={'p': 'path'}, floor=['ppp'])
    got = added_cells.table(place(['...'], {}, metatiles={(0, 0): 0xD0, (1, 0): 0xD9, (2, 0): 0xD9}), was)
    assert [got['floor_kinds'][c] for c in got['floor'][0]] == ['path'] * 3


def test_the_dotted_hole_s_four_floors_are_dry_stone_with_a_pale_platform_and_its_slab():
    """BUG-5e1a7c22, seen on the mend: B1F to B4F took the Sapphire Room's ice by their name, white glints like rain; FireRed draws a dry
    cobble floor, in its middle a pale platform, and on it the braille slab, which stood as a boulder."""
    for floor in ('b1f', 'b2f', 'b3f', 'b4f'):
        made = place(['.....'], {}, {**{(x, 0): 0x281 for x in range(5)}, (1, 0): 0x2F3, (2, 0): 0x2C0, (3, 0): 0x305},
                     tilesets=('primary/general', 'secondary/navel_rock'))
        made['signs'] = [{'at': [2, 0], 'script': 'X_EventScript_BrailleUp'}]
        made['tiles'], made['behaviors'], made['cells'] = made['tiles'] * 3, made['behaviors'] * 3, made['cells'] * 3
        made['signs'][0]['at'] = [2, 1]
        got = added_cells.table(dict(made, id='dotted_hole_' + floor), zone(['.....', '..#..', '.....'], 'cave'))
        assert [kind_of(got, x, 1) for x in (0, 1, 3, 4)] == ['cave', 'pale', 'pale', 'cave'], floor
        assert got['slabs'] == [[2, 1, 1]], floor


def test_a_braille_message_on_a_cave_wall_is_found_for_its_slab():
    """BUG-5e1a7c22: the Sapphire Room's north wall wears FireRed's braille slab above the gem, and ours wore bare rock."""
    made = place(['.....', '.....'], {}, {(x, z): 0x281 for x in range(5) for z in range(2)}, tilesets=('primary/general', 'secondary/navel_rock'))
    made['signs'] = [{'at': [2, 0], 'script': 'X_EventScript_Braille'}, {'at': [3, 1], 'script': 'X_EventScript_Sign'}]
    got = added_cells.table(dict(made, id='dotted_hole_sapphire_room'), zone(['##.##'.replace('.', '#'), '.....'], 'cave'))
    assert got['wall_slabs'] == [[2, 0, 1]]
    outside = added_cells.table(dict(made, id='x'), zone(['#####', '.....'], 'route'))
    assert 'wall_slabs' not in outside


def test_every_braille_cell_of_the_ruby_path_s_reading_room_carries_a_plate():
    """BUG-5e1a7c2a: B4F's twenty-seven braille cells stood as bare blocks of rock. FireRed lays the letters on the floor: three cells make
    one plate (0x350 0x351 0x352), 0x353 is a plate of one cell."""
    rows = ['.............', '.###.###.#...', '.............', '.###.###.#...', '.............']
    tiles, signs = {}, []
    for z in (1, 3):
        for first in (1, 5):
            tiles.update({(first + i, z): 0x350 + i for i in range(3)})
        tiles[9, z] = 0x353
    signs = [{'at': list(c), 'script': 'X_EventScript_Braille'} for c in sorted(tiles)]
    made = place(['.' * 13] * 5, {}, tiles, tilesets=('primary/general', 'secondary/mt_ember'))
    made['signs'] = signs
    got = added_cells.table(dict(made, id='mt_ember_ruby_path_b4f'), zone(rows, 'cave'))
    assert got['slabs'] == [[1, 1, 3], [5, 1, 3], [9, 1, 1], [1, 3, 3], [5, 3, 3], [9, 3, 1]]
    assert sum(w for _, _, w in got['slabs']) == len(signs) and 'wall_slabs' not in got
    assert all(got['walls'][z][x] == ' ' for x, z in tiles), 'no rock of a wall on a plate\'s cell'


def test_a_slanting_coasts_tile_is_said_as_a_slant():
    """FireRed's 0x27A (land to the south-east) and 0x27C (to the south-west): half sea, half cliff, each was a whole square of rock."""
    fm = place(['WWXX', 'WXXX'], {}, {(2, 0): 0x27A, (1, 1): 0x27A})
    got = added_cells.applied(fm, dict(zone(['~~#.', '~#..']), walls=['  r ', ' r  ']))
    assert got['slants'] == [[2, 0, 1], [1, 1, 1]]
    assert added_cells.applied(place(['XXWW'], {}, {(1, 0): 0x27C}), dict(zone(['.#~~']), walls=[' r  ']))['slants'] == [[1, 0, -1]]
    other = place(['WWXX'], {}, {(2, 0): 0x27A}, tilesets=('primary/building',))
    assert 'slants' not in added_cells.applied(other, dict(zone(['~~#.']), walls=['  r ']))
    view = __import__('made_water').under_rocks(got)      # the water runs under its open half; the walking keeps FireRed's shut cell
    assert view['cells'] == ['~~~.', '~~..'] and got['cells'] == ['~~#.', '~#..']
    assert view['heights'][0][2] == got['heights'][0][1] and view['heights'][1][1] == got['heights'][1][0]


def test_a_plateau_s_rim_is_the_path_it_rims_and_mt_ember_s_stays_sand():
    # SAFARI WEST (26,20): metatile 0x207 is the plateau's rim, the same tan as the way beside it (0x0D9) with a thin line: laid as sand
    # it was a pale band one cell wide; on Mt. Ember's and Sevault's tilesets the same tile edges a sand way (BUG-5e1a7c39)
    cells = dict(place(['     '], {(0, 0): 0x0C}, metatiles={(0, 0): 0x207, (1, 0): 0x0D9}, tilesets=('primary/general', 'secondary/fuchsia_city')))
    walked = dict(zone(['.....']), floor=['ppppp'], floor_kinds={'p': 'path'})
    got = added_cells.table(cells, walked)
    assert [kind_of(got, x, 0) for x in range(2)] == ['path', 'path']
    ember = place(['     '], {(0, 0): 0x0C}, metatiles={(0, 0): 0x207}, tilesets=('primary/general', 'secondary/sevii_islands_123'))
    assert kind_of(added_cells.table(ember, walked), 0, 0) == 'sand'


def test_a_mountain_top_wears_the_ground_firereds_tile_draws_and_walks_as_before():
    # BUG-5e1a7c39: Mt. Ember's sand way (metatile 0x385 and its edges, behaviour 0x0C) was laid as rock like the tops beside it
    sand = {(0, 0): 0x385, (1, 0): 0x2C1, (2, 0): 0x207}
    rows = ['....', '####']
    fm = place(['    ', 'XXXX'], {(x, 0): 0x0C for x in range(4)}, metatiles={**sand, (3, 0): 0x332},
               tilesets=('primary/general', 'secondary/sevii_islands_123'))
    asked = dict(zone(rows), walls=['    ', 'rrrr'])
    got = added_cells.table(fm, asked)
    assert [kind_of(got, x, 0) for x in range(4)] == ['sand', 'sand', 'sand', 'rock']
    assert asked['cells'] == rows and asked['walls'] == ['    ', 'rrrr'] and 'cells' not in got      # the walk and the shut tops as they were


def test_a_sevault_mountain_top_is_sand_by_its_own_tilesets_tile():
    fm = place(['   '], {(x, 0): 0x0C for x in range(3)}, metatiles={(0, 0): 0x349, (1, 0): 0x351, (2, 0): 0x332},
               tilesets=('primary/general', 'secondary/sevii_islands_67'))
    got = added_cells.table(fm, zone(['...']))
    assert [kind_of(got, x, 0) for x in range(3)] == ['sand', 'sand', 'greystone']


def test_birth_island_s_burnt_ground_is_the_grey_stone_of_a_cave_wherever_its_tiles_lie():
    """BUG-5e1a7c48: FireRed draws DEOXYS's ground grey and stony, unlike any path of the islands; Let's Go's brown rock was laid there.
    Its floor kind is its own, worn in Rock Tunnel's grey floor, walked and fought on as rock is."""
    place = dict(tilesets=['primary/general', 'secondary/sevii_islands_67'], behaviors=[12, 12, 0, 12], cells=[0x329, 0x332, 0x359, 0x340])
    zone = dict(width=4, kind='route')
    assert [added_cells._ground(place, zone, x, 0) for x in range(4)] == ['greystone', 'greystone', 'greystone', 'sand']
    letter = added_cells.LETTERS['greystone']
    assert list(added_cells.LETTERS.values()).count(letter) == 1
    table = json.load(open(os.path.join(os.path.dirname(__file__), 'dress.json'), encoding='utf-8'))
    assert table['ground_from']['greystone'] == {'from': 'r010d0101', 'material': 'greenblend01_com'}
    assert 'greystone' in made_ground.BARE and 'greystone' in make_zone.TRODDEN
    assert arenas.fought_as('greystone') == 'rock' and arenas.fought_as('sand_safe') == 'sand'


def test_birth_island_s_stone_is_stone_to_its_tip_and_down_its_middle():
    """BUG-5e1a7c48: the two metatiles that draw the tip of the grey ground (0x359) and its middle cell (0x35A) are walked as plain floor,
    so they came out lawn between the rock: two brown squares with grass where FireRed's middle is bare."""
    place = dict(tilesets=['primary/general', 'secondary/sevii_islands_67'], behaviors=[0, 0, 0], cells=[0x359, 0x35A, 0x008])
    zone = dict(width=3, kind='route')
    assert [added_cells._ground(place, zone, x, 0) for x in range(3)] == ['greystone', 'greystone', 'grass']


def test_tanoby_key_s_floor_is_the_sand_fire_red_draws_between_its_rock():
    """BUG-5e1a7c34: Tanoby Key's walked floor (Diglett's Cave tiles 0x2FB, 0x2FC, 0x2FD, 0x304) is sand; named by no table it was plain floor."""
    made = place(['......'], {}, {(x, 0): (0x281, 0x2FB, 0x2FC, 0x2FD, 0x304, 0x281)[x] for x in range(6)}, tilesets=('primary/general', 'secondary/digletts_cave'))
    got = added_cells.table(dict(made, id='tanoby_key'), zone(['......'], 'cave'))
    assert [kind_of(got, x, 0) for x in range(6)] == ['cave', 'sand', 'sand', 'sand', 'sand', 'cave']


def test_ruby_path_s_half_round_pools_at_the_wall_s_foot_are_listed():
    """BUG-5e1a7c34: FireRed draws a blue half-round pool in two tiles (0x2F6, 0x2F7) under the rock; ours was plain floor."""
    rows = ['####', '....']
    made = place(rows, {}, {(0, 1): 0x281, (1, 1): 0x2F6, (2, 1): 0x2F7, (3, 1): 0x281}, tilesets=('primary/general', 'secondary/mt_ember'))
    got = added_cells.table(dict(made, id='mt_ember_ruby_path_b3f'), zone(rows, 'cave'))
    assert got['wall_pools'] == [[1, 1]]


def test_a_walk_reached_over_any_cells_alone_takes_the_ground_it_is_walked_from():
    """Memorial Pillar's tip is elevation 3 (FireRed lays the walker behind it) among cells of elevation 0, on ground of 4 over a ledge:
    no flight or ledge names it, so it lay a step down in a pit (BUG-5e1a7bc1)."""
    levels = {(x, z): 4 for x in range(3) for z in range(3)}
    levels.update({c: 0 for c in ((1, 0), (0, 1), (2, 1), (1, 2))})
    levels[1, 1] = 3
    fm = place(['   '] * 5, {(x, 3): DROP_SOUTH for x in range(3)}, elevations=levels)
    got = added_cells.table(fm, zone(['...', '...', '...', 'vvv', '...']))
    assert got['heights'][0][0] > got['heights'][4][0]      # the ledge holds: the north stands over the south
    assert got['heights'][1] == [got['heights'][0][0]] * 3      # the pillar's tip is no pit


def test_a_line_of_corner_tiles_is_written_as_a_slanting_wall():
    """BUG-5e1a7bc1: two cut corner tiles on one diagonal (a second tileset's beside the first's) are one slanting line; a single one is
    a mass's corner and stays square."""
    tiles = ['......', '..XX.X', '.XX.X.', '......']
    fm = place(['......'] * 4, {}, {(1, 2): 0x68, (2, 1): 0x68, (5, 1): 0x6A, (3, 3): 0x68, (4, 2): 0x35E, (2, 2): 0x71})
    rows = ['......', '..#..#', '.##.#.', '...#..']
    got = added_cells.applied(fm, dict(zone(rows), walls=[''.join('r' if c == '#' else ' ' for c in row) for row in rows]))
    assert sorted(got['cuts']) == [[1, 2, 1], [2, 1, 1], [3, 3, 1], [4, 2, 1]], got.get('cuts')


@pytest.mark.parametrize('tiles, sets', [((0x117, 0x11F), ('primary/general', 'secondary/fuchsia_city')),
                                         ((0x370, 0x372), ('primary/general', 'secondary/sevii_islands_123'))])
def test_a_cut_corner_tile_over_water_is_a_slanting_coast_cell(tiles, sets):
    """BUG-5e1a7c25 (rule K1): FireRed's cut corner over water was a square shut cell."""
    rows = ['~~~~', '~##~', '~##~', '....']
    p = place(rows, {}, metatiles={(1, 1): tiles[0], (2, 1): tiles[1]}, tilesets=sets)
    table = added_cells.table(p, zone(rows))
    assert sorted(table['slants']) == [[1, 1, 1], [2, 1, -1]], table.get('slants')


def test_a_worn_patch_of_three_by_two_tiles_is_sand_with_the_patch_listed_and_no_cell_cut_out():
    """BUG-5e1a7c34, Tanoby Key: FireRed draws one ragged brown patch on the sand (tiles 301 304 300 over 2FD 287 2FB) under a ledge's lip;
    laid by whole cells it was a brown slab with a square of sand cut out of its middle."""
    block = ((0x301, 0x304, 0x300), (0x2FD, 0x287, 0x2FB))
    lip = (0x2BE, 0x2C2, 0x2BF)
    tiles = {(x, z): 0x2FC for x in range(5) for z in range(5)}
    tiles.update({(1 + i, 2): t for i, t in enumerate(lip)})
    tiles.update({(1 + i, 3 + j): t for j, row in enumerate(block) for i, t in enumerate(row)})
    made = place(['.....'] * 5, {(x, 2): DROP_SOUTH for x in (1, 2, 3)}, tiles, tilesets=('primary/general', 'secondary/digletts_cave'))
    got = added_cells.table(dict(made, id='tanoby_key'), zone(['.....', '.....', '.vvv.', '.....', '.....'], 'cave'))
    assert got['worn_patches'] == [[1, 3]]
    assert {kind_of(got, x, z) for x in range(5) for z in range(5)} == {'sand'}


def test_a_round_mark_lies_in_the_ground_about_it_and_not_on_a_square_of_the_cave_s_floor():
    """BUG-5e1a7c76: TANOBY KEY's seven marks (FireRed's strength button, 0x20) stood on squares of brown cave floor cut into the sand."""
    marks = {(1, 1): 0x20, (3, 2): 0x20}
    fm = place(['....', '....', '....'], {**{(x, z): SAND for x in range(3) for z in range(3)}, **marks})
    got = added_cells.table(fm, zone(['....'] * 3, 'cave'))
    assert [kind_of(got, *c) for c in marks] == ['sand', 'cave']      # one with plain floor about it stays on plain floor
