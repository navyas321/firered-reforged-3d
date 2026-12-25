"""A battle arena wall's second picture (the Cerulean gym's rainbow and its stars). Let's Go's plain shader (FieldDefaultShader, TexBlendType 1)
names two pictures; the converter wore the first and the second was nowhere in the file.

Made here: the second picture over the first by the vertex alpha, at its own coordinates (Tex02_UV), as the arena floor's second ground is
(battle_floor). Readings: that the alpha weighs them this way round (the Cerulean back wall's alpha is 1 and the rainbow is its second picture),
and that only a second picture with colour in it is a layer: the grey gradients other walls name are light maps and are left undrawn. A first
picture that is a mask is another rule's and is left alone."""
import json
import os
import struct

import numpy as np
from PIL import Image

import mips

SHADER = 'FieldDefaultShader'
RAISE = 0.2          # model units (2 mm): the second picture over the first, where both show
COLOURED = 40        # the widest gap between a pixel's channels, of 255, over which a picture has colour in it (grey maps: 15 at most)


def has_colour(path):
    with Image.open(path) as image:
        rgb = np.asarray(image.convert('RGB'), dtype=np.int16)
    return int((rgb.max(axis=2) - rgb.min(axis=2)).max()) > COLOURED


def apply(glb, texdir, sources, picture_of):
    """Draws the walls of the arena file `glb` by the rule above. `sources`: {material name: the source model's material};
    `picture_of(source, slot)`: the name of the picture in that slot, or None."""
    data = open(glb, 'rb').read()
    n = struct.unpack('<I', data[12:16])[0]
    j, binary = json.loads(data[20:20 + n]), bytearray(data[28 + n:])
    types = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4)
    textures, layered, drawn = {}, {}, False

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
        if name not in textures:
            with open(os.path.join(texdir, name + '.png'), 'rb') as f:
                j['images'].append(dict(bufferView=view(mips.picture(f.read(), name)), mimeType=mips.MIME, name=name))
            j['textures'].append(dict(source=len(j['images']) - 1, sampler=sampler))
            textures[name] = len(j['textures']) - 1
        return textures[name]

    def material(at, name, blended):
        if (at, blended) not in layered:
            source = j['materials'][at]
            sampler = j['textures'][source['pbrMetallicRoughness']['baseColorTexture']['index']].get('sampler', 0)
            out = json.loads(json.dumps(source))
            out['name'] = '%s|%s' % (source['name'].split('|')[0], name)
            out['pbrMetallicRoughness']['baseColorTexture'] = dict(index=texture(name, sampler))
            out['extras']['lg']['tex'][0] = textures[name]
            if blended:
                out['alphaMode'] = 'BLEND'
            j['materials'].append(out)
            layered[(at, blended)] = len(j['materials']) - 1
        return layered[(at, blended)]

    for mesh in j.get('meshes', []):
        for p in list(mesh['primitives']):
            source = sources.get(j['materials'][p['material']]['name'].split('|')[0])
            if source is None or source['shader'] != SHADER or source['values'].get('TexBlendType') != 1:
                continue
            first, second = picture_of(source, 'Texture01'), picture_of(source, 'Texture02')
            attrs = p['attributes']
            uv = 'TEXCOORD_1' if source['values'].get('Tex02_UV') == 1 else 'TEXCOORD_0'
            if not (first and second) or first == second or 'mask' in first or uv not in attrs or 'COLOR_0' not in attrs:
                continue
            path = os.path.join(texdir, second + '.png')
            if not os.path.isfile(path) or not has_colour(path):
                continue
            colour = values(attrs['COLOR_0']).astype(np.float32)
            bytes_of = {5121: 255.0, 5123: 65535.0}.get(j['accessors'][attrs['COLOR_0']]['componentType'])
            if bytes_of:
                colour /= bytes_of
            faces = values(p['indices']).reshape(-1) if 'indices' in p else np.arange(len(colour))
            faces = faces.reshape(-1, 3)
            alpha = colour[:, 3][faces]
            whole, none = (alpha >= 0.999).all(1), (alpha <= 0.001).all(1)
            if none.all():
                continue
            second_attrs = dict(attrs, TEXCOORD_0=attrs[uv], COLOR_0=accessor(colour, 'VEC4'))
            attrs['COLOR_0'] = second_attrs['COLOR_0']
            at = p['material']

            def part(of, chosen, **change):
                return dict(of, indices=accessor(chosen.reshape(-1, 1), 'SCALAR', 5125), **change)

            added = []
            if whole.any():
                added.append(part(p, faces[whole], material=material(at, second, False), attributes=second_attrs))
            mixed = ~whole & ~none
            if mixed.any():
                raised = values(attrs['POSITION']).astype(np.float32)
                if 'NORMAL' in attrs:
                    raised = raised + RAISE * values(attrs['NORMAL']).astype(np.float32)
                added.append(part(p, faces[mixed], material=material(at, second, True),
                                  attributes=dict(second_attrs, POSITION=accessor(raised, 'VEC3'))))
            if (~whole).any():
                p.update(indices=part(p, faces[~whole])['indices'])
                mesh['primitives'].extend(added)
            else:      # nothing of the first shows: the second takes its place
                p.update(added[0])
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
