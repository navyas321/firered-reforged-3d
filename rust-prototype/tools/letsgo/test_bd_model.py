"""A Brilliant Diamond effect model whose material wears no picture is lit as its shader lights it (Delphis/Character/Standard;
design/hammer-arm-light-cells-design-1231.md, BUG-5e1a7bce)."""
import json
import struct

from moves import bd_model


def material(colour=(0.867, 0.424, 0.0, 1.0), rim=(1.0, 0.922, 0.125, 1.0), scale=0.3, power=4.0, intensity=0.9, strength=4.0,
             shader=bd_model.STANDARD):
    """A material's tree as the game's file holds it: HAMMER ARM's hand unless said otherwise."""
    value = lambda c: dict(zip('rgba', c))
    return {'m_Shader': {'m_FileID': 1, 'm_PathID': shader},
            'm_SavedProperties': {'m_Colors': [('_Color', value(colour)), ('_RimColor', value(rim)), ('_RimColorShadow', value(rim))],
                                  'm_Floats': [('_RimScale', scale), ('_RimPower', power), ('_ColorIntensity', intensity),
                                               ('_RimStrength', strength)]}}


def described(data):
    return json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])


def _screen(c):
    return 255 * (12.92 * c if c <= 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055)


def _close(got, want, by):
    return all(abs(a - b) <= by for a, b in zip(got, want))


def test_a_part_with_no_picture_wears_its_lit_colour():
    colour, _ = bd_model.own_look(material())
    nodes = [dict(name='hand', parent=None, t=(0, 0, 0), q=(0, 0, 0, 1), s=(1, 1, 1))]
    mesh = dict(name='hand_0', node=0, pos=[(0, 0, 0), (1, 0, 0), (0, 1, 0)], uv=[(0, 0)] * 3, tris=[(0, 1, 2)], png=None, bones=None,
                colour=colour)
    worn = described(bd_model.glb(nodes, [mesh]))['materials'][0]['pbrMetallicRoughness']['baseColorFactor']
    # The file's colour is a screen colour; a .glb's factor is linear light.
    assert _close(worn, [1.0, 0.2169, 0.0, 1.0], 0.005), worn


def test_hammer_arm_s_numbers():
    colour, look = bd_model.own_look(material())
    assert _close(look['lit']['shade'], [0.429, 0.424, 1.0], 0.005), look
    assert _close(look['rim'], [0.123, 0.357, 0.0004], 0.005), look
    assert look['power'] == 4.0 and look['rim_gain'] == 4.0
    ramp = bd_model.smooth_ramp()      # the player reads it by the facing s, and mixes the shade's colour and one by what it says
    drawn = lambda s: [_screen(c * (k + ramp[round(255 * s)] / 255 * (1 - k))) for c, k in zip(colour, look['lit']['shade'])]
    for s, want in ((0.0, (175, 86, 0)), (0.5, (215, 107, 0)), (1.0, (255, 128, 0))):
        assert _close(drawn(s), want, 2), (s, drawn(s))
    at = ramp[round(255 * 0.75)] / 255      # the full edge over the body at s 0.75
    edged = [_screen(min(1.0, c * (k + at * (1 - k)) + r)) for c, k, r in zip(colour, look['lit']['shade'], look['rim'])]
    assert _close(edged, (250, 194, 1), 3), edged


def test_the_shade_s_ramp_is_smooth(tmp_path):
    _, look = bd_model.own_look(material())
    bd_model.lit_tables(str(tmp_path), {'hand_0': look})
    from PIL import Image
    ramp = [p[0] for p in Image.open(tmp_path / look['lit']['shade_table']).convert('RGB').crop((0, 0, 256, 1)).getdata()]
    assert _close([ramp[i] for i in (0, 64, 128, 191, 255)], (0, 52, 112, 180, 255), 2), ramp[::32]
    assert ramp == sorted(ramp) and len(set(ramp)) > 200
    assert Image.open(tmp_path / bd_model.NO_GLINT).convert('RGB').getextrema() == ((0, 0), (0, 0), (0, 0))


def test_a_white_hand_stays_white():
    """QUICK GUARD's hand: `_RimColor` black."""
    colour, look = bd_model.own_look(material(colour=(0.84, 0.84, 0.84, 1.0), rim=(0.0, 0.0, 0.0, 1.0), intensity=1.0))
    assert round(_screen(colour[0])) == 255 and abs(_screen(colour[0] * look['lit']['shade'][0]) - 188) <= 2
    assert look['rim'] == [0.0, 0.0, 0.0]


def test_the_words_its_shader_does_not_read_change_nothing():
    plain = bd_model.own_look(material())
    tree = material()
    tree['m_SavedProperties']['m_Floats'] += [('_BlendShadowScale', 0.5), ('_Cascade', 5.0)]
    assert bd_model.own_look(tree) == plain


def test_another_shader_keeps_its_colour_and_edge_alone():
    colour, look = bd_model.own_look(material(shader=1, intensity=0.9))
    assert [round(c, 3) for c in colour] == [0.724, 0.15, 0.0, 1.0] and look == {'rim': [0.3, 0.2495, 0.0043], 'power': 4.0}
    assert bd_model.own_look(material(shader=1, scale=0.0))[1] is None
    assert bd_model.own_look(material(shader=1, rim=(0.0, 0.0, 0.0, 1.0)))[1] is None


def test_a_part_with_a_look_keeps_its_mesh_s_normals():
    nodes = [dict(name='hand', parent=None, t=(0, 0, 0), q=(0, 0, 0, 1), s=(1, 1, 1))]
    mesh = dict(name='hand_0', node=0, pos=[(0, 0, 0), (1, 0, 0), (0, 1, 0)], uv=[(0, 0)] * 3, tris=[(0, 1, 2)], png=None, bones=None,
                colour=[1, 1, 1, 1], normals=[(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)])
    data = bd_model.glb(nodes, [mesh])
    j = described(data)
    at = j['accessors'][j['meshes'][0]['primitives'][0]['attributes']['NORMAL']]
    view = j['bufferViews'][at['bufferView']]
    start = 20 + struct.unpack_from('<I', data, 12)[0] + 8 + view.get('byteOffset', 0)
    assert struct.unpack_from('<9f', data, start) == (-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0)
    del mesh['normals']
    assert 'NORMAL' not in described(bd_model.glb(nodes, [mesh]))['meshes'][0]['primitives'][0]['attributes']
