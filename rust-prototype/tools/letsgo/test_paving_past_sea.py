"""BUG-ff9383fb (Vermilion's gangway): a town's paving carried past the map's last row lay torn on the sea. Made-up cells: no game file.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_paving_past_sea.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402
import wet_rules  # noqa: E402
import world_fit  # noqa: E402

PAVE, PLANKS = 'tile03_01_area09', 'roadbrige01_area09'


def left(path):
    return sorted({(m.split('|')[0], round(sum(v[0] for v in t) / 3), round(sum(v[2] for v in t) / 3)) for _, m, t in world_fit.glb_triangles(path, materials=True)})


def made(tmp_path, rows):
    path = str(tmp_path / 'm.glb')
    hr.write_walk(path, [((0, 0), PAVE), ((1, 1), PAVE), ((2, 1), PLANKS)], {}, [], [[0.0] * 3] * 2, 1)
    return path, dict(tiles=rows)


def test_paving_past_a_side_that_opens_on_the_sea_is_taken_off_and_planks_stay(tmp_path):
    path, fm = made(tmp_path, ['WWW'])      # one row: cells (1, 1) and (2, 1) are past its south edge, which is sea
    assert wet_rules.cut_paving_past_sea([path], fm) == 2
    assert left(path) == [(PLANKS, 2, 1), (PAVE, 0, 0)], left(path)


def test_paving_past_a_side_of_land_stays(tmp_path):
    path, fm = made(tmp_path, ['...'])
    assert wet_rules.cut_paving_past_sea([path], fm) == 0
