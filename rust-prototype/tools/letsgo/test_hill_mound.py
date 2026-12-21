"""hill-foot-lime: blocked hill cells are one grass mound made by rule (hill_mound.py)."""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules  # noqa: E402
import hill_mound  # noqa: E402


def block(x0, z0, w, h):
    return {(x, z) for x in range(x0, x0 + w) for z in range(z0, z0 + h)}


def test_a_block_of_blocked_cells_is_a_mound_with_a_flat_top_and_sloping_edges():
    drawn, tops = hill_mound.plan(block(0, 0, 5, 4))
    assert drawn == block(0, 0, 5, 4), 'every cell of a 5 x 4 block touches a top corner: nothing is dropped'
    assert tops == block(0, 0, 4, 3)
    quads = hill_mound.quads(drawn, tops, lambda x, z: 0.0)
    ys = {(round(x, 1), round(z, 1)): round(y, 3) for four in quads for x, y, z in four}
    assert ys[(1.5, 1.5)] == round(hill_mound.TOP + hill_mound.LIFT, 3), 'an inner corner stands at the top'
    assert ys[(-0.5, -0.5)] == hill_mound.LIFT, 'the outer corner is on the sheet'
    middle = [four for four in quads if four[0][0] == 1.5 and four[0][2] == 1.5]
    assert middle and all(abs(y - (hill_mound.TOP + hill_mound.LIFT)) < 1e-9 for _, y, _ in middle[0]), 'a top cell is flat'
    edge = [four for four in quads if four[0][0] == -0.5 and four[0][2] == 1.5][0]
    assert len({round(y, 3) for _, y, _ in edge}) == 2, 'an edge cell slopes from the top to the sheet'


def test_a_group_under_the_least_size_or_with_no_top_corner_keeps_its_rocks():
    assert hill_mound.plan(block(0, 0, 3, 3)) == (set(), set()), 'nine cells are no hill'
    assert hill_mound.plan(block(0, 0, 14, 1)) == (set(), set()), 'a wall a cell wide has no top corner'
    drawn, _ = hill_mound.plan(block(0, 0, 5, 4) | {(7, 0), (8, 0)})
    assert (7, 0) not in drawn and (8, 0) not in drawn, 'a separate small group beside the hill is not part of it'


def test_the_made_mound_file_holds_the_quads_in_the_one_material():
    drawn, tops = hill_mound.plan(block(0, 0, 4, 4))
    path = os.path.join(tempfile.mkdtemp(), 'hill.glb')
    info = hill_mound.write(path, hill_mound.quads(drawn, tops, lambda x, z: 0.0), 'greenblend01_com', (0.25, 0.0, 0.0, 0.25), None)
    assert info['meshes'] == 1
    tris = list(harbour_rules.triangles_uv(path))
    assert len(tris) == 2 * len(drawn) and {name for name, _, _ in tris} == {'greenblend01_com'}
    assert max(v[1] for _, tri, _ in tris for v in tri) > hill_mound.TOP


def test_a_mountain_of_stone_metatiles_keeps_its_rocks_and_a_bush_hill_is_a_mound():
    w, h = 6, 5
    fm = dict(tiles=[[0] * w for _ in range(h)], cells=[900 if x < 3 else 113 for z in range(h) for x in range(w)], bush_metatiles=[900], stone_metatiles=[113])
    cells = block(0, 0, w, h)
    hill = hill_mound.grass_hill_cells(fm, cells)
    assert hill == block(0, 0, 3, h), 'only the bush metatiles are a grass hill; the stone ones keep their rocks'
    assert hill_mound.plan(hill)[0] == hill
