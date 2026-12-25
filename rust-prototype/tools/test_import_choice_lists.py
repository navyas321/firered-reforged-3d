"""The importer's test for the script choice lists (LP-13 a): tools/choice_rows.py on made-up text and on FireRed's own rows
as the decompilation writes them, and the lists in data/core.json (made by tools/import_core.py) against the counts of LP-1:
65 multichoice sets, 210 rows in them and 7 ListMenu lists, every row split by LP-2 with no code left in it.

usage: python -I tools/test_import_choice_lists.py   (needs data/core.json and reference/pokefirered)
"""
import json
import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
sys.path.insert(0, str(ROOT / 'tools' / 'letsgo'))
import game_data  # noqa: E402
from choice_rows import active_lines, firered_deoxys_base, firered_text, split_row  # noqa: E402

REF = ROOT / 'reference' / 'pokefirered'


NEEDS_REF = unittest.skipUnless(REF.is_dir(), 'no FireRed reference folder (reference/pokefirered) in this tree')

class SplitRow(unittest.TestCase):
    def test_a_price_goes_to_the_right_text(self):
        self.assertEqual(split_row('BICYCLE{CLEAR_TO 0x49}{FONT_SMALL}¥1,000,000', 'x'), dict(left='BICYCLE', right='¥1,000,000'))

    def test_the_numbers_FireRed_pads_with_spaces_are_trimmed(self):
        self.assertEqual(split_row('ABRA{CLEAR_TO 0x55}{FONT_SMALL} 180 COINS', 'x'), dict(left='ABRA', right='180 COINS'))
        self.assertEqual(split_row('{FONT_SMALL} 50 COINS{CLEAR_TO 0x45}¥1,000', 'x'), dict(left='50 COINS', right='¥1,000'))

    def test_a_plain_row_and_an_empty_row(self):
        self.assertEqual(split_row('SINGLE BATTLE', 'x'), dict(left='SINGLE BATTLE', right=''))
        self.assertEqual(split_row('', 'x'), dict(left='', right=''))
        self.assertEqual(split_row('POKéMON JUMP', 'x')['left'], 'POKéMON JUMP')

    def test_any_other_code_stops_the_import(self):
        for bad in ['{PLAYER}', 'A{COLOR RED}B', 'A{CLEAR_TO 0x10}B{CLEAR_TO 0x20}C', 'A{STR_VAR_1}', 'A\\nB']:
            with self.assertRaises(AssertionError, msg=bad):
                split_row(bad, 'x')


class ActiveLines(unittest.TestCase):
    SOURCE = 'a\n#if defined(FIRERED)\nfr\n#elif defined(LEAFGREEN)\nlg\n#endif\nb\n#if REVISION >= 0xA\nnew\n#else\nold\n#endif\nz\n'

    def test_the_firered_build_keeps_its_own_lines(self):
        self.assertEqual(active_lines(self.SOURCE, {'FIRERED': 1, 'REVISION': 0}).split('\n'), ['a', 'fr', 'b', 'old', 'z'])

    def test_the_other_builds_keep_theirs(self):
        self.assertEqual(active_lines(self.SOURCE, {'LEAFGREEN': 1, 'REVISION': 0xA}).split('\n'), ['a', 'lg', 'b', 'new', 'z'])

    def test_a_condition_the_importer_does_not_know_stops_it(self):
        for bad in ['#if MODERN\nx\n#endif', '#ifdef FIRERED\nx\n#endif', '#if 1\nx\n#endif', '#define X 1', '#if defined(FIRERED)\nx']:
            with self.assertRaises(AssertionError, msg=bad):
                active_lines(bad, {'FIRERED': 1, 'REVISION': 0})


class FireRedText(unittest.TestCase):
    @NEEDS_REF
    def test_the_leafgreen_side_is_never_read(self):
        text = '#define LEVEL_UP_END 0xFFFF\nA\n#if defined(FIRERED)\nB\n#elif defined(LEAFGREEN)\nC\n#endif\nD\n'
        self.assertEqual(firered_text(text).split(), ['#define', 'LEVEL_UP_END', '0xFFFF', 'A', 'B', 'D'])
        # The pinned learnsets: Deoxys has one list, FireRed's (ZAP CANNON at 40), and Dugtrio one SCRATCH.
        raw = (ROOT / 'reference/pokefirered/src/data/pokemon/level_up_learnsets.h').read_text(encoding='utf-8')
        kept = firered_text(raw)
        self.assertEqual(kept.count('sDeoxysLevelUpLearnset[]'), 1)
        self.assertIn('LEVEL_UP_MOVE(40, MOVE_ZAP_CANNON)', kept)
        self.assertNotIn('MOVE_RECOVER', kept[kept.index('sDeoxysLevelUpLearnset[]'):])


class DeoxysStats(unittest.TestCase):
    @NEEDS_REF
    def test_the_attack_forme_of_a_firered_build(self):
        c = (ROOT / 'reference/pokefirered/src/pokemon.c').read_text(encoding='utf-8')
        self.assertEqual(firered_deoxys_base(c), dict(baseHP=50, baseAttack=180, baseDefense=20, baseSpeed=150, baseSpAttack=180, baseSpDefense=20))


class Imported(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.lists = json.loads(Path(game_data.data_file('core.json', ROOT)).read_text(encoding='utf-8'))['choice_lists']
        cls.sets = cls.lists['multichoice']
        cls.menus = cls.lists['list_menu']

    def test_the_counts_are_firereds(self):
        self.assertEqual(len(self.sets), 65)
        self.assertEqual(sum(len(s['rows']) for s in self.sets), 210)
        self.assertEqual(len(self.menus), 7)
        self.assertEqual([s['id'] for s in self.sets], list(range(65)))
        self.assertEqual([m['id'] for m in self.menus], list(range(7)))

    @NEEDS_REF
    def test_every_constant_has_its_list(self):
        text = (REF / 'include/constants/menu.h').read_text(encoding='utf-8')
        sets = {m[0]: int(m[1]) for m in re.findall(r'#define\s+(MULTICHOICE_\w+)\s+(\d+)', text)}
        menus = {m[0]: int(m[1]) for m in re.findall(r'#define\s+(LISTMENU_\w+)\s+(\d+)', text)}
        self.assertEqual({v for k, v in sets.items() if k != 'MULTICHOICE_NONE'}, {s['id'] for s in self.sets})
        self.assertEqual(set(menus.values()), {m['id'] for m in self.menus})
        for s in self.sets:
            self.assertEqual(sets['MULTICHOICE_' + s['name']], s['id'])
        for m in self.menus:
            self.assertEqual(menus['LISTMENU_' + m['name']], m['id'])

    def test_no_row_has_a_code_or_an_untrimmed_text(self):
        for rows in [s['rows'] for s in self.sets] + [m['rows'] for m in self.menus]:
            for row in rows:
                for part in (row['left'], row['right']):
                    self.assertTrue('{' not in part and '}' not in part and part == part.strip(), row)

    def test_firereds_rows_as_the_build_shows_them(self):
        rows = lambda i: [(r['left'], r['right']) for r in self.sets[i]['rows']]
        self.assertEqual(rows(0), [('YES', ''), ('NO', '')])
        self.assertEqual(rows(15), [('SLP', ''), ('PSN', ''), ('PAR', ''), ('BRN', ''), ('FRZ', ''), ('EXIT', '')])
        self.assertEqual(rows(13), [('BICYCLE', '¥1,000,000'), ('NO THANKS', '')])
        # The prizes of the FireRed build only (LEAFGREEN's PINSIR is not in it), the cable first as revision 0 builds it.
        self.assertEqual([r[0] for r in rows(14)], ['ABRA', 'CLEFAIRY', 'DRATINI', 'SCYTHER', 'PORYGON', 'NO THANKS'])
        self.assertEqual([r[1] for r in rows(14)][:5], ['180 COINS', '500 COINS', '2,800 COINS', '5,500 COINS', '9,999 COINS'])
        self.assertEqual([r[0] for r in rows(40)], ['Game Link cable', 'Wireless', 'EXIT'])
        self.assertEqual(rows(27), [('50 COINS', '¥1,000'), ('500 COINS', '¥10,000'), ('EXIT', '')])
        self.assertEqual(rows(49)[0], ('POKéMON JUMP', ''))
        self.assertEqual(rows(10), rows(11))
        self.assertEqual(rows(10), rows(12))
        self.assertEqual(rows(10), [('EXIT', '')])

    def test_the_list_menus(self):
        by = {m['name']: m for m in self.menus}
        badges = by['BADGES']
        self.assertEqual((badges['shown'], badges['total'], badges['left'], badges['top'], badges['stays_open']), (4, 9, 1, 1, True))
        self.assertEqual([r['left'] for r in badges['rows']][:2] + [badges['rows'][-1]['left']], ['BOULDERBADGE', 'CASCADEBADGE', 'EXIT'])
        powder = by['BERRY_POWDER']
        self.assertEqual((powder['shown'], powder['total'], powder['left'], powder['stays_open']), (7, 12, 16, False))
        self.assertEqual((powder['rows'][0]['left'], powder['rows'][0]['right']), ('ENERGYPOWDER', '50'))
        self.assertEqual((powder['rows'][10]['left'], powder['rows'][10]['right']), ('PP UP', '3,000'))
        self.assertEqual({n: (m['shown'], m['total'], m['stays_open']) for n, m in by.items()}, {
            'BADGES': (4, 9, True), 'SILPHCO_FLOORS': (7, 12, False), 'ROCKET_HIDEOUT_FLOORS': (4, 4, False),
            'DEPT_STORE_FLOORS': (4, 6, False), 'WIRELESS_LECTURE_HEADERS': (4, 4, True), 'BERRY_POWDER': (7, 12, False),
            'TRAINER_TOWER_FLOORS': (3, 3, False)})
        for m in self.menus:
            self.assertEqual(len(m['rows']), m['total'])


if __name__ == '__main__':
    unittest.main()
