"""Tests for tools/import_teachy_tv.py: the tilemap's entry bits (tile, flips, palette) and the reference's own TV frame."""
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
