"""Every map of the field importer's table MAPS is either placed (a row of `models` in letsgo_roots.json) or written down as not placed yet
(an entry of its `todo`, with its why), or is a harbour the importer makes by its own rule (HARBOUR_MAPS), or a cave floor it writes down as having no Let's Go row (NO_LETSGO_ROW, D-899): the importer takes a map up only when
the table has its row, so a map in MAPS with neither is skipped without a word and the game draws FireRed's own block scenery there (the
12-09 import had Safari Zone East, North and West in that state, and nothing said so). The next such map fails
here by name. No game file needed.
usage: python test_maps_have_a_row.py   (or pytest)
"""
import ast
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def table(name):
    """A module-level dict or tuple of the importer, read from its source (the module's own imports need a Let's Go RomFS)."""
    tree = ast.parse(open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read())
    for node in tree.body:
        if isinstance(node, ast.Assign) and any(getattr(t, 'id', None) == name for t in node.targets):
            v = node.value
            return [k.value for k in v.keys] if isinstance(v, ast.Dict) else [e.value for e in v.elts]
    raise AssertionError(f'{name} is not a module-level table of import_letsgo_field.py')


def test_every_map_of_the_table_is_placed_or_written_down():
    roots = json.load(open(os.path.join(HERE, 'letsgo_roots.json'), encoding='utf-8'))
    placed = {r['map'] for r in roots['models']}
    written = {t['map']: t['why'] for t in roots['todo']}
    harbours = set(table('HARBOUR_MAPS')) | set(table('NO_LETSGO_ROW'))   # NO_LETSGO_ROW (D-899): cave floors Let's Go redrew, drawn from the kit
    maps = table('MAPS')
    assert len(maps) > 50, 'MAPS was not read'
    loose = [m for m in maps if m not in placed and m not in written and m not in harbours]
    assert not loose, f'maps of MAPS with no row in letsgo_roots.json `models`, no `todo` entry and no harbour rule: {loose}'
    # A written entry says why in words, and is for a map of the table that is not placed (a placed map's entry is removed).
    for m, why in written.items():
        assert m in maps, f'todo entry {m} is no map of MAPS'
        assert m not in placed, f'todo entry {m} is placed: remove the entry'
        assert len(why) > 40, f'todo entry {m} says nothing'


def test_the_check_names_a_map_with_no_row():
    # The check's own proof: a table with one unplaced, unwritten map is caught by name.
    placed, written, harbours, maps = {'a'}, {'b': 'x' * 50}, set(), ['a', 'b', 'c']
    assert [m for m in maps if m not in placed and m not in written and m not in harbours] == ['c']


if __name__ == '__main__':
    test_every_map_of_the_table_is_placed_or_written_down()
    test_the_check_names_a_map_with_no_row()
    print('ok')
