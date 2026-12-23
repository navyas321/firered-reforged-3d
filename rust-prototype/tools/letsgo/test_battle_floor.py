"""The battle arenas' floor and far ring (field-arena-dirt-no-lawn-no-distance), on made-up pictures and a made-up file."""
import json
import struct

from PIL import Image

import battle_floor
import import_letsgo_battle

DIRT, DIRT2, LAWN, LAWN2 = (200, 150, 80), (180, 140, 60), (100, 200, 60), (220, 230, 70)


def picture(folder, name, colour):
    Image.new('RGB', (8, 8), colour).save(folder / (name + '.png'))


def floor_glb(path, shader):
    """One triangle of one material: uv0, uv1 = uv0 / 2 + 0.5, and a vertex alpha of 1, 0, 1."""
    position = struct.pack('<9f', 0, 0, 0, 100, 0, 0, 0, 0, 100)
    uv0 = struct.pack('<6f', -10, -10, 10, -10, -10, 10)
    uv1 = struct.pack('<6f', -4.5, -4.5, 5.5, -4.5, -4.5, 5.5)
    colour = struct.pack('<12f', 1, 1, 1, 1, 0.5, 0.5, 0.5, 0, 1, 1, 1, 1)
    blobs = [position, uv0, uv1, colour, b'PNG!']
    views, binary = [], b''
    for blob in blobs:
        views.append(dict(buffer=0, byteOffset=len(binary), byteLength=len(blob)))
        binary += blob
    kinds = [('VEC3', 0), ('VEC2', 1), ('VEC2', 2), ('VEC4', 3)]
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=len(binary))], bufferViews=views,
             accessors=[dict(bufferView=v, componentType=5126, count=3, type=t) for t, v in kinds],
             images=[dict(bufferView=4, mimeType='image/png', name='old')], samplers=[dict()], textures=[dict(source=0, sampler=0)],
             materials=[dict(name='floor|old', pbrMetallicRoughness=dict(baseColorTexture=dict(index=0)),
                             extras=dict(lg=dict(kind=0, shader=shader, tex=[0, -1, -1, -1, -1, -1])))],
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=0, TEXCOORD_0=1, TEXCOORD_1=2, COLOR_0=3), material=0)])])
    text = json.dumps(j).encode()
    text += b' ' * (-len(text) % 4)
    path.write_bytes(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(binary))
                     + struct.pack('<II', len(text), 0x4E4F534A) + text + struct.pack('<II', len(binary), 0x004E4942) + binary)


def read(path):
    b = path.read_bytes()
    n = struct.unpack('<I', b[12:16])[0]
    return json.loads(b[20:20 + n]), b[28 + n:]


def rows(j, binary, accessor):
    a = j['accessors'][accessor]
    v = j['bufferViews'][a['bufferView']]
    w = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4)[a['type']]
    at = v.get('byteOffset', 0) + a.get('byteOffset', 0)
    one = {5126: 'f', 5125: 'I'}[a['componentType']]
    return [struct.unpack_from('<%d%s' % (w, one), binary, at + k * 4 * w) for k in range(a['count'])]


def shown(j, binary, material):
    import io
    lg = material['extras']['lg']
    image = j['images'][j['textures'][lg['tex'][0]]['source']]
    assert material['pbrMetallicRoughness']['baseColorTexture']['index'] == lg['tex'][0]
    v = j['bufferViews'][image['bufferView']]
    return Image.open(io.BytesIO(binary[v['byteOffset']:v['byteOffset'] + v['byteLength']])).convert('RGB').getpixel((0, 0))


def made(tmp_path, blend):
    for name, colour in (('d', DIRT), ('d2', DIRT2), ('l', LAWN), ('l2', LAWN2), ('b', blend)):
        picture(tmp_path, name, colour)
    floor_glb(tmp_path / 'a.glb', 'FieldBattleShader01')
    maps = dict(Ground00Tex01='d', Ground00Tex02='d2', Ground01Tex01='l', Ground01Tex02='l2', BlendTex='b')
    battle_floor.apply(str(tmp_path / 'a.glb'), str(tmp_path), {'floor': maps})
    return read(tmp_path / 'a.glb')


def test_the_floor_is_lawn_with_its_dirt_where_the_vertex_alpha_is_low(tmp_path):
    j, binary = made(tmp_path, (255, 255, 255))
    under, over = j['meshes'][0]['primitives']
    lawn, dirt = [j['materials'][p['material']] for p in (under, over)]
    assert shown(j, binary, lawn) == LAWN2 and shown(j, binary, dirt) == DIRT2, 'a white blend picture: the second of each pair'
    assert dirt['alphaMode'] == 'BLEND' and lawn.get('alphaMode', 'OPAQUE') == 'OPAQUE'
    assert [c[3] for c in rows(j, binary, over['attributes']['COLOR_0'])] == [0.0, 1.0, 0.0]
    assert [c[3] for c in rows(j, binary, under['attributes']['COLOR_0'])] == [1.0, 1.0, 1.0], 'the lawn under it is whole'
    assert [c[:3] for c in rows(j, binary, over['attributes']['COLOR_0'])][1] == (0.5, 0.5, 0.5)
    assert rows(j, binary, over['attributes']['POSITION'])[0][1] > rows(j, binary, under['attributes']['POSITION'])[0][1]
    # The made picture covers two ground tiles each way (the blend picture's period): the coordinates are halved.
    assert rows(j, binary, under['attributes']['TEXCOORD_0']) == [(-5.0, -5.0), (5.0, -5.0), (-5.0, 5.0)]


def test_a_black_blend_picture_gives_the_first_of_each_pair(tmp_path):
    j, binary = made(tmp_path, (0, 0, 0))
    under, over = j['meshes'][0]['primitives']
    assert shown(j, binary, j['materials'][under['material']]) == LAWN and shown(j, binary, j['materials'][over['material']]) == DIRT


def test_another_shaders_floor_is_left_as_made(tmp_path):
    floor_glb(tmp_path / 'a.glb', 'FieldGroundShader01')
    before = (tmp_path / 'a.glb').read_bytes()
    battle_floor.apply(str(tmp_path / 'a.glb'), str(tmp_path), {})
    assert (tmp_path / 'a.glb').read_bytes() == before


def test_an_arena_lists_its_far_ring_where_lets_go_has_one(tmp_path, monkeypatch):
    background = tmp_path / 'romfs' / 'bin' / 'archive' / 'background'
    background.mkdir(parents=True)
    (background / 'btl_F_grass.gfpak').write_bytes(b'')
    done = []

    def convert(romfs, name, dst):
        done.append(name)
        with open(dst, 'wb') as f:
            f.write(name.encode())
        return dict(meshes=1)

    monkeypatch.setattr(import_letsgo_battle, 'convert_stage', convert)
    monkeypatch.setattr(import_letsgo_battle.arenas, 'read', lambda romfs: {})
    monkeypatch.setattr(import_letsgo_battle.battle_waiting, 'write', lambda romfs, out: None)
    import_letsgo_battle.main(str(tmp_path / 'romfs'), str(tmp_path / 'out'))
    listed = json.loads((tmp_path / 'out' / 'battle' / 'battle.json').read_text())
    assert listed['btl_N_grass']['far'] == 'letsgo/battle/btl_F_grass.glb' and done.count('btl_F_grass') == 1
    assert 'far' not in listed['btl_N_road'] and 'btl_F_grass' not in listed
