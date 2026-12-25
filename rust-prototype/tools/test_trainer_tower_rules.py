"""Python checks for the Trainer Tower's rules (0.22.0 TT-4 to TT-8) that need no compiler: the numbers src/trainer_tower.rs writes by
hand are FireRed's (include/constants/trainer_tower.h, pokemon.h, src/trainer_tower.c), the layouts the floors swap to are layouts the
game has, every special the Tower's scripts call is one `call` answers, and the Rust tests the PC run must pass are all written.

usage: python -I tools/test_trainer_tower_rules.py   (needs data/trainer_tower.json, data/field.json and reference/pokefirered)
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
if not (ROOT / 'reference' / 'pokefirered').is_dir():
    WHY = 'no FireRed reference folder (reference/pokefirered) in this tree'
    if __name__ == '__main__':
        print('SKIP ' + WHY)
        raise SystemExit(0)
    import pytest
    pytest.skip(WHY, allow_module_level=True)
rust = (ROOT / 'src/trainer_tower.rs').read_text(encoding='utf-8')
consts_h = (REF / 'include/constants/trainer_tower.h').read_text(encoding='utf-8')
tower_c = (REF / 'src/trainer_tower.c').read_text(encoding='utf-8')
d = json.loads(Path(game_data.data_file('trainer_tower.json', ROOT)).read_text(encoding='utf-8'))


def rust_consts(text):
    return {n: int(v.replace('_', '')) for n, v in re.findall(r'pub const (\w+): \w+ = ([\d_]+);', text)}


class Numbers(unittest.TestCase):
    def test_the_function_numbers_are_firered_s(self):
        mod = re.search(r'pub mod func \{(.*?)\n\}', rust, re.S).group(1)
        ours = rust_consts(mod)
        theirs = {n.removeprefix('TRAINER_TOWER_FUNC_'): int(v) for n, v in re.findall(r'#define\s+(TRAINER_TOWER_FUNC_\w+)\s+(\d+)', consts_h)}
        self.assertEqual(ours, theirs)
        self.assertEqual(len(theirs), 21)

    def test_the_limits_and_answers_are_firered_s(self):
        ours = rust_consts(rust)
        self.assertEqual(ours['MAX_TIME'], int(re.search(r'TRAINER_TOWER_MAX_TIME\s+(\d+)', consts_h).group(1)))
        self.assertEqual(ours['MODES'], 4)
        pokemon_h = (REF / 'include/constants/pokemon.h').read_text(encoding='utf-8')
        self.assertEqual(ours['TWO_USABLE'], int(re.search(r'PLAYER_HAS_TWO_USABLE_MONS\s+(\d+)', pokemon_h).group(1)))
        self.assertEqual(ours['ONE_MON'], int(re.search(r'PLAYER_HAS_ONE_MON\s+(\d+)', pokemon_h).group(1)))
        self.assertEqual(ours['ONE_USABLE'], int(re.search(r'PLAYER_HAS_ONE_USABLE_MON\s+(\d+)', pokemon_h).group(1)))
        self.assertEqual(ours['STATUS_LOST'], int(re.search(r'CHALLENGE_STATUS_LOST\s+(\d+)', consts_h).group(1)))
        self.assertEqual(ours['STATUS_NORMAL'], int(re.search(r'CHALLENGE_STATUS_NORMAL\s+(\d+)', consts_h).group(1)))

    def test_the_clock_is_60_frames_a_second_and_the_board_text_is_firered_s(self):
        self.assertIn('FRAMES_PER_SECOND: f64 = 60.0', rust)
        self.assertIn('* 168 / 100', rust)
        self.assertIn('PRINT_TOWER_TIME', (REF / 'src/trainer_tower.c').read_text(encoding='utf-8'))
        battle_message = (REF / 'src/battle_message.c').read_text(encoding='utf-8')
        self.assertIn('{STR_VAR_1}MIN. {STR_VAR_2}.{STR_VAR_3}SEC.', battle_message)
        self.assertIn('{m:>2}MIN. {s:>2}.{c:02}SEC.', rust)


class Layouts(unittest.TestCase):
    def test_every_floor_layout_is_a_layout_the_game_has(self):
        layouts = json.loads((REF / 'data/layouts/layouts.json').read_text(encoding='utf-8'))['layouts']
        have = {l['id'] for l in layouts if l and 'id' in l}
        names = [n for row in d['floor_layouts'] for n in row] + list(d['layouts'].values())
        self.assertEqual(len(d['floor_layouts']), 8)
        self.assertEqual(len(names), 24 + 3)
        for n in names:
            self.assertIn(n, have, n)
        for i, row in enumerate(d['floor_layouts']):
            self.assertEqual(row, [f'LAYOUT_TRAINER_TOWER_{i + 1}F', f'LAYOUT_TRAINER_TOWER_{i + 1}F_DOUBLES', f'LAYOUT_TRAINER_TOWER_{i + 1}F_KNOCKOUT'])

    def test_the_floors_follow_the_lobby_in_the_layout_order(self):
        """`call` reads a floor from `layout - lobby`: the 1F is the lobby's next, the roof is past the eighth."""
        layouts = json.loads((REF / 'data/layouts/layouts.json').read_text(encoding='utf-8'))['layouts']
        order = [l['id'] for l in layouts if l and l.get('id', '').startswith('LAYOUT_TRAINER_TOWER_') and not l['id'].endswith(('DOUBLES', 'KNOCKOUT'))]
        self.assertEqual(order[:11], ['LAYOUT_TRAINER_TOWER_LOBBY'] + [f'LAYOUT_TRAINER_TOWER_{i}F' for i in range(1, 9)] + ['LAYOUT_TRAINER_TOWER_ROOF', 'LAYOUT_TRAINER_TOWER_ELEVATOR'])


class Scripts(unittest.TestCase):
    def test_every_function_the_towers_scripts_call_is_answered(self):
        """Each `setvar VAR_0x8004, TRAINER_TOWER_FUNC_X` of the Tower's scripts is a function `call` has an arm for."""
        macros = (REF / 'asm/macros/trainer_tower.inc').read_text(encoding='utf-8')
        func_of = {m: f for m, f in re.findall(r'\.macro (ttower_\w+).*?TRAINER_TOWER_FUNC_(\w+)', macros, re.S)}
        scripts = (REF / 'data/scripts/trainer_tower.inc').read_text(encoding='utf-8')
        for path in (REF / 'data/maps').glob('*Tower*/scripts.inc'):
            scripts += path.read_text(encoding='utf-8')
        used = {func_of[m] for m in set(re.findall(r'\b(ttower_\w+)', scripts)) if m in func_of}
        theirs = {n for n, _ in re.findall(r'#define\s+TRAINER_TOWER_FUNC_(\w+)\s+(\d+)', consts_h)}
        self.assertGreater(len(used), 15)
        self.assertLessEqual(used, theirs)
        for name in theirs:
            self.assertIn(f'func::{name} =>', rust, name)
        field = json.loads(Path(game_data.data_file('field.json', ROOT)).read_text(encoding='utf-8'))
        self.assertTrue([k for k in field['labels'] if k.startswith('TrainerTower_')], 'the Tower scripts are in data/field.json')

    def test_the_prize_list_is_firered_s(self):
        items = re.findall(r'ITEM_\w+', re.search(r'sPrizeList\[\] = \{(.*?)\};', tower_c, re.S).group(1))
        self.assertEqual(d['prizes']['items'], items)

    def test_the_hooks_are_marked(self):
        for hook in ('TT-1 specials', 'TT-1 layout', 'battle start', 'timer', 'board', 'music', 'eggs'):
            self.assertIn(f'HOOK({hook})', rust, hook)


class Tests(unittest.TestCase):
    def test_the_rust_tests_are_written(self):
        """The PC run runs them (no compiler here): the run, the timer, the board, doubles, the loss, the prizes, mixed floors, the Pokemon's
        fields, speeches and the floor load must each have a test."""
        names = set(re.findall(r'fn (\w+)\(\) \{', rust[rust.index('mod tests'):]))
        for n in ('a_single_run_from_the_lobby_to_the_roof', 'the_timer_counts_real_time_and_stops_at_the_owner', 'the_board_shows_each_modes_own_time',
                  'doubles_need_two_usable_pokemon', 'a_loss_is_told_once', 'each_mode_has_its_prize', 'a_mixed_floor_is_fought_as_its_set_says',
                  'a_tower_pokemon_keeps_its_stored_fields', 'a_speech_is_said_in_the_speakers_colour', 'a_floor_loads_with_its_layout_and_people'):
            self.assertIn(n, names)


if __name__ == '__main__':
    unittest.main()
