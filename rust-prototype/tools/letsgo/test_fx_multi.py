"""A material that lays several pictures (FxMulti01): together they are its shape and cover. Made-up pictures; no file of the game."""
import os

from PIL import Image

import char2glb


def pictures(tmp_path, values):
    for name, value in values.items():
        Image.new('L', (4, 4), value).save(os.path.join(tmp_path, name + '.png'))
    return {'textures': list(values)}


def material(maps, shader='FxMulti01'):
    return {'shader': shader, 'maps': [(slot, i) for i, slot in enumerate(maps)], 'colors': {}, 'switches': {}, 'values': {}}


def test_the_pictures_laid_over_one_another_are_the_cover(tmp_path):
    m = pictures(tmp_path, {'flow': 255, 'fade': 128, 'mask': 128})
    path = char2glb.fx_multi(m, material(['Tex01WRAP', 'Tex02CLAMP', 'MaskTexWRAP']), str(tmp_path))
    with Image.open(path) as img:
        assert img.convert('RGBA').getpixel((0, 0)) == (255, 255, 255, 64)


def test_a_plain_body_and_a_material_without_pictures_are_left_as_they_are(tmp_path):
    m = pictures(tmp_path, {'flow': 255})
    assert char2glb.fx_multi(m, material(['Tex01WRAP'], 'FxDefault01'), str(tmp_path)) is None
    assert char2glb.fx_multi(m, material(['LightTableTex']), str(tmp_path)) is None
