"""cave-floor-slabs (Victory Road 1F's torn, folded floor): in a cave a walked cell keeps no step inside. The model's cliff lines and crevices ran through walked
cells (samples 0.72, -0.02, 0.84 side by side), and the straightening of a walked cell's ground ran out of doors only. Made-up grid, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as f  # noqa: E402

RES = 4
COLUMN = [1.0] * 4 + [1.0, 0.72, -0.02, 0.84] + [1.0] * 4      # three walked cells; a crevice runs through the middle one


def made():
    fm = {'id': 't', 'tiles': ['...', '...', '...'], 'connections': []}
    return fm, [[v] * 12 for v in COLUMN]


def step_inside(g, z):
    return max(abs(g[j][i] - g[j + 1][i]) for i in range(12) for j in range(z * RES, (z + 1) * RES - 1))


def test_in_a_cave_a_walked_cell_holds_no_step_whether_or_not_the_levelling_moved_it():
    fm, g = made()
    level = [r[:] for r in g]
    assert step_inside(g, 1) > 0.25
    f.straighten_risers(fm, g, level, RES, log=lambda *_: None, every=True)
    assert step_inside(g, 1) <= 0.25 and f.riser_cells(fm, g, level, RES, every=True) == set(), g


def test_out_of_doors_a_step_the_levelling_did_not_move_is_the_models_own_kerb():
    fm, g = made()
    level = [r[:] for r in g]
    f.straighten_risers(fm, g, level, RES, log=lambda *_: None)
    assert g == level


def test_the_importer_straightens_a_caves_cells_too():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as fh:
        src = fh.read()
    assert 'things_grid = straighten_cave_floor(fm, grid, level, res, log=log, skip=lost, made=made)' in src
