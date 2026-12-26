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


def test_a_solid_part_that_writes_depth_is_not_laid_as_a_blended_one():
    # Jump Kick's foot: one colour, alpha one, writing depth. Laid as a blended part it writes none in our player, and its own
    # far faces are painted over its near ones: dark notches along the rim.
    solid = material(5)
    solid['switches'] = {'DepthWrite': True}
    assert char2glb.fx_solid(solid, picture=False)
    assert not char2glb.fx_solid(solid, picture=True)                        # a picture's own alpha thins it
    assert not char2glb.fx_solid(dict(solid, switches={'DepthWrite': False}), picture=False)
    assert not char2glb.fx_solid(dict(solid, switches={'DepthWrite': True, 'FresnelAlpha_Enable': True}), picture=False)
    faint = material(5, Tex01_Alpha=0.4)
    faint['switches'] = {'DepthWrite': True}
    assert not char2glb.fx_solid(faint, picture=False)
