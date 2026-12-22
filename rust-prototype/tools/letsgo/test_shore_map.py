"""design-banks-1222 section 4: a made-up map through wet_rules.apply to its end, two ways out (water to draw; the model's sheet covers every cell).
Made scene files, no game file."""
import json
import os
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import harbour_rules as hr  # noqa: E402
import wet_rules  # noqa: E402
import world_fit  # noqa: E402
from test_wet_rules import fm_of, water_scene  # noqa: E402

LEVEL = -0.5
ROWS = ['......', '.WWWW.', '......']


def mesh_file(path, prims, nodes=((0.0, 0.0),)):
    """prims [(material, [quad of 4 corners])]; `nodes`: the (x, z) places the one mesh is drawn at."""
    g = gf2glb.GLB()
    out = []
    for name, quads in prims:
        mi = g.material(name, None, False, True, color=(0.5, 0.4, 0.3, 1.0), extras=None)
        pos = [p for q in quads for p in q]
        idx = [4 * n + k for n in range(len(quads)) for k in (0, 1, 2, 0, 2, 3)]
        out.append(dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'),
                                        TEXCOORD_0=g.acc([(p[0], p[2]) for p in pos], 'VEC2')), indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4))
    g.j['meshes'].append(dict(primitives=out))
    for x, z in nodes:
        g.j['scenes'][0]['nodes'].append(len(g.j['nodes']))
        g.j['nodes'].append(dict(name='n', mesh=0, translation=[x, 0.0, z]))
    g.save(path)
    return path


def flat(x0, x1, z0, z1, y=0.0):
    return [(x0, y, z0), (x0, y, z1), (x1, y, z1), (x1, y, z0)]


def made(folder, sheet):
    # a sand beach north of the water reaching 0.4 over it, drawn by one mesh at two places; lawn south; cliff walls elsewhere, the commonest steep material
    sand = mesh_file(os.path.join(folder, 'sand.glb'), [('sand01_com', [flat(0.5, 2.5, -0.5, 0.9)])], nodes=((0.0, 0.0), (2.0, 0.0)))
    lawn = mesh_file(os.path.join(folder, 'lawn.glb'), [('grass01_com_soil01_com|soil01_com_soil', [flat(-0.5, 5.5, 1.5, 2.5)])])
    cliffs = [[(x, -1.0, 9.0), (x + 1.0, -1.0, 9.0), (x + 1.0, 0.0, 9.0), (x, 0.0, 9.0)] for x in range(8)]
    wall = mesh_file(os.path.join(folder, 'wall.glb'), [('cliff01_com', cliffs)])
    water = water_scene(folder, sheet, LEVEL)
    files = [sand, lawn, wall, water]
    json.dump(dict(res=4, width=6, height=3, grid=[[0.0] * 24 for _ in range(12)], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in files])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    return files


@pytest.fixture(params=[[1, 2], [1, 2, 3, 4]], ids=['water-to-draw', 'sheet-covers-all'])
def run(request):
    folder = tempfile.mkdtemp()
    fm = dict(fm_of(ROWS))
    cells = request.param
    made(folder, cells)
    wet_rules.apply(folder, 't', fm, log=lambda s: None)
    scenes = [os.path.join(folder, os.path.basename(e['path'])) for e in json.load(open(os.path.join(folder, 'scenery.json')))['t']['scenes']]
    return folder, scenes


def tris(path):
    return [(m or '', t) for _, m, t in world_fit.glb_triangles(path, materials=True)]


def test_1_every_shore_edge_has_one_face(run):
    folder, _ = run
    faces = tris(os.path.join(folder, 't_bank.glb'))
    assert len(faces) == 2 * 10


def test_2_no_ground_lies_over_the_water_also_of_a_mesh_two_nodes_draw(run):
    _, scenes = run
    for path in scenes:
        if path.endswith(('_water.glb', '_bank.glb', '_bed.glb', '_foam.glb', 'water.glb')):
            continue
        for _, t in tris(path):
            flat_ground = max(v[1] for v in t) - min(v[1] for v in t) < 0.05
            over = [v for v in t if 0.51 < v[0] < 4.49 and 0.51 < v[2] < 1.49]      # a corner over a water cell
            assert not (flat_ground and t[0][1] > LEVEL + 0.01 and over), (os.path.basename(path), t)


def test_4_sand_wears_sand_and_the_lawn_no_grass_picture(run):
    folder, _ = run
    faces = tris(os.path.join(folder, 't_bank.glb'))
    north = {m.split('|')[0] for m, t in faces if all(abs(v[2] - 0.5) < 1e-3 for v in t)}
    south = {m for m, t in faces if all(abs(v[2] - 1.5) < 1e-3 for v in t)}
    assert north == {'sand01_com'}
    # the picture is the part after the '|' of the file's material name
    names = {m['name'] for m in hr._read(os.path.join(folder, 't_bank.glb'))[0]['materials']}
    assert south and not any(n.split('|')[-1].startswith('grass') for n in names), names


def test_6_the_bed_is_at_one_height_and_is_no_cliff(run):
    folder, _ = run
    bed = tris(os.path.join(folder, 't_bed.glb'))
    assert bed and {round(v[1], 2) for _, t in bed for v in t} == {LEVEL - 0.3}
    assert not any(m.startswith('cliff') for m, _ in bed)


def test_9_the_picture_rises_with_height_on_every_face(run):
    folder, _ = run
    for _, tri, uv in hr.triangles_uv(os.path.join(folder, 't_bank.glb')):
        lo, hi = min(zip((p[1] for p in tri), (q[1] for q in uv))), max(zip((p[1] for p in tri), (q[1] for q in uv)))
        assert abs(hi[1] - lo[1]) >= 0.2 * (hi[0] - lo[0]) - 1e-6


def test_3_every_face_stands_from_the_bed_to_the_ground_at_its_line(run):
    folder, _ = run
    for _, t in tris(os.path.join(folder, 't_bank.glb')):
        assert {round(v[1], 2) for v in t} <= {round(LEVEL - 0.3, 2), 0.0}, t


def test_5_one_run_wears_one_material_and_its_faces_share_end_points(run):
    folder, _ = run
    faces = tris(os.path.join(folder, 't_bank.glb'))
    for z in (0.5, 1.5):
        side = [(m, t) for m, t in faces if all(abs(v[2] - z) < 1e-3 for v in t)]
        assert len({m for m, _ in side}) == 1
        assert sorted({round(v[0], 3) for _, t in side for v in t}) == [0.5, 1.5, 2.5, 3.5, 4.5]
