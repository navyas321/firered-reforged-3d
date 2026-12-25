"""The importer's test for the Trainer Tower's sets (0.22.0 TT-2): the C reader on made-up text, and data/trainer_tower.json (made
by tools/import_trainer_tower.py from src/trainer_tower_sets.c) against the facts F-56, F-58, F-63 and the decompilation's own counts.

usage: python -I tools/test_import_trainer_tower.py   (needs data/trainer_tower.json, data/core.json and reference/pokefirered)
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
from c_init import Parser, tokens  # noqa: E402

REF = ROOT / 'reference' / 'pokefirered'


def parse(text):
    return Parser(tokens(text)).braces()


NEEDS_REF = unittest.skipUnless(REF.is_dir(), 'no FireRed reference folder (reference/pokefirered) in this tree')

class CReader(unittest.TestCase):
    def test_designated_fields_numbers_and_strings(self):
        got = parse('{ .id = 1, .name = _("COLE"), .otId = 0 | (4096 << 16), .moves = {MOVE_A, MOVE_B}, .x = 0xFFFF } // c')
        self.assertEqual(got, dict(id=1, name='COLE', otId=4096 << 16, moves=['MOVE_A', 'MOVE_B'], x=0xFFFF))

    def test_a_field_written_twice_takes_the_last(self):
        self.assertEqual(parse('{ .a = 1, .a = 2 }'), dict(a=2))

    def test_comments_macros_and_the_dummy_slot(self):
        got = parse('{ /* x */ .w = {EC_MOVE2(THIEF), EC_WORD_EXCL}, .t = {DUMMY_TOWER_TEAM(10)} }')
        self.assertEqual(got, dict(w=['EC_MOVE2(THIEF)', 'EC_WORD_EXCL'], t=[dict(dummy_iv=10)]))

    def test_text_it_cannot_read_stops_the_import(self):
        with self.assertRaises(AssertionError):
            tokens('{ .a = 1 @ }')


class Sets(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.d = json.loads(Path(game_data.data_file('trainer_tower.json', ROOT)).read_text(encoding='utf-8'))
        cls.ids = json.loads(Path(game_data.data_file('core.json', ROOT)).read_text(encoding='utf-8'))['ids']

    @NEEDS_REF
    def test_the_counts_are_the_sources(self):
        src = (REF / 'src/trainer_tower_sets.c').read_text(encoding='utf-8')
        d = self.d
        self.assertEqual(len(d['floors']), len(re.findall(r'^static const struct TrainerTowerFloor ', src, re.M)))
        named = [t for f in d['floors'].values() for t in f['trainers'] if t]
        self.assertEqual((len(d['floors']), len(named), sum(len(t['mons']) for t in named)), (32, 60, 360))
        self.assertEqual(sum(len(t['mons']) for t in named), len(re.findall(r'\.species = SPECIES_', src)))
        self.assertEqual(sum(1 for f in d['floors'].values() for t in f['trainers'] if t is None), len(re.findall(r'DUMMY_TOWER_TEAM\(\d+\)', src)))
        self.assertEqual((d['num_floors'], d['set_id'], d['trainers_per_floor'], d['max_time']), (8, 1, 3, 215999))

    def test_four_sets_of_eight_and_mixed_reuses_four_floors(self):
        sets = self.d['sets']
        self.assertEqual([len(s) for s in sets], [8, 8, 8, 8])
        self.assertEqual(sets[3], ['Mixed_1', 'Mixed_2', 'Mixed_3', 'Double_8', 'Mixed_5', 'Knockout_8', 'Double_3', 'Knockout_2'])
        self.assertEqual(len({n for s in sets for n in s}), 28)
        for n in sets[0] + sets[1] + sets[2]:
            self.assertEqual(self.d['floors'][n]['challenge_type'], ['Single', 'Double', 'Knockout'].index(n.split('_')[0]), n)

    def test_a_mixed_floor_says_how_it_is_fought(self):
        types = [self.d['floors'][n]['challenge_type'] for n in self.d['sets'][3]]
        self.assertEqual(types[3], 1)   # Double_8
        self.assertEqual(types[5], 2)   # Knockout_8
        self.assertTrue(set(types) <= {0, 1, 2} and len(set(types)) == 3, types)

    def test_every_floor_matches_its_kind(self):
        for name, f in self.d['floors'].items():
            n_trainers = sum(1 for t in f['trainers'] if t)
            want = {0: 1, 1: 2, 2: 3}[f['challenge_type']]
            if '_Unused' in name:
                continue
            self.assertEqual(n_trainers, want, name)

    def test_the_four_prizes_are_FireRed_s(self):
        d = self.d
        first = [d['floors'][s[0]]['prize'] for s in d['sets']]
        self.assertEqual([d['prizes']['items'][p] for p in first], ['ITEM_UP_GRADE', 'ITEM_DRAGON_SCALE', 'ITEM_METAL_COAT', 'ITEM_KINGS_ROCK'])
        self.assertEqual(len(d['prizes']['items']), 15)

    def test_the_pick_tables_are_the_sources(self):
        p = self.d['picks']
        self.assertEqual(p['single'][0], [0, 2])
        self.assertEqual(p['double'][7], [1, 5])
        self.assertEqual(p['knockout'][2], [2, 3, 1])
        self.assertEqual((len(p['single']), len(p['double']), len(p['knockout'])), (8, 8, 8))

    def test_every_pokemon_is_whole_and_its_names_are_in_the_core(self):
        for name, f in self.d['floors'].items():
            for t in f['trainers']:
                if not t:
                    continue
                self.assertTrue(t['name'] and len(t['name']) <= 10, name)
                for m in t['mons']:
                    self.assertEqual((len(m['moves']), len(m['evs']), len(m['ivs'])), (4, 6, 6))
                    self.assertLessEqual(sum(m['evs']), 510, (name, t['name'], m['species']))
                    self.assertTrue(all(0 <= e <= 255 for e in m['evs']) and all(0 <= i <= 31 for i in m['ivs']))
                    self.assertIn(m['ability_num'], (0, 1))
                    for key in [m['species'], m['held_item']] + m['moves']:
                        self.assertIn(key, self.ids, key)

    def test_the_speeches_are_six_words_each(self):
        for f in self.d['floors'].values():
            for t in f['trainers']:
                if t:
                    for k in ('speech_before', 'speech_win', 'speech_lose', 'speech_after'):
                        self.assertEqual(len(t[k]), 6, t['name'])

    def test_every_trainer_has_a_sprite_a_gender_and_a_model(self):
        looks = self.d['looks']
        pics = json.loads((ROOT / 'people-models.json').read_text(encoding='utf-8'))['pics']
        self.assertEqual(len(looks), 150)
        for name, f in self.d['floors'].items():
            if '_Unused' in name:
                continue
            named = [t for t in f['trainers'] if t]
            for t in named:
                look = looks[t['facility_class']]
                self.assertIn(look['model_pic'], pics, t['facility_class'])
                self.assertEqual(look['model_pic'], look['pic'])
            first = looks[named[0]['facility_class']]
            if f['challenge_type'] == 1:
                self.assertIsNotNone(first['double'], name)
            else:
                for t in named:
                    self.assertIsNotNone(looks[t['facility_class']]['single'], (name, t['facility_class']))

    def test_a_ruby_sapphire_class_takes_its_firered_class_s_model(self):
        looks = self.d['looks']
        rs = looks['FACILITY_CLASS_RS_AROMA_LADY']
        self.assertEqual((rs['pic'], rs['model_pic'], rs['trainer_class']), ('TRAINER_PIC_RS_AROMA_LADY', 'TRAINER_PIC_AROMA_LADY', 'TRAINER_CLASS_RS_AROMA_LADY'))
        self.assertEqual(looks['FACILITY_CLASS_HIKER']['single'], dict(obj_gfx='OBJ_EVENT_GFX_HIKER', gender=0))
        self.assertEqual(looks['FACILITY_CLASS_COOL_COUPLE']['double'], dict(obj_gfx=['OBJ_EVENT_GFX_COOLTRAINER_M', 'OBJ_EVENT_GFX_COOLTRAINER_F'], gender=[0, 1]))

    def test_encounter_music_is_one_of_the_three_songs(self):
        songs = {look['music'] for look in self.d['looks'].values()}
        self.assertEqual(songs, {'MUS_ENCOUNTER_BOY', 'MUS_ENCOUNTER_GIRL', 'MUS_ENCOUNTER_ROCKET'})

    def test_every_number_is_a_number(self):
        """The floors write MAX_TRAINER_TOWER_FLOORS as their floorIdx: a name left unread would not load as a number."""
        for name, f in self.d['floors'].items():
            for k in ('id', 'floor_idx', 'challenge_type', 'prize'):
                self.assertIsInstance(f[k], int, (name, k))
            self.assertEqual(f['floor_idx'], 8, name)
            for t in f['trainers']:
                for m in (t['mons'] if t else []):
                    for k in ('ability_num', 'personality', 'ot_id', 'friendship'):
                        self.assertIsInstance(m[k], int, (name, k))


if __name__ == '__main__':
    unittest.main()
