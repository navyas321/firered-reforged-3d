"""The stairs outdoors are pale stone (BUG-5e1a7c75): FireRed draws every rock stair white and grey, and Let's Go's one stair we cut
(dress.json `cliffs.stair`) is its pale blue one, striped as corrugated sheet on bare rock. All places and pictures made up."""
import json

from PIL import Image

from world import make_zone

BLUE_TREAD, BLUE_RISER = (170, 214, 222, 255), (104, 150, 168, 255)


def test_the_stair_is_cut_with_a_skin_that_greys_its_own_picture():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    stair = table['cliffs']['stair']
    rows = table['skins'].get(stair.get('skin'), [])
    assert any('grey' in row and stair['material'] in row['over'] for row in rows), 'the stair keeps its blue picture'


def test_a_grey_skin_keeps_the_steps_lines_and_loses_the_blue(tmp_path, monkeypatch):
    picture = Image.new('RGBA', (8, 8), BLUE_TREAD)
    for x in range(8):
        picture.putpixel((x, 3), BLUE_RISER)
    picture.putpixel((0, 0), BLUE_TREAD[:3] + (0,))
    picture.save(tmp_path / 'stair.png')
    dress = tmp_path / 'dress.json'
    dress.write_text(json.dumps({'skins': {'s': [{'grey': [110, 245], 'over': ['stair', 'absent']}]}}))
    monkeypatch.setattr(make_zone, 'DRESS', str(dress))
    make_zone.skinned('romfs', str(tmp_path), str(tmp_path), str(tmp_path), 's')
    with Image.open(tmp_path / 'stair.png') as out:
        tread, riser, clear = out.getpixel((1, 1)), out.getpixel((1, 3)), out.getpixel((0, 0))
    assert tread[0] == tread[1] == tread[2] == 245, 'the tread is not the pale stone'
    assert riser[:3] == (110, 110, 110), 'the riser is not the grey line'
    assert clear[3] == 0 and tread[3] == 255
    assert not (tmp_path / 'absent.png').exists()


def test_the_stairs_cut_asks_for_the_stair_with_its_skin(monkeypatch):
    asked = []
    monkeypatch.setattr(make_zone, 'edge_source', lambda romfs, world, work, row: asked.append(row))
    make_zone.cliff_cuts('romfs', 'world', 'work', {'stair': {'from': 'z', 'material': 'm', 'skin': 's'}})
    assert asked == [{'from': 'z', 'skin': 's'}], 'the stair is read without its skin'
