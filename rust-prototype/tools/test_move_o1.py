"""Tests for step O1 of the move overhaul (design MOVES-animation-overhaul.md): the parts table (MO-2), the 18 type languages (MO-10
to MO-13), the five steps of strength (MO-14 to MO-17), the ceilings (MO-32) and the NO-TWINS check over the move table (MO-4).
Tests that read FireRed's scripts skip when reference/pokefirered is not on this PC; under CI (CI is set) a missing one fails.
Run from rust-prototype: python -I tools/test_move_o1.py"""
import json
import os
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
import build_move_parts as bp
import gen_move_looks as g
import gen_move_o1 as o1
import move_facts as mf
import move_recount as rc

DECOMP = ROOT / 'reference' / 'pokefirered'


def load(name):
    return json.loads((ROOT / name).read_text(encoding='utf-8'))


def need_decomp(test):
    if not (DECOMP / 'data' / 'battle_anim_scripts.s').exists() or not (ROOT / 'data' / 'modern.json').exists():
        if os.environ.get('CI'):
            test.fail('CI is set but reference/pokefirered or data/modern.json is missing')
        test.skipTest('FireRed\'s scripts are not on this PC')


class Languages(unittest.TestCase):
    def setUp(self):
        self.lang = load('move-languages.json')['types']

    def test_eighteen_types_each_with_two_colours(self):
        self.assertEqual(set(self.lang), set(g.TYPE_COLOURS))
        self.assertEqual(len(self.lang), 18)
        for t, row in self.lang.items():
            self.assertEqual(row['own'], list(g.TYPE_COLOURS[t]), t)
            self.assertEqual(len(row['accent']), 3, t)
            self.assertNotEqual(row['own'], row['accent'], t)
            self.assertTrue(row['signature'], f'{t} has no signature parts')

    def test_only_dark_and_ghost_blend_dark(self):
        dark = {t for t, r in self.lang.items() if r['blend'] == 'dark'}
        self.assertEqual(dark, {'DARK', 'GHOST'})

    def test_no_two_types_share_a_language(self):
        keys = {json.dumps([r['picture'], r['aim'], r['path'], r['tempo'], r['accent'], r['own']]) for r in self.lang.values()}
        self.assertEqual(len(keys), 18)

    def test_signature_parts_stay_under_the_ceilings(self):
        for t, r in self.lang.items():
            self.assertLessEqual(len(r['signature']), 16, t)
            for p in r['signature']:
                self.assertLessEqual(p.get('count', 0), 40, t)


class Steps(unittest.TestCase):
    def setUp(self):
        self.steps = load('move-steps.json')

    def test_five_steps_grow(self):
        rows = self.steps['steps']
        self.assertEqual([r['step'] for r in rows], [1, 2, 3, 4, 5])
        scales = [r['scale'] for r in rows]
        self.assertEqual(scales, sorted(scales))
        self.assertEqual(len(set(scales)), 5)
        for a, b in zip(rows, rows[1:]):
            self.assertLessEqual(a['windup'], b['windup'])
            self.assertLessEqual(a['aftermath'], b['aftermath'])
        self.assertTrue(rows[4].get('big'))

    def test_edges(self):
        s = lambda mid, p, c='Physical': o1.step_of(mid, p, c, self.steps)
        for power, step in [(0, 1), (40, 1), (41, 2), (70, 2), (71, 3), (99, 3), (100, 4), (119, 4), (120, 5), (250, 5)]:
            self.assertEqual(s('MOVE_X', power), step, power)
        self.assertEqual(s('MOVE_X', 0, 'Status'), 1)
        self.assertEqual(s('MOVE_FISSURE', 0), 5)
        for mid in o1.SIGNATURE_MOVES:
            self.assertEqual(s(mid, 20), 5, mid)


class PartsTable(unittest.TestCase):
    def test_file_is_what_the_builder_makes(self):
        need_decomp(self)
        names = {t for m in mf.facts(DECOMP).values() for t in m['all_templates']}
        self.assertEqual(load('move-parts.json')['templates'], json.loads(json.dumps(bp.build(names))))
        self.assertEqual(load('move-parts.json')['forms'], bp.FORMS)

    def test_every_template_has_a_row_and_a_known_form(self):
        need_decomp(self)
        table = load('move-parts.json')
        for mid, m in mf.facts(DECOMP).items():
            for t in m['all_templates']:
                self.assertIn(t, table['templates'], f'{mid}: {t}')
        for t, row in table['templates'].items():
            self.assertIn(row['form'], table['forms'], t)
            self.assertIn(row['kind'], ('mesh', 'emitter', 'stage', 'body'), t)
            if row['kind'] == 'emitter':
                self.assertLessEqual(row.get('count', 1), 40, t)


class Recount(unittest.TestCase):
    def test_numbers_and_file(self):
        need_decomp(self)
        facts = mf.facts(DECOMP)
        self.assertEqual(len(facts), 354)
        ours = mf.recount(facts)
        self.assertEqual(load('move-recount.json')['1b'], {k: {'recount': v, 'design_page': mf.DESIGN[k]} for k, v in ours.items()})
        modern = load('data/modern.json')
        self.assertEqual(load('move-recount.json')['1a'], rc.section_1a(load('move-looks.json'), modern['moves']))


class NoTwins(unittest.TestCase):
    def test_table_has_354_moves_and_no_two_look_alike(self):
        doc = load('move-o1.json')
        rows = doc['moves']
        self.assertEqual(len(rows), 354)
        sigs = [r['signature'] for r in rows.values()]
        self.assertEqual(len(set(sigs)), 354, 'two moves share a signature (MO-4)')
        for mid, r in rows.items():
            self.assertGreater(r['settled_at'], 0, mid)
            self.assertIn(r['step'], (1, 2, 3, 4, 5), mid)
            self.assertLessEqual(len(set(r['forms'])), 16, f'{mid}: more than 16 kinds of part (MO-32)')

    def test_most_moves_are_told_apart_by_what_they_show_first(self):
        # the ladder's first rung (type, step, forms) already separates most moves; the later rungs are the tiebreak
        rows = load('move-o1.json')['moves']
        first = sum(1 for r in rows.values() if r['settled_at'] == 1)
        self.assertGreaterEqual(first, 250)

    def test_file_is_what_the_generator_makes(self):
        need_decomp(self)
        doc = o1.build(DECOMP, *o1.load(ROOT))
        self.assertEqual(load('move-o1.json'), json.loads(json.dumps(doc)))

    def test_the_weak_to_strong_sheet_has_its_moves(self):
        rows = load('move-o1.json')['moves']
        for t in ('FIRE', 'WATER', 'ELECTRIC', 'GRASS', 'PSYCHIC', 'FIGHTING'):
            for step in (1, 3, 5):
                self.assertTrue([m for m, r in rows.items() if r['type'] == t and r['step'] == step], f'{t} step {step}')

    def test_steps_follow_power(self):
        rows = load('move-o1.json')['moves']
        self.assertEqual(rows['MOVE_HYPER_BEAM']['step'], 5)
        self.assertEqual(rows['MOVE_TACKLE']['step'], 1)
        self.assertEqual(rows['MOVE_SURF']['step'], 3)
        self.assertEqual(rows['MOVE_FISSURE']['step'], 5)


if __name__ == '__main__':
    unittest.main()
