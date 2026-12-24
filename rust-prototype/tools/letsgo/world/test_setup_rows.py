"""Setup's rows for wave 0's six zones: written, and reached only by their own switch (the group's place in _order.json)."""
import json
import shutil
import sys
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


def test_the_world_group_is_in_setups_table():
    # (switched on with the game's own default, D-1538: until then this asserted it was not there)
    assert read(ROWS, 'letsgo_world', '_group.json')['folder'] == 'assets/letsgo/world'
    assert 'letsgo_world' in read(ROWS, '_order.json')['groups']


def test_the_world_s_row_says_all_of_it_and_the_screen_has_its_words():
    assert read(ROWS, 'letsgo_world', 'w1-whole-world.json')['areas'] == 'all'
    group = read(ROWS, 'letsgo_world', '_group.json')
    assert group['adds'] and group['without']


def test_switched_on_the_table_holds_the_world_group_with_its_rows(tmp_path):
    """The switch is one word in _order.json: with it, the joined table (join_recipes) carries the world's group, its two rows and its words."""
    sys.path.insert(0, os.path.join(HERE, '..', '..', '..', '..', 'tools'))
    import join_recipes
    into = tmp_path / 'recipes'
    shutil.copytree(ROWS, into)
    order = read(str(into), '_order.json')
    assert order['groups'].count('letsgo_world') == 1
    (group,) = [g for g in json.loads(join_recipes.join(str(into)))['recipes'] if g['group'] == 'letsgo_world']
    assert group['stages'] == ['import_letsgo_world.py'] and group['adds'] and group['without']
    # A later change of made files adds its own row (FORM.md "Recipe rows"): the two of the switch are among them, no id twice.
    ids = [r['id'] for r in group['rows']]
    assert {'w0-pallet-six-zones', 'w1-whole-world'} <= set(ids) and len(ids) == len(set(ids))
    assert [r['areas'] for r in group['rows'] if r['id'] == 'w1-whole-world'] == ['all']


def test_an_update_from_2_0_0_makes_every_place_again():
    """The maker's mends since 2.0.0 was cut reach most of the world: MADE is above 2.0.0's 54, and 2.0.1's row runs the world's step."""
    row = read(ROWS, 'letsgo_world', 'w2-mends-since-2-0-0.json')
    assert row['areas'] == 'all' and row['at'] == '2.0.1' and row['id'] == 'w2-mends-since-2-0-0'
    sys.path.insert(0, os.path.join(HERE, '..'))
    import make_zone
    assert make_zone.MADE > 54
