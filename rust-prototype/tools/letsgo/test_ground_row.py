"""ground-one-height (design family G): the one row of the change names every outdoor map with a model, by the rule. A released map (Pallet, Route 1)
is made by the released importer, which none of this touches."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))


def test_the_ground_row_names_every_outdoor_map_with_a_model():
    import import_letsgo_field as ilf
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                        'the-ground-is-finished-before-it-is-cut.json')
    row = json.load(open(path, encoding='utf-8'))
    plan = ilf.plan()
    assert row['areas'] == sorted(m for m in ilf.MAPS if m in plan and not ilf.MAPS[m].get('released') and not any(r['cave'] for r in plan[m]))
