"""The importer's test for the Easy Chat words (0.22.0 TT-3): data/easy_chat.json (made by tools/import_easy_chat.py) against the
decompilation's own counts, and against every word the Trainer Tower's speeches use (data/trainer_tower.json).

usage: python -I tools/test_import_easy_chat.py   (needs data/easy_chat.json, data/trainer_tower.json and reference/pokefirered)
"""
import json
import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent / 'letsgo'))
import game_data  # noqa: E402
REF = ROOT / 'reference' / 'pokefirered'
ec = json.loads(Path(game_data.data_file('easy_chat.json', ROOT)).read_text(encoding='utf-8'))
tower = json.loads(Path(game_data.data_file('trainer_tower.json', ROOT)).read_text(encoding='utf-8'))


def speech_words():
    for floor in tower['floors'].values():
        for t in floor['trainers']:
            if t:
                for k in ('speech_before', 'speech_win', 'speech_lose', 'speech_after'):
                    yield t['name'], k, t[k]


NEEDS_REF = unittest.skipUnless(REF.is_dir(), 'no FireRed reference folder (reference/pokefirered) in this tree')

class EasyChat(unittest.TestCase):
    @NEEDS_REF
    def test_the_alphabetical_lists_are_read(self):
        # easy_chat_words_by_letter.h: 27 lists (others, then A to Z), the counts of its pointer table, a line for each word or each doubled species.
        by_letter = ec['by_letter']
        self.assertEqual(len(by_letter), 27)
        table = (REF / 'src/data/easy_chat/easy_chat_words_by_letter.h').read_text(encoding='utf-8')
        counts = [int(n) for n in re.findall(r'\.numWords = (\d+),', table[table.index('sEasyChatWordsByLetterPointers'):])]
        for lines, count in zip(by_letter, counts):
            self.assertEqual(sum(1 if len(line) == 1 else len(line) + 2 for line in lines), count)
        self.assertEqual(len(by_letter[0]), 10)  # the ten marks
        self.assertEqual(by_letter[0][0], [ec['values']['EC_WORD_EXCL']])
        self.assertTrue(all(isinstance(v, int) and 0 <= v < 0x10000 for letter in by_letter for line in letter for v in line))

    @NEEDS_REF
    def test_every_plain_word_is_read(self):
        ids = re.findall(r'#define\s+(EC_WORD_\w+)\s+\(EC_GROUP_\w+ << 9\)', (REF / 'include/constants/easy_chat.h').read_text(encoding='utf-8'))
        plain = [n for n in ids if n in ec['words']]
        self.assertEqual(len(plain), len(ids))
        self.assertGreater(len(ids), 1000)
        self.assertEqual(ec['words']['EC_WORD_GOTCHA'], 'GOTCHA')
        self.assertEqual(ec['words']['EC_WORD_POKEMON'], 'POKéMON')

    @NEEDS_REF
    def test_pokemon_and_move_words_use_the_games_names(self):
        self.assertEqual(ec['words']['EC_MOVE2(THIEF)'], 'THIEF')
        names = dict(re.findall(r'\[MOVE_(\w+)\]\s*=\s*_\("([^"]*)"\)', (REF / 'src/data/text/move_names.h').read_text(encoding='utf-8')))
        moves = {k: v for k, v in ec['words'].items() if k.startswith('EC_MOVE')}
        self.assertGreater(len(moves), 20)
        for k, v in moves.items():
            self.assertEqual(v, names[k[k.index('(') + 1:-1]], k)
        self.assertEqual(ec['unknown'], '???')

    def test_every_word_a_speech_uses_is_in_the_table_and_has_every_glyph(self):
        seen = 0
        for name, field, words in speech_words():
            self.assertEqual(len(words), 6, (name, field))
            for w in words:
                if w == 0xFFFF:
                    continue
                self.assertIn(w, ec['words'], (name, field))
                for c in ec['words'][w]:
                    self.assertIn(c, ec['widths'], (w, c))
                seen += 1
        self.assertGreater(seen, 1000)

    @NEEDS_REF
    def test_the_screens_groups_list_what_the_decompilation_counts(self):
        sizes = re.findall(r'\.numWords = (\d+),\s*\.numEnabledWords = (\d+)', (REF / 'src/data/easy_chat/easy_chat_groups.h').read_text(encoding='utf-8'))
        self.assertEqual(len(sizes), 22)
        for number, (words, enabled) in enumerate(sizes):
            if number == 0x14:  # TRENDY SAYING: nothing enabled, never offered
                self.assertNotIn(str(number), ec['groups'])
                continue
            listed = ec['groups'][str(number)]['words']
            # A plain group lists its enabled words; the Pokemon and move groups list every value of their arrays.
            self.assertEqual(len(listed), int(enabled) if number not in (0, 0x12, 0x13, 0x15) else int(words), number)
            self.assertEqual(len({w['value'] for w in listed}), len(listed), number)
            self.assertTrue(all(w['value'] >> 9 == number for w in listed), number)
        # TRAINER's first word on the screen is BAG (the struct's first entry shows word index 25, `.alphabeticalOrder`).
        self.assertEqual(ec['groups']['1']['words'][0]['text'], 'BAG')
        self.assertEqual(ec['groups']['1']['words'][0]['value'], ec['values']['EC_WORD_BAG'])

    def test_words_have_their_values(self):
        self.assertEqual(ec['values']['EC_WORD_I_AM'], (5 << 9) | 0x29)
        self.assertEqual(ec['values']['EC_WORD_MYSTERY'], (0xa << 9) | 0x3a)
        self.assertEqual(len(ec['values']), len(ec['words']) - len([k for k in ec['words'] if k.startswith('EC_MOVE') or k.startswith('EC_POKEMON')]))

    @NEEDS_REF
    def test_font_widths_are_firered_s(self):
        w = ec['widths']
        self.assertEqual((w[' '], w['A'], w['I'], w['é']), (6, 6, 6, 6))
        self.assertTrue(all(0 < v <= 12 for v in w.values()), w)
        # An independent read of the table: glyph id = the character's charmap byte.
        text_c = (REF / 'src/text.c').read_text(encoding='utf-8')
        table = [int(x) for x in re.findall(r'\d+', re.search(r'sFontNormalLatinGlyphWidths\[\] =\s*\{(.*?)\};', text_c, re.S).group(1))]
        self.assertEqual((w['.'], w["'"], w['!']), (table[0xAD], table[0xB4], table[0xAB]))



if __name__ == '__main__':
    unittest.main()
