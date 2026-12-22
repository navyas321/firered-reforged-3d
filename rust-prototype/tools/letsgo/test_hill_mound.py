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


def _folder_with_ground():
    """A made-up map folder: one ground scene (grass over every cell of a 24 x 24 map), its scenery entry and its height file naming a 5 x 4 hill. No game file."""
    import json
    import glb_merge
    import wet_rules
    n = 24
    folder = tempfile.mkdtemp()
    out = glb_merge.Out()
    pos = [(-0.5, 0.0, -0.5), (n - 0.5, 0.0, -0.5), (-0.5, 0.0, n - 0.5), (n - 0.5, 0.0, n - 0.5)]
    import gf2glb
    out.j['materials'].append(dict(name='grass01_com', pbrMetallicRoughness={}, extras=dict(lg=dict(kind=gf2glb.KIND_GROUND))))
    prim = dict(attributes=dict(POSITION=wet_rules._acc(out, pos, 'VEC3', 5126, 34962, True), NORMAL=wet_rules._acc(out, [(0.0, 1.0, 0.0)] * 4, 'VEC3', 5126, 34962),
                                TEXCOORD_0=wet_rules._acc(out, [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)], 'VEC2', 5126, 34962)),
                indices=wet_rules._acc(out, [(k,) for k in (0, 2, 1, 1, 2, 3)], 'SCALAR', 5125, 34963), material=0, mode=4)
    out.j['meshes'].append(dict(name='m', primitives=[prim]))
    out.j['nodes'].append(dict(name='ground', mesh=0))
    out.j['scenes'][0]['nodes'].append(0)
    out.save(os.path.join(folder, 'hill1_0.glb'))
    json.dump(dict(hill1=dict(scenes=[dict(path='letsgo/hill1_0.glb')])), open(os.path.join(folder, 'scenery.json'), 'w'))
    hill = sorted(block(8, 8, 5, 4))
    json.dump(dict(res=1, grid=[[0.0] * n for _ in range(n)], hill=[list(c) for c in hill]), open(os.path.join(folder, 'hill1_height.json'), 'w'))
    return folder, dict(id='hill1', tiles=['.' * n] * n)


def test_apply_runs_the_step_to_its_end_on_a_made_up_map():
    """The import's step (wet_unit_made calls hill_mound.apply): the height file's hill cells get a mound file, named in the scenery entry, in the ground picture beside it."""
    import json
    folder, fm = _folder_with_ground()
    assert hill_mound.apply(folder, 'hill1', fm), 'a hill with a ground picture beside it is written'
    entry = json.load(open(os.path.join(folder, 'scenery.json')))['hill1']
    assert entry['scenes'][-1]['path'] == 'letsgo/hill1_hill.glb'
    assert harbour_rules.triangles_uv(os.path.join(folder, 'hill1_hill.glb')), 'the file holds the mound'
    assert not hill_mound.apply(folder, 'hill1', fm), 'a second run writes nothing again'
    bare, _ = _folder_with_ground()
    heights = json.load(open(os.path.join(bare, 'hill1_height.json')))
    heights['hill'] = []
    json.dump(heights, open(os.path.join(bare, 'hill1_height.json'), 'w'))
    assert not hill_mound.apply(bare, 'hill1', fm), 'no hill cells, no file'
