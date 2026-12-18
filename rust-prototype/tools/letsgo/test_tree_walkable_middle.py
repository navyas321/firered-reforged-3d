"""trees cause D (BUG-f7011e49): a tree whose middle stands on a cell one walks on was skipped by tree_fits, so its crown, hanging below head
height over walkable cells, was never cut (52 of 64 low-crown cells of the 1.1.0 files). The crown cut now runs on every tree wherever its middle
stands; the fit (move and scale) still runs only for a tree standing on a blocked cell. Made-up maps, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import import_letsgo_field as ilf  # noqa: E402
from test_footprint_fit import _tree_over_open_cells  # noqa: E402


def _run(tiles, crown_y):
    part = dict(_tree_over_open_cells(crown_y), kind='tree')
    fm = dict(tiles=tiles)
    md = dict(shift={}, root=(0.0, 0.0))
    trim, logs = set(), []
    out = ilf.tree_fits(md, [part], fm, lambda x, z: 0.0, logs.append, 'm', lambda t: 0.0, trim)
    return part, out, md, trim, logs


def test_a_low_crown_over_open_cells_is_cut_though_the_tree_stands_on_a_walkable_cell():
    part, out, md, trim, logs = _run(['.....'] * 5, 1.0)
    assert trim, 'the crown below head height over walkable cells is cut wherever the middle stands'
    assert out == [part] and not md['shift'], 'the tree itself is not moved or scaled: only the crown triangles go'
    assert any('cut away' in l for l in logs)


def test_a_crown_above_head_height_is_left_on_a_walkable_cell():
    _, _, _, trim, _ = _run(['.....'] * 5, 2.4)
    assert not trim, 'nothing hangs below head height'


def test_a_tree_on_a_blocked_cell_still_takes_the_fit_first():
    # the middle cell blocked: unchanged behaviour (fit by scale, or cut when no scale clears)
    part, out, md, trim, logs = _run(['.....', '.....', '..X..', '.....', '.....'], 1.0)
    assert md['shift'] or trim, 'the blocked-cell branch still acts'


ROW = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'trees-on-a-walkable-cell-lose-their-low-crown.json')


def test_the_setup_row_names_only_maps_this_importer_makes_that_are_not_caves():
    import json
    assert os.path.exists(ROW), 'the row is missing'
    row = json.load(open(ROW, encoding='utf-8'))
    rows = ilf.plan()
    reach = [m for m in ilf.MAPS if m in rows and not any(r['cave'] for r in rows[m])]   # released maps too: their own step takes the same rule
    assert row['areas'] and row['areas'] == sorted(row['areas']), 'the maps measured on the 1.1.0 files, sorted'
    assert all(a in reach for a in row['areas']), 'a map the rule cannot reach (a cave) is named'
    assert row['at'] in ('1.2.0', '1.3.0')
