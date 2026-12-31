"""cave-faces-dropped: beside Mt. Moon's way out (made cell (14,15) of r011d0102) a neighbouring rock's lip leans a fifth of a cell over a
walked cell, a cell's height up. The rule that leaves out ground overhead of a walked cell took it whole, and the ground showed through a
square hole. A face that keeps to the quarter of the cell along one side stays; ground over the cell is still left out."""
import struct

import pytest

import make_zone
from test_make_zone import folder, part, read

FLOOR = ((100, 0, 100), (100, 0, 200), (200, 0, 100), (200, 0, 100), (100, 0, 200), (200, 0, 200))


@pytest.mark.parametrize('lip, kept', [
    (((179, 100, 155), (200, 100, 200), (200, 100, 155)), True),       # the eastern quarter
    (((100, 100, 155), (121, 100, 200), (121, 100, 155)), True),       # the western
    (((155, 100, 179), (200, 100, 200), (155, 100, 200)), True),       # the southern
    (((110, 100, 110), (110, 100, 190), (190, 100, 110)), False),      # over the cell
    (((150, 100, 155), (200, 100, 200), (200, 100, 155)), False),      # half way in
])
def test_a_lip_beside_a_walked_cell_is_not_ground_overhead(tmp_path, lip, kept):
    data = b''
    for x, y, z in FLOOR + lip:
        data += struct.pack('<3f3f2f', x, y, z, 0.0, 1.0, 0.0, 0.25, 0.75)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    values, maps = {}, [('GroundTex01', 'soil')]
    source = dict(name='rock', shader='FieldCliffShader01', maps=[(slot, k) for k, (slot, _) in enumerate(maps)], switches={}, values=values, colors={})
    model = dict(textures=['soil'], materials=[source], groups=[dict(bone=0, mesh=0)], bones=[part()],
                 meshes=[dict(polys=[dict(material=0, faces=list(range(9)))], attrs=attrs, data=data)])
    settings = [dict(name='rock', shader='FieldCliffShader01', switches={}, values=values, colors={}, render={},
                     maps=[dict(slot=slot, picture=name, sampler={}) for slot, name in maps])]
    pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', soil=(90, 40, 9, 255)))
    j, rows = read(make_zone.zone_glb(model, settings, pictures, 'A', {'A': (0, 0, 4, 4)}, walk={(1, 1): 0})[0])
    high = [p for mesh in j['meshes'] for prim in mesh['primitives'] for p in rows(prim['attributes']['POSITION']) if p[1] > 0.5]
    assert bool(high) == kept, high


@pytest.mark.parametrize('face, kept', [
    (((1.0, 1.0, 0.1), (1.0, 1.0, 0.9), (1.2, 1.0, 0.5)), True),       # a lip from the land west of the water cell (1, 0)
    (((1.8, 1.0, 0.5), (2.0, 1.0, 0.9), (2.0, 1.0, 0.1)), True),       # from the land east of it
    (((1.0, 1.0, 0.1), (1.0, 1.0, 0.9), (1.6, 1.0, 0.5)), False),      # out over the water
    (((1.1, 1.0, 0.1), (1.5, 1.0, 0.9), (1.9, 1.0, 0.1)), False),
])
def test_a_rock_s_lip_beside_land_is_no_bank_over_the_water(face, kept):
    """The bank left out over water a way needs (BUG-1f017983) took a land rock's lip with it: a face that keeps to the quarter of the
    water cell along a side with no bank beyond stays."""
    pts = [tuple(p) for p in face]
    assert make_zone.lip_over_water(pts, {(1, 0): 0.0}) == kept
    assert not make_zone.lip_over_water(pts, {(0, 0): 0.0, (1, 0): 0.0, (2, 0): 0.0}), "water banked on both sides: it is the bank"
