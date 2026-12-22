"""dept5f-shelves-loose: the Department Store 5F's shelf units are made by rule, one cell deep, laid as whole copies down their runs."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as R  # noqa: E402

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')


def test_the_5fs_shelves_are_made_by_rule(tmp_path):
    with open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8') as f:
        data = json.load(f)
    assert R.made_how(data, 'CeladonCity_DepartmentStore_5F', 'shelf') == 'shelf'
    assert R.made_repeats('shelf') and not R.made_repeats('counter')
    size, ys = R.MAKERS['shelf'](str(tmp_path / 's.glb'), 2.0, 3.0)
    assert 1.8 < size[0] <= 2.0 and abs(size[1] - 1.0) < 1e-6, size      # one cell deep whatever the group: copies make the run
    assert ys[0] == 0.0 and 1.5 < ys[1] < 1.8
