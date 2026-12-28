"""A material that lays several pictures with a colour picture first (FxMulti01): the colour is kept, the others are its cover.
Made-up pictures; no file of the game."""
import os

from PIL import Image

import char2glb


def test_a_colour_picture_keeps_its_colour_and_the_other_pictures_are_its_cover(tmp_path):
    Image.new('RGB', (4, 4), (43, 34, 23)).save(os.path.join(tmp_path, 'rock.png'))
    Image.new('L', (4, 4), 77).save(os.path.join(tmp_path, 'blur.png'))
    mat = {'name': 'edge', 'shader': 'FxMulti01', 'maps': [('Tex01WRAP', 0), ('Tex02WRAP', 1)], 'colors': {}, 'switches': {}, 'values': {}}
    path = char2glb.fx_multi({'textures': ['rock', 'blur']}, mat, str(tmp_path))
    with Image.open(path) as img:
        assert img.convert('RGBA').getpixel((0, 0)) == (43, 34, 23, 77)
