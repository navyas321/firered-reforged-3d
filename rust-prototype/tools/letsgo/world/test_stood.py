"""Let's Go's placed Pokemon stood in the made world where FireRed's events leave the cell free."""
import json

from world import spots, stood


def person(x, z, dex_hash=None, mark=spots.NONE):
    return {'at': (x, 0.0, z), 'yaw': 90.0, 'scale': (1, 1, 1), 'strings': [], 'size': None, 'turn': 0.0, 'mark': mark,
            'who': None if dex_hash is None else (spots.CHANSEY[0], dex_hash)}


def test_a_placed_pokemon_is_named_on_its_person_spot():
    rows = [person(150, 150, 7), person(250, 150, 8), person(350, 150, 7, mark=5), person(450, 150)]
    made = spots.spots('t', {1: rows}, (0.0, 0.0), 6, 3, dex={7: 52, 8: 143})
    assert [s.get('pokemon') for s in made] == ['pm0052_00', None, None, None]      # Snorlax is FireRed's own, a marked row is a story's
    assert made[0]['turn'] == 90.0 and made[0]['kind'] == 'person'


def zone(cells, *at):
    return {'cells': cells, 'doors': [],
            'spots': [{'id': 't:person:%d' % n, 'kind': 'person', 'cell': list(c), 'pokemon': 'pm0052_00', 'turn': 0.0} for n, c in enumerate(at)]}


def test_it_stands_on_a_shut_cell_and_firered_s_wins():
    z = zone(['...', '..#', '...'], (0, 0), (2, 1), (2, 2), (0, 2))
    layer = {'spots': {'npc:1': 't:person:3'}, 'cells': {'npc:2': [2, 2]}}
    made = stood.zone_stood(z, [layer])
    assert made['cells'] == ['#..', '..#', '...']
    assert [s['kind'] for s in made['spots']] == ['helper', 'helper', 'person', 'person']
    assert made['spots'][0] == {'id': 't:helper:0', 'kind': 'helper', 'cell': [0, 0], 'at': [0.5, 0.0, 0.5], 'turn': 0.0,
                                'scale': [1, 1, 1], 'model': 'pm0052_00'}


def test_one_that_would_cut_the_way_is_not_stood():
    assert stood.zone_stood(zone(['...'], (1, 0)), []) is None


def test_the_made_world_s_files_are_written(tmp_path):
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'zones' / 't.json').write_text(json.dumps(zone(['..', '..'], (0, 0))))
    (tmp_path / 'layers' / 'a.json').write_text(json.dumps({'zone': 't', 'cells': {}, 'spots': {}}))
    said = []
    stood.stand(str(tmp_path), said.append)
    assert json.loads((tmp_path / 'zones' / 't.json').read_text())['cells'] == ['#.', '..'] and said == ["world: 1 of Let's Go's own Pokemon stood"]


def test_the_one_cell_a_thing_is_faced_from_is_left_open():
    """Vermilion (12-25): a Pokemon stood before the town map, the one cell it is read from."""
    act = [{'acts': [{'cell': [0, 0], 'behavior': 133}]}]
    assert stood.zone_stood(zone(['###', '...'], (0, 1)), act) is None
    assert stood.zone_stood(zone(['#..', '...'], (0, 1)), act) is not None, 'faced from the east as well'


def test_no_pokemon_of_let_s_go_s_is_stood_on_a_cell_a_thing_of_the_room_takes():
    """Vermilion house 3 (BUG-5e1a7c09): Let's Go's own FARFETCH'D stood inside the dining table, on one of the table's cells. A floor or a
    carpet under it is no thing."""
    z = zone(['###', '###', '...'], (0, 0), (2, 0))
    z['furniture'] = [{'name': 'obj/bm_table03', 'cells': [[0, 0], [1, 0]], 'at': [1.0, 0.66, 0.5]},
                      {'name': 'room/carpet1', 'cells': [[2, 0]], 'at': [2.5, 0.51, 0.5]},
                      {'name': 'obj/bm_window01', 'cells': [[2, 0]], 'at': [2.5, 2.07, 0.5]},      # hung over the cell, in no one's way
                      {'name': 'room/floor01', 'cells': [[x, y] for x in range(3) for y in range(3)], 'at': [1.5, 0.0, 1.5]}]
    made = stood.zone_stood(z, [])
    assert [(s['kind'], s['cell']) for s in made['spots']] == [('helper', [0, 2]), ('helper', [2, 0])], made['spots']      # beside the table


def test_a_creature_leaves_the_side_a_north_facing_thing_answers_on():
    """Cerulean house 4: the TV answers only one who faces north (acts.FACING_NORTH); a creature stood on the cell under it, the room's cells
    open beside the TV, and the TV no longer answered."""
    cells = ['.#.', '...', '...']
    assert stood.zone_stood(zone(cells, (1, 1)), [{'acts': [{'cell': [1, 0], 'behavior': 0x86}]}]) is None
    assert stood.zone_stood(zone(cells, (1, 1)), [{'acts': [{'cell': [1, 0], 'behavior': 0x85}]}]) is not None, 'a map is read from its sides too'


def test_a_person_is_not_a_cell_somebody_is_talked_to_from():
    """Vermilion house 3: the person was come to from two cells, one with another person on it; a creature stood on the other one."""
    cells = ['....', '..#.', '....']
    two = [{'cells': {'npc:1': [2, 0], 'npc:2': [3, 0]}}]
    assert stood.zone_stood(zone(cells, (1, 0)), two) is None
    assert stood.zone_stood(zone(cells, (1, 0)), [{'cells': {'npc:1': [2, 0]}}]) is not None, 'talked to from the cell east of it as well'


def test_a_cell_the_layer_shuts_is_no_side_either():
    cells = ['....', '..#.', '....']
    table = [{'cells': {'npc:1': [2, 0]}, 'blocked': [{'cell': [3, 0]}]}]
    assert stood.zone_stood(zone(cells, (1, 0)), table) is None


def test_a_creature_goes_past_the_cells_lets_gos_collision_holds():
    """Saffron's Pidgey house (BUG-5e1a7c09): the spot's cell, and the nearest free cell by distance, are held in their middle by Let's Go's
    collision (a shelf taller than a table, the corner behind the sofa): it stands on the next free cell in the open."""
    z = dict(zone(['.....', '.....', '.....'], (4, 0)), kind='room', middle_shut=[[4, 0], [3, 0], [4, 1]])
    made = stood.zone_stood(z, [{'cells': {}, 'spots': {}}])
    assert made['spots'][0]['cell'] == [2, 0], made['spots']


def test_no_copy_is_laid_where_firereds_own_creature_of_its_kind_is_in_the_room():
    z = dict(zone(['.....', '.....'], (0, 0)), kind='room')
    z['spots'].append({'id': 't:person:1', 'kind': 'person', 'cell': [2, 0], 'pokemon': 'pm0016_00', 'turn': 0.0})
    made = stood.zone_stood(z, [{'cells': {}, 'spots': {}, 'creatures': [52]}])
    assert [(s['kind'], s.get('model')) for s in made['spots']] == [('person', None), ('helper', 'pm0016_00')], made['spots']
    # out of doors FireRed's one creature does not stand for every one of its kind
    assert stood.zone_stood(zone(['.....', '.....'], (0, 0)), [{'cells': {}, 'spots': {}, 'creatures': [52]}])['spots'][0]['kind'] == 'helper'
