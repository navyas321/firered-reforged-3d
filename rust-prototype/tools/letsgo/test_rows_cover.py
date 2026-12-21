"""Rows at 1.2.2 must name every map the release import changes (D-1240: the release import confirms the list).
Compared: the shipped 1.2.1 assets against the line's import, scene sha256 and the height, walls and blocks files by content: 88 maps differ; every one is made
by a row at 1.2.2 except Mount Ember's summit, which the Sevii cliff row misses (it names the exterior, whose files do not change)."""
import glob
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

RECIPES = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')


def rows_at(at):
    out = {}
    for p in glob.glob(os.path.join(RECIPES, '*.json')):
        if os.path.basename(p).startswith('_'):
            continue
        j = json.load(open(p, encoding='utf-8'))
        if j.get('at') == at:
            out[j['id']] = j['areas']
    return out


def test_mount_embers_summit_is_made_again_by_a_row_at_1_2_2():
    import import_letsgo_field as f
    rows = rows_at('1.2.2')
    assert rows['mt-ember-summit-takes-the-cliff'] == ['mt_ember_summit']
    assert 'mt_ember_summit' in set(f.plan()) | set(f.sevii_made(f.world())), 'a map the importer makes'
    others = [k for k, v in rows.items() if 'mt_ember_summit' in v]
    assert others == ['mt-ember-summit-takes-the-cliff'], 'named once'
