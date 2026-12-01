"""The things import and the game agree (0.10.5, BL-3184): every {"object": name} row of people-models.json is made by
import_letsgo_things.py under the key the game looks up (src/people_models.rs: thing_<name>), and the importer makes nothing the
table does not name. No Let's Go file is read.

usage: python tools/letsgo/test_things.py
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)


def test_the_importer_makes_what_the_table_names():
    import import_letsgo_things as things, import_letsgo_trainers as people
    table = json.load(open(people.TABLE, encoding='utf8'))
    named = sorted({r['object'] for r in table['kinds'].values() if r.get('object')})
    assert named == sorted(n for n, _ in things.THINGS), (named, things.THINGS)
    for name in named:
        row = next(r for r in table['kinds'].values() if r.get('object') == name)
        assert people.model_key(row, table['player']) == things.model_key(name) == 'thing_' + name
    assert all(bone.startswith('obj_') for _, bone in things.THINGS)


def test_the_people_import_leaves_object_rows_to_the_things_import():
    import import_letsgo_trainers as people
    table = json.load(open(people.TABLE, encoding='utf8'))
    keys = people.wanted(table)
    assert 'thing_fossil' in keys and keys['thing_fossil'].get('object') == 'fossil'


if __name__ == '__main__':
    test_the_importer_makes_what_the_table_names()
    test_the_people_import_leaves_object_rows_to_the_things_import()
    print('ok')
