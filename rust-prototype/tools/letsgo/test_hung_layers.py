"""BUG-d6780992: a flat lawn half a tile over the walked ground (Celadon) is taken off; the ground under it, a raised ground with nothing under it and a layer over
blocked cells stay. Made-up map, the pass run to its end over written files. No game files."""
import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hung_layers  # noqa: E402
import world_fit  # noqa: E402
import gf2glb  # noqa: E402

TILES = ['.....', '...XX', '.....']


def floor(path, quads, material='grass01_com_soil01_com'):
    g = gf2glb.GLB()
    mi = g.material(material, None, False, False, color=(0.4, 0.7, 0.3, 1.0), extras=dict(kind=1, shader='FieldGroundShader01', tex=[], cloud=-1))
    pos, idx = [], []
    for x0, x1, z0, z1, y in quads:
        base = len(pos)
        pos += [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]
        idx += [base, base + 2, base + 1, base, base + 3, base + 2]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'), TEXCOORD_0=g.acc([(p[0], p[2]) for p in pos], 'VEC2')),
                indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='ground', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(path)


def made(quads, grid_y=0.0, holes=None):
    out = tempfile.mkdtemp()
    floor(os.path.join(out, 't_0.glb'), quads)
    with open(os.path.join(out, 't_height.json'), 'w') as f:
        json.dump(dict(res=1, grid=[[grid_y] * 5 for _ in range(3)], holes=holes or []), f)
    entry = dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old')])
    changed = hung_layers.apply(out, 't', dict(tiles=TILES, map_type='MAP_TYPE_TOWN'), entry, log=lambda s: None)
    tris = [t for _, _, t in world_fit.glb_triangles(os.path.join(out, 't_0.glb'), materials=True)]
    return changed, tris, entry


def over(tris, y):
    return [t for t in tris if all(abs(v[1] - y) < 1e-6 for v in t)]


def test_a_lawn_hanging_over_walked_cells_goes_and_the_ground_stays():
    changed, tris, entry = made([(-0.5, 4.5, -0.5, 2.5, 0.0), (-0.5, 4.5, -0.5, 0.5, 0.5)])
    assert changed and over(tris, 0.5) == [], over(tris, 0.5)
    assert len(over(tris, 0.0)) == 2 and entry['scenes'][0]['sha256'] != 'old'


def test_a_layer_over_blocked_cells_stays():
    changed, tris, _ = made([(-0.5, 4.5, -0.5, 2.5, 0.0), (2.5, 4.5, 0.5, 1.5, 0.5)])
    assert not changed and len(over(tris, 0.5)) == 2


def test_a_terraces_sheet_standing_out_past_where_the_ground_climbs_goes():
    # Route 3 (x 19.5 to 20.15): the walk ground stays low into the blocked cell and climbs only in its far half; the upper sheet starts before it,
    # a flat slab with air under it. Its part over the low half goes, the rest and the ground under it stay.
    out = tempfile.mkdtemp()
    floor(os.path.join(out, 't_0.glb'), [(-0.5, 4.5, -0.5, 2.5, 0.0), (2.65, 4.5, 0.5, 1.5, 0.5)])
    with open(os.path.join(out, 't_height.json'), 'w') as f:
        json.dump(dict(res=2, grid=[[0, 0, 0, 0, 0, 0, 0, .5, .5, .5] for _ in range(6)], holes=[]), f)
    entry = dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old')])
    assert hung_layers.apply(out, 't', dict(tiles=TILES, map_type='MAP_TYPE_TOWN'), entry, log=lambda s: None)
    tris = [t for _, _, t in world_fit.glb_triangles(os.path.join(out, 't_0.glb'), materials=True)]
    top = [t for t in tris if all(v[1] > 0.4 for v in t)]
    assert top and min(v[0] for t in top for v in t) > 2.99, top
    assert [t for t in over(tris, 0.0) if min(v[0] for v in t) < 2.0], 'the ground under it stays'
    assert entry['scenes'][0]['sha256'] != 'old'


def test_raised_ground_with_nothing_under_it_stays():
    changed, tris, _ = made([(-0.5, 4.5, -0.5, 0.5, 0.5)])
    assert not changed and len(over(tris, 0.5)) == 2


def test_a_lawn_reaching_part_way_into_a_cell_goes_whole():
    # Celadon's real files: one pass left the hung lawn over 2 walked cells, where a face covered neither the cell's middle nor had its own middle there
    changed, tris, _ = made([(-0.5, 4.5, -0.5, 2.5, 0.0), (-0.5, 0.9, -0.5, 0.5, 0.5)])
    assert changed and not [t for t in tris if max(v[1] for v in t) > 0.4], [t for t in tris if max(v[1] for v in t) > 0.4]


def test_the_wet_pass_runs_it_on_every_map():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as f:
        src = f.read()
    assert 'hung_layers.apply(out, mid, maps_[mid], ' in src


def test_a_rocks_mask_card_goes_from_a_lower_height_than_a_lawn():
    # Route 18's seam: rockmask01 at 0.10 over soil at -0.08; a lawn at the same height stays
    for material, goes in (('rockmask01_com', True), ('grass01_com', False)):
        out = tempfile.mkdtemp()
        floor(os.path.join(out, 't_0.glb'), [(-0.5, 4.5, -0.5, 2.5, 0.0)])
        floor(os.path.join(out, 't_1.glb'), [(-0.5, 4.5, -0.5, 0.5, 0.15)], material)
        fm = dict(tiles=TILES, map_type='MAP_TYPE_TOWN')
        cells = hung_layers.hung_cells([os.path.join(out, 't_0.glb'), os.path.join(out, 't_1.glb')], fm, [[0.0] * 5 for _ in range(3)], 1)
        assert bool(cells) == goes, (material, cells)


def test_a_lip_over_part_of_a_walked_cell_goes_at_the_cells_edge():
    # walked-sheet: the cliff top of the blocked row south of the way reaches 0.45 of a cell into it: neither the face's middle nor the cell's middle is under it
    changed, tris, _ = made([(-0.5, 4.5, -0.5, 2.5, 0.0), (2.5, 4.5, 0.2, 1.4, 0.5)])
    left = over(tris, 0.5)
    assert changed and left and all(min(v[2] for v in t) >= 0.5 - 1e-6 for t in left), left      # (what stands over the blocked row stays)


def test_the_bank_face_under_a_lip_that_went_goes_too():
    """BUG-5b47c98b (Route 3 (55,14)): the lawn lip over half a walked cell went and its steep bank face stayed, hiding RED's shoes."""
    out = tempfile.mkdtemp()
    floor(os.path.join(out, 't_0.glb'), [(-0.5, 4.5, -0.5, 2.5, 0.0), (2.5, 4.5, 0.2, 1.4, 0.5)])
    g = gf2glb.GLB()
    mi = g.material('grass01_com_soil01_com', None, False, False, color=(0.4, 0.7, 0.3, 1.0), extras=dict(kind=1, shader='FieldGroundShader01', tex=[], cloud=-1))
    pos = [(2.5, 0.0, 0.05), (4.5, 0.0, 0.05), (4.5, 0.5, 0.2), (2.5, 0.5, 0.2)]      # rises 0.5 over 0.15: its normal's y is about 0.29
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 0.29, -0.96)] * 4, 'VEC3'), TEXCOORD_0=g.acc([(p[0], p[2]) for p in pos], 'VEC2')),
                indices=g.acc([0, 2, 1, 0, 3, 2], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='bank', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(os.path.join(out, 't_1.glb'))
    with open(os.path.join(out, 't_height.json'), 'w') as f:
        json.dump(dict(res=1, grid=[[0.0] * 5 for _ in range(3)], holes=[]), f)
    entry = dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old'), dict(path='letsgo/t_1.glb', sha256='old')])
    assert hung_layers.apply(out, 't', dict(tiles=TILES, map_type='MAP_TYPE_TOWN'), entry, log=lambda s: None)
    left = [t for f in ('t_0.glb', 't_1.glb') for _, _, t in world_fit.glb_triangles(os.path.join(out, f), materials=True)
            if max(v[1] for v in t) > 0.25 and min(v[2] for v in t) < 0.45]
    assert not left, left


def test_a_sheet_with_nothing_under_it_goes_where_the_game_draws_the_ground():
    changed, tris, _ = made([(-0.5, 4.5, -0.5, 0.5, 0.5)], holes=[[True] * 5 for _ in range(3)])
    assert changed and over(tris, 0.5) == [], over(tris, 0.5)


def test_a_rounded_lip_that_leans_hangs_too():
    # normal 0.78: a lip rounded down over the walked cell, the lawn under it (1.4.0: 183 walked cells of the made files kept one)
    out = tempfile.mkdtemp()
    f = os.path.join(out, 't_0.glb')
    floor(f, [(-0.5, 4.5, -0.5, 2.5, 0.0)])
    floor(os.path.join(out, 't_1.glb'), [(-0.5, 4.5, -0.5, 0.5, 0.5)])
    tri = [((-0.5, 0.3, 0.3), (1.5, 0.3, 0.3), (-0.5, 0.62, -0.1))]
    real = world_fit.glb_triangles
    world_fit.glb_triangles = lambda path, materials=False: [(None, 'grass01_com_soil01_com', t) for t in (tri if path.endswith('t_1.glb') else [((-0.5, 0.0, -0.5), (-0.5, 0.0, 2.5), (4.5, 0.0, -0.5))])]
    try:
        cells = hung_layers.hung_cells([f, os.path.join(out, 't_1.glb')], dict(tiles=TILES), [[0.0] * 10 for _ in range(6)], 2)
    finally:
        world_fit.glb_triangles = real
    assert (0, 0) in cells, cells


def test_a_lip_with_nothing_under_it_leaves_the_walked_cell_to_the_games_ground():
    """BUG-5b47c98b (Route 12 (7, 17)): a blocked cell's ground leans half over the walked cell beside it, 0.4 up, with no ground under it. It ends at the
    cell's line and the height file marks that half a hole: the game lays its ground there. A raised ground over the whole walked cell stays."""
    out = tempfile.mkdtemp()
    floor(os.path.join(out, 't_0.glb'), [(-0.5, 1.99, -0.5, 2.5, 0.0), (2.0, 3.5, 0.5, 1.5, 0.4)])
    with open(os.path.join(out, 't_height.json'), 'w') as f:
        json.dump(dict(res=2, grid=[[0.0] * 10 for _ in range(6)], holes=[]), f)
    entry = dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old')])
    assert hung_layers.apply(out, 't', dict(tiles=TILES, map_type='MAP_TYPE_TOWN'), entry, log=lambda s: None)
    tris = [t for _, _, t in world_fit.glb_triangles(os.path.join(out, 't_0.glb'), materials=True)]
    top = [t for t in tris if all(v[1] > 0.3 for v in t)]
    assert top and min(v[0] for t in top for v in t) > 2.49, top
    with open(os.path.join(out, 't_height.json')) as f:
        holes = json.load(f)['holes']
    assert [(i, j) for j, r in enumerate(holes) for i, c in enumerate(r) if c == '1'] == [(5, 2), (5, 3)], holes


def stepped(low):
    """A walked row whose ground steps up by 0.6 between cells 1 and 2; the upper level's rim leans over cell 1, `low` under the lower cells."""
    out = tempfile.mkdtemp()
    floor(os.path.join(out, 't_0.glb'), [(-0.5, 1.02, -0.5, 0.5, low), (1.05, 4.5, -0.5, 0.5, 0.6)])
    with open(os.path.join(out, 't_height.json'), 'w') as f:
        json.dump(dict(res=2, grid=[[0.0] * 4 + [0.6] * 6 for _ in range(2)], holes=[]), f)
    entry = dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old')])
    changed = hung_layers.apply(out, 't', dict(tiles=['.....'], map_type='MAP_TYPE_TOWN'), entry, log=lambda s: None)
    tris = [t for _, _, t in world_fit.glb_triangles(os.path.join(out, 't_0.glb'), materials=True)]
    with open(os.path.join(out, 't_height.json')) as f:
        holes = json.load(f)['holes']
    return changed, [t for t in tris if all(v[1] > 0.5 for v in t)], [(i, j) for j, r in enumerate(holes) for i, c in enumerate(r) if c == '1']


def test_the_rim_of_a_level_step_leaves_the_walked_cell_below_it():
    """BUG-5b47c98b (the 28 "rim or sliver at a level step" and the 14 "ground under it, off the walk"): the upper level's edge leaned over the walked cell
    below the step, which is no blocked cell, so no rule took it. It ends at the cell's line and the game lays the ground there; so does one whose only
    ground under lies far below the walk."""
    for low in (0.0, -0.6):
        changed, top, holes = stepped(low)
        assert changed and top and min(v[0] for t in top for v in t) > 1.49, (low, top)
        assert holes == [(3, 0), (3, 1)], (low, holes)
