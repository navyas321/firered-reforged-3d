"""Setup's rows for wave 0's six zones: written, and reached only by their own switch (the group's place in _order.json)."""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROWS = os.path.join(HERE, '..', '..', '..', '..', 'installer', 'recipes')
LAYERS = os.path.join(HERE, '..', 'layers', 'rows')


def read(*path):
    with open(os.path.join(*path), encoding='utf-8') as f:
        return json.load(f)


def test_the_six_zones_are_the_ones_the_layers_stand_on():
    row = read(ROWS, 'letsgo_world', 'w0-pallet-six-zones.json')
    # Wave 0's six, each with its own rows file; the layers hold rows for every place of the later waves too.
    assert row['areas'] == ['road001', 't001r0101', 't001r0102', 't001r0201', 't001r0301', 'town001']
    assert all(os.path.isfile(os.path.join(LAYERS, a + '.json')) for a in row['areas'])
    assert row['id'] == 'w0-pallet-six-zones' and row['at'] == '2.0.0'


def test_the_world_group_is_not_in_setups_table_until_it_is_switched_on():
    assert read(ROWS, 'letsgo_world', '_group.json')['folder'] == 'assets/letsgo/world'
    assert 'letsgo_world' not in read(ROWS, '_order.json')['groups']


def test_the_world_s_row_says_all_of_it_and_the_screen_has_its_words():
    assert read(ROWS, 'letsgo_world', 'w1-whole-world.json')['areas'] == 'all'
    group = read(ROWS, 'letsgo_world', '_group.json')
    assert group['adds'] and group['without']
