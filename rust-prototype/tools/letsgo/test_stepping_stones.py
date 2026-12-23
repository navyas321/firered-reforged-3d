"""maps-one-by-one-ground (BUG-69753389): a road's stepping stones stay where the game redraws the ground under them (Routes 2, 5 and 8 lost theirs)."""
import gf2glb
import hole_lay
import import_letsgo_field as ilf

RES, ROOT = 2, (0, 0, 1)
STONE, SHEET = 'roadstone01_com', 'grass01_com_soil01_com'


def made_grid(height):
    return [[height] * (4 * RES + 1) for _ in range(4 * RES + 1)]


def laid_one(name, mark, walked):
    pos = [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0)]
    stones = hole_lay.stone_lay(mark, made_grid(walked), RES, ROOT)
    opened = gf2glb.lay_ground_faces([dict(material=0, faces=[0, 1, 2])], [name], pos, [(0.0, 1.0, 0.0)] * 3, [0.0] * 3, {}, [], {7: None, 3: None}, 3,
                                     stones, lambda pi, t, tri: False)
    return pos, opened


def test_a_stone_over_redrawn_ground_lies_on_the_walked_height():
    mark = [[True] * (4 * RES) for _ in range(4 * RES)]
    pos, opened = laid_one(STONE, mark, 0.5)
    used = {v for tris in opened.values() for t in tris for v in t}
    assert used and all(abs(pos[v][1] - (0.5 + hole_lay.STONE_OVER)) < 1e-6 for v in used)


def test_the_sheet_under_it_is_not_laid_and_an_unmarked_map_has_no_stone_lay():
    mark = [[True] * (4 * RES) for _ in range(4 * RES)]
    pos, opened = laid_one(SHEET, mark, 0.5)
    assert not opened and all(p[1] == 0.0 for p in pos)
    assert hole_lay.stone_lay(None, made_grid(0.0), RES, ROOT) is None
    assert hole_lay.stone_lay([[False]], made_grid(0.0), RES, ROOT) is None


def test_the_cut_takes_the_sheet_and_leaves_the_stone():
    cut = ilf.outdoor_cut_ground(True, True)
    assert cut(SHEET, 1.0) and not cut(STONE, 1.0)
    assert ilf.outdoor_cut_ground(False, False)(STONE, 1.0), 'where no stone is laid the cut is as it was'
