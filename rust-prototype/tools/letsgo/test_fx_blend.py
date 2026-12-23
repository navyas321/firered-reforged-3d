"""An effect model's material marked BlendMode 5 is blended by its alpha (Sharpen's highlight, 159), not drawn opaque. Made-up materials."""
import char2glb


def material(mode, shader='FxMulti01', **values):
    return {'name': 'm', 'shader': shader, 'values': dict(values, BlendMode=mode), 'switches': {}, 'colors': {}, 'maps': []}


def test_an_effect_material_of_blend_mode_5_is_blended_at_the_alpha_its_file_gives():
    assert char2glb.fx_alpha(material(5, Tex01_Alpha=0.4)) == 0.4
    assert char2glb.fx_alpha(material(5)) == 1.0           # none given: the picture's own alpha alone


def test_every_other_material_is_drawn_as_before():
    assert char2glb.fx_alpha(material(0, Tex01_Alpha=0.4)) is None
    assert char2glb.fx_alpha(material(5, shader='PokeDefault')) is None
