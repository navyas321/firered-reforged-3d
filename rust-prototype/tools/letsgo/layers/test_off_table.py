"""A thing FireRed has on something (its cell shut, floor beside it: a table, a desk) stands on a made part that holds a thing."""
import off_table

PLACE = {'tiles': ['XXXX', '.X..', '....'], 'npcs': [{'local_id': 1, 'graphics': 'X_ITEM_BALL', 'at': [1, 1]}, {'local_id': 2, 'graphics': 'X_SCIENTIST', 'at': [1, 0]},
                                                    {'local_id': 3, 'graphics': 'X_POKEDEX', 'at': [3, 0]}]}
TABLE = {'name': 'room/obj/balltable7_1', 'cells': [[5, 5]]}


def test_a_thing_on_a_table_that_stands_on_no_holder_is_named():
    zone = {'furniture': [TABLE, {'name': 'room/obj/plant01', 'cells': [[6, 6]]}]}
    on = {'cells': {'npc:1': [6, 6], 'npc:2': [7, 7], 'npc:3': [8, 8]}}
    assert off_table.off(PLACE, on, zone) == [(1, 'X_ITEM_BALL', (6, 6)), (3, 'X_POKEDEX', (8, 8))], 'a person is no thing'


def test_a_thing_on_a_holder_and_one_on_the_floor_are_not():
    zone = {'furniture': [TABLE]}
    assert off_table.off(PLACE, {'cells': {'npc:1': [5, 5], 'npc:2': [0, 0], 'npc:3': [5, 5]}}, zone) == []


def test_a_thing_the_layer_has_no_cell_for_is_left_to_the_layer_s_own_count():
    assert off_table.off(PLACE, {'cells': {}}, {'furniture': []}) == []
