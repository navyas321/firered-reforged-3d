"""The walls FireRed means a player not to see (layers/unseen_walls.py)."""
import json
import os

import pytest

import unseen_walls

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'data', 'world.json')


def place(piece, tileset='secondary/fuchsia_gym'):
    return dict(tilesets=['primary/building', tileset], tiles=['.X'], cells=[0x3281, 0x400 | piece])


def test_a_shut_piece_of_the_dotted_floor_is_an_unseen_wall():
    assert unseen_walls.walls(place(0x282)) == [(1, 0)]
    assert unseen_walls.walls(place(0x28f)) == [], 'the gym\'s own brick is seen'
    assert unseen_walls.walls(place(0x282, 'secondary/cave')) == [], 'the same number in another set is another picture'


def test_the_layer_of_a_place_with_unseen_walls_says_so(tmp_path):
    os.makedirs(tmp_path / 'layers')
    for name, firered in (('a', 'maze'), ('b', 'hall')):
        (tmp_path / 'layers' / (name + '.json')).write_text(json.dumps(dict(firered=firered)), encoding='utf-8')
    said = unseen_walls.lay(str(tmp_path), dict(maze=place(0x282), hall=place(0x28f)))
    read = {n: json.loads((tmp_path / 'layers' / (n + '.json')).read_text(encoding='utf-8')) for n in 'ab'}
    assert read['a']['unseen_walls'] is True and 'unseen_walls' not in read['b'] and said == ['a: FireRed draws none of its 1 walls']


@pytest.mark.skipif(not os.path.isfile(DATA), reason='no game data')
def test_only_fuchsia_gym_has_walls_firered_does_not_draw():
    with open(DATA, encoding='utf-8') as f:
        maps = json.load(f)['maps']
    assert {m['id']: len(unseen_walls.walls(m)) for m in maps if unseen_walls.walls(m)} == {'fuchsia_gym': 54}
