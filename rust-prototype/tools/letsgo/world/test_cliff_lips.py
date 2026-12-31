"""BUG-5e1a7c87, out of doors: a cliff's sloped lip that the file lays by its side set wears the cliff picture, as its caves' courses do.
The file marks a face with no side picture by laying its three side corners on one point (u -0.05 v 0.95 out of doors); a lip's corners lie
apart on the picture."""
import struct

import pytest

import make_zone
from test_make_zone import folder, part, read

LAID = ((8.0, 0.9), (8.2, 0.9), (8.0, 0.96))        # three corners apart on the picture
MARK = ((-0.05, 0.95),) * 3
POINT = ((0.9, 1.0),) * 3


@pytest.mark.parametrize('shader, sides, level, want', [
    ('FieldCliffShader01', LAID, 0.85, 'stones'),
    ('FieldCliffShader01', LAID, 0.70, 'stones'),
    ('FieldCliffShader01', MARK, 0.85, 'soil'),
    ('FieldCliffShader01', POINT, 0.85, 'soil'),
    ('FieldCliffShader01', LAID, 1.0, 'soil'),         # a level top stays the ground
    ('FieldRockShader', LAID, 0.85, 'soil'),           # its rock tops carry no mark: the file does not say
])
def test_a_cliff_s_lip_out_of_doors(tmp_path, shader, sides, level, want):
    data = b''
    for (x, z), side in zip(((100, 100), (100, 200), (200, 100)), sides):
        data += struct.pack('<3f3f2f2f', x, 0.0, z, 0.0, level, (1 - level * level) ** 0.5, 0.25, 0.75, *side)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2)]
    values, maps = dict(Tex01_UV=1), [('CliffTex01', 'stones'), ('GroundTex01', 'soil')]
    source = dict(name='cliff', shader=shader, maps=[(slot, k) for k, (slot, _) in enumerate(maps)], switches={}, values=values, colors={})
    model = dict(textures=['stones', 'soil'], materials=[source], groups=[dict(bone=0, mesh=0)], bones=[part()],
                 meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='cliff', shader=shader, switches={}, values=values, colors={}, render={},
                     maps=[dict(slot=slot, picture=name, sampler={}) for slot, name in maps])]
    pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', stones=(9, 9, 9, 255), soil=(90, 40, 9, 255)))
    j, rows = read(make_zone.zone_glb(model, settings, pictures, 'A', {'A': (0, 0, 4, 4)})[0])
    prim, = j['meshes'][0]['primitives']
    laid = rows(prim['attributes']['TEXCOORD_0'])[0]
    assert (tuple(laid) != (0.25, 0.75)) == (want == 'stones'), laid
