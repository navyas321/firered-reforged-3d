"""behind.py: a walked cell a house we placed hides is closed where FireRed needs no way through it."""
import json
import os

import numpy as np
import pytest

import behind

ROW = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', '..', 'installer', 'recipes', 'letsgo_world', 'behind-houses-shut.json')

# a wall two high across x 0..5 at z 3, seen from the south: FireRed's open-air camera looks 32 degrees down
WALL = np.array([[[0, 0, 3], [5, 0, 3], [5, 2.6, 3]], [[0, 0, 3], [5, 2.6, 3], [0, 2.6, 3]]], float)


def test_the_cells_close_behind_a_house_are_hidden_and_the_farther_ones_are_not():
    walked = {(2, z) for z in range(0, 3)} | {(2, 4)}
    assert behind.hidden([WALL], walked, lambda x, z: 0.0, 32) == {(2, 1), (2, 2)}


def test_a_hidden_cell_fire_red_needs_no_way_through_is_closed():
    cells = ['....', '....', '....']
    assert behind.closed(cells, {(1, 1), (2, 1)}, set()) == {(1, 1), (2, 1)}


def test_the_only_way_and_a_warp_stay_walked():
    # a passage: closing its middle cuts the two ends apart, which are on the map's edge
    assert behind.closed(['###', '...', '###'], {(1, 1)}, set()) == set()
    assert behind.closed(['....', '....', '....'], {(1, 1)}, {(1, 1)}) == set()


def test_a_thing_keeps_a_side_to_face_it_from():
    # the ball at (1, 0) is faced from (1, 1) alone
    cells = ['#.#', '...', '...']
    assert (1, 1) not in behind.closed(cells, {(1, 1)}, {(1, 0)})


def test_what_the_layers_name_is_needed():
    zone = dict(cells=['.....'] * 5, doors=[dict(cells=[[2, 2]])])
    layer = dict(cells={'npc:1': [0, 1]}, stands=[[1, 1]], open=[], named=[[3, 3, 4, 3]], acts=[dict(cell=[4, 0], behavior=1)],
                 triggers=[dict(cells=[[0, 4]])], walks=[dict(ends=[dict({'from': [1, 4], 'to': [3, 4]})])])
    need = behind.needed(zone, [layer])
    assert {(2, 2), (2, 3), (0, 1), (1, 1), (3, 3), (4, 3), (4, 0), (0, 4), (1, 4), (2, 4), (3, 4)} <= need


def test_every_door_person_sign_and_hidden_item_stays_reachable_as_it_was():
    # a town with a pocket, a sign beside a passage and a hidden item behind a house: every walked cell hidden at once
    cells = ['#..#....#', '#..#.##.#', '.......#.', '#.###..#.', '#...#....', '###.#.##.', '...........'[:9]]
    walked = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '.'}
    need = {(1, 0), (6, 0), (1, 4), (7, 4)}

    def reach(open_, start):
        seen, todo = {start}, [start]
        for x, z in todo:
            for c in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if c in open_ and c not in seen:
                    seen.add(c)
                    todo.append(c)
        return seen

    shut = behind.closed(cells, set(walked), need)
    assert shut and not shut & need
    for thing in need:
        assert reach(walked, thing) & need == reach(walked - shut, thing) & need


def test_water_and_people_are_no_way_round_and_a_thing_keeps_each_way_it_had():
    """2.2.1's first run: the Safari Zone's land ways were cut where water still joined them (the Flute's people came only after SURF), and
    Cape Brink's hidden item was left its far side alone."""
    water = ['#####', '.....', '.~~~.', '#####']
    assert behind.closed(water, {(2, 1)}, set()) == set()
    two = ['#####', '.....', '.....', '#####']
    assert behind.closed(two, {(2, 1)}, {(2, 2)}, people={(2, 2)}) == set()
    assert behind.closed(two, {(2, 1)}, {(2, 2)}) == {(2, 1)}      # a cell a way needs but nobody stands on is a way round
    item = ['#####', '..#..', '#####']
    assert behind.closed(item, {(1, 1)}, {(2, 1)}) == set()


@pytest.mark.skipif(not os.environ.get('FIRERED_MADE_WORLD'), reason='no made world named')
def test_on_the_row_s_places_every_door_person_sign_and_hidden_item_keeps_each_way_by_land_too():
    """Every walked cell of the made places taken as hidden at once (more than any house hides): what FireRed has there, its ways among them
    (doors and the map's edge), reaches what it reached, over everything walked and over land round the people."""
    world = os.environ['FIRERED_MADE_WORLD']

    def load(*parts):
        with open(os.path.join(world, *parts), encoding='utf-8') as f:
            return json.load(f)

    def reaches(walked, thing, need):
        seen = {c for c in [thing] + [(thing[0] + x, thing[1] + z) for x, z in behind.NEAR] if c in walked}
        todo = list(seen)
        for x, z in todo:
            for c in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if c in walked and c not in seen:
                    seen.add(c)
                    todo.append(c)
        return {n for n in need if n in seen or any((n[0] + x, n[1] + z) in seen for x, z in behind.NEAR)}

    with open(ROW, encoding='utf-8') as f:
        names = json.load(f)['areas']
    lost = []
    for name in names:
        if not os.path.isfile(os.path.join(world, 'zones', name + '.json')):
            continue
        zone, layers = load('zones', name + '.json'), []
        if os.path.isfile(os.path.join(world, 'layers', name + '.json')):
            layer = load('layers', name + '.json')
            layers = [layer] + layer.get('also', [])
        need = behind.needed(zone, layers)
        people = {tuple(c) for l in layers for k, c in l.get('cells', {}).items() if k.startswith('npc:')}
        walked = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c in '.~'}
        need |= {(x, z) for x, z in walked if x in (0, len(zone['cells'][z]) - 1) or z in (0, len(zone['cells']) - 1)}
        shut = behind.closed(zone['cells'], set(walked), need, people)
        land = {(x, z) for x, z in walked if zone['cells'][z][x] == '.'} - people
        for ground in (walked, land):
            lost += [(name, thing) for thing in need if not reaches(ground, thing, need) - shut <= reaches(ground - shut, thing, need)]
    assert not lost, lost[:12]


def test_what_is_read_from_the_south_alone_keeps_the_cell_south_of_it():
    """Seven Island Center's sign: FireRed reads it only facing north, and the rule kept it another side."""
    zone = dict(cells=['.....'] * 4, doors=[])
    need = behind.needed(zone, [dict(cells={}, acts=[dict(cell=[2, 1], behavior=0x87), dict(cell=[4, 1], behavior=0x9B)])])
    assert (2, 2) in need and (4, 2) not in need


def test_a_hidden_item_with_one_land_side_keeps_it_though_water_lies_beside_it():
    """Cape Brink's hidden item at FireRed (15,13): its only land side is the cell west of it, and the water north of it is no way to press it."""
    cells = ['######', '~~~~~#', '....##', '######']
    assert (2, 2) not in behind.closed(cells, {(2, 2)}, {(3, 2)})


@pytest.mark.skipif(not os.environ.get('FIRERED_MADE_WORLD'), reason='no made world named')
def test_cape_brink_s_hidden_item_keeps_its_land_side():
    with open(os.path.join(os.environ['FIRERED_MADE_WORLD'], 'zones', 'cape_brink.json'), encoding='utf-8') as f:
        zone = json.load(f)
    with open(os.path.join(os.environ['FIRERED_MADE_WORLD'], 'layers', 'cape_brink.json'), encoding='utf-8') as f:
        layer = json.load(f)
    layers = [layer] + layer.get('also', [])
    walked = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c in '.~'}
    people = {tuple(c) for l in layers for k, c in l.get('cells', {}).items() if k.startswith('npc:')}
    assert zone['cells'][13][14] == '.'
    assert (14, 13) not in behind.closed(zone['cells'], walked, behind.needed(zone, layers), people)


@pytest.mark.skipif(not os.environ.get('FIRERED_MADE_WORLD'), reason='no made world named')
def test_the_way_from_safari_west_s_entrances_to_the_secret_house_s_door_stays():
    """The secret house's giver (npc:1) stands in a room reached only over Safari West's ground: the door at (12,7) stays reached from the
    zone's ways in, over land round the people and with SURF, as far as it was."""
    world = os.environ['FIRERED_MADE_WORLD']
    with open(os.path.join(world, 'zones', 'safari_zone_west.json'), encoding='utf-8') as f:
        zone = json.load(f)
    with open(os.path.join(world, 'layers', 'safari_zone_west.json'), encoding='utf-8') as f:
        layer = json.load(f)
    layers = [layer] + layer.get('also', [])
    walked = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c in '.~'}
    people = {tuple(c) for l in layers for k, c in l.get('cells', {}).items() if k.startswith('npc:')}
    ways_in = [tuple(c) for d in zone['doors'] if d['to'].startswith('safari_zone_') for c in d['cells']]
    (door,), = [d['cells'] for d in zone['doors'] if d['to'] == 'safari_secret_house']

    def reached(ground):
        todo = [c for w in ways_in for c in [w] + [(w[0] + x, w[1] + z) for x, z in behind.NEAR] if c in ground]
        seen = set(todo)
        for x, z in todo:
            for c in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if c in ground and c not in seen:
                    seen.add(c)
                    todo.append(c)
        return any(c in seen for c in [tuple(door)] + [(door[0] + x, door[1] + z) for x, z in behind.NEAR])

    shut = behind.closed(zone['cells'], set(walked), behind.needed(zone, layers), people)
    land = {(x, z) for x, z in walked if zone['cells'][z][x] == '.'} - people
    assert reached(walked)
    for ground in (walked, land):
        assert not reached(ground) or reached(ground - shut)


def test_a_cell_behind_our_house_is_opened_only_where_an_eye_shows_him(tmp_path, monkeypatch):
    """BUG-5e1a7c12, Five Isle Meadow (15, 16): the porch's frame stood between two of the heights read, and the cell was opened at an eye
    that showed the top of his cap."""
    import numpy as np

    import make_zone
    quad = lambda a, b, c, d: [[a, b, c], [a, c, d]]
    cells = ['.', '#', '#', '#', '#']
    for high, shut in ((3.15, set()), (9.0, {(0, 0)})):
        house = quad((-3, 2.5, 1.4), (4, 2.5, 1.4), (4, 2.5, 5), (-3, 2.5, 5)) + quad((-3, 0, 1.8), (4, 0, 1.8), (4, high, 1.8), (-3, high, 1.8))
        monkeypatch.setattr(make_zone.unseen, 'parts', lambda path, house=house: [('wall', np.array(house, float))])
        monkeypatch.setattr(make_zone.behind, 'needed', lambda zone, layers: set())
        monkeypatch.setattr(make_zone.behind, 'closed', lambda cells, hid, need, people=(): set(hid))
        zone = dict(kind='town', cells=cells, heights=[[0] for _ in cells])
        row = dict(model='pieces/h.glb', at=[0, 0, 0], house='isle:door:0')
        assert make_zone.behind_houses(str(tmp_path), 'isle', zone, [row]) == shut, high
