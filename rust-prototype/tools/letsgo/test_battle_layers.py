"""A battle arena wall's second picture (the Cerulean gym's rainbow and its stars) is laid over the first by the vertex alpha, on made-up
pictures and a made-up file."""
import json
import struct

from PIL import Image

import battle_layers


def wall_glb(path, alphas):
    """One wall of three triangles, one material: each triangle's three corners carry one of `alphas`; uv1 = uv0 / 2."""
    position = struct.pack('<27f', *[c for t in range(3) for c in (t * 100, 0, 0, t * 100 + 50, 0, 0, t * 100, 50, 0)])
    normal = struct.pack('<27f', *(0, 0, 1) * 9)
    uv0 = struct.pack('<18f', *(4, 0, 6, 0, 4, 1) * 3)
    uv1 = struct.pack('<18f', *(0, 0, 0.5, 0, 0, 0.5) * 3)
    colour = struct.pack('<36f', *[c for a in alphas for _ in range(3) for c in (1, 1, 1, a)])
    blobs = [position, normal, uv0, uv1, colour, b'PNG!']
    views, binary = [], b''
    for blob in blobs:
        views.append(dict(buffer=0, byteOffset=len(binary), byteLength=len(blob)))
        binary += blob
    kinds = ['VEC3', 'VEC3', 'VEC2', 'VEC2', 'VEC4']
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=len(binary))], bufferViews=views,
             accessors=[dict(bufferView=v, componentType=5126, count=9, type=t) for v, t in enumerate(kinds)],
             images=[dict(bufferView=5, mimeType='image/png', name='old')], samplers=[dict()], textures=[dict(source=0, sampler=0)],
             materials=[dict(name='wall|old', pbrMetallicRoughness=dict(baseColorTexture=dict(index=0)),
                             extras=dict(lg=dict(kind=0, shader='FieldDefaultShader', tex=[0, -1, -1, -1, -1, -1])))],
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=0, NORMAL=1, TEXCOORD_0=2, TEXCOORD_1=3, COLOR_0=4), material=0)])])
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
    one = {5126: 'f', 5125: 'I'}[a['componentType']]
    return [struct.unpack_from('<%d%s' % (w, one), binary, v['byteOffset'] + k * 4 * w) for k in range(a['count'])]


def source(first, second, shader='FieldDefaultShader', blend=1):
    return dict(name='wall', shader=shader, values=dict(TexBlendType=blend, Tex02_UV=1), maps=[('Texture01', first), ('Texture02', second)])


def made(tmp_path, of, alphas=(1.0, 0.0, 0.5)):
    Image.new('RGB', (8, 8), (200, 220, 240)).save(tmp_path / 'pale.png')
    Image.new('RGB', (8, 8), (250, 120, 160)).save(tmp_path / 'rainbow.png')
    Image.new('RGB', (8, 8), (128, 128, 128)).save(tmp_path / 'grey.png')
    glb = tmp_path / 'a.glb'
    wall_glb(glb, alphas)
    before = glb.read_bytes()
    battle_layers.apply(str(glb), str(tmp_path), {'wall': of}, lambda source_, slot: dict(source_['maps']).get(slot))
    return glb, before


def test_the_second_picture_lies_over_the_first_by_the_vertex_alpha(tmp_path):
    glb, _ = made(tmp_path, source('pale', 'rainbow'))
    j, binary = read(glb)
    drawn = []
    for p in j['meshes'][0]['primitives']:
        material = j['materials'][p['material']]
        picture = j['images'][j['textures'][material['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]['name']
        faces = [i for (i,) in rows(j, binary, p['indices'])]
        uv = rows(j, binary, p['attributes']['TEXCOORD_0'])
        z = rows(j, binary, p['attributes']['POSITION'])[faces[0]][2]
        alpha = rows(j, binary, p['attributes']['COLOR_0'])[faces[0]][3]
        drawn.append((picture, material.get('alphaMode', 'OPAQUE'), sorted(set(i // 3 for i in faces)), uv[faces[1]], round(z, 2), alpha))
    # Where the alpha is 0 or between, the first picture, on its own coordinates.
    assert ('old', 'OPAQUE', [1, 2], (6.0, 0.0), 0.0, 0.0) in drawn
    # Where it is 1, the second alone, on the second coordinates.
    assert ('rainbow', 'OPAQUE', [0], (0.5, 0.0), 0.0, 1.0) in drawn
    # Between, the second over the first, a hair out along the normal, as much as the alpha says.
    assert ('rainbow', 'BLEND', [2], (0.5, 0.0), 0.2, 0.5) in drawn
    assert len(drawn) == 3


def test_a_grey_second_picture_and_a_mask_first_are_not_layers(tmp_path):
    # A grey gradient is a light map, not a picture to lay over the wall.
    glb, before = made(tmp_path, source('pale', 'grey'))
    assert glb.read_bytes() == before
    glb, before = made(tmp_path, source('pale', 'rainbow', shader='FieldObjectShader_room'))
    assert glb.read_bytes() == before
    glb, before = made(tmp_path, source('pale', 'rainbow', blend=0))
    assert glb.read_bytes() == before
    (tmp_path / 'rockmask.png').write_bytes((tmp_path / 'pale.png').read_bytes())
    glb, before = made(tmp_path, source('rockmask', 'rainbow'))
    assert glb.read_bytes() == before
