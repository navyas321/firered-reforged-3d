"""Route 16's dark sheet (1.3.3): a walked cell with no model ground in part wore the game's own darker lawn beside the model's. It wears the model's lawn.
Made-up cells: no game file. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_lawn_beside.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402

LAWN = 'grass01_com'
PATH = 'tile01_01_area03'


def test_a_half_bare_cell_beside_the_models_lawn_is_laid_with_its_picture(tmp_path):
    fm = dict(tiles=['....'], behaviors=[0] * 4)
    res = 2
    model = str(tmp_path / 'model.glb')
    hr.write_walk(model, [((0, 0), LAWN), ((3, 0), PATH)], {}, [], [[0.0] * 4], 1)      # cells 1 and 2 have no model ground
    grid = [[0.0] * 8 for _ in range(res)]
    holes = [[2 <= i < 6 for i in range(8)] for _ in range(res)]
    out = str(tmp_path / 'made_up_walk.glb')
    info, cells = hr.lawn_beside(out, fm, [model], grid, holes, res)
    assert info and os.path.exists(out)
    assert (1, 0) in cells, cells      # the cell beside the lawn
    assert not any(holes[j][i] for j in range(res) for i in (2, 3))
    assert (3, 0) not in cells and (0, 0) not in cells      # ground of its own: nothing laid on it


def test_a_bare_cell_nearer_the_path_than_the_lawn_stays_the_games(tmp_path):
    fm = dict(tiles=['...'], behaviors=[0] * 3)
    model = str(tmp_path / 'model.glb')
    hr.write_walk(model, [((0, 0), PATH)], {}, [], [[0.0] * 3], 1)
    holes = [[False, True, True]]
    info, cells = hr.lawn_beside(str(tmp_path / 'x_walk.glb'), fm, [model], [[0.0] * 3], holes, 1)
    assert info is None and cells == [] and holes == [[False, True, True]]
