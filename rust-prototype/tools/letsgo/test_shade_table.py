"""An effect model's shade table (Celebrate's box, 606): read for a part drawn with no picture of its own. Made-up pictures."""
from PIL import Image

import char2glb


class Pictures:
    def __init__(self):
        self.paths = []

    def image(self, path):
        self.paths.append(path)
        return len(self.paths) - 1

    def wrapped(self, texture, wrap):
        return texture


def box(tmp_path, shader='FxDefault02', samplers=('LightTableTex', 'ShadowToonTable')):
    ramp = Image.new('L', (256, 8), 255)
    ramp.paste(0, (0, 0, 128, 8))                   # shade for a face turned away, lit from half way on
    for name in ('table', 'light'):
        ramp.save(tmp_path / (name + '.png'))
    names = {'LightTableTex': 'light', 'ShadowToonTable': 'table'}
    m = {'textures': ['table', 'light'], 'materials': []}
    mat = {'name': 'box', 'shader': shader, 'maps': [(s, m['textures'].index(names[s])) for s in samplers],
           'colors': {'ConstantColor01': (1.0, 1.0, 1.0), 'Shadow_Color': (0.35, 0.35, 0.35)}, 'values': {}, 'switches': {}, 'wraps': {}}
    m['materials'] = [mat]
    g = Pictures()
    return g, char2glb.char_extras(g, m, mat, str(tmp_path), None)


def test_a_bare_effect_part_takes_its_lit_and_shaded_sides_from_its_shade_table(tmp_path):
    g, ex = box(tmp_path)
    _, shade, _, bands, _, _ = ex['tex']
    band = Image.open(g.paths[bands]).convert('RGB')
    # The player reads the bands by how far a face is turned from the light (0 towards it): red lit, green in shade.
    assert band.getpixel((2, 0))[:2] == (255, 0) and band.getpixel((253, 0))[:2] == (0, 255)
    # The shaded side is the part's colour times its Shadow_Color, stored as a picture's (sRGB) value.
    assert Image.open(g.paths[shade]).convert('RGB').getpixel((0, 0)) == (160, 160, 160)
    assert ex['rim'] == [0.0, 0.0, 0.0]             # no edge light: the part switches none on


def test_a_part_with_no_shade_table_is_drawn_as_before(tmp_path):
    _, ex = box(tmp_path, samplers=('LightTableTex',))
    assert ex['tex'] == [-1, -1, -1, -1, -1, -1] and ex['rim'] == [0.55, 1.0, 0.35]
    _, ex = box(tmp_path, shader='PokeDefault')
    assert ex['tex'][3] == -1
