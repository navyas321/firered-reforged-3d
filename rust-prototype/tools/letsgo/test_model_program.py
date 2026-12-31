"""An effect model's material ships its own program as text; the converter reads it, works it out and writes it as shader text.
The programs here are made up: no game text stands in the repo."""
import json
import math
import os
import struct

import pytest

from moves import made, model_program as mp
import game_files

FRAGMENT = """!!NVfp5.0
OPTION NV_bindless_texture;
 CBUFFER buf0[] = { program.buffer[0] };
ATTRIB fragment_attrib[] = { fragment.attrib[0..3] };
TEMP R0, R1, R2;
LONG TEMP D0;
OUTPUT result_color0 = result.color;
LDC.F32 R0.x, buf0[4];
LDC.F32X4 R1.xyz, buf1[16];
LDC.U64 D0.x, buf14[8];
TEX.F R2, fragment.attrib[3], handle(D0.x), 2D;
MUL.F32 R0.y, R0.x, {-2, 1, 0, 0}.x;
MAD.F32 R2.xyz, R2, R1, -R0;
MUL.F32 result_color0.xyz, R2.zwzw, R1;
MOV.F.SAT result_color0.w, R0.y;
END
"""


def picture(n, u, v):
    return (n + u, v, 0.25, 0.5)


def test_a_materials_program_text_is_read():
    data = b'BNSH' + bytes(40) + b'!!NVfp5.0\nMOV.F result_color0, {1, 0, 0, 1};\nEND\n\x00tail'
    assert mp.text_of(data) == '!!NVfp5.0\nMOV.F result_color0, {1, 0, 0, 1};\nEND\n'
    assert mp.text_of(b'BNSH only') is None


def test_a_program_is_worked_out_with_the_materials_numbers():
    values = [9.0, 0.5] + [0.0] * 6
    colours = [(0, 0, 0, 1), (2.0, 3.0, 4.0, 1.0)]
    got = mp.worked(FRAGMENT, values, colours, picture, {3: (0.25, 0.75, 0, 0)})
    # R0 = (0.5, -1, 0, 0); R2 = picture 1 at (.25, .75) = (1.25, .75, .25, .5); R2.xyz = R2 * (2, 3, 4) - R0 = (2.0, 3.25, 1.0)
    # out.xyz = (R2.z, R2.w, R2.z) * (2, 3, 4) = (2.0, 1.5, 4.0); out.w = sat(R0.y = -1)
    assert got == [2.0, 1.5, 4.0, 0.0]


def test_the_buffers_of_a_program_are_named():
    single = "LDC.F32 R0.x, buf1[0];\nLDC.F32X4 R1, buf2[0];\nLDC.F32X4 R2, buf0[64];\nLDC.U64 D0.x, buf14[0];\n"
    assert mp.buffers(single) == (1, 2, [0])
    assert mp.buffers("LDC.F32 R0.x, buf0[0];\n") == (0, 1, [])


def test_a_program_becomes_shader_text():
    assert mp.shader_of(FRAGMENT) == '\n'.join([
        'fn program(a: array<vec4<f32>, 8>) -> vec4<f32> {',
        '    var colour0 = vec4<f32>(0.0);',
        '    var r0 = vec4<f32>(0.0);',
        '    var r1 = vec4<f32>(0.0);',
        '    var r2 = vec4<f32>(0.0);',
        '    r0.x = numbers[0][1];',
        '    { let v = colours[1]; r1.x = v.x; r1.y = v.y; r1.z = v.z; }',
        '    r2 = textureSample(picture1, sample1, a[3].xy);',
        '    { let v = r0.xxxx * vec4<f32>(-2.0, 1.0, 0.0, 0.0).xxxx; r0.y = v.y; }',
        '    { let v = r2 * r1 + -(r0); r2.x = v.x; r2.y = v.y; r2.z = v.z; }',
        '    { let v = r2.zwzw * r1; colour0.x = v.x; colour0.y = v.y; colour0.z = v.z; }',
        '    { let v = clamp(r0.yyyy, vec4<f32>(0.0), vec4<f32>(1.0)); colour0.w = v.w; }',
        '    return colour0;',
        '}', ''])
    assert mp.shader_of(FRAGMENT.replace('END', 'IF NE.x;\nENDIF;\nEND')) is None
    assert mp.shader_of(FRAGMENT.replace('MUL.F32 R0.y', 'LG2.F32 R0.y')) is None


def test_a_fragments_inputs_are_named_from_the_vertex_program():
    vertex = """!!NVvp5.0
LDC.F32X4 R0, buf0[80];
MUL.F32 R1, vertex.attrib[0].y, R0;
ADD.F32 result.attrib[1], R1, R0;
MOV.F result.position, R1;
I2F.U R1, vertex.attrib[7];
MUL.F32 result.attrib[2], R1, {0.00392156886, 0, 0, 0}.x;
MOV.F result.attrib[3].xy, vertex.attrib[3];
MOV.F result.attrib[3].zw, {0, 0, 0, 0}.x;
MOV.F result.attrib[4].xy, vertex.attrib[4];
MOV.F R2.xyz, vertex.attrib[1];
MOV.F result.attrib[0], R2;
END
"""
    assert mp.inputs(vertex) == {0: 'normal', 1: 'place', 2: 'colour', 3: 'uv0', 4: 'uv1'}


def resources(samplers, slots):
    """A made-up `.bnsh_fsh` table: the dictionaries of an input, an output and `samplers`, and the slots' array."""
    blob = bytearray(b'BNSH' + bytes(12))
    def add(b):
        at = len(blob)
        blob.extend(b + bytes(-len(b) % 8))
        return at
    def dic(names):
        where = [add(struct.pack('<H', len(n)) + n.encode() + b'\0') for n in names]
        return add(b'_DIC' + struct.pack('<I', len(names)) + bytes(16) + b''.join(struct.pack('<IHHQ', 0, 0, 0, at) for at in where))
    dics = [dic(['OUT_map1']), dic(['OUT_Color0']), dic(samplers)]
    array = add(struct.pack('<%di' % (2 + len(slots)), -1, 0, *slots))
    add(struct.pack('<QQQ', *dics) + bytes(32) + struct.pack('<Q', array) + bytes(8))
    return bytes(blob)


def test_the_pictures_of_a_program_stand_in_the_slots_its_file_gives():
    names = ['AddTexWRAP', 'LightTableTex', 'Tex01WRAP', 'Tex02CLAMP']
    assert mp.handles(resources(names, [0, 3, 1, 2])) == ['AddTexWRAP', 'Tex01WRAP', 'Tex02CLAMP', 'LightTableTex']
    assert mp.handles(b'BNSH' + bytes(64)) is None


def test_a_materials_program_is_handed_over_with_its_numbers_colours_and_blend():
    mat = dict(shader='FxMulti01', values={'Tex01Rot': 9.0, 'S': 0.5, 'CullMode': 2, 'BlendMode': 5, 'PreMultiplieMode': 1},
               colors={'ConstantColor03': (1.0, 1.0, 1.0), 'ConstantColor02': (0.0, 0.25, 0.5)}, switches={'DepthTest': True},
               maps=[('Tex01WRAP', 0), ('ColorTexWRAP', 1)], wraps={})
    vertex = 'MOV.F result.attrib[3].xy, vertex.attrib[3];\n'
    HELD = ['ColorTexWRAP', 'Tex01WRAP']
    got = mp.program_of(mat, ['one', 'two'], FRAGMENT, vertex, HELD)
    assert got['numbers'] == [9.0, 0.5, 2, 5, 1]
    assert got['colours'] == [[1.0, 1.0, 1.0, 1.0], [0.0, 0.25, 0.5, 1.0]]
    # (handle order: ColorTex first)
    assert got['pictures'] == ['two', 'one']
    assert got['inputs'] == {3: 'uv0'} and got['blend'] == 'premultiplied' and got['cull'] == 2 and got['through'] is False
    assert got['shader'] == mp.shader_of(FRAGMENT)
    assert mp.program_of(dict(mat, values=dict(mat['values'], PreMultiplieMode=0)), ['one', 'two'], FRAGMENT, vertex, HELD)['blend'] == 'over'
    assert mp.program_of(dict(mat, values=dict(mat['values'], BlendMode=0)), ['one', 'two'], FRAGMENT, vertex, HELD)['blend'] == 'solid'
    none = {k: v for k, v in mat['values'].items() if k != 'BlendMode'}
    assert mp.program_of(dict(mat, values=none), ['one', 'two'], FRAGMENT, vertex, HELD) is None, 'a material with no blend said'
    assert mp.program_of(mat, ['one', 'two'], FRAGMENT + 'LDC.F32X4 R0, buf3[0];\n', vertex, HELD) is None, 'a buffer of the scene'


def test_a_look_carries_its_materials_program_under_the_switch(monkeypatch):
    from moves import lg_particles, made
    held = dict(name='M_space', shader='FxMulti01', colors={'Shadow_Color': (0.0, 0.0, 0.0)}, switches={}, values={}, maps=[])
    plain = dict(held, name='other')
    program = lambda m: {'shader': 's'} if m['name'] == 'M_space' else None
    assert made.look_of([held, plain], program=program) == {'M_space': {'rim': [0.0, 0.0, 0.0], 'power': 1.0, 'program': {'shader': 's'}}}
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'model_program'})
    assert made.look_of([held, plain], program=program) == {}


def test_a_programs_pictures_are_written_beside_the_move_as_stored(tmp_path):
    from moves import made
    waza, out = tmp_path / 'waza', tmp_path / 'out'
    (waza / 'model' / 'x').mkdir(parents=True)
    (waza / 'model' / 'x' / 'm.bnsh_fsh').write_bytes(resources(['Tex01WRAP'], [0]) + b'!!NVfp5.0\nLDC.F32 R0.x, buf0[0];\nLDC.U64 D0.x, buf14[0];\nTEX.F result_color0, fragment.attrib[3], handle(D0.x), 2D;\nEND\n\x00')
    (waza / 'model' / 'x' / 'm.bnsh_vsh').write_bytes(b'!!NVvp5.0\nMOV.F result.attrib[3].xy, vertex.attrib[3];\nEND\n\x00')
    material = dict(name='m', shader='FxMulti01', values={'S': 1.0, 'BlendMode': 0}, colors={}, switches={}, maps=[('Tex01WRAP', 0)], textures=['pic'], wraps={'Tex01WRAP': (1, 0)})
    written = []
    got = made.program_of(str(waza), 'x/x.gfbmdl', material, str(out), picture=lambda *a: written.append(a) or 'pictures/lit_pic.png')
    assert got['pictures'] == ['pictures/lit_pic.png'] and got['wraps'] == [[1, 0]] and got['inputs'] == {3: 'uv0'}
    assert written == [(str(waza), 'x/x.gfbmdl', 'pic', str(out))]
    assert made.program_of(str(waza), 'x/x.gfbmdl', material, str(out), picture=lambda *a: None) is None, 'a picture that does not read'
    assert made.program_of(str(waza), 'x/x.gfbmdl', dict(material, name='none'), str(out)) is None


MODELS = os.path.join(game_files.named('FIRERED_LG_ROMFS'), 'bin', 'battle', 'waza', 'model')


@pytest.mark.skipif(not os.path.isdir(MODELS), reason="Let's Go's files are not here")
def test_a_part_with_a_program_keeps_its_colours_and_is_not_baked(tmp_path):
    """SEISMIC TOSS's sky: its parts wear their own programs in the player, so the .glb holds the mesh's colours and no baked picture."""
    import import_letsgo_effects as imp
    romfs = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(MODELS))))
    out = str(tmp_path / 'earth.glb')
    imp.convert_model(romfs, 'ew069_earth/ew069_earth.gfbmdl', None, out)
    with open(out, 'rb') as f:
        head = f.read(20)
        j = json.loads(f.read(struct.unpack_from('<I', head, 12)[0]))
    materials = {m['name']: m for m in j['materials']}
    prims = {j['materials'][p['material']]['name']: p for mesh in j['meshes'] for p in mesh['primitives']}
    assert set(prims) >= {'M_space', 'M_star', 'M_glow'}
    for name, blend in (('M_space', 'BLEND'), ('M_star', 'BLEND'), ('M_glow', 'BLEND')):
        assert materials[name].get('alphaMode') == blend and 'baseColorTexture' not in materials[name].get('pbrMetallicRoughness', {}), name
        assert 'COLOR_0' in prims[name]['attributes'], name
    # (M_earth's program reads the light, which the player feeds: blended, and no baked picture either)
    assert materials['M_earth'].get('alphaMode') == 'BLEND' and 'baseColorTexture' not in materials['M_earth']['pbrMetallicRoughness']


def test_a_moving_number_of_a_program_is_carried(monkeypatch):
    """The model's animation moves a value the program reads: the look says it at that value's place among the numbers."""
    material = {'name': 'm', 'shader': 'FxMulti01', 'values': {'BlendMode': 5, 'ColorUVScrollU': 0.0}, 'switches': {}, 'colors': {}, 'maps': []}
    monkeypatch.setattr(made, 'look_of', lambda read, table, program: {'m': {'rim': [0, 0, 0], 'power': 1.0, 'program': {'shader': ''}}})
    moving = {'fps': 30, 'materials': {'m': {'ColorUVScrollU': {'kind': 2, 'keys': [[0, 0.0], [30, 1.0]]}}}}
    out = made.looks_of({'a.gfbmdl': 'a.glb'}, {'a': {'source': 'a'}}, lambda source: [material], lambda name: moving)
    assert out['a.glb']['m']['program']['tracks'] == {'1': [[0.0, 0.0], [1.0, 1.0]]}


def test_a_program_that_reads_the_light_or_the_eye_names_them():
    """EARTHQUAKE's ground and dome read a third buffer: the way the light travels (it meets the normal in a DP3), or the eye's
    place (the fragment's world place is taken from it). Any other read keeps the look of today."""
    lit = chr(10).join(['LDC.F32X4 R0.xyz, buf2[0];', 'DP3.F32 R1.x, fragment.attrib[1], -R0;', 'LDC.F32 R2.x, buf0[0];', 'LDC.F32X4 R3.xyz, buf1[0];',
                        'MUL.F32 result_color0.xyz, R1.x, R3;'])
    assert mp.feeds(lit) == {2: {0: 'light'}}
    shader = mp.shader_of(lit)
    assert 'feeds[0]' in shader and 'colours[0]' in shader, shader
    seen = lit.replace('DP3.F32 R1.x, fragment.attrib[1], -R0;', 'ADD.F32 R1.xyz, R0, -fragment.attrib[2];')
    assert mp.feeds(seen) == {2: {0: 'eye'}} and 'feeds[1]' in mp.shader_of(seen)
    assert mp.shader_of(lit.replace('DP3.F32 R1.x, fragment.attrib[1], -R0;', 'MUL.F32 R1.x, R0, R0;')) is None


def test_earthquakes_dome_is_solid_under_its_program():
    """sh_dome03 (FxDefault02, BlendMode 0, one picture, two constants): it was written MASK and cut where its mask is dark."""
    text = chr(10).join(['TEX.F R0, fragment.attrib[1], handle(D0.x), 2D;', 'LDC.F32X4 R1.xyz, buf1[0];', 'LDC.F32X4 R2.xyz, buf1[16];',
                         'MAD.F32 result_color0.xyz, R0.x, R1, R2;'])
    text = 'LDC.U64 D0.x, buf14[0];' + chr(10) + 'LDC.F32 R3.x, buf0[0];' + chr(10) + text
    material = dict(values={'BlendMode': 0}, colors={'ConstantColor01': (0.193, 0.146, 0.016), 'ConstantColor02': (0.039, 0.014, 0)},
                    maps=[('Tex01WRAP', 0)], switches={'DepthTest': True})
    got = mp.program_of(material, ['fxmt_0_mask003_m'], text, '', ['Tex01WRAP'])
    assert got['blend'] == 'solid' and not got['through'] and got['pictures'] == ['fxmt_0_mask003_m'], got


@pytest.mark.skipif(not os.path.isdir(MODELS), reason="Let's Go's files are not here")
def test_a_program_part_keeps_the_files_own_v(tmp_path):
    """A program turns v over itself (`1 - (v - TranslateV)`), so the .glb of its part holds the file's own: SHARPEN's shell (BUG-a8ff6408),
    whose standing sides run from 0 at the foot to 0.25 at the top."""
    import import_letsgo_effects as imp
    romfs = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(MODELS))))
    out = str(tmp_path / 'shell.glb')
    imp.convert_model(romfs, 'ew159_Highlight/ew159_Highlight.gfbmdl', None, out)
    with open(out, 'rb') as f:
        data = f.read()
    length = struct.unpack_from('<I', data, 12)[0]
    j, binary = json.loads(data[20:20 + length]), data[28 + length:]

    def read(at, width):
        a = j['accessors'][at]
        view = j['bufferViews'][a['bufferView']]
        start = view.get('byteOffset', 0) + a.get('byteOffset', 0)
        step = view.get('byteStride', 4 * width)
        return [struct.unpack_from('<%df' % width, binary, start + i * step) for i in range(a['count'])]

    prim = j['meshes'][0]['primitives'][0]
    where, normal, uv = (read(prim['attributes'][k], n) for k, n in (('POSITION', 3), ('NORMAL', 3), ('TEXCOORD_0', 2)))
    standing = [(p, t) for p, nr, t in zip(where, normal, uv) if abs(nr[1]) < 0.5]
    foot = {round(t[1], 2) for p, t in standing if p[1] < 0}
    top = {round(t[1], 2) for p, t in standing if p[1] > 0}
    assert (foot, top) == ({0.0}, {0.25}), (sorted(foot), sorted(top))


def test_a_program_says_whether_its_material_writes_depth():
    mat = dict(shader='FxMulti01', values={'Tex01Rot': 9.0, 'S': 0.5, 'CullMode': 2, 'BlendMode': 5},
               colors={'ConstantColor03': (1.0, 1.0, 1.0), 'ConstantColor02': (0.0, 0.25, 0.5)}, switches={'DepthWrite': True},
               maps=[('Tex01WRAP', 0), ('ColorTexWRAP', 1)], wraps={})
    said = lambda write: mp.program_of(dict(mat, switches={'DepthWrite': write}), ['one', 'two'], FRAGMENT, 'MOV.F result.attrib[3].xy, vertex.attrib[3];\n', ['ColorTexWRAP', 'Tex01WRAP'])['depth']
    assert said(True) is True and said(False) is False


def test_a_moving_colour_of_a_program_is_carried(monkeypatch):
    """SHARPEN's shell (BUG-a8ff6408): its animation moves ConstantColor01 from black to white. A colour is carried by its place."""
    material = {'name': 'm', 'shader': 'FxMulti01', 'values': {'BlendMode': 5}, 'switches': {}, 'colors': {'ConstantColor01': (0.0, 0.0, 0.0)}, 'maps': []}
    monkeypatch.setattr(made, 'look_of', lambda read, table, program: {'m': {'rim': [0, 0, 0], 'power': 1.0, 'program': {'shader': ''}}})
    moving = {'fps': 30, 'materials': {'m': {'ConstantColor01': {'kind': 3, 'keys': [[0, [0.0, 0.0, 0.0]], [30, [1.0, 1.0, 1.0]]]}}}}
    out = made.looks_of({'a.gfbmdl': 'a.glb'}, {'a': {'source': 'a'}}, lambda source: [material], lambda name: moving)
    assert out['a.glb']['m']['program']['colour_tracks'] == {'0': [[0.0, 0.0, 0.0, 0.0], [1.0, 1.0, 1.0, 1.0]]}


CUT = 'SHORT TEMP HC;\nSLE.F32 R0.x, R0.y, R0;\nTRUNC.U.CC HC.x, R0;\nMOV.F R1.w, R0.y;\nIF NE.x;\nMOV.U.CC RC.x, {1, 0, 0, 0};\nKIL NE.x;\nENDIF;\n'


def test_the_cut_is_read():
    """BUG-5e1a7bb2: CRABHAMMER's water ends its program with a cut; unread, the part lost its program and every track of it."""
    cut = FRAGMENT.replace('END\n', CUT + 'END\n')
    shader = mp.shader_of(cut)
    assert shader is not None and shader.count('discard;') == 1 and 'if ((r0).x != 0.0) { discard; }' in shader, shader
    values = [9.0, 0.5] + [0.0] * 6
    colours = [(0, 0, 0, 1), (2.0, 3.0, 4.0, 1.0)]
    assert mp.worked(cut, values, colours, picture, {3: (0.25, 0.75, 0, 0)}) is None, 'a cut point draws nothing'
    assert mp.worked(cut.replace('SLE.F32 R0.x', 'SGT.F32 R0.x'), values, colours, picture, {3: (0.25, 0.75, 0, 0)}) is not None


def test_a_material_with_many_numbers_hands_on_what_its_program_reads():
    values = {'BlendMode': 0}
    values.update({'v%d' % i: float(i) for i in range(1, 66)})
    mat = dict(values=values, colors={}, maps=[], switches={})
    text = 'LDC.F32 R0.x, buf0[144];\nMOV.F result_color0, R0;\n'
    assert len(mp.program_of(mat, [], text, '', [])['numbers']) == 64
    assert mp.program_of(mat, [], text.replace('144', '260'), '', []) is None


def test_a_sampler_named_texture_and_a_program_with_no_picture_are_read():
    names = ['SpecularTexture', 'Tex01WRAP']
    assert mp.handles(resources(names, [1, 0])) == ['Tex01WRAP', 'SpecularTexture']
    mat = dict(values={'BlendMode': 0}, colors={}, maps=[], switches={})
    assert mp.program_of(mat, [], 'LDC.F32 R0.x, buf0[0];\nMOV.F result_color0, {1, 0, 0, 1};\n', '', None)['pictures'] == []


def test_a_picture_stored_as_screen_values_is_named(tmp_path):
    from moves import made
    waza = tmp_path / 'waza'
    (waza / 'model' / 'x').mkdir(parents=True)
    (waza / 'model' / 'x' / 'm.bnsh_fsh').write_bytes(resources(['ATex', 'BTex'], [0, 1]) + b'!!NVfp5.0\nLDC.F32 R0.x, buf0[0];\nLDC.U64 D0.x, buf14[0];\nTEX.F R1, fragment.attrib[3], handle(D0.x), 2D;\nLDC.U64 D0.x, buf14[8];\nTEX.F result_color0, fragment.attrib[3], handle(D0.x), 2D;\nEND\n\x00')
    (waza / 'model' / 'x' / 'm.bnsh_vsh').write_bytes(b'!!NVvp5.0\nEND\n\x00')
    material = dict(name='m', values={'BlendMode': 0}, colors={}, switches={}, maps=[('ATex', 0), ('BTex', 1)], textures=['screen', 'plain'], wraps={})
    got = made.program_of(str(waza), 'x/x.gfbmdl', material, str(tmp_path), picture=lambda w, s, name, o: name, stored=lambda w, s, name: {'screen': 0x1a06, 'plain': 0x0201}[name])
    assert got['screen'] == [0]


def test_an_input_taken_from_the_eye_is_the_place():
    vertex = 'MOV.F R6.xyz, vertex.attrib[1];\nDP3.F32 R7.w, R6, R6;\nMUL.F32 R7, vertex.attrib[0].y, R7;\nMOV.F result.attrib[2].xyz, R7;\n'
    assert mp.inputs(vertex) == {2: 'place'}, 'a length kept in one place marks no other'
    both = 'ADD.F32 result.attrib[2], vertex.attrib[0], vertex.attrib[1];\nMOV.F result.attrib[1], vertex.attrib[1];\n'
    assert mp.inputs(both) == {1: 'normal', 2: 'normal'}
    seen = 'LDC.F32X4 R2.xyz, buf2[0];\nADD.F32 R0.yzw, R2.xxyz, -fragment.attrib[2].xxyz;\n'
    assert mp.inputs(both, 'LDC.F32 R0.x, buf0[0];\n' + seen) == {1: 'normal', 2: 'place'}


def test_a_third_set_of_places_is_named():
    assert mp.inputs('MOV.F result.attrib[5].xy, vertex.attrib[5];\n') == {5: 'uv2'}


@pytest.mark.skipif(not os.path.isdir(MODELS), reason="Let's Go's files are not here")
def test_crabhammers_water_and_licks_tongue_are_read(tmp_path):
    from moves import made
    waza = os.path.dirname(MODELS)
    def program(source, name):
        material = next(m for m in made.materials_of(waza, source) if m['name'] == name)
        if name == 'M_water':
            assert list(material['values']).index('Dissovle_Fade_Alpha') == 28
        return made.program_of(waza, source, material, str(tmp_path))
    crab = 'ew152_crab/ew152_crab.gfbmdl'
    for name in ('M_water', 'M_water_kiseki'):
        assert program(crab, name), name
    claw = program(crab, 'M_crab')
    assert claw['pictures'].index('pictures/lit_fxmt_ew152_crab_m.png') in claw['screen'], claw
    assert program('ew122_tanM/ew122_tanM.gfbmdl', 'M_tan')['inputs'] == {1: 'normal', 2: 'place'}


@pytest.mark.skipif(not os.path.isdir(MODELS), reason="Let's Go's files are not here")
def test_a_part_with_a_program_keeps_its_third_set_of_places(tmp_path):
    """CRABHAMMER's water: its program reads a mask at a third set of places."""
    import import_letsgo_effects as imp
    romfs = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(MODELS))))
    out = str(tmp_path / 'crab.glb')
    imp.convert_model(romfs, 'ew152_crab/ew152_crab.gfbmdl', None, out)
    with open(out, 'rb') as f:
        head = f.read(20)
        j = json.loads(f.read(struct.unpack_from('<I', head, 12)[0]))
    prims = {j['materials'][p['material']]['name']: p for mesh in j['meshes'] for p in mesh['primitives']}
    for name in ('M_water', 'M_water_kiseki'):
        assert {'_UV2', 'TEXCOORD_1', 'COLOR_0'} <= set(prims[name]['attributes']), name
