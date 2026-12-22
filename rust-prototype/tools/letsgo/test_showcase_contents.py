"""museum-cases (12-21): what stands in a showcase goes with the showcase's piece. The Pewter Museum's cases were empty: the fossil, the stone set, the pokemon on its
stand are parts of their own in the room model, under no frame, and the piece cut took the frame and its glass only. The rule (import_letsgo_rooms.contents_beside):
a piece whose frame is a showcase takes the topmost parts of its model inside its box, or standing on it, whatever their material. Made-up models, no game files."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402
from test_museum_case_glass import Fake  # noqa: E402

FRAME = (0, 10, 0, 1, 0, 4)


def room(extra):
    """A frame `showcase03_x` (bone 1 under bone 0), its glass (bone 2), another case's frame (bone 3, outside) and the `extra` bones."""
    return Fake([('obj', -1, 'wood01', (0, 0, 0, 0, 0, 0)),
                 ('t_showcase_00', 0, 'showcase03_x', FRAME),
                 ('showcase_glass', -1, 'glass01_x', (0, 10, 0, 1, 0, 4)),
                 ('t_showcase_01', 0, 'showcase03_x', (20, 30, 0, 1, 0, 4))] + extra)


def test_a_thing_inside_the_showcase_goes_with_it_whatever_its_material():
    m = room([('object01', 0, 'object01_x', (3, 6, 0.4, 0.9, 1, 3)), ('stones', -1, 'stoneset01_x', (1, 2, 0.5, 0.9, 1, 3))])
    assert rooms.contents_beside(m, [1], m.extent([1])) == [4, 5]


def test_the_glass_the_other_cases_and_things_outside_are_not_contents():
    m = room([('far', -1, 'object01_x', (50, 52, 0, 1, 0, 2)), ('floor', -1, 'floor01_x', (-5, 60, 0, 0.01, -5, 9))])
    assert rooms.contents_beside(m, [1], m.extent([1])) == [], 'glass, the other frame, a far thing and the floor stay out'


def test_a_thing_standing_on_a_stand_goes_with_the_stand():
    m = Fake([('stand', -1, 'showcase04_x', (0, 4, 0, 0.37, 0, 4)), ('pm', -1, 'objpm02_x', (1, 3, 0.37, 1.65, 1, 3)),
              ('up', -1, 'objpm01_x', (1, 3, 5, 6, 1, 3)), ('beside', -1, 'objpm01_x', (6, 8, 0.37, 1.6, 1, 3))])
    assert rooms.contents_beside(m, [0], m.extent([0])) == [1], 'touching its top and within its plan: yes; floating over it or beside it: no'


def test_a_piece_that_is_no_showcase_takes_nothing():
    m = Fake([('shelf', -1, 'woodshelf01_x', (0, 10, 0, 1, 0, 4)), ('book', -1, 'book01_x', (1, 2, 0.2, 0.5, 1, 2))])
    assert rooms.contents_beside(m, [0], m.extent([0])) == []


def test_the_piece_is_made_with_its_contents_and_the_glass():
    m = room([('object01', 0, 'object01_x', (3, 6, 0.4, 0.9, 1, 3))])
    got = {rooms.material_name(m, t[0]) if False else m.mats[t[0]] for t in rooms.with_glass(m, [1])}
    assert 'object01_x' in got and 'glass01_x' in got


def test_a_part_another_kind_of_the_room_names_is_its_own_piece_not_a_content():
    m = room([('object02_SpaceShuttle', 0, 'object02_x', (3, 6, 0.4, 0.9, 1, 3)), ('object01', 0, 'object01_x', (3, 6, 0.4, 0.9, 1, 3))])
    assert rooms.contents_beside(m, [1], m.extent([1])) == [4, 5]
    m.claimed_words = frozenset({'spaceshuttle', 'shuttle'})
    assert rooms.contents_beside(m, [1], m.extent([1])) == [5], 'the shuttle is made once, by its kind'


def test_the_rooms_the_rule_can_reach_are_the_rooms_with_a_display_case():
    """The rule acts only on a piece whose frame is a showcase, the kind `display case` (room-kinds.json: letsgo word `showcase`). The rooms that have that kind on
    their map are the ones the Setup row may name; the Pewter Museum's two floors and the Celadon department store's 3F are the ones whose cases hold something."""
    import json
    proto = os.path.join(HERE, '..', '..')
    import game_data
    world_file = game_data.data_file('world.json', proto)
    if not os.path.exists(world_file):
        import pytest
        pytest.skip('no data/world.json')
    table = json.load(open(os.path.join(proto, 'room-kinds.json'), encoding='utf-8'))
    rows = json.load(open(os.path.join(proto, 'rooms.json'), encoding='utf-8'))
    world = {m['source']: m for m in json.load(open(world_file, encoding='utf-8'))['maps']}
    show = [k for k, v in table['kinds'].items() if 'showcase' in v.get('letsgo', ())]
    # walkable-furniture added `walked display case` (a case's cells that RED walks on), with the same Let's Go word: the rule acts on both kinds.
    assert show == ['display case', 'walked display case']
    have = sorted(r['map'] for r in rows['rooms'] if r['map'] in world and set(show) & set(rooms.room_kinds(world[r['map']], table, rows['corrections'])[0]))
    for room in ('PewterCity_Museum_1F', 'PewterCity_Museum_2F', 'CeladonCity_DepartmentStore_3F'):
        assert room in have
