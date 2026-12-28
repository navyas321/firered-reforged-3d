import json

from PIL import Image

import made_gates
import make_zone


def test_a_studded_block_has_two_rows_of_round_blue_studs_in_violet_rings():
    """FireRed's Tanoby blocks wear two rows of round blue studs in a dark violet ring; ours were bare, then pale squares that read as lit
    windows (BUG-5e1a7bb9)."""
    studs = made_gates.parts('dress_studs', 1)
    assert {m for m, _ in studs} == {'stud_ring', 'stud_blue'}
    at = lambda b: (round((b[0] + b[1]) / 2, 2), round((b[2] + b[3]) / 2, 2))
    places = {at(b) for _, b in studs}
    assert len({y for _, y in places}) == 2 and len(places) == 4, 'two rows of two'
    for x, y in places:
        ring, blue = [[b for m, b in studs if m == kind and at(b) == (x, y)] for kind in ('stud_ring', 'stud_blue')]
        for boxes in (ring, blue):
            wide, high = max(b[1] - b[0] for b in boxes), max(b[3] - b[2] for b in boxes)
            assert not any(b[1] - b[0] == wide and b[3] - b[2] == high for b in boxes), 'its corners cut off: round, no square'
        assert max(b[1] - b[0] for b in blue) < max(b[1] - b[0] for b in ring) and blue[0][5] > ring[0][5], 'blue inside the ring, in front'
        for x0, x1, y0, y1, z0, z1 in ring + blue:
            assert -0.5 < x0 < x1 < 0.5 and 0 < y0 < y1 < 0.7 and z0 == 0.5 and 0.5 < z1 < 0.6
    r, g, b = made_gates.stud_picture('stud_blue').convert('RGB').getpixel((4, 4))
    assert b > r + 60 and b > g
    r, g, b = made_gates.stud_picture('stud_ring').convert('RGB').getpixel((4, 4))
    assert b > r > g and b < 130, 'dark violet'


def test_the_north_wall_s_pictures_are_yellow_brick_and_a_grey_panel():
    brick, pillar = made_gates.north_picture('brick'), made_gates.north_picture('pillar')
    colours = [c for _, c in brick.convert('RGB').getcolors(1 << 16)]
    r, g, b = max(brick.convert('RGB').getcolors(1 << 16))[1]
    assert r > 150 and g > 130 and b < 140 and len(colours) >= 3, 'yellow bricks with darker mortar'
    r, g, b = pillar.convert('RGB').getpixel((pillar.width // 2 + pillar.width // 5, pillar.height // 2))
    assert max(r, g, b) - min(r, g, b) < 30, 'the pillar\'s panel is grey'


def test_the_chambers_north_face_wears_brick_and_pillars_in_fire_red_s_columns(tmp_path, monkeypatch):
    with open(make_zone.DRESS, encoding='utf-8') as f:
        entry = json.load(f)['kinds']['room_tanoby']
    assert entry['studs'] is True and entry['north'] == {'pillars': [3, 6, 9, 13, 16, 19]}
    cells = ['#' * 8, '#' * 8, '#......#', '#.#....#', '#......#', '########']
    zone = dict(zone='z', kind='cave', cells=cells)
    seen = []
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (seen.append((model, donor)) or dict(model='m%d' % len(seen)), set()))
    monkeypatch.setattr(make_zone, 'stood_of', lambda world, zone: set())
    materials = [dict(name=n, maps=[('Texture01', 0)]) for n in ('wall', 'wall_brick', 'wall_pillar')]
    donor = (dict(textures=['t'], materials=materials), [dict(name=m['name'], maps=[]) for m in materials], None)
    dress = dict(room_wall=(donor, 0, 1.0), room_north=dict(brick=(donor, 1, 1.0), pillar=(donor, 2, 1.0), pillars=[3]), edges={})
    make_zone.room_walls(str(tmp_path), zone, dress, cells)
    worn = {}
    for model, _ in seen:
        data = model['meshes'][0]['data']
        import struct
        for k in range(0, len(data), 32):
            x, y, z, nx, ny, nz, u, v = struct.unpack_from('<8f', data, k)
            worn.setdefault(model['materials'][0]['name'], []).append((x / made_gates.UNITS, y / made_gates.UNITS, z / made_gates.UNITS, nz))
    assert {int(x) for x, _, z, nz in worn['wall_pillar'] if x % 1} == set() and {round(x) for x, *_ in worn['wall_pillar']} == {3, 4}
    assert all(nz == 1 and round(z) == 2 for *_, z, nz in worn['wall_brick'] + worn['wall_pillar']), 'the north wall\'s south face alone'
    assert {round(x) for x, *_ in worn['wall_brick']} >= {1, 2, 5, 7}
    assert not any(nz == 1 and round(z) == 2 and 1 < x < 7 for x, y, z, nz in worn['wall'])
