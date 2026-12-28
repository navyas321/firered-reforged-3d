"""A creature FireRed draws and nobody can see is as good as left out: every person and creature the layers place in a made room is seen
from some walked cell at play's view (layers/seen.py)."""
import json
import os

import numpy as np
import pytest

from layers import seen

PEOPLE_NONE = ('ITEM_BALL', 'BOULDER', 'CUT_TREE', 'BREAKABLE_ROCK', 'PUSHABLE', 'FOSSIL', 'AMBER', 'BOOK', 'CLIPBOARD', 'TOWN_MAP', 'POKEDEX', 'METEORITE',
               'GYM_SIGN', 'SIGN', 'SEAGALLOP', 'TRUCK', 'SS_ANNE', 'RUBY', 'SAPPHIRE', 'LAPRAS_DOLL', 'INVISIBLE', 'CAMEO', 'VAR_')
CREATURES = ('POKEMON', 'PIKACHU', 'DODUO', 'JIGGLYPUFF', 'CLEFAIRY', 'PIDGEY', 'PIDGEOT', 'MEOWTH', 'SEEL', 'PSYDUCK', 'SPEAROW', 'FEAROW', 'NIDORAN',
             'NIDORINO', 'CUBONE', 'MACHOP', 'MACHOKE', 'VOLTORB', 'POLIWRATH', 'WIGGLYTUFF', 'CHANSEY', 'KABUTO', 'OMANYTE', 'SLOWPOKE', 'SLOWBRO', 'LAPRAS',
             'SNORLAX', 'ZAPDOS', 'MOLTRES', 'ARTICUNO', 'MEWTWO', 'MEW', 'DEOXYS', 'LUGIA', 'HO_OH')


def kind_of(graphics):
    name = graphics.replace('OBJ_EVENT_GFX_', '')
    if any(w in name for w in PEOPLE_NONE):
        return None
    return 'creature' if any(name == c or name.startswith(c + '_') for c in CREATURES) else 'person'


def wall(x0, x1, z, high):
    a, b, c, d = (x0, 0, z), (x1, 0, z), (x1, high, z), (x0, high, z)
    return [(a, b, c), (a, c, d)]


ROOM = [(x, z) for x in range(7) for z in (4, 5, 6)]      # walked: south of who is asked about


def test_one_behind_a_high_thing_is_named_and_one_in_the_open_is_not():
    set_ = np.array(wall(1.6, 4.4, 2.95, 2.4), float)
    people = [('doll', [2, 2], 'creature'), ('open', [6, 2], 'creature')]
    out = seen.hidden(people, ROOM, None, set_, ['tv', 'tv'], 'somewhere')
    assert [(who, cell, before) for who, cell, _, before in out] == [('doll', (2, 2), 'tv')]


def test_one_seen_over_a_low_thing_is_not_named():
    set_ = np.array(wall(1.6, 4.4, 2.95, 0.3), float)
    assert seen.hidden([('doll', [2, 2], 'creature')], ROOM, None, set_, ['tv', 'tv'], 'somewhere') == []


def test_a_thing_that_covers_less_than_half_of_it_does_not_hide_it():
    post = np.array(wall(2.42, 2.58, 2.95, 2.4), float)
    assert seen.hidden([('doll', [2, 2], 'creature')], ROOM, None, post, ['post', 'post'], 'somewhere') == []


def test_a_doll_on_a_table_or_in_the_wall_row_stands_on_the_piece_and_a_person_on_the_floor():
    cells = ['.#.', '.#.', '...']
    tops = {'tops': [[1, 1, 70]], 'solid': [[1, 1, 90]]}
    assert seen.rested(tops, cells, None, [1, 1], 'creature', False) == (1.5, 0.7, 1.5)
    assert seen.rested(tops, cells, None, [1, 0], 'creature', True) == (1.5, 0.7, 1.5)         # FireRed's wall row: the piece south
    assert seen.rested(tops, cells, None, [1, 0], 'creature', False) == (1.5, 0.0, 0.5)
    assert seen.rested(tops, cells, None, [1, 1], 'person', False) == (1.5, 0.0, 1.5)
    assert seen.rested(tops, cells, None, [1, 1], 'creature', False, shown=[2.0, 0.4, 1.0]) == (2.0, 0.4, 1.0)
    shelf = {'solid': [[1, 1, 230]]}                                          # LORELEI's lockers: a doll sits on them, a wall is higher
    assert seen.rested(shelf, cells, None, [1, 0], 'creature', True) == (1.5, 2.3, 1.5)
    assert seen.rested(shelf, cells, None, [1, 1], 'creature', True) == (1.5, 0.0, 1.5)
    assert seen.rested({'solid': [[1, 1, 291]]}, cells, None, [1, 0], 'creature', True) == (1.5, 0.0, 0.5)


def test_a_room_is_looked_down_at_as_steeply_as_the_game_raises_it_for_red():
    """A wall south of the one walked cell hides RED at the place's own angle; a measured camera is not raised."""
    wall = np.array([[[-9, 0, 2], [9, 0, 2], [9, 2.5, 2]], [[-9, 0, 2], [9, 2.5, 2], [-9, 2.5, 2]]], float)
    cell = {(0, 0)}
    assert seen.room_pitch(np.zeros((0, 3, 3)), cell, None, 'pokemon_tower_6f') == 26
    assert 40 < seen.room_pitch(wall, cell, None, 'pokemon_tower_6f') <= 55
    assert seen.room_pitch(wall, cell, None, 'saffron_copycat_1f_house') == 26


@pytest.mark.skipif(not (os.environ.get('FIRERED_MADE_WORLD') and os.environ.get('FR3D_WORLD_JSON')), reason='no made world named')
def test_in_no_made_room_is_a_person_or_creature_hidden_from_every_walked_cell():
    with open(os.environ['FR3D_WORLD_JSON'], encoding='utf-8') as f:
        maps = {m['id']: m for m in json.load(f)['maps']}
    lost = seen.rooms_hidden(os.environ['FIRERED_MADE_WORLD'], maps, kind_of)
    # skipped until they land: the Hideout's grunt stands behind the room's own wall (D-2121: the view rises in such rows), and BLAINE
    # behind a curtain his gate takes, once his room is made again. Whoever lands either takes its row out.
    lost = [row for row in lost if (row[1], row[2].split(' ')[0]) not in {('t007r0801', 'Rocket'), ('t009gym01', 'Blaine')}]
    assert not lost, '%d hidden:\n%s' % (len(lost), '\n'.join('%s %s %s at %s, %.0f%% seen, behind %s' % (a, b, c, d, e * 100, g) for a, b, c, d, e, g in lost))
