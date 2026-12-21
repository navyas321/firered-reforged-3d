"""gate-entrance-slab: a building's doorway box (material gate01_05_com) is squashed to a thin slab about its face on the door's side (entrance_slab.py), on a made-up
gate: no game files. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_entrance_slab.py"""
import hashlib
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import entrance_slab as es  # noqa: E402
import glb_merge  # noqa: E402
import wet_rules  # noqa: E402

TX = -0.5


def make_gate(tmp_path, lo, hi, name='gate01_05_com|gate01_05_com', frame=False):
    out = glb_merge.Out()
    corners = [(x, y, z) for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])]
    pos = [((x - TX) / 0.01, y / 0.01, (z - TX) / 0.01) for x, y, z in corners]
    idx = [0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5, 0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4, 1, 5, 7, 1, 7, 3]
    out.j['materials'].append(dict(name=name))
    prim = dict(attributes=dict(POSITION=wet_rules._acc(out, pos, 'VEC3', 5126, 34962, True)), indices=wet_rules._acc(out, [(k,) for k in idx], 'SCALAR', 5125, 34963), material=0, mode=4)
    prims = [prim]
    if frame:      # the gate02 doorway: the box and its frame are two primitives of one mesh
        out.j['materials'].append(dict(name='gate01_04_com|gate01_04_com'))
        prims.append(dict(prim, material=1))
    out.j['meshes'].append(dict(primitives=prims))
    out.j['nodes'] += [dict(name='root', scale=[0.01, 0.01, 0.01], translation=[TX, 0, TX], children=[1]), dict(name='forest001_00_gate01_entrance_01', mesh=0)]
    out.j['scenes'][0]['nodes'] = [0]
    path = str(tmp_path / 'forest_0.glb')
    out.save(path)
    scene = dict(path='letsgo/forest_0.glb', sha256=hashlib.sha256(open(path, 'rb').read()).hexdigest(), building=True)
    json.dump({'forest': dict(scenes=[scene])}, open(tmp_path / wet_rules.MANIFEST, 'w'))
    return str(tmp_path), path


def span(path, axis):
    (_, lo, hi), = es.boxes(path)
    return round(lo[axis], 3), round(hi[axis], 3), [round(c, 3) for c in lo], [round(c, 3) for c in hi]


FM = dict(id='forest', warps=[dict(at=[29, 62], map='gate')])


def test_the_forest_gates_box_is_squashed_about_its_face_on_the_doors_side(tmp_path):
    out, path = make_gate(tmp_path, (27.58, 0.29, 62.87), (30.42, 2.0, 65.63))
    assert es.apply(out, 'forest', FM, log=lambda *a: None)
    z0, z1, lo, hi = span(path, 2)
    assert z0 == 62.87 and z1 == round(62.87 + es.SLAB, 3), 'the door-side face stays, the depth is the slab'
    assert (lo[0], hi[0], lo[1], hi[1]) == (27.58, 30.42, 0.29, 2.0), 'width and height stay'
    entry = json.load(open(tmp_path / wet_rules.MANIFEST))['forest']['scenes'][0]
    assert entry['sha256'] == hashlib.sha256(open(path, 'rb').read()).hexdigest()


def test_the_door_on_the_other_side_keeps_the_other_face(tmp_path):
    out, path = make_gate(tmp_path, (27.58, 0.29, 62.87), (30.42, 2.0, 65.63))
    fm = dict(FM, warps=[dict(at=[29, 67], map='gate')])
    es.apply(out, 'forest', fm, log=lambda *a: None)
    z0, z1, _, _ = span(path, 2)
    assert z1 == 65.63 and z0 == round(65.63 - es.SLAB, 3)


def test_a_door_along_x_squashes_x(tmp_path):
    out, path = make_gate(tmp_path, (21.2, 0.3, 4.5), (24.1, 2.1, 7.5))
    fm = dict(FM, warps=[dict(at=[20, 6], map='gate')])
    es.apply(out, 'forest', fm, log=lambda *a: None)
    x0, x1, lo, hi = span(path, 0)
    assert x0 == 21.2 and x1 == round(21.2 + es.SLAB, 3) and (lo[2], hi[2]) == (4.5, 7.5)


def test_a_thin_box_a_far_door_and_a_second_run_change_nothing(tmp_path):
    out, path = make_gate(tmp_path, (27.58, 0.29, 62.87), (30.42, 2.0, 63.1))
    assert not es.apply(out, 'forest', FM, log=lambda *a: None), 'already thin'
    (tmp_path / 'b').mkdir()
    out2, path2 = make_gate(tmp_path / 'b', (27.58, 0.29, 62.87), (30.42, 2.0, 65.63))
    assert not es.apply(out2, 'forest', dict(FM, warps=[dict(at=[10, 10], map='gate')]), log=lambda *a: None), 'no door cell within reach'
    assert es.apply(out2, 'forest', FM, log=lambda *a: None)
    before = open(path2, 'rb').read()
    assert not es.apply(out2, 'forest', FM, log=lambda *a: None) and open(path2, 'rb').read() == before, 'the same result twice'


def test_another_material_is_not_touched(tmp_path):
    out, path = make_gate(tmp_path, (27.58, 0.29, 62.87), (30.42, 2.0, 65.63), name='gate01_04_com|gate01_04_com')
    assert not es.apply(out, 'forest', FM, log=lambda *a: None)


def test_a_box_that_shares_its_mesh_with_a_frame_is_not_touched(tmp_path):
    out, path = make_gate(tmp_path, (27.58, 0.29, 62.87), (30.42, 2.0, 65.63), frame=True)
    assert not es.apply(out, 'forest', FM, log=lambda *a: None)
