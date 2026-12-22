#!/usr/bin/env python3
"""The restaurant's menu boards are made by rule, to the end: a glb of four pink slips across FireRed's two cells."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as R  # noqa: E402


def test_the_restaurants_menu_is_four_pink_slips_made_by_rule(tmp_path):
    rooms = json.load(open(os.path.join(HERE, '..', '..', 'rooms.json'), encoding='utf-8'))
    assert [m['how'] for m in rooms['made_by_rule'] if m['map'] == 'CeladonCity_Restaurant' and m['kind'] == 'notice'] == ['menu_slips']
    out = str(tmp_path / 'slips.glb')
    R.MAKERS['menu_slips'](out, 2, 0)
    assert os.path.getsize(out) > 500


def test_the_roof_rooms_table_with_the_open_book_is_made_by_rule(tmp_path):
    rooms = json.load(open(os.path.join(HERE, '..', '..', 'rooms.json'), encoding='utf-8'))
    assert [m['how'] for m in rooms['made_by_rule'] if m['map'] == 'CeladonCity_Condominiums_RoofRoom' and m['kind'] == 'desk'] == ['book_table']
    wide, one = str(tmp_path / 'wide.glb'), str(tmp_path / 'one.glb')
    R.MAKERS['book_table'](wide, 2, 1)
    R.MAKERS['book_table'](one, 1, 1)
    assert b'pages' in open(wide, 'rb').read() and b'pages' not in open(one, 'rb').read()


def test_the_vermilion_houses_bin_is_made_beside_the_cupboard(tmp_path):
    rooms = json.load(open(os.path.join(HERE, '..', '..', 'rooms.json'), encoding='utf-8'))
    got = R.added_things(rooms['added'], 'VermilionCity_House1', str(tmp_path), 'house', 2)
    assert [e['source'] for e in got] == ['made:slim_bin'] and got[0]['at'] == [3.71875, 1.6]
    assert os.path.getsize(str(tmp_path / 'house_added2.glb')) > 500
    assert R.added_things(rooms['added'], 'CeladonCity_Restaurant', str(tmp_path), 'x', 0) == []


def test_a_floor_with_a_hole_is_not_taken_for_the_rooms_floor():
    quad = lambda x0, z0, x1, z1: [((x0, z0), (x1, z0), (x1, z1)), ((x0, z0), (x1, z1), (x0, z1))]
    cells = [(x, z) for x in range(4) for z in range(3)]
    assert R.room_shell.covers_cells(quad(0, 0, 4, 3), cells)
    ring = quad(0, 0, 4, 1) + quad(0, 2, 4, 3) + quad(0, 1, 1, 2) + quad(3, 1, 4, 2)
    assert not R.room_shell.covers_cells(ring, cells), "two cells of twelve are bare"
    assert R.room_shell.covers_cells(ring, [c for c in cells if c[1] == 0]), "a hole under no walked cell is no fault"


def test_the_vermilion_bin_stands_on_the_columns_firered_draws_it_on():
    """The bin's place is the metatile's own: the middle of the columns of FireRed's cell (3, 1) that hold the bin's white and grey."""
    import pytest
    decomp = os.path.join(HERE, '..', '..', 'reference', 'pokefirered')
    if not os.path.isfile(os.path.join(decomp, 'data', 'layouts', 'layouts.json')):
        pytest.skip('no decompilation here')
    sys.path.insert(0, os.path.join(HERE, '..'))
    import game_data
    import make_tile_colours
    world = json.load(open(game_data.data_file('world.json', os.path.join(HERE, '..', '..')), encoding='utf-8'))
    fr = next(m for m in world['maps'] if m['source'] == 'VermilionCity_House1')
    wide = len(fr['tiles'][0])
    pictures = make_tile_colours.Pictures(decomp)
    cupboard = pictures.picture(fr['tilesets'], fr['cells'][wide + 3] & 0x3FF)
    # the bin's own two shades, white and its grey side; the cupboard's glass has a white shine too, left of its dark side, so the last run is the bin
    drawn = [x for x in range(16) if any(cupboard[y][x] in ((255, 255, 255), (180, 180, 164)) for y in range(8, 16))]
    drawn = [x for x in drawn if all(c in drawn for c in range(x, drawn[-1] + 1))]
    first, last = drawn[0], drawn[-1] + 1
    rooms = json.load(open(os.path.join(HERE, '..', '..', 'rooms.json'), encoding='utf-8'))
    for n in (1, 2, 3):
        row = next(r for r in rooms['added'] if r['map'] == f'VermilionCity_House{n}')
        assert row['at'][0] == 3 + (first + last) / 32, (drawn, row['at'])
