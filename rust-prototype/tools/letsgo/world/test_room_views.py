"""One behind a room's own wall is shown by a view that rises on the cells he is asked from, and only there (BUG-5e1a7c31, D-2123)."""
import json
import os

import numpy as np
import pytest

from world import room_views, sightline

ROOM = {'box': [-6.0, -6.0, 40.0, 40.0], 'eye': [0.0, 9.12, 7.24], 'look': [1.0, 0.0], 'fov': 35.0}      # Let's Go's, of a Hideout floor


def wall(x0, x1, z0, z1, high=1.8):
    """The two faces and the top of a wall standing from z0 to z1."""
    def quad(a, b, c, d):
        return [(a, b, c), (a, c, d)]
    out = []
    for z in (z0, z1):
        out += quad((x0, 0, z), (x1, 0, z), (x1, high, z), (x0, high, z))
    out += quad((x0, high, z0), (x1, high, z0), (x1, high, z1), (x0, high, z1))
    return np.array(out, float)


def body(cell, ask):
    return {'cell': list(cell), 'kind': 'person', 'ask': [list(c) for c in ask]}


def seen(cameras, cell, who, triangles):
    points = room_views.body_points((who[0] + 0.5, 0.0, who[1] + 0.5), 'person')
    return room_views.seen_from(sightline.taken(cameras, cell), cell, None, points, triangles)


def test_one_behind_a_high_wall_is_seen_from_the_cells_beside_him_and_the_rest_of_the_room_keeps_its_camera():
    cells, set_ = ['.' * 14, '.' * 14, '#' * 14], wall(0, 14, 2, 3)
    who, ask = (3, 1), [(2, 1), (4, 1), (3, 0)]
    assert all(seen([ROOM], c, who, set_) < 0.5 for c in ask), 'hidden under the room\'s own camera'
    rows = room_views.of_room([ROOM], cells, None, [body(who, ask)], set_)
    assert len(rows) == 1
    assert all(seen([ROOM] + rows, c, who, set_) >= 0.5 for c in ask), rows
    # A cell behind the same wall with nobody hidden near it keeps the room's own camera.
    assert sightline.taken([ROOM] + rows, (10, 1)) == ROOM
    assert room_views.of_room([ROOM], cells, None, [], set_) == []
    # One who stands a row further from the wall is seen: nothing rises.
    assert room_views.of_room([ROOM], cells, None, [body((3, 0), [(2, 0), (4, 0)])], set_) == []


def test_the_grunt_of_the_hideout_s_first_basement():
    # t007r0801's rows 16 to 19 and Let's Go's camera there; row 19 is the room's own wall, 1.8 high from x 3.2 to 10.9.
    rows_ = ['  #.......###...##...##.#..#  ', '  #.......###...##.........#  ', '  #........##...##.........#  ',
             '  #################..#######  ']
    cells = [' ' * 30] * 16 + rows_
    camera = {'box': [-6.0, 2.0, 34.0, 34.0], 'eye': [0.0, 9.12, 7.24], 'look': [1.0, 0.0], 'fov': 35.0}
    set_ = wall(3.2, 10.91, 19, 20)
    ask = [(7, 18), (9, 18), (8, 17)]
    assert all(seen([camera], c, (8, 18), set_) < 0.5 for c in ask)
    out = room_views.of_room([camera], cells, None, [body((8, 18), ask)], set_)
    assert len(out) == 1
    assert all(seen([camera] + out, c, (8, 18), set_) >= 0.5 for c in ask), out
    # a step early (the Route 23 rule's ease), and not over the room
    x0, z0, x1, z1 = out[0]['box']
    assert (x0, z0, x1, z1) == (6, 16, 11, 19), out


def test_the_step_a_box_is_led_by_takes_no_cell_one_is_spoken_to_from_over_a_counter():
    cells, set_ = ['.' * 14, '.' * 14, '#' * 14], wall(0, 14, 2, 3)
    who, ask = (3, 1), [(2, 1), (4, 1), (3, 0)]
    plain = room_views.of_room([ROOM], cells, None, [body(who, ask)], set_)[0]['box']
    cell = (plain[0], 1)
    assert cell not in ask, 'led a step west of the cells asked: %s' % plain
    # One stands two cells north of that led step, a counter between: from there he keeps the room's own camera.
    clerk = (plain[0], -1)
    cells = ['.' * plain[0] + '#' + '.' * (13 - plain[0]), *cells[1:]]
    assert cell in room_views.across([clerk], set(sightline.walked_of(cells)))
    rows = room_views.of_room([ROOM], cells, None, [body(who, ask)], set_, people=[clerk])
    assert sightline.taken([ROOM] + rows, cell) == ROOM, rows
    assert all(seen([ROOM] + rows, c, who, set_) >= 0.5 for c in ask), rows


def test_the_maker_writes_the_raised_view_into_the_room_s_zone(tmp_path, monkeypatch):
    from world import make_zone
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'models').mkdir()
    (tmp_path / 'models' / 'r.glb').write_bytes(b'')
    (tmp_path / 'layers' / 'r.json').write_text(json.dumps({'bodies': [body((3, 1), [(2, 1), (4, 1), (3, 0)])]}))
    monkeypatch.setattr(make_zone.unseen, 'parts', lambda path: [('wall', wall(0, 14, 2, 3))])
    zone = {'zone': 'r', 'cells': ['.' * 14, '.' * 14, '#' * 14], 'cameras': [ROOM]}
    out = make_zone.viewed_over_walls(str(tmp_path), 'r', zone, lambda line: None)
    assert len(out['cameras']) == 2 and json.loads((tmp_path / 'zones' / 'r.json').read_text())['cameras'] == out['cameras']
    assert make_zone.viewed_over_walls(str(tmp_path), 'r', out, lambda line: None) is out, 'made again, it adds nothing'


def test_a_room_made_again_gets_the_row_the_rule_makes_now_not_the_one_it_held(tmp_path, monkeypatch):
    """BUG-5e1a7c7f: Viridian's Center kept its box of before the counter's rule (its file of 12-31 12:18): handed the zone's cameras
    with its own earlier row among them, the maker found the one behind the wall seen already and wrote nothing."""
    from world import make_zone
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'models').mkdir()
    (tmp_path / 'models' / 'r.glb').write_bytes(b'')
    who, ask = (3, 1), [(2, 1), (4, 1), (3, 0)]
    (tmp_path / 'layers' / 'r.json').write_text(json.dumps({'bodies': [body(who, ask)]}))
    monkeypatch.setattr(make_zone.unseen, 'parts', lambda path: [('wall', wall(0, 14, 2, 3))])
    zone = {'zone': 'r', 'cells': ['.' * 14, '.' * 14, '#' * 14], 'cameras': [ROOM]}
    now = make_zone.viewed_over_walls(str(tmp_path), 'r', zone, lambda line: None)['cameras'][1]
    old = dict(now, box=[now['box'][0] - 3, now['box'][1], now['box'][2] + 3, now['box'][3]])      # a wider box of an older rule
    assert room_views.raised_rows([ROOM, old]) == [old] and room_views.raised_rows([ROOM]) == []
    out = make_zone.viewed_over_walls(str(tmp_path), 'r', dict(zone, cameras=[ROOM, old]), lambda line: None)
    assert out['cameras'] == [ROOM, now], out['cameras']


def test_no_raised_box_holds_a_cell_one_is_spoken_to_from_over_a_counter_though_another_is_asked_from_it():
    """Four Marts: one stands beside the clerk's cell and is asked from it; the view raised for him took the clerk's talk too."""
    cells, set_ = ['.' * 14, '.' * 14, '#' * 14], wall(0, 14, 2, 3)
    who, ask = (3, 1), [(2, 1), (4, 1), (3, 0)]
    clerk = (4, -1)
    cells = ['....#.........', *cells[1:]]
    assert (4, 1) in room_views.across([clerk], set(sightline.walked_of(cells)))
    rows = room_views.of_room([ROOM], cells, None, [body(who, ask)], set_, people=[clerk])
    assert rows and sightline.taken([ROOM] + rows, (4, 1)) == ROOM, rows
    assert seen([ROOM] + rows, (2, 1), who, set_) >= 0.5, 'from his other side he is still shown'


def test_one_asked_from_beside_a_counter_alone_gets_no_box():
    cells, set_ = ['....#.........', '.' * 14, '#' * 14], wall(0, 14, 2, 3)
    assert room_views.of_room([ROOM], cells, None, [body((3, 1), [(4, 1)])], set_, people=[(4, -1)]) == []


@pytest.mark.skipif(not os.environ.get('FIRERED_MADE_WORLD'), reason='a made world')
def test_no_made_room_has_a_raised_box_over_a_cell_spoken_from_over_a_counter():
    """BUG-5e1a7c7f: the nurse's and the clerk's talk take the room's own camera in every room of a made world."""
    world = os.environ['FIRERED_MADE_WORLD']
    found = []
    for name in sorted(os.listdir(os.path.join(world, 'layers'))):
        path = os.path.join(world, 'zones', name)
        if not os.path.isfile(path):
            continue
        with open(path, encoding='utf-8') as f:
            zone = json.load(f)
        with open(os.path.join(world, 'layers', name), encoding='utf-8') as f:
            layer = json.load(f)
        people = [c for who, c in layer.get('cells', {}).items() if who.startswith('npc:')]
        kept = room_views.across(people, set(sightline.walked_of(zone['cells']))) if zone.get('cameras') else set()
        found += [(name, row['box'], c) for row in room_views.raised_rows(zone.get('cameras', [])) for c in sorted(kept)
                  if row['box'][0] <= c[0] < row['box'][2] and row['box'][1] <= c[1] < row['box'][3]]
    assert not found, found


def test_a_pokemon_center_has_no_raised_view(tmp_path, monkeypatch):
    """BUG-5e1a7cc1: in a Center's lower rows the camera stood almost overhead, a box raised for one behind the room's wall; RED's view
    keeps its height in every walked cell of a Center, and a box raised before goes."""
    import json
    import make_zone
    theirs = {'box': [0, 0, 10, 10], 'eye': [0.0, 2.44, 4.395], 'look': [1.333, 0.0], 'fov': 35.0}
    ours = {'box': [2, 5, 5, 8], 'eye': [0.0, 5.592, 1.55], 'look': [1.333, 0.0], 'fov': 35.0}
    assert make_zone.room_views.raised_rows([theirs, ours]) == [ours]
    for folder in ('layers', 'models', 'zones'):
        (tmp_path / folder).mkdir()
    (tmp_path / 'models' / 'c.glb').write_bytes(b'')
    (tmp_path / 'layers' / 'c.json').write_text(json.dumps({'firered': 'viridian_center', 'bodies': [['npc:3', 'person', [3, 6], [[3, 7]]]]}), encoding='utf-8')
    monkeypatch.setattr(make_zone.unseen, 'parts', lambda *_: [])
    monkeypatch.setattr(make_zone.room_views, 'of_room', lambda *a, **k: [ours])
    zone = {'cells': ['..........'] * 10, 'cameras': [theirs, ours]}
    got = make_zone.viewed_over_walls(str(tmp_path), 'c', zone, lambda *_: None)
    assert got['cameras'] == [theirs]
