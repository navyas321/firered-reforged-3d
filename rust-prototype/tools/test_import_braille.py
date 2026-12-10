"""Tests for tools/import_braille.py (needs the pinned reference checkout and data/braille.json made by it)."""
import json
import unittest
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent / 'letsgo'))
import game_data  # noqa: E402
DATA = json.loads(Path(game_data.data_file('braille.json', ROOT)).read_text(encoding='utf-8'))


class BrailleFont(unittest.TestCase):
    def test_every_cell_has_a_16_by_16_glyph(self):
        self.assertEqual(len(DATA['glyphs']), 64)
        for glyph in DATA['glyphs']:
            self.assertEqual([len(r) for r in glyph], [16] * 16)

    def test_the_letter_a_is_one_dark_dot(self):
        # BRAILLE_CHAR_A is 0x01: dot 1 only. The picture draws the 3 by 3 block of that dot as the text (1) and the other places as shadow (2).
        a = DATA['glyphs'][0x01]
        self.assertEqual(a[0][:3], '111')
        self.assertNotIn('1', ''.join(a[3:]))
        self.assertEqual(a[12][:3], '222')

    def test_the_cursor_is_the_standard_menu_red_arrow(self):
        self.assertEqual(DATA['cursor_colors']['4'], [230, 8, 8])
        self.assertEqual(DATA['cursor_bob'], [0, 1, 2, 1])
        self.assertEqual(DATA['cursor_frames'], 9)


if __name__ == '__main__':
    unittest.main()
