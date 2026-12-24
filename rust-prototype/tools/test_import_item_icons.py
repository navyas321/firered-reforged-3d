"""FireRed's item icon importer (D-592 step 3): every item has a row of FireRed's icon table whose picture and palette the shipped symbol map
names, and the picture's decoding is the decomposition's own (tiles built from a decomp picture decode to its pixels in its palette).
Where CI is set the data and the decomposition must be there; elsewhere the test skips without them."""
import json
import os
import re
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_item_icons as ii
import game_data

REF = ii.ROOT / 'reference' / 'pokefirered'


class Badges(unittest.TestCase):
    """BUG-640ee246: the Trainer Card's eight badges are FireRed's own pictures. A made-up file: no game file."""

    def test_each_badge_is_its_four_tiles_of_the_sheet_in_the_kanto_palette(self):
        import tempfile
        from PIL import Image
        palette = struct.pack('<16H', *[n * 2 for n in range(16)])      # colour n is red n * 2 of 31
        tiles = b''.join(bytes([(t % 15 + 1) * 0x11]) * 32 for t in range(32))      # tile t is one colour
        packed = b'\x10' + len(tiles).to_bytes(3, 'little') + b''.join(b'\x00' + tiles[i:i + 8] for i in range(0, len(tiles), 8))
        rom = palette + packed
        out = Path(tempfile.mkdtemp()) / 'badges'
        ii.badges(rom, {'sKantoTrainerCardBadges_Pal': 0, 'sKantoTrainerCardBadges_Gfx': 32}, out)
        self.assertEqual(sorted(p.name for p in out.iterdir()), ['%d.png' % n for n in range(1, 9)])
        for i in range(8):
            picture = Image.open(out / ('%d.png' % (i + 1))).convert('RGBA')
            self.assertEqual(picture.size, (64, 64))
            for tile, at in ((2 * i, (0, 0)), (2 * i + 1, (63, 0)), (2 * i + 16, (0, 63)), (2 * i + 17, (63, 63))):
                # (changed: the card's badges are painted in their colours now, so the sheet's tone is read through that painting)
                tone = ((tile % 15 + 1) * 2 * 255 // 31, 0, 0)
                self.assertEqual(picture.getpixel(at), ii.paint(i, at[0] // 4, at[1] // 4, tone) + (255,), (i, at))

    def test_each_badge_but_the_grey_one_is_painted_in_its_colour_over_firered_s_shading(self):
        import tempfile
        from PIL import Image
        # FireRed's palette: 0 clear, 1 white, 2 to 4 greys, 15 black.
        greys = {0: 0, 1: 31, 2: 26, 3: 22, 4: 15, 15: 0}
        palette = struct.pack('<16H', *[greys.get(n, 0) * 0x421 for n in range(16)])
        tiles = b''.join(bytes([(1 + t % 2 + 2 * (t // 16)) * 0x11]) * 32 for t in range(32))      # a badge's four tiles are the four tones
        packed = b'\x10' + len(tiles).to_bytes(3, 'little') + b''.join(b'\x00' + tiles[i:i + 8] for i in range(0, len(tiles), 8))
        out = Path(tempfile.mkdtemp()) / 'badges'
        ii.badges(palette + packed, {'sKantoTrainerCardBadges_Pal': 0, 'sKantoTrainerCardBadges_Gfx': 32}, out)

        def tones(n):
            picture = Image.open(out / ('%d.png' % n)).convert('RGBA')
            return {picture.getpixel((x, y))[:3] for x in (3, 20, 40, 60) for y in (3, 20, 40, 60)}

        self.assertTrue(all(abs(r - b) < 10 for r, g, b in tones(1)), 'the Boulder badge is a grey stone')
        self.assertTrue(any(b > r + 80 for r, g, b in tones(2)), 'Cascade is blue')
        self.assertTrue(any(r > 200 and g > 150 and b < 100 for r, g, b in tones(3)), 'Thunder is yellow')
        self.assertTrue(any(r > 180 and b > 100 and g < 130 for r, g, b in tones(5)), 'Soul is pink')
        self.assertTrue(any(r > 180 and g < 110 and b < 90 for r, g, b in tones(7)), 'Volcano is red')
        self.assertTrue(any(g > r + 50 for r, g, b in tones(8)), 'Earth is green')
        petals = Image.open(out / '4.png').convert('RGBA')
        self.assertGreater(len({petals.getpixel(at)[:3] for at in ((32, 6), (58, 32), (32, 58), (6, 32))}), 3, 'Rainbow has a colour to each side')

    def test_the_symbol_maps_name_the_badges(self):
        for name in ii.REVISIONS.values():
            symbols = {l.split('\t')[-1] for l in (ii.ROOT / 'data/symbols' / name).read_text().splitlines() if '\t' in l}
            self.assertTrue({'sKantoTrainerCardBadges_Gfx', 'sKantoTrainerCardBadges_Pal'} <= symbols, name)


class Icons(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        core = Path(game_data.data_file('core.json', ii.ROOT))
        if not core.exists() or not REF.exists():
            if os.environ.get('CI'):
                raise AssertionError('CI: data/core.json or reference/pokefirered is missing')
            raise unittest.SkipTest('needs data/core.json and reference/pokefirered')
        cls.items = json.loads(core.read_text(encoding='utf-8'))['items']

    def test_every_item_has_an_icon_and_a_palette_in_the_table_and_the_symbol_map(self):
        text = (REF / 'src/data/item_icon_table.h').read_text(encoding='utf-8')
        rows = {c: (p, q) for c, p, q in re.findall(r'\[(ITEM_\w+)\]\s*=\s*\{(gItemIcon_\w+),\s*(gItemIconPalette_\w+)\}', text)}
        symbols = {l.split('\t')[-1] for l in (ii.ROOT / 'data/symbols/firered.tsv').read_text().splitlines() if '\t' in l}
        self.assertIn('sItemIconTable', symbols)
        named = ii.plan(self.items)
        self.assertEqual(len(named), 307, "FireRed's 375 rows less its 68 unused ones (ITEM_NONE)")
        for k, n in named.items():
            const = self.items[str(n)]['itemId']
            self.assertIn(const, rows, 'no icon row for %s' % const)
            for sym in rows[const]:
                self.assertIn(sym, symbols, '%s: %s is not in the symbol map' % (const, sym))

    def test_the_keys_are_the_lets_go_tables_files(self):
        rows = json.loads((ii.ROOT / 'tools/letsgo/item_twins.json').read_text(encoding='utf-8'))['items']
        named = ii.plan(self.items)
        firered = [r for r in rows if r['firered'] in {it['itemId'] for it in self.items.values()}]
        self.assertEqual(len(firered), 220, "the table's FireRed items (the rest are the game's own: Mega Stones and the like)")
        for r in firered:
            self.assertEqual(ii.key(r['firered']), r['file'])
            self.assertIn(r['file'], named)

    def test_a_picture_decodes_to_the_decompositions_pixels_in_its_palette(self):
        from PIL import Image
        for pic, pal in (('antidote', 'antidote'), ('amulet_coin', 'amulet_coin')):
            im = Image.open(REF / 'graphics/items/icons' / (pic + '.png'))
            lines = (REF / 'graphics/items/icon_palettes' / (pal + '.pal')).read_text().split()
            nums = list(map(int, lines[3:51]))
            colours = [tuple(nums[i:i + 3]) for i in range(0, 48, 3)]
            tiles = bytearray(9 * 32)
            for y in range(24):
                for x in range(24):
                    i = im.getpixel((x, y))
                    at = ((y // 8) * 3 + x // 8) * 32 + (y % 8) * 4 + (x % 8) // 2
                    tiles[at] |= i << 4 if x % 2 else i
            rows = ii.decode(bytes(tiles), colours)
            for y in range(24):
                for x in range(24):
                    i = im.getpixel((x, y))
                    self.assertEqual(rows[y][x], (0, 0, 0, 0) if i == 0 else colours[i] + (255,), (pic, x, y))
        self.assertEqual(ii.colours_of(struct.pack('<16H', *([0x7fff] + [0] * 15)))[0], (255, 255, 255))


if __name__ == '__main__':
    unittest.main()
