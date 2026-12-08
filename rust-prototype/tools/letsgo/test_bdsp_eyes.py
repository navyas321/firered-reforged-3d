"""bdsp_eyes.py on made-up pictures (no game file, no Pillow)."""
import os
import struct
import sys
import zlib

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_eyes as ey


def solid(name, w, h, rgba, wrap=(0, 0)):
    return ey.Pic(name, w, h, [rgba] * (w * h), wrap)


def test_a_picture_must_hold_its_pixels():
    with pytest.raises(ValueError):
        ey.Pic('x', 2, 2, [(0, 0, 0, 0)] * 3)


def test_wrap_modes_repeat_clamp_and_mirror():
    assert ey.wrap1(1.25, 0) == pytest.approx(0.25) and ey.wrap1(-0.25, 0) == pytest.approx(0.75)
    assert ey.wrap1(5.0, 1) < 1.0 and ey.wrap1(-5.0, 1) == 0.0
    assert ey.wrap1(1.25, 2) == pytest.approx(0.75 * 0.999999) and ey.wrap1(0.25, 2) == pytest.approx(0.25 * 0.999999)
    p = ey.Pic('p', 2, 1, [(1, 0, 0, 255), (0, 1, 0, 255)])
    assert ey.sample_pic(p, 0.1, 0.5) == (1, 0, 0, 255) and ey.sample_pic(p, 0.9, 0.5) == (0, 1, 0, 255)
    assert ey.gl_sample(p, 1.9, 0.5, ey.GL_MIRROR, ey.GL_CLAMP) == (1, 0, 0, 255)


def test_the_rest_translate_is_the_nodes_position_in_hundredths_plus_the_base():
    assert ey.rest_translate(None, (0.25, 0.0)) == (0.25, 0.0)
    assert ey.rest_translate((0.0025, 0.005, 0.0), (0.0, 0.5)) == pytest.approx((0.25, 1.0))


def test_the_color_base_is_added_only_where_it_puts_the_range_inside_one_frame():
    # a sheet of 2 frames across (scale 2): raw u 0..0.2 at translate 0.3 straddles two frames; plus the base 0.2 it sits inside one
    ct = ey.eye_translate((0.3, 0.0), (2.0, 1.0), (0.2, 0.0), ((0.0, 0.2), (0.0, 1.0)))
    assert ct[0] == pytest.approx(0.5) and ct[1] == 0.0
    # already inside one frame: the base is not added
    assert ey.eye_translate((0.0, 0.0), (2.0, 1.0), (0.2, 0.0), ((0.0, 0.2), (0.0, 1.0)))[0] == 0.0
    assert ey.eye_translate((0.1, 0.2), (1.0, 1.0), (0.0, 0.0), ((0, 1), (0, 1))) == [0.1, 0.2]


UVS = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]


def test_ey1_shows_the_layer_through_the_clear_texels_of_the_eye_picture():
    eye = ey.Pic('eye', 2, 1, [(255, 0, 0, 255), (0, 0, 0, 0)])           # left red and solid, right clear
    layer = solid('skin', 2, 2, (0, 200, 0, 40))
    baked, cover = ey.bake_layer(eye, layer, (1, 1), (0, 0), (1, 1), (0, 0), UVS, switch_priority=True)
    assert baked.W == baked.H == 32 and baked.wrap == (1, 1)
    left, right = baked.at(4, 16), baked.at(28, 16)
    assert left == (255, 0, 0, 255) and right == (0, 200, 0, 255), 'the eye where it is drawn, the layer through its clear part, always solid'


def test_ey2_lays_the_layer_over_the_picture_by_its_own_alpha():
    eye = solid('eye', 2, 2, (100, 100, 100, 200))
    layer = solid('lid', 2, 2, (200, 0, 0, 255))
    baked, _ = ey.bake_layer(eye, layer, (1, 1), (0, 0), (1, 1), (0, 0), UVS, switch_priority=False, over=0.5, tint=(1, 1, 1))
    r, g, b, a = baked.at(10, 10)
    assert (r, g, b) == (150, 50, 50) and a == 200, 'half over: the picture keeps its own alpha'


def test_the_bake_covers_only_the_used_uv_area_and_the_new_uvs_land_inside():
    eye = solid('eye', 256, 256, (1, 2, 3, 255))
    layer = solid('l', 4, 4, (9, 9, 9, 255))
    used = [(0.4, 0.4), (0.6, 0.4), (0.4, 0.6)]
    baked, cover = ey.bake_layer(eye, layer, (1, 1), (0, 0), (1, 1), (0, 0), used, True)
    assert baked.W == 54 and baked.H == 54, 'about 0.2 x 1.04 of 256 px: the area only, not the whole sheet'
    for uv in used:
        u, v = ey.baked_uv(uv, cover)
        assert 0.0 <= u <= 1.0 and 0.0 <= v <= 1.0


def test_a_renderer_is_hidden_only_at_the_games_own_hidden_value_and_any_other_value_raises():
    assert ey.hidden_renderers({'Feeler': -0.01, 'Body': 0.0, 'Tail': -0.0}) == {'Feeler'}
    # the value as the file stores it (a 32-bit float) is the same flag
    assert ey.hidden_renderers({'Feeler': struct.unpack('<f', struct.pack('<f', -0.01))[0]}) == {'Feeler'}
    for x in (-0.004, -0.0075, -0.02, 0.01):
        with pytest.raises(ey.UndecidedVisibility) as e:
            ey.hidden_renderers({'Flame': x})
        assert 'Flame' in str(e.value)


def test_a_picture_writes_a_png_that_reads_back():
    p = ey.Pic('p', 2, 1, [(1, 2, 3, 4), (5, 6, 7, 8)])
    data = ey.png_bytes(p)
    assert data[:8] == b'\x89PNG\r\n\x1a\n'
    n = struct.unpack('>I', data[8:12])[0]
    assert struct.unpack('>II', data[16:24]) == (2, 1)
    idat = data.index(b'IDAT')
    ln = struct.unpack('>I', data[idat - 4:idat])[0]
    assert zlib.decompress(data[idat + 4:idat + 4 + ln]) == b'\x00' + bytes([1, 2, 3, 4, 5, 6, 7, 8]) and n == 13


def test_the_alpha_mode_is_the_shaders_blend_state_and_constant_alpha_never_a_picture_or_the_queue():
    bump = ey.ANALYSED_SHADER
    # the battle materials' own combinations (_BlendMode, _SrcBlend, _DstBlend, _ConstantAlpha), every one the game's battle bundles hold
    mat = lambda mode, src, dst, ca: ey.material_alpha_mode('m', bump, dict(_BlendMode=mode, _SrcBlend=src, _DstBlend=dst, _ConstantAlpha=ca, _DiscardValue=0.5))
    assert mat(0.0, 1.0, 0.0, 1.0) == ('OPAQUE', None, 1.0)
    assert mat(0.0, 1.0, 0.0, 0.0) == ('OPAQUE', None, 1.0)          # _ConstantAlpha is not used under _BlendMode 0
    assert mat(1.0, 5.0, 10.0, 1.0) == ('BLEND', None, 1.0)
    assert mat(1.0, 5.0, 10.0, 0.5) == ('BLEND', None, 0.5)          # under _BlendMode 1, 2 and 3 the alpha is times _ConstantAlpha
    assert mat(2.0, 5.0, 1.0, 1.0) == ('BLEND', 'add', 1.0)
    assert mat(2.0, 5.0, 1.0, 0.0) == ('BLEND', 'add', 0.0)
    assert mat(2.0, 1.0, 1.0, 1.0) == ('BLEND', 'add_one', 1.0)      # LANTURN's body: One, One
    # One, OneMinusSrcAlpha is the premultiplied blend (no battle material uses it; it is built, not approximated)
    assert ey.material_alpha_mode('m', bump, dict(_SrcBlend=1.0, _DstBlend=10.0)) == ('BLEND', 'premultiplied', 1.0)
    # _DiscardValue cuts nothing: the shader has no discard, and the material stays opaque whatever it holds
    assert ey.material_alpha_mode('m', bump, dict(_BlendMode=0.0, _SrcBlend=1.0, _DstBlend=0.0, _DiscardValue=0.9)) == ('OPAQUE', None, 1.0)
    assert set(b for _, b in ey.BLEND_STATES.values() if b) == set(ey.BLENDS)


def test_a_material_the_file_leaves_open_raises_named():
    bump = ey.ANALYSED_SHADER
    for shader, floats in [(bump, {}), (bump, {'_SrcBlend': 1.0}), (bump, {'_SrcBlend': 3.0, '_DstBlend': 7.0}),
                           (bump, {'_SrcBlend': 1.0, '_DstBlend': 0.0, '_BlendMode': 1.0}), (bump, {'_SrcBlend': 5.0, '_DstBlend': 10.0, '_BlendMode': 7.0}),
                           (bump, {'_SrcBlend': 5.0, '_DstBlend': 10.0, '_BlendMode': 4.0, '_DiscardValue': 0.5}),
                           (bump, {'_SrcBlend': 5.0, '_DstBlend': 1.0, '_BlendMode': 2.0}),
                           ('Mitake/FireMask1st', {'_SrcBlend': 1.0, '_DstBlend': 0.0})]:
        with pytest.raises(ey.UndecidedMode) as e:
            ey.material_alpha_mode('Body', shader, floats)
        assert 'Body' in str(e.value)
