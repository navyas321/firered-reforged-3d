"""Tests for gen_move_looks.py (0.11.0 ML-3): the one rule that gives every move a recipe, on twenty well-known moves written
in Pokemon Showdown's own row layout, and (when the pinned checkout and data/modern.json are on this PC) on every shipped
move. Run from rust-prototype: python -I tools/test_gen_move_looks.py"""
import itertools
import json
import os
import pathlib
import sys
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE / 'letsgo'))
import game_data  # noqa: E402
import gen_move_looks as g


def row(category, power, mtype, target, flags='', extra=''):
    return (f'\t\tnum: 1,\n\t\tbasePower: {power},\n\t\tcategory: "{category}",\n\t\tflags: {{ {flags} }},\n{extra}'
            f'\t\ttarget: "{target}",\n\t\ttype: "{mtype}",\n')


BOOST = lambda s: f'\t\tboosts: {{\n\t\t\t{s},\n\t\t}},\n'

# (move, its row, the recipe it must get): the moves a player knows, one or two for every rule.
KNOWN = [
    ('TACKLE', row('Physical', 40, 'Normal', 'normal', 'contact: 1, protect: 1'), 'strike'),
    ('BITE', row('Physical', 60, 'Dark', 'normal', 'bite: 1, contact: 1'), 'bite'),
    ('CUT', row('Physical', 50, 'Normal', 'normal', 'contact: 1, slicing: 1'), 'slice'),
    ('MEGA PUNCH', row('Physical', 80, 'Normal', 'normal', 'contact: 1, punch: 1'), 'punch'),
    ('DOUBLE KICK', row('Physical', 30, 'Fighting', 'normal', 'contact: 1'), 'kick'),
    ('EMBER', row('Special', 40, 'Fire', 'normal', 'protect: 1'), 'stream'),
    ('WATER GUN', row('Special', 40, 'Water', 'normal', 'protect: 1'), 'stream'),
    ('FLAMETHROWER', row('Special', 90, 'Fire', 'normal'), 'stream'),
    ('SHADOW BALL', row('Special', 80, 'Ghost', 'normal', 'bullet: 1'), 'projectile'),
    ('HYPER BEAM', row('Special', 150, 'Normal', 'normal', 'recharge: 1'), 'beam'),
    ('CONFUSION', row('Special', 50, 'Psychic', 'normal'), 'burst'),
    ('THUNDERBOLT', row('Special', 90, 'Electric', 'normal'), 'bolt'),
    ('ROCK THROW', row('Physical', 50, 'Rock', 'normal', 'protect: 1'), 'fall'),
    ('BONEMERANG', row('Physical', 50, 'Ground', 'normal'), 'rise'),
    ('EARTHQUAKE', row('Physical', 100, 'Ground', 'allAdjacent'), 'wave'),
    ('EXPLOSION', row('Physical', 250, 'Normal', 'allAdjacent', '', '\t\tselfdestruct: "always",\n'), 'blast'),
    ('HYPER VOICE', row('Special', 90, 'Normal', 'allAdjacentFoes', 'sound: 1'), 'sound'),
    ('GROWL', row('Status', 0, 'Normal', 'allAdjacentFoes', 'sound: 1', BOOST('atk: -1')), 'sound'),
    ('MEGA DRAIN', row('Special', 40, 'Grass', 'normal', 'heal: 1', '\t\tdrain: [1, 2],\n'), 'drain'),
    ('WRAP', row('Physical', 15, 'Normal', 'normal', 'contact: 1', "\t\tvolatileStatus: 'partiallytrapped',\n"), 'bind'),
    ('HARDEN', row('Status', 0, 'Normal', 'self', 'snatch: 1', BOOST('def: 1')), 'aura'),
    ('RECOVER', row('Status', 0, 'Normal', 'self', 'heal: 1'), 'heal'),
    ('PROTECT', row('Status', 0, 'Normal', 'self', '', "\t\tvolatileStatus: 'protect',\n"), 'protect'),
    ('REFLECT', row('Status', 0, 'Psychic', 'allySide', '', "\t\tsideCondition: 'reflect',\n"), 'screen'),
    ('SPIKES', row('Status', 0, 'Ground', 'foeSide', '', "\t\tsideCondition: 'spikes',\n"), 'hazard'),
    ('RAIN DANCE', row('Status', 0, 'Water', 'all', '', "\t\tweather: 'RainDance',\n"), 'weather'),
    ('SWORDS DANCE', row('Status', 0, 'Normal', 'self', 'dance: 1', BOOST('atk: 2')), 'stat_up'),
    ('LEER', row('Status', 0, 'Normal', 'allAdjacentFoes', 'protect: 1', BOOST('def: -1')), 'stat_down'),
    ('SLEEP POWDER', row('Status', 0, 'Grass', 'normal', 'powder: 1', "\t\tstatus: 'slp',\n"), 'cloud'),
    ('SMOKESCREEN', row('Status', 0, 'Normal', 'normal', 'protect: 1', BOOST('accuracy: -1')), 'cloud'),
]


def facts(name, text):
    return g.facts_of(name, int(g.im.field(text, 'basePower')), g.word(text, 'category'), g.word(text, 'type').upper(), text)


class Sorting(unittest.TestCase):
    def test_twenty_known_moves_get_the_recipe_a_player_expects(self):
        wrong = [(n, g.recipe_of(facts(n, t))[0], want) for n, t, want in KNOWN if g.recipe_of(facts(n, t))[0] != want]
        self.assertEqual(wrong, [])
        self.assertGreaterEqual(len(KNOWN), 20)

    def test_the_known_moves_cover_all_eight_recipes(self):
        self.assertEqual(sorted({w for *_, w in KNOWN}), sorted(g.RECIPES))

    def test_every_combination_of_a_moves_facts_gets_exactly_one_recipe_of_the_eight(self):
        for category, target, flag, boosts, status, selfdestruct, contact, power, mtype in itertools.product(
            ['Physical', 'Special', 'Status'],
            ['normal', 'self', 'allAdjacent', 'allAdjacentFoes', 'foeSide', 'allySide', 'all', 'any', 'adjacentAllyOrSelf', 'randomNormal'],
            [set(), {'sound'}, {'bullet'}, {'recharge'}, {'pulse'}, {'charge'}, {'bite'}, {'punch'}, {'slicing'}, {'heal'}],
            [{}, {'atk': 1}, {'def': 2}, {'atk': -1}, {'accuracy': -1}],
            [None, 'slp'], [False, True], [False, True], [0, 60, 100], ['FIRE', 'PSYCHIC', 'FIGHTING', 'ELECTRIC', 'ROCK', 'GROUND'],
        ):
            m = {'category': category, 'power': power, 'type': mtype, 'target': target, 'flags': flag, 'boosts': boosts,
                 'status': status, 'volatile': None, 'weather': None, 'side_condition': None, 'pseudo_weather': None,
                 'terrain': None, 'priority': 0, 'selfdestruct': selfdestruct, 'contact': contact, 'multihit': False, 'drain': False}
            recipe, why = g.recipe_of(m)
            self.assertIn(recipe, g.RECIPES, m)
            self.assertTrue(why)
            r = g.row_of(m)
            self.assertTrue(0 < r['hit'] <= r['length'] <= g.MAX_FRAMES, m)

    def test_the_users_body_moves_by_the_move_s_data(self):
        body = {n: g.row_of(facts(n, t))['body'] for n, t, _ in KNOWN}
        self.assertEqual((body['TACKLE'], body['ROCK THROW'], body['EMBER'], body['HARDEN']), ('lunge', 'step', 'spot', 'spot'))
        # A move that hits from the user's own place stays on its spot, whatever its category.
        self.assertEqual((body['EARTHQUAKE'], body['EXPLOSION']), ('spot', 'spot'))
        fly = row('Physical', 90, 'Flying', 'any', 'contact: 1, charge: 1')
        self.assertTrue(g.row_of(facts('FLY', fly))['two_turn'])

    def test_size_follows_power_and_a_status_move_is_small(self):
        self.assertEqual([g.size_of('Special', p) for p in (40, 59, 60, 99, 100, 150)], ['small', 'small', 'medium', 'medium', 'large', 'large'])
        self.assertEqual(g.size_of('Status', 0), 'small')


class Shipped(unittest.TestCase):
    def setUp(self):
        have = pathlib.Path(game_data.data_file('modern.json', HERE.parent)).exists() and (HERE.parent / 'reference/pokemon-showdown/data/moves.ts').exists()
        if not have:
            # CI has both (the workflow imports them first): there a missing file is a failure, not a skipped test.
            if os.environ.get('CI'):
                self.fail('CI is set but data/modern.json or the pinned simulator checkout is missing')
            self.skipTest('needs the imported data and the pinned simulator checkout')

    def test_every_shipped_move_has_exactly_one_row_and_the_checked_in_file_is_the_generator_s_output(self):
        modern = json.loads(pathlib.Path(game_data.data_file('modern.json', HERE.parent)).read_text(encoding='utf-8'))
        rows = g.im.rows((HERE.parent / 'reference/pokemon-showdown/data/moves.ts').read_text(encoding='utf-8'))
        tasks = json.loads((HERE.parent / 'data/move-screen-tasks.json').read_text(encoding='utf-8'))
        import gen_move_o1
        doc = g.build(modern, rows, tasks, gen_move_o1.load_files(HERE.parent))
        want = set(modern['moves']) | set(modern['added_moves'])
        self.assertEqual(set(doc['moves']), want)
        self.assertEqual(len(want), 536)
        checked = json.loads((HERE.parent / 'move-looks.json').read_text(encoding='utf-8'))
        self.assertEqual(checked, doc, 'move-looks.json is not what tools/gen_move_looks.py writes: run it again')
        o1 = json.loads((HERE.parent / 'move-o1.json').read_text(encoding='utf-8'))
        self.assertEqual(o1, json.loads(json.dumps(gen_move_o1.table_doc(gen_move_o1.LAST_TABLE))), 'move-o1.json is not what the generator writes')
        big = json.loads((HERE.parent / 'move-big.json').read_text(encoding='utf-8'))
        self.assertEqual(big, json.loads(json.dumps(gen_move_o1.LAST_BIG)), 'move-big.json is not what the generator writes')



class OwnMotion(unittest.TestCase):
    def test_a_move_whose_script_moves_the_user_has_that_motion_and_not_the_recipes(self):
        tasks = {'moves': {
            'MOVE_A': {'turns': [{'tasks': [{'kind': 'body_move', 'who': 'attacker', 'how': 'slide_to_offset'}]}]},
            'MOVE_B': {'turns': [{'tasks': [{'kind': 'body_move', 'who': 'target', 'how': 'slide_to_offset'}]}]},
            'MOVE_C': {'turns': [{'tasks': [{'kind': 'body_move', 'who': 'attacker', 'how': 'deep_inhale'}]}]}}}
        self.assertEqual(g.own_motion_moves(tasks), {'MOVE_A'})

if __name__ == '__main__':
    unittest.main()
