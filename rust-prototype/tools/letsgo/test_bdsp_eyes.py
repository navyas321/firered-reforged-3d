"""bdsp_eyes.py on made-up pictures (no game file, no Pillow)."""
import os
import struct
import sys
import zlib

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_eyes as ey


def solid(name, w, h, rgba, wrap=(0, 0), filt=1):
    return ey.Pic(name, w, h, [rgba] * (w * h), wrap, filt)


def grid(name, w, h):
    """Each texel says where it is: (column, row counted from the top, 0, 255)."""
    return ey.Pic(name, w, h, [(x, y, 0, 255) for y in range(h) for x in range(w)], (0, 0), 1)


def test_a_picture_must_hold_its_pixels_and_a_filter_unity_has():
    with pytest.raises(ValueError):
        ey.Pic('x', 2, 2, [(0, 0, 0, 0)] * 3)
    with pytest.raises(ValueError):
        ey.Pic('x', 1, 1, [(0, 0, 0, 0)], (0, 0), 5)


def test_a_texel_index_goes_through_each_of_unitys_four_wrap_modes():
    assert [ey.wrap_index(i, 2, 0) for i in (-1, 0, 1, 2, 3)] == [1, 0, 1, 0, 1]          # repeat
    assert [ey.wrap_index(i, 2, 1) for i in (-3, -1, 0, 1, 2, 9)] == [0, 0, 0, 1, 1, 1]    # clamp
    assert [ey.wrap_index(i, 2, 2) for i in (-2, -1, 0, 1, 2, 3, 4)] == [1, 0, 0, 1, 1, 0, 0]   # mirror
    assert [ey.wrap_index(i, 2, 3) for i in (-3, -2, -1, 0, 1, 2)] == [1, 1, 0, 0, 1, 1]   # mirror once: about 0, then clamped
    with pytest.raises(ValueError):
        ey.wrap_index(0, 2, 4)


def test_a_picture_is_read_as_the_gpu_reads_it_by_its_own_filter():
    p = ey.Pic('p', 2, 1, [(0, 0, 0, 255), (100, 0, 0, 255)], (1, 1), 1)
    assert ey.read(p, 0.5, 0.5)[0] == 50.0, 'bilinear: halfway between the two texel centres'
    assert ey.read(p, 0.25, 0.5)[0] == 0.0 and ey.read(p, 0.75, 0.5)[0] == 100.0, 'a texel centre is the texel'
    q = ey.Pic('q', 2, 1, [(0, 0, 0, 255), (100, 0, 0, 255)], (1, 1), 0)
    assert ey.read(q, 0.49, 0.5)[0] == 0.0 and ey.read(q, 0.51, 0.5)[0] == 100.0, 'point: the texel the coordinate falls in'
    r = ey.Pic('r', 1, 2, [(7, 0, 0, 255), (9, 0, 0, 255)], (0, 0), 0)
    assert ey.read(r, 0.5, 0.25)[0] == 9.0 and ey.read(r, 0.5, 0.75)[0] == 7.0, 'v runs up: the bottom row is v 0'


def test_a_nodes_resting_value_is_its_position_in_hundredths_with_x_negated():
    # kind 218's BodyInc: its ConstantAlpha node rests at x -0.005 and the material holds 0.5
    assert ey.rest_scalar((-0.005, 0.0, 0.0)) == 0.5
    assert ey.rest_scalar((0.0, 0.0, 0.0)) == 0.0
    # an eye's ColorUVTranslate: the base (the material's _ColorBase) plus (-100 x, 100 y)
    assert ey.rest_uv((0.0, 0.0, 0.0), (-0.5, 0.0)) == (-0.5, 0.0)
    assert ey.rest_uv((0.0025, 0.005, 0.0), (-0.5, 0.0)) == (-0.75, 0.5)


UVS = [[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]]


def test_ey1_shows_the_layer_through_the_clear_texels_of_the_eye_picture():
    eye = ey.Pic('eye', 2, 1, [(255, 0, 0, 255), (0, 0, 0, 0)])           # left red and solid, right clear
    layer = solid('skin', 2, 2, (0, 200, 0, 40))
    baked, cover = ey.bake_layer(eye, layer, (1, 1), (0, 0), (1, 1), (0, 0), UVS, True, 1.0, (1, 1, 1))
    # texels -1 to 2 across (the triangle spans u 0 to 1, two texels, and a bilinear read at its edge touches one more each side), -1 to 1 up
    assert (baked.W, baked.H) == (4, 3) and baked.wrap == (1, 1)
    assert [baked.at(x, 1) for x in range(4)] == [(0, 200, 0, 255), (255, 0, 0, 255), (0, 200, 0, 255), (255, 0, 0, 255)], \
        'the eye where it is drawn, the layer through its clear part, always solid; the picture repeats'


def test_ey2_lays_the_layer_over_the_picture_by_its_own_alpha():
    eye = solid('eye', 2, 2, (100, 100, 100, 200))
    layer = solid('lid', 2, 2, (200, 0, 0, 255))
    baked, _ = ey.bake_layer(eye, layer, (1, 1), (0, 0), (1, 1), (0, 0), UVS, False, 0.5, (1, 1, 1))
    assert set(baked.px) == {(150, 50, 50, 200)}, 'half over: the picture keeps its own alpha'


def test_the_bake_is_the_colour_pictures_own_texels_over_the_area_its_triangles_read():
    eye = grid('eye', 256, 256)
    layer = solid('l', 4, 4, (9, 9, 9, 0))           # a clear layer over (EY-2): the bake is the picture itself
    tris = [[(0.4, 0.4), (0.6, 0.4), (0.4, 0.6)]]
    baked, cover = ey.bake_layer(eye, layer, (1, 1), (0, 0), (1, 1), (0, 0), tris, False, 1.0, (1, 1, 1))
    # u 0.4 to 0.6 is texel 102.4 to 153.6; a bilinear read there touches texels 101 to 154: 54 of them, the same up
    assert (baked.W, baked.H) == (54, 54)
    for col, row in ((0, 0), (53, 53), (20, 31)):
        j = 155 - 1 - row                                # the row counted from the bottom
        assert baked.at(col, row) == (101 + col, 255 - j, 0, 255), 'texel for texel, never resampled'
    # u 0 is texel 0, 101 texels left of the bake's first; v runs down in glTF: v 0 is 155 texels below the bake's top (54 texels a unit)
    assert cover == (256 / 54, -101 / 54, -256 / 54, 155 / 54)
    assert ey.baked_uv((0.0, 0.0), cover) == (-101 / 54, 155 / 54)


def test_the_bake_takes_the_pictures_scale_and_offset():
    eye = grid('eye', 8, 4)
    layer = solid('l', 1, 1, (0, 0, 0, 0))
    # an eye sheet of two frames across (scale 2), the second frame by the offset 0.5: u 0.1 to 0.2 reads u 0.7 to 0.9 of the picture
    baked, cover = ey.bake_layer(eye, layer, (2, 1), (0.5, 0), (1, 1), (0, 0), [[(0.1, 0.25), (0.2, 0.25), (0.1, 0.5)]], False, 1.0, (1, 1, 1))
    xs = sorted({p[0] for p in baked.px})
    assert xs == [5, 6, 7], 'texels 5.6 to 7.2 of 8 are read: 5, 6 and 7'
    assert cover[:2] == (2 * 8 / 3, (0.5 * 8 - 5) / 3), 'u: two frames across a picture 8 texels wide, the bake 3 texels from texel 5'


def test_a_layer_on_the_second_uv_set_is_read_through_the_triangle_each_texel_lies_in():
    colour = solid('c', 4, 4, (0, 0, 0, 255), filt=0)
    layer = ey.Pic('l', 2, 1, [(255, 0, 0, 255), (0, 0, 255, 255)], (1, 1), 0)     # left red, right blue
    square = [[(0, 0), (1, 0), (1, 1)], [(0, 0), (1, 1), (0, 1)]]
    mirrored = [[(1 - u, v) for u, v in t] for t in square]           # the layer's UVs run the other way
    baked, _ = ey.bake_layer(colour, layer, (1, 1), (0, 0), (1, 1), (0, 0), square, False, 1.0, (1, 1, 1), mirrored)
    assert baked.W == 6, 'texels -1 to 4'
    row = 3                                                          # colour row 1 from the bottom
    assert baked.at(1, row) == (0, 0, 255, 255) and baked.at(4, row) == (255, 0, 0, 255), 'the left of the mesh reads the right of the layer'


def test_a_zero_scale_or_no_triangle_cannot_be_baked():
    eye, layer = solid('e', 2, 2, (0, 0, 0, 255)), solid('l', 2, 2, (0, 0, 0, 0))
    with pytest.raises(ValueError):
        ey.bake_layer(eye, layer, (0, 1), (0, 0), (1, 1), (0, 0), UVS, False, 1.0, (1, 1, 1))
    with pytest.raises(ValueError):
        ey.bake_layer(eye, layer, (1, 1), (0, 0), (1, 1), (0, 0), [], False, 1.0, (1, 1, 1))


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
    # the battle materials' own pairings (_BlendMode, _SrcBlend, _DstBlend) with the _ConstantAlpha each is drawn with: every one the game's battle bundles hold
    mat = lambda mode, src, dst, ca: ey.material_alpha_mode('m', bump, dict(_BlendMode=mode, _SrcBlend=src, _DstBlend=dst, _DiscardValue=0.5), ca)
    assert mat(0.0, 1.0, 0.0, 1.0) == ('OPAQUE', None, 1.0)
    assert mat(0.0, 1.0, 0.0, 0.0) == ('OPAQUE', None, 1.0)          # _ConstantAlpha is not used under _BlendMode 0
    assert mat(1.0, 5.0, 10.0, 1.0) == ('BLEND', None, 1.0)
    assert mat(1.0, 5.0, 10.0, 0.5) == ('BLEND', None, 0.5)          # under _BlendMode 1, 2 and 3 the alpha is times _ConstantAlpha
    assert mat(2.0, 5.0, 1.0, 1.0) == ('BLEND', 'add', 1.0)
    assert mat(2.0, 5.0, 1.0, 0.0) == ('BLEND', 'add', 0.0)
    assert mat(2.0, 1.0, 1.0, 1.0) == ('BLEND', 'add_one', 1.0)      # LANTURN's body: One, One
    # _DiscardValue cuts nothing: the shader has no discard, and the material stays opaque whatever it holds
    assert ey.material_alpha_mode('m', bump, dict(_BlendMode=0.0, _SrcBlend=1.0, _DstBlend=0.0, _DiscardValue=0.9), 1.0) == ('OPAQUE', None, 1.0)
    assert set(b for _, b in ey.BLEND_STATES.values() if b) == set(ey.BLENDS)


def test_a_material_the_file_leaves_open_raises_named():
    bump = ey.ANALYSED_SHADER
    for shader, floats in [(bump, {}), (bump, {'_SrcBlend': 1.0, '_DstBlend': 0.0}),                       # no _BlendMode
                           (bump, {'_SrcBlend': 1.0, '_DstBlend': 10.0}),                                      # premultiplied, no _BlendMode
                           (bump, {'_SrcBlend': 1.0, '_DstBlend': 10.0, '_BlendMode': 1.0}),                   # a pairing no material holds
                           (bump, {'_SrcBlend': 3.0, '_DstBlend': 7.0, '_BlendMode': 0.0}),
                           (bump, {'_SrcBlend': 1.0, '_DstBlend': 0.0, '_BlendMode': 1.0}), (bump, {'_SrcBlend': 5.0, '_DstBlend': 10.0, '_BlendMode': 7.0}),
                           (bump, {'_SrcBlend': 5.0, '_DstBlend': 10.0, '_BlendMode': 4.0, '_DiscardValue': 0.5}),
                           (bump, {'_SrcBlend': 5.0, '_DstBlend': 1.0, '_BlendMode': 3.0}),
                           ('Mitake/FireMask1st', {'_SrcBlend': 1.0, '_DstBlend': 0.0, '_BlendMode': 0.0})]:
        with pytest.raises(ey.UndecidedMode) as e:
            ey.material_alpha_mode('Body', shader, floats, 1.0)
        assert 'Body' in str(e.value)


# ---- BD-26: the blink, from BD's own eye01 clip (design reports, 12-23) ----

def test_the_shut_value_is_the_third_hold_of_the_eye_clip():
    frames = [(x, 0.0, 0.0) for x in [0] * 10 + [-0.0025] * 10 + [-0.005] * 10 + [0] * 10]
    assert ey.shut_hold(frames) == frames[20]
    # BD's own clips put one in-between frame between two holds (read from kinds 152 to 175): it is no hold
    steps = [(0.0, y, 0.0) for y in [0] * 10 + [0.00186] + [0.0025] * 9 + [0.00436] + [0.005] * 9]
    assert ey.shut_hold(steps) == (0.0, 0.005, 0.0)
    assert ey.shut_hold([(0.0, 0.0, 0.0)] * 40) is None
    assert ey.shut_hold([(0.0, 0.0, 0.0)] * 20 + [(-0.005, 0.0, 0.0)] * 20) is None


def test_a_sheet_eye_s_step_is_the_translate_s_difference_with_v_turned():
    assert ey.closed_step(rest=(0.0, 0.0), shut=(0.5, 0.25)) == (0.5, -0.25)
    assert ey.closed_step(rest=(0.5, 0.25), shut=(0.5, 0.25)) is None


def test_a_baked_eye_holds_open_over_shut_with_a_gutter():
    red, blue = (255, 0, 0, 255), (0, 0, 255, 255)
    both, step = ey.stack_cells(ey.Pic('open', 2, 2, [red] * 4), ey.Pic('shut', 2, 2, [blue] * 4), gutter=2)
    assert (both.W, both.H, both.wrap) == (2, 6, (1, 1))
    assert [both.at(0, y) for y in range(6)] == [red] * 3 + [blue] * 3
    assert step == (0.0, 4 / 6)
    assert ey.stacked_uv((0.5, 1.0), 2, gutter=2) == (0.5, 2 / 6)


def test_cells_of_different_sizes_are_not_stacked():
    px = (0, 0, 0, 255)
    with pytest.raises(ValueError, match='cells differ'):
        ey.stack_cells(ey.Pic('open', 2, 2, [px] * 4), ey.Pic('shut', 2, 3, [px] * 6), gutter=2)
