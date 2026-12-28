"""Let's Go's effect models came out white: their shaders keep the colour in places the character reader does not look (a constant, or a
picture in the Tex01 slot). Made-up materials and pictures; no file of the game."""
import os

from PIL import Image

import char2glb

GREEN = (0.43, 0.87, 0.13)


def model(tmp_path, pictures):
    for name, colour in pictures.items():
        Image.new('RGBA', (4, 4), colour).save(os.path.join(tmp_path, name + '.png'))
    return {'textures': list(pictures)}


def material(maps=(), colours=None, tex01=False, shader='FxDefault01'):
    return {'shader': shader, 'maps': list(maps), 'colors': colours or {}, 'switches': {'Tex01Enable': tex01}, 'values': {}}


def test_a_constant_is_the_colour_where_the_picture_is_a_mask(tmp_path):
    m = model(tmp_path, {'circle_m': (200, 200, 200, 255)})
    mat = material([('Tex01WRAP', 0)], {'ConstantColor01': GREEN}, tex01=True)
    assert char2glb.fx_colour(m, mat, str(tmp_path)) == (None, GREEN)


def test_a_colour_picture_is_handed_over_with_what_multiplies_it(tmp_path):
    m = model(tmp_path, {'coin_m': (230, 180, 40, 255)})
    mat = material([('Tex01WRAP', 0)], {'Tex01_Multiply_Color': (0.63, 0.63, 0.63)}, tex01=True)
    assert char2glb.fx_colour(m, mat, str(tmp_path)) == ('coin_m', (0.63, 0.63, 0.63))


def test_a_white_picture_gives_way_to_the_constant_and_nothing_gives_nothing(tmp_path):
    m = model(tmp_path, {'white_a': (255, 255, 255, 255)})
    egg = material([('Tex01CLAMP', 0)], {'ConstantColor01': (1.0, 0.98, 0.89)}, tex01=True)
    assert char2glb.fx_colour(m, egg, str(tmp_path)) == (None, (1.0, 0.98, 0.89))
    assert char2glb.fx_colour(m, material(colours={'ConstantColor01': (1.0, 1.0, 1.0)}), str(tmp_path)) == (None, None)
    assert char2glb.fx_colour(m, material(colours={'ConstantColor01': GREEN}, shader='PokeDefault'), str(tmp_path)) == (None, None)


def test_a_plain_white_picture_takes_the_colour_that_multiplies_it(tmp_path):
    m = model(tmp_path, {'white_a': (255, 255, 255, 255)})
    scissors = material([('Tex01WRAP', 0)], {'Tex01_Multiply_Color': (1.0, 0.29, 0.07)}, tex01=True)
    assert char2glb.fx_colour(m, scissors, str(tmp_path)) == (None, (1.0, 0.29, 0.07))


def test_the_two_pieces_white_in_the_source_stay_white(tmp_path):
    """cmn_locator (a marker: dummy_Shader, ConstantColor01 white, no picture) and ew252_hand (ConstantColor01 and FresnelColor white, no
    picture): no field of theirs holds a colour. The other two that came out white do: ew011_hasami01 (the scissors) and ew155_bone01 keep it
    in Tex01_Multiply_Color over a plain white picture."""
    m = model(tmp_path, {})
    for colours in ({'ConstantColor01': (1.0, 1.0, 1.0)}, {'ConstantColor01': (1.0, 1.0, 1.0), 'FresnelColor': (1.0, 1.0, 1.0), 'Shadow_Color': (0.21, 0.21, 0.21)}):
        assert char2glb.fx_colour(m, material(colours=colours), str(tmp_path)) == (None, None)


def test_a_leaf_keeps_its_shape_under_a_constant_colour(tmp_path):
    # Two-channel pictures hold the shape in the second channel; others in their alpha. R0_A1_Tex01_Alpha says it is the card's clearness.
    shape = Image.new('L', (4, 4), 0)
    shape.paste(255, (1, 1, 3, 3))
    full, empty = Image.new('L', (4, 4), 255), Image.new('L', (4, 4), 0)
    for name, bands in (('two_a', (full, shape, empty, full)), ('four_a', (full, full, full, shape))):
        Image.merge('RGBA', bands).save(os.path.join(tmp_path, name + '.png'))
        mat = material([('Tex01WRAP', 0)], {'ConstantColor01': GREEN}, tex01=True)
        mat['values'] = {'R0_A1_Tex01_Alpha': 1.0}
        made = char2glb.fx_shape({'textures': [name]}, mat, str(tmp_path))
        with Image.open(made) as out:
            assert out.convert('RGBA').getpixel((0, 0))[3] == 0 and out.convert('RGBA').getpixel((2, 2)) == (255, 255, 255, 255), name
        mat['values'] = {'R0_A1_Tex01_Alpha': 0}
        assert char2glb.fx_shape({'textures': [name]}, mat, str(tmp_path)) is None, name


def test_the_colour_comes_from_the_source_the_material_names(tmp_path):
    """D-1668: `Tex01_Color_Choice` 1 is the constant, white too; 0 is the Tex01 picture. Ours took the constant first and the picture
    after a white one."""
    m = model(tmp_path, {'coin_m': (230, 180, 40, 255)})
    mat = dict(material([('Tex01WRAP', 0)], {'ConstantColor01': (1.0, 1.0, 1.0)}, tex01=True), values={'Tex01_Color_Choice': 1})
    assert char2glb.fx_colour(m, mat, str(tmp_path)) == (None, (1.0, 1.0, 1.0))
    mat['values'] = {'Tex01_Color_Choice': 0}
    assert char2glb.fx_colour(m, mat, str(tmp_path)) == ('coin_m', None)
    unsaid = material([('Tex01WRAP', 0)], {'ConstantColor01': GREEN}, tex01=True)
    assert char2glb.fx_colour(m, unsaid, str(tmp_path)) == (None, GREEN)


def test_a_picture_looked_up_by_facing_takes_the_second_constant_as_its_colour(tmp_path):
    """IRON TAIL's whip: ConstantColor01 where its picture is white, ConstantColor02 where it is black, the picture looked up by how
    the surface faces the eye. Written as the first constant alone, the tail was a bare white band."""
    m = model(tmp_path, {'cube_m': (200, 200, 200, 255)})
    mat = material([('Tex01CLAMP', 0)], {'ConstantColor01': (1.0, 1.0, 1.0), 'ConstantColor02': (0.032, 0.032, 0.032)}, tex01=True)
    mat['switches']['SubColor_Tex1Enable'] = True
    mat['values'] = {'Tex01_UVW': 1, 'Tex01_Color_Choice': 1}
    assert char2glb.fx_colour(m, mat, str(tmp_path)) == (None, (0.032, 0.032, 0.032))


def test_a_picture_that_picks_between_two_constants_is_baked_with_both(tmp_path):
    """A leaf's veins and rim: with `SubColor_Tex1Enable` the picture's first channel picks ConstantColor01 (white in it) or
    ConstantColor02 (black), on the mesh's own places; a two-channel picture's second channel stays its shape."""
    light, dark = (1.0, 1.0, 1.0), (0.0, 0.214, 0.0)
    pick = Image.new('L', (4, 4), 255)
    pick.paste(0, (0, 0, 2, 4))         # the left half is vein
    shape = Image.new('L', (4, 4), 255)
    shape.paste(0, (0, 0, 4, 1))        # the top row is off the leaf
    Image.merge('RGBA', (pick, shape, Image.new('L', (4, 4), 0), Image.new('L', (4, 4), 255))).save(os.path.join(tmp_path, 'leaf_a.png'))
    m = {'textures': ['leaf_a']}
    mat = material([('Tex01WRAP', 0)], {'ConstantColor01': light, 'ConstantColor02': dark}, tex01=True)
    mat['switches']['SubColor_Tex1Enable'] = True
    mat['values'] = {'Tex01_Color_Choice': 1, 'R0_A1_Tex01_Alpha': 1.0}
    with Image.open(char2glb.fx_two(m, mat, str(tmp_path))) as out:
        out = out.convert('RGBA')
        assert out.getpixel((3, 2)) == (255, 255, 255, 255), 'the first constant'
        assert out.getpixel((0, 2)) == (0, 127, 0, 255), 'the second, as the picture is stored (sRGB of 0.214)'
        assert out.getpixel((3, 0))[3] == 0, 'the shape'
    mat['values'] = {'Tex01_Color_Choice': 1}
    with Image.open(char2glb.fx_two(m, mat, str(tmp_path))) as out:
        assert out.convert('RGBA').getpixel((3, 0))[3] == 255, 'no clearness taken from the picture'
    mat['values'] = {'Tex01_Color_Choice': 1, 'Tex01_UVW': 1}
    assert char2glb.fx_two(m, mat, str(tmp_path)) is None, 'looked up by facing: another rule'
    mat['values'] = {'Tex01_Color_Choice': 0}
    assert char2glb.fx_two(m, mat, str(tmp_path)) is None, "the picture's own colour is asked"
    mat['values'], mat['switches']['SubColor_Tex1Enable'] = {'Tex01_Color_Choice': 1}, False
    assert char2glb.fx_two(m, mat, str(tmp_path)) is None


def test_a_stem_and_a_leaf_that_bake_one_picture_keep_their_own_shapes(tmp_path):
    """LEECH SEED: the stem bakes the leaf's picture whole (it takes no clearness from it) and the leaf cuts its own shape; one
    file for both held the stem's, and the leaf was drawn as a square card."""
    pick = Image.new('L', (4, 4), 255)
    pick.paste(0, (0, 0, 2, 4))
    shape = Image.new('L', (4, 4), 255)
    shape.paste(0, (0, 0, 4, 1))
    Image.merge('RGBA', (pick, pick, pick, shape)).save(os.path.join(tmp_path, 'leaf_a.png'))
    m = {'textures': ['leaf_a']}
    baked = {}
    for name, takes in (('sh_base', 0), ('sh_leaf', 1.0)):
        mat = material([('Tex01WRAP', 0)], {'ConstantColor01': (1.0, 1.0, 1.0), 'ConstantColor02': (0.0, 0.2, 0.0)}, tex01=True)
        mat['name'] = name
        mat['switches']['SubColor_Tex1Enable'] = True
        mat['values'] = {'Tex01_Color_Choice': 1, 'R0_A1_Tex01_Alpha': takes}
        baked[name] = char2glb.fx_two(m, mat, str(tmp_path))
    assert baked['sh_base'] != baked['sh_leaf']
    for name, alpha in (('sh_base', 255), ('sh_leaf', 0)):
        with Image.open(baked[name]) as out:
            assert out.convert('RGBA').getpixel((3, 0))[3] == alpha, name


def test_a_streak_runs_between_two_constants_along_its_picture_where_the_file_says_so(tmp_path):
    """BRICK BREAK's tail (FxMulti, `Texure_Choice` 1, `Color_Math_Choice` 3, `Alpha_Choice` 1): the picture says where between the
    second and third constants a point lies, and how clear it is."""
    picture = Image.new('RGBA', (2, 1), (0, 0, 0, 255))
    picture.putpixel((1, 0), (255, 0, 0, 255))
    picture.save(os.path.join(tmp_path, 'ramp.png'))
    model_ = {'textures': ['ramp']}
    colours = {'ConstantColor02': (1.0, 0.0, 0.0), 'ConstantColor03': (0.0, 0.0, 1.0)}
    tail = material([('Tex01WRAP', 0)], colours, tex01=True, shader='FxMulti01')
    tail['values'] = {'Texure_Choice': 1, 'Color_Math_Choice': 3, 'Alpha_Choice': 1}
    with Image.open(char2glb.fx_streak(model_, tail, str(tmp_path))) as out:
        assert [out.getpixel((x, 0)) for x in (0, 1)] == [(255, 0, 0, 0), (0, 0, 255, 255)]
    tail['values'] = dict(tail['values'], Alpha_Choice=0)
    assert char2glb.fx_streak(model_, tail, str(tmp_path)) is None


def test_a_mesh_that_holds_its_colour_by_point_keeps_it():
    """BUG-c6de142b: EARTHQUAKE's sky is a dome whose picture is olive and whose points are black; the points' colour was dropped and it stood olive."""
    dome = {'shader': 'FxDefault02', 'switches': {'VertexColorEnable': True}}
    assert char2glb.own_tint(dome, {7: [(0, 0, 0, 255), (18, 11, 0, 255)]}) == [(0.0, 0.0, 0.0, 1.0), (18 / 255, 11 / 255, 0.0, 1.0)]
    for said in ({'shader': 'FxDefault02', 'switches': {}}, {'shader': 'PokeDefault', 'switches': {'VertexColorEnable': True}}):
        assert char2glb.own_tint(said, {7: [(0, 0, 0, 255)]}) is None, said
    assert char2glb.own_tint(dome, {}) is None, 'no colours by point'
