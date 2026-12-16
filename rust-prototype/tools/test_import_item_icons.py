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
