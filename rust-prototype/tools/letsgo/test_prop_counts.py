"""safari-bench: the log line that prints rule P's own sample count per prop (import_letsgo_field.prop_counts). Made-up parts: no game file."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import import_letsgo_field as f  # noqa: E402


def test_a_bench_over_a_walked_cell_prints_its_samples_there_and_what_rule_p_did():
    fm = dict(tiles=['...', '.X.', '...'], behaviors=[0] * 9)
    # one prop standing over cell (0, 0): a box 0.4 high filling its left half
    tris = [('bench', ((0.0, 0.3, 0.0), (0.5, 0.3, 0.0), (0.0, 0.3, 0.9))), ('bench', ((0.5, 0.3, 0.0), (0.5, 0.3, 0.9), (0.0, 0.3, 0.9)))]
    part = dict(key=1, kind='prop', tris=tris, centre=(0.25, 0.45), low=0.3, bbox=(0.0, 0.5, 0.0, 0.9))
    lines = f.prop_counts([part], fm, lambda x, z: 0.0, None, None, set(), dict(moved={}, gone=set(), cut=[]))
    assert len(lines) == 1 and 'rule P count: prop' in lines[0] and '((0, 0),' in lines[0] and 'rule P nothing' in lines[0], lines
    assert f.prop_counts([part], fm, lambda x, z: 0.0, None, None, {1}, dict(moved={}, gone=set(), cut=[]))[0].count('kept whole True') == 1
    assert f.prop_counts([], fm, lambda x, z: 0.0, None, None, set(), dict(moved={}, gone=set(), cut=[])) == []
