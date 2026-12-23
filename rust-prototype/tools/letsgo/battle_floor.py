"""The battle arenas' floor (field-arena-dirt-no-lawn-no-distance). Let's Go's floor shader (FieldBattleShader01) lays two grounds: dirt
(Ground00) and lawn (Ground01), each two pictures joined by one blend picture, and the lawn is weighed by the floor's vertex alpha, so the
dirt shows where the battlers stand. The converter has no rule for it and wore the first picture, the dirt, all over.

Made here: the lawn (each pair joined into one picture) under the whole floor, and the dirt over it where the alpha is under 1. Readings: that
the blend picture joins each pair (its second where white), and its grey as the weight."""
import io
import json
import os
import struct

import numpy as np
from PIL import Image

SHADER = 'FieldBattleShader01'
RAISE = 0.2          # model units (2 mm): the dirt over the lawn, as the field's soil lies over its grass
TILE = 512           # the widest a ground picture is kept


def linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def shown(c):
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.clip(c, 0, None) ** (1 / 2.4) - 0.055)


def joined(texdir, first, second, blend, times, shift):
    """One picture of `times` ground tiles each way: `second` laid over `first` by the blend picture, which covers the whole of it once,
    moved by `shift` (shares of its size)."""
    def read(name, size, mode):
        return Image.open(os.path.join(texdir, name + '.png')).convert(mode).resize((size, size), Image.BILINEAR)
    tile = min(TILE, max(Image.open(os.path.join(texdir, n + '.png')).width for n in (first, second)))
    size = tile * times
    a, b = [np.tile(linear(np.asarray(read(n, tile, 'RGB'), float) / 255), (times, times, 1)) for n in (first, second)]
    w = np.asarray(read(blend, size, 'L'), float) / 255
    w = np.roll(w, (-round(shift[1] * size), -round(shift[0] * size)), (0, 1))[..., None]
    out = io.BytesIO()
    Image.fromarray((shown(a + (b - a) * w) * 255 + 0.5).astype(np.uint8), 'RGB').save(out, 'PNG')
    return out.getvalue()


def period(uv0, uv1):
    """(times, shift) where uv1 = uv0 / times + shift, or None: the blend picture's cover of the ground tiles."""
    out = []
    for axis in (0, 1):
        a, b = uv0[:, axis], uv1[:, axis]
        if np.ptp(a) == 0:
            return None
        slope, start = np.polyfit(a, b, 1)
        times = int(round(1 / slope)) if slope > 0 else 0
        if not 1 <= times <= 4 or abs(slope * times - 1) > 0.01 or np.abs(a * slope + start - b).max() > 0.01:
            return None
        out.append((times, start % 1.0))
    return (out[0][0], (out[0][1], out[1][1])) if out[0][0] == out[1][0] else None


def apply(glb, texdir, maps):
    """Draws the floor of the arena file `glb` by the rule above; `maps`: {material: {slot: picture name}} of the source model."""
    data = open(glb, 'rb').read()
    n = struct.unpack('<I', data[12:16])[0]
    j, binary = json.loads(data[20:20 + n]), bytearray(data[28 + n:])
    types = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4)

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

    def material(source, png, name):
        sampler = j['textures'][source['pbrMetallicRoughness']['baseColorTexture']['index']].get('sampler', 0)
        j['images'].append(dict(bufferView=view(png), mimeType='image/png', name=name))
        j['textures'].append(dict(source=len(j['images']) - 1, sampler=sampler))
        at = len(j['textures']) - 1
        out = json.loads(json.dumps(source))
        out['name'] = '%s|%s' % (source['name'].split('|')[0], name)
        out['pbrMetallicRoughness']['baseColorTexture'] = dict(index=at)
        out['extras']['lg']['tex'][0] = at
        j['materials'].append(out)
        return len(j['materials']) - 1

    drawn = False
    for mesh in j.get('meshes', []):
        for p in list(mesh['primitives']):
            source = j['materials'][p['material']]
            of = maps.get(source['name'].split('|')[0])
            if source.get('extras', {}).get('lg', {}).get('shader') != SHADER or not of:
                continue
            want = ['%s%s' % (g, t) for g in ('Ground00', 'Ground01') for t in ('Tex01', 'Tex02')] + ['BlendTex']
            attrs = p['attributes']
            covers = 'TEXCOORD_1' in attrs and period(values(attrs['TEXCOORD_0']), values(attrs['TEXCOORD_1']))
            if not covers or any(slot not in of for slot in want) or 'COLOR_0' not in attrs:
                print('battle floor: %s: not the two-ground floor the rule reads, drawn with its first picture' % source['name'].split('|')[0])
                continue
            times, shift = covers
            colour = values(attrs['COLOR_0']).astype(np.float32)
            dirt = material(source, joined(texdir, of['Ground00Tex01'], of['Ground00Tex02'], of['BlendTex'], times, shift), of['Ground00Tex01'])
            lawn = material(source, joined(texdir, of['Ground01Tex01'], of['Ground01Tex02'], of['BlendTex'], times, shift), of['Ground01Tex01'])
            attrs['TEXCOORD_0'] = accessor(values(attrs['TEXCOORD_0']) / times, 'VEC2')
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
                over = dict(p, material=dirt, attributes=dict(attrs, POSITION=accessor(raised, 'VEC3'), COLOR_0=accessor(part, 'VEC4')),
                            indices=accessor(faces.reshape(-1, 1), 'SCALAR', 5125))
                mesh['primitives'].append(over)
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
