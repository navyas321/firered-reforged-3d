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
