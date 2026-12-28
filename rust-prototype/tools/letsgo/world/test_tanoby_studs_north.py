import json

from PIL import Image

import made_gates
import make_zone


def test_a_studded_block_has_two_rows_of_studs_on_its_south_face():
    """FireRed's Tanoby blocks wear two rows of studs on the face one sees; ours were bare (BUG-5e1a7bb9)."""
    studs = made_gates.parts('dress_studs', 1)
    rows = {round((b[2] + b[3]) / 2, 2) for _, b in studs}
    assert len(rows) == 2 and len(studs) == 4, 'two rows of two'
    for _, (x0, x1, y0, y1, z0, z1) in studs:
        assert -0.5 < x0 < x1 < 0.5 and 0 < y0 < y1 < 0.7, 'in the lower part of a face 1.2 high'
        assert z0 == 0.5 and 0.5 < z1 < 0.6, 'out from the south face, not sunk in it'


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
