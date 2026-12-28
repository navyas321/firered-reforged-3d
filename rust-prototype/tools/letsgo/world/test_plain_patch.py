"""A low wall's top wears a plain square of the wall's picture (BUG-5e1a7b85: the rest house's south wall top showed stretched pale
blue stripes: its picture is painted with a ring, and no square a quarter of it wide is plain)."""
from PIL import Image, ImageDraw

import make_zone


def painted(tmp_path, ring):
    picture = Image.new('RGB', (256, 256), (250, 245, 235))
    if ring:      # stripes over all but a strip 40 wide at the left
        draw = ImageDraw.Draw(picture)
        for y in range(0, 256, 24):
            draw.rectangle([40, y, 255, y + 11], fill=(170, 240, 232))
    picture.save(tmp_path / 'w.png')

    class Seen:
        texdir = str(tmp_path)
    maps = [dict(slot='Texture01', picture='w')]
    return make_zone.counter_patch((('m', [dict(maps=maps)], Seen), 0, 1.0), small=True)


def test_a_painted_wall_gives_a_smaller_square_that_is_plain(tmp_path):
    u, v, side = painted(tmp_path, True)
    assert side == 0.125 and u + side <= 40 / 256, (u, v, side)


def test_a_plain_wall_keeps_the_quarter(tmp_path):
    assert painted(tmp_path, False)[2] == 0.25
