"""The battle arenas' objects (walls, pillars, stands). Let's Go's object shading lights a face by the material's shadow ramp, not by its
direction: a wall that names no ramp stands as bright as its picture. The converter marked none, so an arena's walls took the standard lighting
and, under a room's sun from straight above, stood grey.

The made places' rule (world/make_zone.py): the three object shaders, and the emission shader where it names a ramp and nothing of it glows, are
drawn by the game's object shading (letsgo_material: `toon`), slot 3 the shadow ramp, slot 4 the light ramp."""
import json
import os
import struct

from PIL import Image

import mips

OBJECT_SHADERS = ('FieldObjectShader', 'FieldObjectShader_room', 'FieldDefaultShader')
RAMPS = ((3, 'ShadowToonTable'), (4, 'lightToonTable'))


def flat_white(path):
    """Whether a ramp picture is white all over: it shades nothing."""
    with Image.open(path) as image:
        return all(low >= 250 for low, _high in image.convert('RGB').getextrema())


def apply(glb, texdir, sources, picture_of):
    """Marks the object materials of the arena file `glb`. `sources`: {material name: the source model's material}; `picture_of(source, slot)`:
    the name of the picture in that slot, or None."""
    data = open(glb, 'rb').read()
    n = struct.unpack('<I', data[12:16])[0]
    j, binary = json.loads(data[20:20 + n]), bytearray(data[28 + n:])
    textures, marked = {}, False

    def texture(name):
        if name not in textures:
            with open(os.path.join(texdir, name + '.png'), 'rb') as f:
                blob = mips.picture(f.read(), name)
            binary.extend(b'\0' * (-len(binary) % 4))
            j['bufferViews'].append(dict(buffer=0, byteOffset=len(binary), byteLength=len(blob)))
            binary.extend(blob)
            sampler = dict(wrapS=mips.CLAMP_TO_EDGE, wrapT=mips.CLAMP_TO_EDGE, magFilter=9729, minFilter=9987)
            if sampler not in j['samplers']:
                j['samplers'].append(sampler)
            j['images'].append(dict(bufferView=len(j['bufferViews']) - 1, mimeType=mips.MIME, name=name))
            j['textures'].append(dict(source=len(j['images']) - 1, sampler=j['samplers'].index(sampler)))
            textures[name] = len(j['textures']) - 1
        return textures[name]

    for material in j.get('materials', []):
        lg = material.get('extras', {}).get('lg', {})
        source = sources.get(material['name'].split('|')[0])
        if source is None:
            continue
        ramps = {}
        for at, slot in RAMPS:
            name = picture_of(source, slot)
            if name and os.path.isfile(os.path.join(texdir, name + '.png')):
                ramps[slot] = (at, name)
        shader = lg.get('shader')
        glows = shader == 'FieldObjectShader_Emission' and any((source['colors'].get('EmissionColor') or [0, 0, 0])[:3])
        if not (shader in OBJECT_SHADERS or (shader == 'FieldObjectShader_Emission' and 'ShadowToonTable' in ramps and not glows)):
            continue
        for slot, (at, name) in ramps.items():
            # (a flat white shadow ramp shades nothing, as none: left out)
            if not (slot == 'ShadowToonTable' and flat_white(os.path.join(texdir, name + '.png'))):
                lg['tex'][at] = texture(name)
        light = source['colors'].get('lightColor') if source['switches'].get('LightDir_Hilight') else None
        lg.update(toon=1, deep_color=list(light[:3]) if light else [0.0, 0.0, 0.0])
        marked = True
    if not marked:
        return
    j['buffers'][0]['byteLength'] = len(binary)
    text = json.dumps(j, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    binary.extend(b'\0' * (-len(binary) % 4))
    with open(glb, 'wb') as f:
        f.write(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(binary)) + struct.pack('<II', len(text), 0x4E4F534A) + text
                + struct.pack('<II', len(binary), 0x004E4942) + bytes(binary))
