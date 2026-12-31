"""A made cave's wall tops are as light against its floor as FireRed draws them (BUG-5e1a7c4c: ALTERING CAVE's stood at 0.6 of the floor
where FireRed's are 1.22). `cave_top_ratio` is that figure for each added cave, read from FireRed's own drawing of the place (a fifth of the way down
from the brightest of the rock's tops (the darker cells are faces) over the median of the walked floor)."""
import json
import os

from PIL import Image

import make_zone


def table():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        return json.load(f)['cave_top_ratio']


def test_the_table_has_fire_red_s_own_figure_for_the_caves():
    assert (table()['altering_cave'], table()['tanoby_key']) == (1.22, 0.93)
    assert len(table()) == 68 and all(0.3 <= v <= 1.5 for v in table().values())


def test_the_gain_takes_the_top_s_picture_to_fire_red_s_ratio_over_the_floor_s():
    gain = make_zone.top_gain(1.22, floor=(150, 150, 150), top=(80, 80, 80))
    assert abs(80 * gain / 150 - 1.22) < 1e-6
    assert make_zone.top_gain(1.0, floor=(100, 100, 100), top=(0, 0, 0)) == 1      # a black picture is left as it is


def donor(texdir, **materials):
    """A donor of the made ground: `materials` {name: (GroundTex01's grey, GroundTex02's grey)}."""
    textures, listed, said = [], [], []
    for name, greys in materials.items():
        maps = []
        for slot, grey in zip(('GroundTex01', 'GroundTex02'), greys):
            picture = '%s_%s' % (name, slot)
            Image.new('RGBA', (4, 4), (grey, grey, grey, 255)).save(str(texdir / (picture + '.png')))
            maps.append((slot, len(textures), picture))
            textures.append(picture)
        listed.append(dict(name=name, maps=[(slot, at) for slot, at, _ in maps]))
        said.append(dict(name=name, maps=[dict(slot=slot, picture=picture) for slot, _, picture in maps]))
    return dict(textures=textures, materials=listed), said, make_zone.Pictures(str(texdir), str(texdir))


def grey_of(found):
    """The mean grey of the two ground pictures a chosen row wears."""
    (materials, said, pictures), worn = found
    got = []
    for m in said[worn[0]]['maps']:
        with Image.open(os.path.join(pictures.texdir, m['picture'] + '.png')) as picture:
            got.append(picture.getpixel((0, 0))[0])
    return sum(got) / len(got)


def test_a_made_cave_s_top_picture_stands_over_its_floor_s_as_fire_red_draws_them(tmp_path):
    theirs = donor(tmp_path, floor=(150, 150), rock=(80, 84))
    chosen = {'cave': (theirs, (0, None, 1)), 'rock': (theirs, (1, None, 1))}
    half = {(x, 0): (0.0, 'cave') for x in range(4)} | {(4, 0): (1.0, 'rock')}
    lit = make_zone.lit_tops(dict(zone='altering_cave'), chosen, half)
    assert abs(grey_of(lit['rock']) / grey_of(lit['cave']) - 1.22) < 0.01
    assert grey_of(chosen['rock']) == 82 and lit['cave'] == chosen['cave']      # the donor's own stay as they are
    assert make_zone.lit_tops(dict(zone='rock_tunnel_of_let_s_go'), chosen, half) == chosen
