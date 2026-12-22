import json
import struct

import gf2glb
import glow_decals


def test_every_emission_cut_out_of_a_cave_is_drawn_as_light(tmp_path):
    """BUG-2ade1ce1: Let's Go's pools of crystal light lay on Cerulean Cave's floor as flat coloured splashes."""
    g = gf2glb.GLB()
    quad = lambda name: dict(attributes=dict(POSITION=g.acc([(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0)], 'VEC3', minmax=True)),
                             indices=g.acc([0, 1, 2], 'SCALAR', comp=5125, target=34963), material=g.material(name, None, False, False, color=(1.0, 1.0, 1.0, 1.0)), mode=4)
    floor, glow = quad('grd001_01'), quad('cliff001_01|cliff003_01')
    g.j['materials'][glow['material']].update(alphaMode='MASK', extras=dict(lg=dict(shader='FieldObjectShader_Emission')))
    g.j['meshes'] += [dict(primitives=[floor]), dict(primitives=[glow])]
    g.j['nodes'] += [dict(name='floor', mesh=0), dict(name='yuka2', mesh=1)]
    g.j['scenes'][0]['nodes'] += [0, 1]
    g.save(str(tmp_path / 'c_0.glb'))
    entry = dict(scenes=[dict(path='letsgo/c_0.glb', sha256='old')])
    assert glow_decals.apply(str(tmp_path), 'c', entry, log=lambda line: None) == 1 and entry['scenes'][0]['sha256'] != 'old'
    raw = (tmp_path / 'c_0.glb').read_bytes()
    j = json.loads(raw[20:20 + struct.unpack_from('<I', raw, 12)[0]])
    lit = [m for m in j['materials'] if (m.get('extras') or {}).get('lg', {}).get('blend') == 'add']
    assert [m['name'] for m in lit] == ['cliff001_01|cliff003_01'] and j['nodes'][1]['mesh'] == 1, 'the quad stays, as light'
    assert glow_decals.apply(str(tmp_path), 'c', entry, log=lambda line: None) == 0
