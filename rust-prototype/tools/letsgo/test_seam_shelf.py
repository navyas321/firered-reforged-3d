"""BUG-3ef82d8b: the wide sheet at roof height west of Saffron Connection. Its blocked north row was given Route 5's height, 4.3 over its own ground:
a level one-cell shelf across the whole map, in the air over its trees and buildings."""
import json
import os

import import_letsgo_field as field

W, H = 4, 3


def made(theirs):
    """A map of walls under a neighbour of walls whose height is `theirs`; its own ground stands at 2.22. Returns its height grid after the rule."""
    fm = dict(id='under', tiles=['X' * W] * H, connections=[dict(direction='up', offset=0, map='over')])
    over = dict(id='over', tiles=['X' * W] * H, connections=[dict(direction='down', offset=0, map='under')])
    grid = [[2.22] * W for _ in range(H)]
    nb = dict(res=1, grid=[[theirs] * W for _ in range(H)])
    field.level_shared_rock(fm, grid, 1, dict(under=fm, over=over), dict(over=nb), log=lambda s: None)
    return grid


def test_a_border_row_is_not_lifted_into_a_shelf_over_its_own_map():
    assert made(6.49)[0] == [2.22] * W


def test_a_shared_border_still_takes_one_height():
    assert made(3.48)[0] == [3.48] * W and made(1.09)[0] == [1.09] * W


def test_the_setup_row_names_every_map_the_limit_changes():
    """The borders whose rock stood more than ROCK_SHELF from the map's own ground and took the neighbour's height, counted by the rule over every map's
    height grid and world.json's connections (made files, so the list is kept here): Route 22 | Viridian 2.5, Saffron Connection | Routes 5 and 7 4.27 and
    2.72, Water Path | Ruin Valley 2.73. A player's update makes each of them again."""
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'a-border-is-not-lifted-into-a-shelf-over-its-own-map.json')
    with open(row, encoding='utf-8') as f:
        assert json.load(f)['areas'] == ['route22', 'saffron_connection', 'water_path']
