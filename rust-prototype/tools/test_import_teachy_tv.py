"""Tests for tools/import_teachy_tv.py: the tilemap's entry bits (tile, flips, palette) and the reference's own TV frame."""
import json
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_teachy_tv as t  # noqa: E402


def entry(tile=0, h=0, v=0, pal=0):
    return tile | h << 10 | v << 11 | pal << 12


def tilemap(cells):
    """A 32 x 32 map of tile 0 (clear) with `cells` {(col, row): entry} set."""
    data = bytearray(2048)
    for (c, r), e in cells.items():
        data[2 * (r * 32 + c)] = e & 0xFF
        data[2 * (r * 32 + c) + 1] = e >> 8
    return bytes(data)


# Tile 1: a pixel of index 5 at its top left corner (0, 0), index 7 at its bottom right (7, 7); every other pixel clear.
def corner_tiles(tile, x, y):
    if tile != 1:
        return 0
    return 5 if (x, y) == (0, 0) else 7 if (x, y) == (7, 7) else 0


def test_a_cell_draws_its_tile_with_its_palette_and_clear_pixels_stay_clear():
    rows = t.compose(tilemap({(2, 3): entry(1, pal=2)}), corner_tiles)
    assert len(rows) == 160 and all(len(r) == 240 for r in rows)
    assert rows[24][16] == t.ALPHABET[2 * 16 + 5] and rows[31][23] == t.ALPHABET[2 * 16 + 7]
    assert sum(c != '.' for r in rows for c in r) == 2


def test_only_the_low_four_bits_of_a_tile_pixel_are_its_index():
    # tiles.png keeps palette * 16 + index (values to 45): a pixel 33 in a cell of palette 2 is index 1 of palette 2, not colour 33
    rows = t.compose(tilemap({(0, 0): entry(1, pal=2)}), lambda tile, x, y: 33 if (x, y) == (0, 0) else 0)
    assert rows[0][0] == t.ALPHABET[2 * 16 + 1]


def test_the_flips_move_the_tiles_pixels():
    h = t.compose(tilemap({(0, 0): entry(1, h=1)}), corner_tiles)
    assert (h[0][7], h[7][0]) == (t.ALPHABET[5], t.ALPHABET[7])
    v = t.compose(tilemap({(0, 0): entry(1, v=1)}), corner_tiles)
    assert (v[7][0], v[0][7]) == (t.ALPHABET[5], t.ALPHABET[7])
    both = t.compose(tilemap({(0, 0): entry(1, h=1, v=1)}), corner_tiles)
    assert (both[7][7], both[0][0]) == (t.ALPHABET[5], t.ALPHABET[7])


def test_only_30_by_20_cells_are_on_the_screen():
    rows = t.compose(tilemap({(30, 0): entry(1), (0, 20): entry(1)}), corner_tiles)
    assert sum(c != '.' for r in rows for c in r) == 0


def test_the_alphabet_has_a_character_for_each_of_the_64_colours():
    assert len(t.ALPHABET) == 64 == len(set(t.ALPHABET)) and '.' not in t.ALPHABET


REF = t.REF / 'graphics/teachy_tv/screen.bin'


@pytest.mark.skipif(not REF.exists(), reason='needs the pinned reference checkout')
def test_the_reference_frame_has_a_window_cut_out_of_it_and_uses_its_palettes():
    from PIL import Image
    tiles = Image.open(t.REF / 'graphics/teachy_tv/tiles.png')
    pixel = lambda tile, x, y: tiles.getpixel(((tile % 16) * 8 + x, (tile // 16) * 8 + y))
    rows = t.compose(REF.read_bytes(), pixel)
    clear = sum(c == '.' for r in rows for c in r)
    assert 0 < clear < 240 * 160, clear
    colors = t.read_palettes((t.REF / 'graphics/teachy_tv/palettes.pal').read_text())
    assert len(colors) == 64


# --- the Route 1 piece BG3 holds behind the frame (TeachyTvLoadBg3Map) -------------------------------------------------------------------------

def fake_tileset(tile_rows, palettes, metatiles):
    """`tile_rows`: {tile id: a function (x, y) -> index}; `palettes`: {n: 16 colours}; `metatiles`: {n: 8 words}."""
    return t.Tileset(lambda tid, x, y: tile_rows.get(tid, lambda x, y: 0)(x, y), lambda n: palettes.get(n, [(9, 9, 9)] * 16), lambda n: metatiles[n])


def word(tile, pal=0, h=0, v=0):
    return tile | h << 10 | v << 11 | pal << 12


def test_a_metatile_is_four_tiles_bottom_layer_then_top_layer_over_it():
    pal = [(0, 0, 0)] + [(i, i, i) for i in range(1, 16)]
    solid = lambda n: (lambda x, y: n)
    # bottom layer: tile 1 (index 3) everywhere; top layer: tile 2 (index 5) on the top left quarter only, clear elsewhere
    ts = fake_tileset({1: solid(3), 2: solid(5)}, {0: pal}, {0: [word(1)] * 4 + [word(2), word(0), word(0), word(0)]})
    pic = t.metatile_picture(ts, ts, 0)
    assert pic[0][0] == (5, 5, 5) and pic[7][7] == (5, 5, 5), 'the top layer is over the bottom'
    assert pic[0][8] == (3, 3, 3) and pic[15][15] == (3, 3, 3), 'where the top layer is clear the bottom shows'


def test_the_quarters_sit_top_left_top_right_bottom_left_bottom_right_and_flips_turn_a_tile():
    pal = [(0, 0, 0)] + [(i, i, i) for i in range(1, 16)]
    corner = lambda x, y: 4 if (x, y) == (0, 0) else 0
    ts = fake_tileset({1: corner}, {0: pal}, {0: [word(1), word(0), word(0), word(0), 0, 0, 0, 0], 1: [word(0), word(1, h=1), word(0), word(0), 0, 0, 0, 0],
                                              2: [word(0), word(0), word(1, v=1), word(1, h=1, v=1), 0, 0, 0, 0]})
    a = t.metatile_picture(ts, ts, 0)
    assert a[0][0] == (4, 4, 4) and sum(c is not None for r in a for c in r) == 1
    b = t.metatile_picture(ts, ts, 1)
    assert b[0][15] == (4, 4, 4), 'a tile flipped across in the top right quarter has its corner at the right'
    c = t.metatile_picture(ts, ts, 2)
    assert c[15][0] == (4, 4, 4) and c[15][15] == (4, 4, 4), 'flipped down, the corner is at the bottom of the bottom left quarter; flipped both ways, at the bottom right of the bottom right'


def test_tiles_and_palettes_from_the_secondary_tileset_start_at_640_and_7_and_a_block_from_640_is_the_secondarys():
    pri_pal = [(0, 0, 0)] + [(1, 0, 0)] * 15
    sec_pal = [(0, 0, 0)] + [(0, 2, 0)] * 15
    solid = lambda n: (lambda x, y: n)
    pri = fake_tileset({}, {0: pri_pal}, {0: [word(0)] * 8})
    sec = fake_tileset({0: solid(1)}, {7: sec_pal}, {0: [word(640, pal=7)] * 4 + [0] * 4})
    pic = t.metatile_picture(pri, sec, 640)
    assert pic[3][3] == (0, 2, 0), 'block 640 is the secondary tileset\'s first, drawing its tile 0 (word 640) in its palette 7'


def test_the_piece_reads_blocks_from_column_8_row_6_of_the_layout_and_numbers_its_colours():
    pal = [(0, 0, 0)] + [(10, 20, 30)] + [(0, 0, 0)] * 14
    ts = fake_tileset({1: lambda x, y: 1}, {0: pal}, {0: [word(0)] * 8, 5: [word(1)] * 4 + [0] * 4})
    width = 24
    blocks = [0] * (width * 40)
    blocks[8 + 6 * width] = 5          # the first block of the piece
    blocks[7 + 6 * width] = 5          # one column to its left: not in the piece
    colors, rows = t.route1_piece(blocks, width, ts, ts)
    assert len(rows) == 144 and all(len(r) == 512 for r in rows)
    assert colors[0] == [0, 0, 0] and [10, 20, 30] in colors
    n = colors.index([10, 20, 30])
    assert rows[0][:2] == '%02x' % n and rows[0][32:34] == '00', 'the block at column 8 is drawn, the next one (empty) is the backdrop black'


@pytest.mark.skipif(not (t.REF / 'data/layouts/layouts.json').exists(), reason='needs the pinned reference checkout')
def test_the_reference_route1_piece_is_256_by_144_and_the_scroll_is_the_cs():
    import json
    import struct
    from PIL import Image

    def tileset(path):
        png = Image.open(t.REF / path / 'tiles.png')
        pals = [t.read_palettes((t.REF / path / 'palettes' / f'{i:02}.pal').read_text()) for i in range(16)]
        mt = list(struct.iter_unpack('<8H', (t.REF / path / 'metatiles.bin').read_bytes()))
        cols = png.width // 8
        return t.Tileset(lambda tid, x, y: png.getpixel(((tid % cols) * 8 + x, (tid // cols) * 8 + y)) if (tid // cols) * 8 + y < png.height else 0, lambda n: pals[n], lambda n: mt[n])
    layout = next(l for l in json.loads((t.REF / 'data/layouts/layouts.json').read_text())['layouts'] if l.get('id') == 'LAYOUT_ROUTE1')
    blocks = [v for (v,) in struct.iter_unpack('<H', (t.REF / layout['blockdata_filepath']).read_bytes())]
    colors, rows = t.route1_piece(blocks, layout['width'], tileset('data/tilesets/primary/general'), tileset('data/tilesets/secondary/pallet_town'))
    assert len(rows) == 144 and len(rows[0]) == 512 and 4 < len(colors) <= 256, len(colors)
    src = (t.REF / 'src/teachy_tv.c').read_text()
    assert 'ChangeBgX(3, 0x1000, 2)' in src and 'ChangeBgY(3, 0x2800, 1)' in src


def test_a_sprite_sheet_is_a_hex_digit_a_pixel_and_clear_where_its_index_is_zero():
    pal = [(i, i, i) for i in range(16)]
    pix = {(0, 0): 5, (1, 0): 0, (0, 1): 0x2F}       # a PNG may keep more than the index in the high bits: the low four are the index
    out = t.sprite_sheet(lambda x, y: pix.get((x, y), 0), 2, 2, pal)
    assert out['rows'] == ['5.', 'f.'] and out['colors'][5] == [5, 5, 5] and len(out['colors']) == 16


def test_the_grass_pattern_is_read_from_the_c_arrays_cells():
    src = 'static const u8 sGrassAnimArray[] = \n{\n    0, 0, 1, 1,\n    1, 0, 0, 1,\n};\n'
    assert t.grass_pattern(src) == [0, 0, 1, 1, 1, 0, 0, 1]


@pytest.mark.skipif(not (t.REF / 'src/teachy_tv.c').exists(), reason='needs the pinned reference checkout')
def test_the_reference_grass_pattern_is_18_lines_of_8_cells():
    pattern = t.grass_pattern((t.REF / 'src/teachy_tv.c').read_text())
    assert len(pattern) == 144 and set(pattern) == {0, 1}
    assert pattern[:8] == [0, 0, 1, 1, 1, 1, 1, 1] and pattern[-8:] == [1, 1, 1, 1, 1, 1, 0, 0]


def test_the_end_card_is_tiles_d1_to_d8_over_e1_to_e8_of_palette_0():
    seen = []
    def pixel(tile, x, y):
        seen.append(tile)
        return 1 if (tile, x, y) == (0xE8, 7, 7) else 0
    rows = t.end_card(pixel)
    assert len(rows) == 16 and all(len(r) == 64 for r in rows)
    assert sorted(set(seen)) == list(range(0xD1, 0xD9)) + list(range(0xE1, 0xE9)), 'the 16 tiles of sBg1EndGraphic'
    assert rows[15][63] == t.ALPHABET[1] and rows[0] == '.' * 64, 'the last pixel of the last tile is its own, the rest clear'


def test_the_noise_tile_is_tile_1f_of_palette_3_and_clear_where_its_index_is_zero():
    seen = []
    def pixel(tile, x, y):
        seen.append(tile)
        return 0 if x == 0 else 13 + (x % 3)
    rows = t.noise_tile(pixel)
    assert len(rows) == 8 and all(len(r) == 8 for r in rows)
    assert set(seen) == {0x1F}, 'tile 0x1F of tiles.png (teachy_tv.c TeachyTvBg2AnimController: 0x301F)'
    assert rows[0][0] == '.' and rows[0][1] == t.ALPHABET[48 + 14], 'palette 3 is colours 48 to 63'


def test_the_importer_runs_to_its_end_and_writes_both_files(tmp_path, monkeypatch):
    # the whole step, on the FireRed reference tree, written into a made-up folder
    (tmp_path / 'data').mkdir()
    monkeypatch.setattr(t, 'ROOT', tmp_path)
    t.main()
    out = json.loads((tmp_path / 'data/teachy_tv.json').read_text(encoding='utf-8'))
    assert out['screen'] and out['sprites']['grass_pattern'] and out['route1']['rows']
    assert json.loads((tmp_path / 'data/teachy_tv-provenance.json').read_text(encoding='utf-8'))['sources']
