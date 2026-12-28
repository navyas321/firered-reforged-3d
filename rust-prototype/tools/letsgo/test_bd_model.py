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
    assert [round(c, 3) for c in worn] == [0.724, 0.15, 0.0, 1.0]


def test_its_edge_is_lit_as_the_material_says():
    _, look = bd_model.own_look(material())
    assert look == {'rim': [0.3, 0.2495, 0.0043], 'power': 4.0}


def test_no_edge_light_where_the_material_gives_none():
    assert bd_model.own_look(material(scale=0.0))[1] is None
    assert bd_model.own_look(material(rim=(0.0, 0.0, 0.0, 1.0)))[1] is None


def test_a_part_with_no_picture_and_a_shaded_side_is_lit_from_above(tmp_path):
    """HAMMER ARM's arm (BUG-5e1a7bce): its material names a shadow's share (`_BlendShadowScale`), and the real frame shows a
    darker underside; ours drew one flat orange."""
    tree = material()
    tree['m_SavedProperties']['m_Floats'].append(('_BlendShadowScale', 0.5))
    _, look = bd_model.own_look(tree)
    assert look['rim'] == [0.3, 0.2495, 0.0043]
    assert look['lit'] == {'shade': [0.5, 0.5, 0.5], 'shade_range': 1.0, 'glint': [0.0, 0.0, 0.0], 'glint_range': 1.0,
                           'glint_table': bd_model.NO_GLINT}
    bd_model.lit_tables(str(tmp_path), {'hand_0': look})
    from PIL import Image
    assert Image.open(tmp_path / bd_model.NO_GLINT).convert('RGB').getextrema() == ((0, 0), (0, 0), (0, 0))
    bd_model.lit_tables(str(tmp_path / 'other'), {'hand_0': bd_model.own_look(material())[1]})
    assert not (tmp_path / 'other').exists()


def test_a_shaded_part_with_a_cascade_is_shaded_in_flat_steps(tmp_path):
    """HAMMER ARM's arm was shaded smoothly where the real one is solid orange in flat steps: its material counts them
    (`_Cascade` 5; that the number is the steps' count is a reading of its name)."""
    tree = material()
    tree['m_SavedProperties']['m_Floats'] += [('_BlendShadowScale', 0.5), ('_Cascade', 5.0)]
    _, look = bd_model.own_look(tree)
    assert look['lit']['shade_table'] == 'made/pictures/bd-steps-5.png'
    bd_model.lit_tables(str(tmp_path), {'hand_0': look})
    from PIL import Image
    ramp = [p[0] for p in Image.open(tmp_path / look['lit']['shade_table']).convert('RGB').crop((0, 0, 256, 1)).getdata()]
    # u is half the facing plus a half: what faces away is the first step, and each further fifth of the facing one more
    assert sorted(set(ramp)) == [0, 64, 128, 191, 255] and ramp == sorted(ramp) and ramp[:128] == [0] * 128
    assert ramp.count(255) in range(24, 28)
    assert 'shade_table' not in bd_model.own_look(material())[1]
