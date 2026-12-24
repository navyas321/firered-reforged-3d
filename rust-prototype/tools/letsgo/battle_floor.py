"""The battle arenas' floor (field-arena-dirt-no-lawn-no-distance). Let's Go's floor shader (FieldBattleShader01) lays two grounds, Ground00
(dirt, rock) and Ground01 (lawn), each two pictures joined by one blend picture at the floor's second coordinates, and the second ground is
weighed by the floor's vertex alpha. The converter has no rule for it and wore the first picture, the dirt, all over.

Made here: Ground01 under the whole floor and Ground00 over it where the alpha is under 1, each written as the game's two-picture ground
(letsgo_material: kind 1, `mix` 5). Readings: that the blend picture joins each pair (its second where white) and that the alpha weighs the
grounds this way round (the dirt then lies where the battlers stand, as in Let's Go's picture of the grass arena)."""
import json
import os
import struct

import numpy as np

SHADER = 'FieldBattleShader01'
RAISE = 0.2          # model units (2 mm): the dirt over the lawn, as the field's soil lies over its grass
SLOTS = ('Ground00Tex01', 'Ground00Tex02', 'Ground01Tex01', 'Ground01Tex02', 'BlendTex')


def apply(glb, texdir, maps):
    """Draws the floor of the arena file `glb` by the rule above; `maps`: {material: {slot: picture name}} of the source model."""
    data = open(glb, 'rb').read()
    n = struct.unpack('<I', data[12:16])[0]
    j, binary = json.loads(data[20:20 + n]), bytearray(data[28 + n:])
    types = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4)
    pictures = {}

    def values(at):
        a = j['accessors'][at]
        v = j['bufferViews'][a['bufferView']]
        kind = {5126: '<f4', 5125: '<u4', 5123: '<u2', 5121: 'u1'}[a['componentType']]
        w, size = types[a['type']], np.dtype(kind).itemsize
        step = v.get('byteStride', w * size)
        start = v.get('byteOffset', 0) + a.get('byteOffset', 0)
        return np.array([np.frombuffer(binary, kind, w, start + k * step) for k in range(a['count'])])

    def view(blob):
        binary.extend(b'\0' * (-len(binary) % 4))
        j['bufferViews'].append(dict(buffer=0, byteOffset=len(binary), byteLength=len(blob)))
        binary.extend(blob)
        return len(j['bufferViews']) - 1

    def accessor(rows, kind, code=5126):
        a = dict(bufferView=view(np.asarray(rows, '<f4' if code == 5126 else '<u4').tobytes()), componentType=code, count=len(rows), type=kind)
        if kind == 'VEC3':
            a.update(min=[float(x) for x in np.min(rows, 0)], max=[float(x) for x in np.max(rows, 0)])
        j['accessors'].append(a)
        return len(j['accessors']) - 1

    def texture(name, sampler):
        if name not in pictures:
            with open(os.path.join(texdir, name + '.png'), 'rb') as f:
                j['images'].append(dict(bufferView=view(f.read()), mimeType='image/png', name=name))
            j['textures'].append(dict(source=len(j['images']) - 1, sampler=sampler))
            pictures[name] = len(j['textures']) - 1
        return pictures[name]

    def material(source, of, ground):
        sampler = j['textures'][source['pbrMetallicRoughness']['baseColorTexture']['index']].get('sampler', 0)
        first, second, blend = [texture(of[s], sampler) for s in (ground + 'Tex01', ground + 'Tex02', 'BlendTex')]
        out = json.loads(json.dumps(source))
        out['name'] = '%s|%s' % (source['name'].split('|')[0], of[ground + 'Tex01'])
        out['pbrMetallicRoughness']['baseColorTexture'] = dict(index=first)
        out['extras']['lg'].update(kind=1, mix=5, tex=[first, second, -1, -1, blend, -1])
        j['materials'].append(out)
        return len(j['materials']) - 1

    drawn = False
    for mesh in j.get('meshes', []):
        for p in list(mesh['primitives']):
            source = j['materials'][p['material']]
            if source.get('extras', {}).get('lg', {}).get('shader') != SHADER:
                continue
            of, attrs = maps.get(source['name'].split('|')[0], {}), p['attributes']
            if any(s not in of or not os.path.isfile(os.path.join(texdir, of[s] + '.png')) for s in SLOTS) or 'TEXCOORD_1' not in attrs or 'COLOR_0' not in attrs:
                print('battle floor: %s: not the two-ground floor the rule reads, drawn with its first picture' % source['name'].split('|')[0])
                continue
            colour = values(attrs['COLOR_0']).astype(np.float32)
            dirt, lawn = material(source, of, 'Ground00'), material(source, of, 'Ground01')
            whole, part = colour.copy(), colour.copy()
            whole[:, 3], part[:, 3] = 1.0, 1.0 - colour[:, 3]
            attrs['COLOR_0'] = accessor(whole, 'VEC4')
            p['material'] = lawn
            faces = values(p['indices']).reshape(-1) if 'indices' in p else np.arange(len(colour))
            faces = faces.reshape(-1, 3)
            faces = faces[(part[:, 3][faces] > 0).any(1)]
            if len(faces):
                j['materials'][dirt]['alphaMode'] = 'BLEND'
                raised = values(attrs['POSITION']).astype(np.float32)
                raised[:, 1] += RAISE
                mesh['primitives'].append(dict(p, material=dirt, indices=accessor(faces.reshape(-1, 1), 'SCALAR', 5125),
                                               attributes=dict(attrs, POSITION=accessor(raised, 'VEC3'), COLOR_0=accessor(part, 'VEC4'))))
            drawn = True
    if not drawn:
        return
    j['buffers'][0]['byteLength'] = len(binary)
    text = json.dumps(j, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    binary.extend(b'\0' * (-len(binary) % 4))
    with open(glb, 'wb') as f:
        f.write(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(binary)) + struct.pack('<II', len(text), 0x4E4F534A) + text
                + struct.pack('<II', len(binary), 0x004E4942) + bytes(binary))


def own_coordinates(glb):
    """A plain picture its material draws by the second coordinates (`side_uv`: Tex01_UV 1, the grass banks round the arenas) is laid by them: the
    converter wrote the first set, on which the bank's picture was stretched into tall stripes."""
    data = open(glb, 'rb').read()
    n = struct.unpack('<I', data[12:16])[0]
    j, rest = json.loads(data[20:20 + n]), data[20 + n:]
    moved = False
    for mesh in j.get('meshes', []):
        for p in mesh['primitives']:
            lg = j['materials'][p['material']].get('extras', {}).get('lg', {})
            if lg.get('kind') == 0 and lg.get('side_uv') == 1 and 'TEXCOORD_1' in p['attributes']:
                p['attributes']['TEXCOORD_0'] = p['attributes']['TEXCOORD_1']
                moved = True
    if not moved:
        return
    text = json.dumps(j, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    with open(glb, 'wb') as f:
        f.write(struct.pack('<III', 0x46546C67, 2, 20 + len(text) + len(rest)) + struct.pack('<II', len(text), 0x4E4F534A) + text + rest)
