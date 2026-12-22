"""The made things beside FireRed's drawing (reports/outdoor-pieces-beside-firered.md): the mailbox, Two Island's pot, basket and pole in FireRed's shape and
colour, and no thing at all on the sand of the exit paths.
usage: python -m pytest test_two_islands_pieces.py"""
import json
import struct

import area_rules
import import_letsgo_rooms as rooms


def made(maker, tmp_path):
    """{material: ((x0, y0, z0), (x1, y1, z1), (r, g, b))} of the piece `maker` writes."""
    path = str(tmp_path / 'p.glb')
    maker(path, 1.0, 1.0)
    data = open(path, 'rb').read()
    j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
    out = {}
    for mesh in j['meshes']:
        for p in mesh['primitives']:
            a, m = j['accessors'][p['attributes']['POSITION']], j['materials'][p['material']]
            out[m['name']] = (a['min'], a['max'], m['pbrMetallicRoughness']['baseColorFactor'][:3])
    return out


def whole(parts):
    return [min(p[0][i] for p in parts.values()) for i in range(3)], [max(p[1][i] for p in parts.values()) for i in range(3)]


def pale(c):
    return min(c) > 0.6


def test_the_mailbox_is_a_tall_round_topped_postbox_grey_white_and_pale_blue(tmp_path):
    parts = made(rooms.mailbox_piece, tmp_path)
    lo, hi = whole(parts)
    assert hi[1] >= 1.4 and hi[0] - lo[0] >= 0.75
    assert pale(parts['mailbox'][2]) and parts['mailbox'][2][2] > parts['mailbox'][2][0], 'pale blue'
    assert pale(parts['mailbox_top'][2]) and parts['mailbox_top'][1][1] == hi[1], 'its grey-white round top'
    assert 'mailbox_post' not in parts


def test_the_pot_is_a_round_dark_red_brown_jar_with_a_dark_mouth(tmp_path):
    parts = made(rooms.pot_piece, tmp_path)
    jar, mouth = parts['pot'], parts['pot_mouth']
    assert jar[2][0] > 1.5 * jar[2][2] and jar[2][0] < 0.6, 'dark red-brown'
    assert max(mouth[2]) < 0.2 and mouth[1][1] >= jar[1][1]
    assert 'hoop' not in parts


def test_the_basket_is_round_and_filled_white_blue_and_orange(tmp_path):
    parts = made(rooms.basket_piece, tmp_path)
    fills = [parts[n][2] for n in ('fill_white', 'fill_blue', 'fill_orange')]
    assert pale(fills[0]) and fills[1][2] > fills[1][0] and fills[2][0] > fills[2][1] > fills[2][2]
    assert parts['basket'][1][0] - parts['basket'][0][0] >= 0.75


def test_the_pole_is_pale_blue_grey_on_a_pink_foot(tmp_path):
    parts = made(rooms.pole_piece, tmp_path)
    pole, foot = parts['pole'][2], parts['foot'][2]
    assert min(pole) > 0.55 and pole[2] >= pole[0] and foot[0] > foot[1] and foot[0] > 0.7


def test_the_sand_of_the_exit_paths_takes_no_post_and_no_mound():
    fm = dict(tilesets=['primary/general', 'secondary/fuchsia_city'], tiles=['XXX.'], cells=[0xDB, 0xDC, 0xDD, 0x8], behaviors=[0] * 4)
    assert [area_rules.line_kind(fm, x, 0) for x in range(3)] == ['bare'] * 3 and not area_rules.mound_cells(fm)


def test_the_sand_row_names_every_map_with_that_sand():
    import os

    import game_data
    here = os.path.dirname(os.path.abspath(__file__))
    maps = json.load(open(game_data.data_file('world.json', os.path.join(here, '..', '..')), encoding='utf-8'))['maps']
    want = {m['id'] for m in maps if not m.get('indoor') and m.get('map_type') != 'MAP_TYPE_UNDERGROUND' and len(m.get('tilesets') or ()) > 1
            and any(c == 'X' and (m['tilesets'][0], m['cells'][z * len(row) + x] & 0x3ff) in area_rules.EXIT_SAND for z, row in enumerate(m['tiles']) for x, c in enumerate(row))}
    with open(os.path.join(here, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'the-sand-of-the-exit-paths-is-bare.json'), encoding='utf-8') as f:
        assert set(json.load(f)['areas']) == want
