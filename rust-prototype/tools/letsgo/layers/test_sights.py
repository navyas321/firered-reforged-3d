"""sights.py: no two trainers' sights meet on a zone where FireRed's do not. The made world is read where FR3D_SIGHTS_WORLD says."""
import os

import pytest

import sights

SIDE = {'down': (0, 1), 'up': (0, -1)}
ROOM = {(x, y) for x in range(8) for y in range(8)}


def place(*trainers):
    """An 8 by 8 room of floor with trainers facing down: (local id, x, y, sight)."""
    npcs = [{'local_id': i, 'at': [x, y], 'movement': 'MOVEMENT_TYPE_FACE_DOWN', 'trainer_sight': s} for i, x, y, s in trainers]
    return {'tiles': ['.' * 8] * 8, 'cells': [0x3000] * 64, 'npcs': npcs}


def test_side_by_side_in_firered_and_one_below_the_other_on_the_zone_fails():
    room = place((1, 5, 2, 2), (2, 3, 2, 2))
    assert sights.pairs(room, {'npc:1': (4, 4), 'npc:2': (4, 5)}, {}, ROOM) == [('npc:1', 'npc:2', 'stands in the line')]
    assert sights.pairs(room, {'npc:1': (4, 4), 'npc:2': (2, 4)}, {}, ROOM) == []


def test_lines_that_cross_fail_and_a_line_stops_at_a_wall():
    room = place((1, 5, 2, 3), (2, 3, 2, 3))
    cells, sides = {'npc:1': (4, 2), 'npc:2': (4, 6)}, {'npc:2': SIDE['up']}
    assert sights.pairs(room, cells, sides, ROOM) == [('npc:1', 'npc:2', 'lines cross')]
    assert sights.pairs(room, cells, sides, ROOM - {(4, 4)}) == []


def grid(walked, w=8, h=8):
    return [''.join('.' if (x, y) in walked else '#' for x in range(w)) for y in range(h)]


def apart(room, cells, walked, turned=None, facing=None):
    turned = {} if turned is None else turned
    return sights.apart(room, cells, walked, grid(walked), max(walked, key=lambda c: (c[1], -c[0])), turned, facing or {}), turned


def test_the_second_stands_at_firered_s_offset_where_the_floor_has_it():
    room = place((1, 5, 2, 2), (2, 3, 2, 2))
    cells = {'npc:1': (4, 4), 'npc:2': (4, 5)}
    assert apart(room, cells, ROOM)[0] == ['npc:2']
    assert cells == {'npc:1': (4, 4), 'npc:2': (2, 4)}, 'two west of the first, as FireRed has them'
    assert apart(room, cells, ROOM)[0] == []


def test_in_a_narrow_room_the_second_stands_where_the_two_do_not_meet():
    room = place((1, 5, 2, 2), (2, 3, 2, 2))
    narrow = {(x, y) for x in (3, 4) for y in range(8)}
    cells = {'npc:1': (4, 2), 'npc:2': (4, 3)}
    assert apart(room, cells, narrow)[0] == ['npc:2']
    assert not sights.pairs(room, cells, {}, narrow) and cells['npc:2'] != (4, 3)


def test_one_the_zone_turned_into_the_other_looks_as_firered_has_him():
    room = place((1, 5, 2, 3), (2, 3, 2, 3))
    cells, turned = {'npc:1': (4, 2), 'npc:2': (4, 6)}, {'npc:2': 'north'}
    one_wide = {(4, y) for y in range(8)}
    moved, turned = apart(room, cells, one_wide, turned)
    assert not sights.pairs(room, cells, {e: SIDE['up'] for e in turned}, one_wide)


def test_one_who_looks_about_has_no_line_but_stands_in_another_s():
    room = place((1, 3, 1, 3), (2, 2, 5, 1))
    room['npcs'][1]['movement'] = 'MOVEMENT_TYPE_LOOK_AROUND'
    assert sights.pairs(room, {'npc:1': (3, 2), 'npc:2': (3, 4)}, {}, ROOM) == [('npc:1', 'npc:2', 'stands in the line')]
    assert sights.pairs(room, {'npc:1': (3, 2), 'npc:2': (5, 4)}, {}, ROOM) == []


def test_what_firered_s_own_map_does_is_no_fault():
    room = place((1, 4, 2, 2), (2, 4, 3, 2))
    assert sights.pairs(room, {'npc:1': (4, 4), 'npc:2': (4, 5)}, {}, ROOM) == []


@pytest.mark.skipif(not os.environ.get('FR3D_SIGHTS_WORLD'), reason='no made world named (FR3D_SIGHTS_WORLD: the folder with data and assets)')
def test_no_two_sights_of_the_made_world_meet_where_firered_s_do_not():
    judged, failed = sights.of_world(os.environ['FR3D_SIGHTS_WORLD'])
    assert judged and failed == [], failed


def test_the_second_is_never_stood_into_furniture():
    """S.S. Anne B1F (12-25): the sailor stood apart went onto the desk."""
    room = place((1, 5, 2, 2), (2, 3, 2, 2))
    cells = {'npc:1': (4, 4), 'npc:2': (4, 5)}
    moved = sights.apart(room, cells, ROOM, grid(ROOM), (0, 7), {}, {}, under={(2, 4)})
    assert moved == ['npc:2'] and cells['npc:2'] not in ((2, 4), (4, 5))
