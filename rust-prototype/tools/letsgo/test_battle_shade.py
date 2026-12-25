"""The battle arenas' objects are shaded as the made places' are (Let's Go's object shading: no face is shaded by its direction but by its shadow
ramp), on a made-up file and made-up pictures."""
import json
import struct

from PIL import Image

import battle_shade


def arena_glb(path, shaders):
    """One material to each shader name, each with its picture in slot 0."""
    binary = b'PNG!'
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=len(binary))], bufferViews=[dict(buffer=0, byteOffset=0, byteLength=4)],
             images=[dict(bufferView=0, mimeType='image/png', name='old')], samplers=[dict()], textures=[dict(source=0, sampler=0)],
             materials=[dict(name='%s|old' % name, extras=dict(lg=dict(kind=0, shader=shader, tex=[0, -1, -1, -1, -1, -1], deep_color=[0.2, 0.2, 0.2])))
                        for name, shader in shaders])
    text = json.dumps(j).encode()
    text += b' ' * (-len(text) % 4)
    path.write_bytes(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(binary))
                     + struct.pack('<II', len(text), 0x4E4F534A) + text + struct.pack('<II', len(binary), 0x004E4942) + binary)


def read(path):
    b = path.read_bytes()
    n = struct.unpack('<I', b[12:16])[0]
    return json.loads(b[20:20 + n])


def source(name, shader, maps=(), colors=None, switches=None):
    return dict(name=name, shader=shader, maps=list(maps), colors=colors or {}, switches=switches or {})


def test_an_arena_s_wall_is_shaded_as_an_object_and_its_ramp_is_carried(tmp_path):
    Image.new('RGB', (8, 8), (255, 255, 255)).save(tmp_path / 'white.png')
    Image.new('RGB', (8, 8), (60, 90, 120)).save(tmp_path / 'ramp.png')
    glb = tmp_path / 'a.glb'
    named = [('wall', 'FieldObjectShader'), ('floor', 'FieldObjectShader_room'), ('deck', 'FieldObjectShader_room'), ('sea', 'FieldWaterShader01'),
             ('lamp', 'FieldObjectShader_Emission')]
    arena_glb(glb, named)
    of = {'wall': source('wall', 'FieldObjectShader'),
          'floor': source('floor', 'FieldObjectShader_room', [('ShadowToonTable', 'white')]),
          'deck': source('deck', 'FieldObjectShader_room', [('ShadowToonTable', 'ramp')], dict(lightColor=(0.5, 0.25, 0.125, 1.0)), dict(LightDir_Hilight=True)),
          'sea': source('sea', 'FieldWaterShader01'),
          'lamp': source('lamp', 'FieldObjectShader_Emission', colors=dict(EmissionColor=(1.0, 1.0, 1.0, 1.0)))}
    battle_shade.apply(str(glb), str(tmp_path), of, lambda source_, slot: dict(source_['maps']).get(slot))
    j = read(glb)
    lg = {m['name'].split('|')[0]: m['extras']['lg'] for m in j['materials']}
    # A wall names no ramp: object shading with none, so it stands at its picture's brightness whatever way it faces (not by N.L).
    assert (lg['wall']['toon'], lg['wall']['tex'][3:5], lg['wall']['deep_color']) == (1, [-1, -1], [0.0, 0.0, 0.0])
    # A flat white ramp darkens no face: the same as none.
    assert (lg['floor']['toon'], lg['floor']['tex'][3]) == (1, -1)
    # A ramp with shade in it is carried in slot 3, read clamped; the light colour comes with its switch.
    at = lg['deck']['tex'][3]
    texture = j['textures'][at]
    assert j['images'][texture['source']]['name'] == 'ramp' and j['samplers'][texture['sampler']]['wrapS'] == 33071
    assert lg['deck']['deep_color'] == [0.5, 0.25, 0.125]
    # Water is not an object, and a glowing lamp keeps the lighting that draws its glow.
    assert 'toon' not in lg['sea'] and 'toon' not in lg['lamp']
