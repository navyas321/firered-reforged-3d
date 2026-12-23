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


def worn(j, material):
    """The pictures of a made floor material's first, second and blend slots."""
    lg = material['extras']['lg']
    # (5, not 4: a made world's object names its second picture of light 4.)
    assert (lg['kind'], lg['mix']) == (1, 5) and material['pbrMetallicRoughness']['baseColorTexture']['index'] == lg['tex'][0]
    return [j['images'][j['textures'][lg['tex'][k]]['source']]['name'] for k in (0, 1, 4)]


def made(tmp_path):
    for name in ('d', 'd2', 'l', 'l2', 'b'):
        picture(tmp_path, name, (10, 20, 30))
    floor_glb(tmp_path / 'a.glb', 'FieldBattleShader01')
    maps = dict(Ground00Tex01='d', Ground00Tex02='d2', Ground01Tex01='l', Ground01Tex02='l2', BlendTex='b')
    battle_floor.apply(str(tmp_path / 'a.glb'), str(tmp_path), {'floor': maps})
    return read(tmp_path / 'a.glb')


def test_the_floor_is_lawn_with_its_dirt_where_the_vertex_alpha_is_low(tmp_path):
    j, binary = made(tmp_path)
    under, over = j['meshes'][0]['primitives']
    lawn, dirt = [j['materials'][p['material']] for p in (under, over)]
    assert worn(j, lawn) == ['l', 'l2', 'b'] and worn(j, dirt) == ['d', 'd2', 'b']
    assert dirt['alphaMode'] == 'BLEND' and lawn.get('alphaMode', 'OPAQUE') == 'OPAQUE'
    assert [c[3] for c in rows(j, binary, over['attributes']['COLOR_0'])] == [0.0, 1.0, 0.0]
    assert [c[3] for c in rows(j, binary, under['attributes']['COLOR_0'])] == [1.0, 1.0, 1.0], 'the lawn under it is whole'
    assert [c[:3] for c in rows(j, binary, over['attributes']['COLOR_0'])][1] == (0.5, 0.5, 0.5)
    assert rows(j, binary, over['attributes']['POSITION'])[0][1] > rows(j, binary, under['attributes']['POSITION'])[0][1]
    for p in (under, over):       # both coordinate sets as the file has them: the blend picture is read at the second
        assert p['attributes']['TEXCOORD_0'] == 1 and p['attributes']['TEXCOORD_1'] == 2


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


def test_a_picture_on_the_second_coordinates_is_laid_by_them(tmp_path):
    # The arenas' grass banks: their material draws its picture by the second set (side_uv 1); by the first it stood as tall stripes.
    for side, read in ((1, 2), (0, 1)):
        glb = tmp_path / ('bank%d.glb' % side)
        floor_glb(glb, 'FieldObjectShader')
        data = glb.read_bytes()
        j, binary = read_glb(data)
        j['materials'][0]['extras']['lg']['side_uv'] = side
        write_glb(glb, j, binary)
        battle_floor.own_coordinates(str(glb))
        j, after = read_glb(glb.read_bytes())
        assert j['meshes'][0]['primitives'][0]['attributes']['TEXCOORD_0'] == read
        assert after == binary


def read_glb(data):
    n = struct.unpack('<I', data[12:16])[0]
    return json.loads(data[20:20 + n]), data[28 + n:]


def write_glb(path, j, binary):
    text = json.dumps(j).encode()
    text += b' ' * (-len(text) % 4)
    path.write_bytes(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(binary))
                     + struct.pack('<II', len(text), 0x4E4F534A) + text + struct.pack('<II', len(binary), 0x004E4942) + binary)
