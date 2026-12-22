"""The released 1.3.1 row of ground-holes-uncut (the rule itself is replaced by lay by default, design family G)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))


def test_the_setup_row_names_thirty_eight_table_maps_with_no_cave_row():
    import json
    import import_letsgo_field as ilf
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                       'a-hole-in-the-ground-the-model-nearly-reaches-is-not-cut.json')
    j = json.load(open(row, encoding='utf-8'))
    assert j['at'] == '1.3.1' and len(j['areas']) == 38 and j['areas'] == sorted(j['areas'])
    rows = ilf.plan()
    for m in j['areas']:
        assert m in ilf.MAPS and m in rows, m
        assert not any(r['cave'] for r in rows[m]), m
