"""cave-floor-quads: a hole cell's floor in a cave keeps to its cell's walking height and wears the floor's material, not a cliff's.
Made-up cells like Victory Road 1F (6,8): no model, no game file. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_cave_floor_quads.py"""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402
import gf2glb  # noqa: E402
import world_fit  # noqa: E402

CLIFF = 'cliff001_01_r023d01_grd002_01'
FLOOR = 'greenblend01_com'


def fm_of(rows):
    return dict(tiles=rows, behaviors=[0] * (len(rows) * len(rows[0])))


def test_a_cave_floor_quad_never_rises_more_than_the_cap_inside_its_cell():
    # a rise of 1.0 between cell 1 and cell 2: the corners of cell 1 read 0 on one side and 0.5 or more on the other
    grid = [[0.0, 0.0, 1.0, 1.0]]
    p = os.path.join(tempfile.mkdtemp(), 'walk.glb')
    hr.write_walk(p, [((1, 0), FLOOR)], {}, [], grid, 1, rise_cap=hr.CAVE_RISE_CAP)
    ys = [v[1] for _, tri, _ in hr.triangles_uv(p) for v in tri]
    assert max(ys) - min(ys) <= hr.CAVE_RISE_CAP + 1e-6, (min(ys), max(ys))
    # the same cell with no cap (outdoors) is as it was
    q = os.path.join(tempfile.mkdtemp(), 'walk.glb')
    hr.write_walk(q, [((1, 0), FLOOR)], {}, [], grid, 1)
    ys = [v[1] for _, tri, _ in hr.triangles_uv(q) for v in tri]
    assert max(ys) - min(ys) > hr.CAVE_RISE_CAP


def test_a_cave_floor_cell_beside_a_cliff_and_a_floor_wears_the_floor_even_when_the_cliff_is_nearer():
    fm = fm_of(['....'])
    p = os.path.join(tempfile.mkdtemp(), 'floor.glb')
    hr.write_walk(p, [((0, 0), FLOOR), ((1, 0), CLIFF), ((3, 0), FLOOR)], {}, [], [[0.0] * 4], 1)   # no ground on cell 2: cell 1 (a cliff) is nearest
    quads, grass, _ = hr.plan_walk(fm, [p], [[0.0] * 4], [[False] * 4], 1, cave=True)
    assert quads == [((2, 0), FLOOR)], quads


def test_a_cave_with_no_floor_material_of_its_own_keeps_the_rock_as_before():
    fm = fm_of(['...'])
    p = os.path.join(tempfile.mkdtemp(), 'floor.glb')
    hr.write_walk(p, [((0, 0), CLIFF), ((2, 0), CLIFF)], {}, [], [[0.0] * 3], 1)
    quads, _, _ = hr.plan_walk(fm, [p], [[0.0] * 3], [[False] * 3], 1, cave=True)
    assert quads == [((1, 0), CLIFF)], quads

def test_a_caves_walk_floor_is_the_floors_commonest_picture_never_its_soil_layer():
    floor, soil, patch = 'greenblend01_com|grd001_01_r011d01', 'greenblend01_com|grd003_01_r011d01_soil', 'greenblend01_com|grd003_01_r011d01'
    layers = {(0, i): [(0.0, 'land', floor), (0.0, 'land', soil)] for i in range(5)}
    layers[(1, 0)] = [(0.0, 'land', floor), (0.0, 'land', patch)]
    assert hr.cave_floor(layers) == floor
    assert hr.cave_floor({(0, 0): [(0.0, 'land', soil)]}) is None


def test_a_caves_laid_floor_goes_on_half_a_cell_under_the_wall_beside_it():
    fm = {'tiles': ['XXX', 'X..', 'XXX']}
    quads = [((1, 1), 'floor'), ((2, 1), 'floor')]
    got = hr.wall_tongues(fm, quads, {}, 4)
    assert sorted(got[(1, 1)]) == [(-1, 0), (0, -1), (0, 1)]
    assert (1, 0) not in got[(2, 1)]
    # ground of the model's own in the near half of the wall cell: nothing is laid over it
    assert (-1, 0) not in hr.wall_tongues(fm, quads, {(4, 3): [(0.0, 'land', 'g')]}, 4)[(1, 1)]
    strip = hr.tongue_quads(1, 1, [(0, -1)], [(0.5, 0.0, 0.5), (1.5, 0.2, 0.5), (1.5, 0.0, 1.5), (0.5, 0.0, 1.5)])[0]
    assert sorted({z for _, _, z in strip}) == [0.0, 0.5] and max(y for _, y, _ in strip) < 0.2


def test_the_cells_before_a_cave_gate_are_the_two_rows_in_front_of_its_door():
    got = hr.cave_mouths([{'tile': [8.0, 19.0], 'kind': 'cave'}, {'tile': [13.0, 20.0], 'kind': 'pc'}])
    assert got == {(x, z) for x in (7, 8, 9) for z in (19, 20)}


def test_a_cave_gates_posts_that_end_in_the_air_are_set_down_to_the_way(tmp_path):
    g = gf2glb.GLB()
    mi = g.material('m', None, False, False, color=(0.5, 0.5, 0.5, 1.0))
    pos = [(7.0, 9.6, 18.0), (8.0, 9.6, 18.0), (8.0, 12.0, 18.0)]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc([0, 1, 2], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='road_cave_gate_01', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    path = str(tmp_path / 'g.glb')
    g.save(path)
    assert hr.drop_gate_foot(path, (8, 19), 8.73) == 2
    ys = sorted(v[1] for _, _, t in world_fit.glb_triangles(path, materials=True) for v in t)
    assert abs(ys[0] - 8.73) < 1e-4 and abs(ys[1] - 8.73) < 1e-4 and abs(ys[2] - 12.0) < 1e-4, ys
    assert hr.drop_gate_foot(path, (8, 19), 8.73) == 0 and hr.drop_gate_foot(path, (40, 40), 0.0) == 0


def test_a_cave_walls_face_reaches_its_cap(tmp_path):
    g = gf2glb.GLB()
    mi = g.material('cliff001|a', None, False, False, color=(0.5, 0.5, 0.5, 1.0))
    pos = [(0.0, 1.0, 0.5), (1.0, 1.0, 0.5), (1.0, 1.0, 0.0), (0.0, 0.98, 0.5), (1.0, 0.98, 0.5), (1.0, 0.5, 0.7)]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc([0, 1, 2, 3, 5, 4], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='cliff', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    path = str(tmp_path / 'c.glb')
    g.save(path)
    assert hr.weld_cliff_lips(path) == 2
    ys = sorted(round(v[1], 4) for _, _, t in world_fit.glb_triangles(path, materials=True) for v in t)
    assert ys == [0.5, 1.0, 1.0, 1.0, 1.0, 1.0], ys
    assert hr.weld_cliff_lips(path) == 0


def test_a_cave_walls_face_reaches_its_cap_in_a_file_that_holds_centimetres(tmp_path):
    g = gf2glb.GLB()
    mi = g.material('cliff001|a', None, False, False, color=(0.5, 0.5, 0.5, 1.0))
    pos = [(0.0, 100.0, 50.0), (100.0, 100.0, 50.0), (100.0, 100.0, 0.0), (0.0, 98.0, 50.0), (100.0, 98.0, 50.0), (100.0, 50.0, 70.0)]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc([0, 1, 2, 3, 5, 4], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='cliff', mesh=0))
    g.j['nodes'].append(dict(name='letsgo_root', translation=[3.0, 0, 0], scale=[0.01, 0.01, 0.01], children=[0]))
    g.j['scenes'][0]['nodes'].append(1)
    path = str(tmp_path / 'cm.glb')
    g.save(path)
    assert hr.weld_cliff_lips(path) == 2
    ys = sorted(round(v[1], 4) for _, _, t in world_fit.glb_triangles(path, materials=True) for v in t)
    assert ys == [0.5, 1.0, 1.0, 1.0, 1.0, 1.0], ys


def test_each_post_of_a_cave_gate_is_judged_by_its_own_foot(tmp_path):
    # as the importer writes it: centimetres under a root that scales and shifts them onto the tiles; one post on the ground, one in the air, a cap over both
    g = gf2glb.GLB()
    mi = g.material('m', None, False, False, color=(0.5, 0.5, 0.5, 1.0))
    ground = [(700.0, 873.0, 1800.0), (740.0, 873.0, 1800.0), (700.0, 1200.0, 1800.0)]
    air = [(900.0, 963.0, 1800.0), (940.0, 963.0, 1800.0), (900.0, 1200.0, 1800.0)]
    cap = [(700.0, 1210.0, 1800.0), (940.0, 1210.0, 1800.0), (700.0, 1230.0, 1800.0)]
    prim = dict(attributes=dict(POSITION=g.acc(ground + air + cap, 'VEC3', minmax=True)), indices=g.acc(list(range(9)), 'SCALAR', comp=5125, target=34963),
                material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='road_cave_gate_01', mesh=0))
    g.j['nodes'].append(dict(name='letsgo_root', translation=[1.0, 0, 0], scale=[0.01, 0.01, 0.01], children=[0]))
    g.j['scenes'][0]['nodes'].append(1)
    path = str(tmp_path / 'two.glb')
    g.save(path)
    assert hr.drop_gate_foot(path, (9, 19), 8.73) == 2
    ys = [round(v[1], 3) for _, _, t in world_fit.glb_triangles(path, materials=True) for v in t]
    assert ys == [8.73, 8.73, 12.0, 8.73, 8.73, 12.0, 12.1, 12.1, 12.3], ys
