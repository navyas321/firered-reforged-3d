"""A Brilliant Diamond effect model whose material wears no picture keeps the material's own colour and edge light."""
import json
import struct

from moves import bd_model


def material(colour=(0.867, 0.424, 0.0, 1.0), rim=(1.0, 0.922, 0.125, 1.0), scale=0.3, power=4.0):
    """A material's tree as the game's file holds it: HAMMER ARM's hand unless said otherwise."""
    value = lambda c: dict(zip('rgba', c))
    return {'m_SavedProperties': {'m_Colors': [('_Color', value(colour)), ('_RimColor', value(rim))],
                                  'm_Floats': [('_RimScale', scale), ('_RimPower', power)]}}


def described(data):
    return json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])


def test_a_part_with_no_picture_wears_its_materials_colour():
    colour, _ = bd_model.own_look(material())
    nodes = [dict(name='hand', parent=None, t=(0, 0, 0), q=(0, 0, 0, 1), s=(1, 1, 1))]
    mesh = dict(name='hand_0', node=0, pos=[(0, 0, 0), (1, 0, 0), (0, 1, 0)], uv=[(0, 0)] * 3, tris=[(0, 1, 2)], png=None, bones=None,
                colour=colour)
    worn = described(bd_model.glb(nodes, [mesh]))['materials'][0]['pbrMetallicRoughness']['baseColorFactor']
    # The file's colour is a screen colour; a .glb's factor is linear light.
    assert [round(c, 3) for c in worn] == [0.723, 0.15, 0.0, 1.0]


def test_its_edge_is_lit_as_the_material_says():
    _, look = bd_model.own_look(material())
    assert look == {'rim': [0.3, 0.2492, 0.0043], 'power': 4.0}


def test_no_edge_light_where_the_material_gives_none():
    assert bd_model.own_look(material(scale=0.0))[1] is None
    assert bd_model.own_look(material(rim=(0.0, 0.0, 0.0, 1.0)))[1] is None
