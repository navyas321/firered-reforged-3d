"""Tests for move_tasks.py. Run: python -I tools/test_move_tasks.py
The reader is checked on hand-written scripts whose frames were counted by hand from FireRed's own code (the clock is
tools/move_sounds.py's: `delay n` is n + 2 frames), then six real moves are checked against the checked-in
data/move-screen-tasks.json with numbers written here from reading their scripts in data/battle_anim_scripts.s. Where the
decomposition and the sounds data are on disk (CI, a developer's machine) the file is also checked to be exactly what the tool
makes now."""
import json
import os
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import move_tasks as mt

ROOT = pathlib.Path(__file__).resolve().parents[1]
DEFINES = {'ANIM_ATTACKER': '0', 'ANIM_TARGET': '1', 'TRUE': '1', 'FALSE': '0', 'MAX_BATTLERS_COUNT': '4',
           'F_PAL_BG': '1', 'F_PAL_ATTACKER': '2', 'F_PAL_TARGET': '4', 'RGB_RED': 'RGB(31, 0, 0)',
           'SOUND_PAN_TARGET': '63'}
SONGS = {'SE_A': 10}


def run(text, label='Move_X', turn=0):
    script = mt.TaskScript(text)
    mt.TaskWalk.SONGS = SONGS
    return mt.TaskWalk(script, mt.TaskEnv(dict(DEFINES)), SONGS, label, turn=turn).run()


def brief(w):
    return [(t['frame'], t['kind'], t['task']) for t in w.tasks]


class Reader(unittest.TestCase):
    def test_a_target_shake_has_its_frames_and_marks_the_hit(self):
        # delay 3 = 5 frames; ShakeMon (battler, x, y, 4 shakes, every 1 frame): 1 + 3 * 2 = 7 frames long
        w = run('Move_X:\n\tdelay 3\n\tcreatevisualtask AnimTask_ShakeMon, 5, ANIM_TARGET, 4, 0, 4, 1\n\tend\n')
        t = w.tasks[0]
        self.assertEqual((t['frame'], t['kind'], t['who'], t['x'], t['y'], t['count'], t['delay'], t['frames']),
                         (5, 'mon_shake', 'target', 4, 0, 4, 1, 7))
        self.assertEqual(w.hit['frame'], 5)

    def test_a_user_shake_does_not_mark_the_hit(self):
        w = run('Move_X:\n\tcreatevisualtask AnimTask_ShakeMon2, 5, ANIM_ATTACKER, 1, 0, 4, 1\n\tend\n')
        self.assertEqual(w.tasks[0]['who'], 'attacker')
        self.assertIsNone(w.hit)

    def test_horizontal_shake_is_the_stage_or_the_battlers(self):
        # the terrain is MAX_BATTLERS_COUNT + 1 and every battler MAX_BATTLERS_COUNT (AnimTask_HorizontalShake's own comment)
        w = run('Move_X:\n\tcreatevisualtask AnimTask_HorizontalShake, 5, (MAX_BATTLERS_COUNT + 1), 10, 50\n'
                '\tcreatevisualtask AnimTask_HorizontalShake, 5, MAX_BATTLERS_COUNT, 10, 50\n\tend\n')
        self.assertEqual([(t['kind'], t.get('what') or t.get('who')) for t in w.tasks],
                         [('ground_shake', 'terrain'), ('mon_shake', 'all_battlers')])
        # offset 10 + 3 = 13; 50 acts of 2 frames, then 12 steps down of 4 acts of 2 frames: 100 + 96, and the destroying call: +1
        self.assertEqual((w.tasks[0]['x'], w.tasks[0]['frames']), (13, 197))

    def test_colours_split_on_the_commas_inside_rgb_and_are_fireReds_15_bit(self):
        w = run('Move_X:\n\tcreatevisualtask AnimTask_BlendBattleAnimPal, 10, F_PAL_TARGET, 2, 0, 11, RGB(25, 25, 25)\n'
                '\tcreatesprite gSimplePaletteBlendSpriteTemplate, ANIM_ATTACKER, 2, F_PAL_BG, 4, 0, 16, RGB_RED\n\tend\n')
        a, b = w.tasks
        self.assertEqual((a['palettes'], a['delay'], a['start'], a['end'], a['rgb15'], a['frames']),
                         (['target'], 2, 0, 11, 25 | 25 << 5 | 25 << 10, 2 + 11 * 3))
        self.assertEqual((b['palettes'], b['rgb'], b['frames']), (['background'], [255, 0, 0], 55))   # BeginNormalPaletteFade: 8 steps of 2, 4 waits each, the finish

    def test_two_turn_script_has_each_halfs_own_tasks(self):
        text = ('Move_X:\n\tchoosetwoturnanim Up, Down\nUp:\n\tcreatevisualtask AnimTask_ShakeMon, 5, ANIM_ATTACKER, 1, 0, 2, 1\n\tend\n'
                'Down:\n\tcreatevisualtask AnimTask_InvertScreenColor, 2, 0x100, 0x100, 0\n\tend\n')
        script = mt.TaskScript(text)
        mt.TaskWalk.SONGS = SONGS
        turns, _unread, _cmds, _by = mt.walk_move(script, mt.TaskEnv(dict(DEFINES)), 'Move_X')
        self.assertEqual([[t['kind'] for t in turn['tasks']] for turn in turns], [['mon_shake'], ['invert']])
        self.assertEqual(turns[1]['tasks'][0]['background'], True)
        self.assertEqual((turns[1]['tasks'][0]['attacker'], turns[1]['tasks'][0]['target']), (True, False))

    def test_a_task_that_is_no_kind_is_counted_by_name_never_dropped(self):
        w = run('Move_X:\n\tcreatevisualtask AnimTask_SomethingElse, 2, 1\n\tcreatevisualtask AnimTask_SomethingElse, 2, 2\n'
                '\tcreatevisualtask AnimTask_ShakeMon, 5, ANIM_TARGET, 1, 0, 2, 1\n\tend\n')
        self.assertEqual(dict(w.unread), {'AnimTask_SomethingElse': 2})
        self.assertEqual(len(w.tasks), 1)

    def test_the_dig_halves_hide_and_show_the_model(self):
        w = run('Move_X:\n\tcreatevisualtask AnimTask_DigDownMovement, 2, FALSE\n\tcreatevisualtask AnimTask_DigDownMovement, 2, TRUE\n'
                '\tcreatevisualtask AnimTask_DigUpMovement, 2, TRUE\n\tend\n')
        self.assertEqual([(t['kind'], t['how']) for t in w.tasks],
                         [('battler_move', 'dig_down_bounce'), ('battler_hide', 'dig_down_disappear'),
                          ('battler_show', 'dig_up_rises_from_hole')])


class Body(unittest.TestCase):
    """ML-15: the tasks that move, scale, sway or turn the Pokemon itself are kinds of ours."""

    def test_ellipse_scale_sway_and_rotate_carry_their_arguments_and_lengths(self):
        w = run('Move_X:\n\tcreatevisualtask AnimTask_TranslateMonEllipticalRespectSide, 2, ANIM_ATTACKER, 24, 6, 4, 4\n'
                '\tcreatevisualtask AnimTask_ScaleMonAndRestore, 5, -6, -6, 15, ANIM_TARGET, 1\n'
                '\tcreatevisualtask AnimTask_SwayMon, 5, 0, 8, 2048, 6, ANIM_TARGET\n'
                '\tcreatevisualtask AnimTask_RotateMonSpriteToSide, 2, 4, 6, ANIM_ATTACKER, 0\n\tend\n')
        e, s, y, r = w.tasks
        # 4 loops of 256 / 2^4 = 16 steps: 63 frames
        self.assertEqual((e['kind'], e['how'], e['who'], e['args'], e['frames']),
                         ('body_move', 'ellipse', 'attacker', {'width': 24, 'height': 6, 'loops': 4, 'speed': 4}, 63))
        self.assertEqual((s['how'], s['who'], s['args'], s['frames']),
                         ('scale_and_restore', 'target',
                          {'x_scale_delta': -6, 'y_scale_delta': -6, 'duration': 15, 'sprite_mode': 1}, 30))
        self.assertEqual((y['how'], y['who'], y['args']),
                         ('sway', 'target', {'axis': 0, 'amplitude': 8, 'period': 2048, 'count': 6}))
        self.assertEqual((r['how'], r['who'], r['args']),
                         ('rotate_to_side', 'attacker', {'angle_per_step': 4, 'steps': 6, 'mode': 0}))
        self.assertEqual(dict(w.unread), {})

    def test_a_squish_of_the_attacker_and_a_lunge_sprite_are_the_body_too(self):
        w = run('Move_X:\n\tcreatevisualtask AnimTask_GrowAndShrink, 2\n'
                '\tcreatesprite gHorizontalLungeSpriteTemplate, ANIM_ATTACKER, 2, 6, 4\n\tend\n')
        self.assertEqual([(t['how'], t['who']) for t in w.tasks], [('grow_and_shrink', 'attacker'), ('lunge', 'attacker')])
        self.assertEqual((w.tasks[1]['args'], w.tasks[1]['frames']), ({'frames_each_way': 6, 'pixels_per_frame': 4}, 17))


class TheFile(unittest.TestCase):
    path = ROOT / 'data/move-screen-tasks.json'

    @classmethod
    def setUpClass(cls):
        cls.doc = json.loads(cls.path.read_text(encoding='utf-8'))
        cls.moves = cls.doc['moves']

    def tasks(self, move, turn=0, kind=None):
        return [t for t in self.moves[move]['turns'][turn]['tasks'] if kind is None or t['kind'] == kind]

    def test_earthquake_shakes_the_ground_and_the_battlers_then_flashes_twice(self):
        # Move_EARTHQUAKE: HorizontalShake terrain 10, 50 and all battlers 10, 50 at once; delay 10 (12 frames), a black-white
        # blend of the background; delay 16 (18 frames), the same again
        g = self.tasks('MOVE_EARTHQUAKE', kind='ground_shake')[0]
        self.assertEqual((g['frame'], g['what'], g['x'], g['count'], g['frames']), (0, 'terrain', 13, 50, 197))
        m = self.tasks('MOVE_EARTHQUAKE', kind='mon_shake')[0]
        self.assertEqual((m['frame'], m['who'], m['mode']), (0, 'all_battlers', 'horizontal'))
        washes = self.tasks('MOVE_EARTHQUAKE', kind='colour_wash')
        self.assertEqual([w['frame'] for w in washes], [12, 30])
        self.assertEqual((washes[0]['first']['rgb'], washes[0]['second']['rgb'], washes[0]['palettes']),
                         ([0, 0, 0], [255, 255, 255], ['background']))

    def test_flash_is_one_flash_task_at_the_start(self):
        f = self.tasks('MOVE_FLASH')
        self.assertEqual([(t['frame'], t['kind'], t['task']) for t in f], [(0, 'screen_flash', 'AnimTask_Flash')])

    def test_hyper_beam_darkens_shakes_both_and_lightens_the_target(self):
        # Move_HYPER_BEAM is ONE script (the recharge turn has no animation of its own): the background fades to black
        # (delay 4, 0 to 16), the attacker's ShakeMon2, then ShakeMon on it and ShakeMon2 on the target 50 times, the target
        # blended to RGB(25, 25, 25) in 11 steps and back, the background faded back
        self.assertEqual(len(self.moves['MOVE_HYPER_BEAM']['turns']), 1)
        t = self.tasks('MOVE_HYPER_BEAM')
        self.assertEqual((t[0]['kind'], t[0]['palettes'], t[0]['start'], t[0]['end'], t[0]['rgb']), ('colour_wash', ['background'], 0, 16, [0, 0, 0]))
        shakes = [(x['who'], x['task'], x['count']) for x in t if x['kind'] == 'mon_shake']
        self.assertEqual(shakes, [('attacker', 'AnimTask_ShakeMon2', 4), ('attacker', 'AnimTask_ShakeMon', 50),
                                  ('target', 'AnimTask_ShakeMon2', 50)])
        blends = [x for x in t if x['task'] == 'AnimTask_BlendBattleAnimPal']
        self.assertEqual([(b['palettes'], b['start'], b['end'], b['rgb15']) for b in blends],
                         [(['target'], 0, 11, 25 | 25 << 5 | 25 << 10), (['target'], 11, 0, 25 | 25 << 5 | 25 << 10)])
        self.assertEqual(t[-1]['start'], 16)
        self.assertEqual(self.moves['MOVE_HYPER_BEAM']['turns'][0]['hit']['by'], 'AnimTask_ShakeMon2')

    def test_psychic_fades_to_its_background_and_back(self):
        bg = self.tasks('MOVE_PSYCHIC', kind='background')
        self.assertEqual([(t['frame'], t['task'], t.get('bg')) for t in bg],
                         [(0, 'fadetobg', 'BG_PSYCHIC'), (17, 'AnimTask_SetPsychicBackground', None),
                          (bg[2]['frame'], 'restorebg', None)])
        self.assertEqual([t['kind'] for t in self.tasks('MOVE_PSYCHIC', kind='alpha_blend')], ['alpha_blend', 'alpha_blend'])
        wash = self.tasks('MOVE_PSYCHIC', kind='colour_wash')[0]
        self.assertEqual((wash['palettes'], wash['rgb15'], wash['blends']), (['attacker'], 31 | 23 << 5, 2))

    def test_dig_has_two_halves(self):
        self.assertEqual(len(self.moves['MOVE_DIG']['turns']), 2)
        down = [(t['kind'], t['how']) for t in self.tasks('MOVE_DIG', 0) if t['kind'].startswith('battler')]
        up = [(t['kind'], t['how']) for t in self.tasks('MOVE_DIG', 1) if t['kind'].startswith('battler')]
        self.assertEqual(down, [('battler_move', 'dig_down_bounce'), ('battler_hide', 'dig_down_disappear')])
        self.assertEqual(up, [('battler_move', 'dig_up_shown_underground'), ('battler_show', 'dig_up_rises_from_hole')])
        shake = self.tasks('MOVE_DIG', 1, 'mon_shake')[0]               # ShakeMon target 5, 0, 6, 1 in the unleash half
        self.assertEqual((shake['who'], shake['x'], shake['count']), ('target', 5, 6))
        self.assertIsNone(self.moves['MOVE_DIG']['turns'][0]['hit'])
        self.assertIsNotNone(self.moves['MOVE_DIG']['turns'][1]['hit'])

    def test_double_kick_has_one_strike_part_at_frame_0(self):
        # the script holds one strike (a hit sprite, a target ShakeMon 4, 0, 6, 1, one sound); the engine plays it once per hit
        self.assertEqual(len(self.tasks('MOVE_DOUBLE_KICK', kind='mon_shake')), 1)
        s = self.tasks('MOVE_DOUBLE_KICK', kind='mon_shake')[0]
        self.assertEqual((s['frame'], s['who'], s['x'], s['count']), (6, 'target', 4, 6))
        self.assertEqual(self.moves['MOVE_DOUBLE_KICK']['turns'][0]['hit'], {'frame': 6, 'exact': True, 'by': 'AnimTask_ShakeMon'})

    def test_every_move_is_here_and_the_added_ones_take_the_sounds_pairing(self):
        self.assertEqual(len(self.moves), 556)
        sounds = json.loads((ROOT / 'data/move-sounds.json').read_text(encoding='utf-8'))['moves']
        self.assertEqual(sorted(self.moves), sorted(sounds))
        for m, e in self.moves.items():
            self.assertEqual(e['source'] == 'pairing', sounds[m]['source'] == 'pairing', m)
            if e['source'] == 'pairing':
                self.assertEqual(e['like'], sounds[m]['like'], m)
                self.assertEqual(e['turns'], self.moves[e['like']]['turns'], m)

    def test_paralysis_sparks_are_the_size_of_firereds(self):
        # FireRed's spark is drawn 14 pixels wide against a front picture 47 pixels high (the median of its 386), and keeps that size.
        with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'status-looks.json'), encoding='utf-8') as f:
            row = json.load(f)['rows']['B_ANIM_STATUS_PRZ']
        sparks = [p for p in row['parts'] if p.get('picture') == 'spark']
        self.assertEqual(len(sparks), 1)
        for size in sparks[0]['size']:      # a spark's square is twice its size figure
            self.assertAlmostEqual(2 * size, 14 / 47, delta=0.02)

    def test_the_status_looks_are_their_own_rows(self):
        self.assertEqual(sorted(self.doc['status']), ['B_ANIM_STATUS_BRN', 'B_ANIM_STATUS_CONFUSION', 'B_ANIM_STATUS_CURSED',
                                                      'B_ANIM_STATUS_FRZ', 'B_ANIM_STATUS_INFATUATION', 'B_ANIM_STATUS_NIGHTMARE',
                                                      'B_ANIM_STATUS_PRZ', 'B_ANIM_STATUS_PSN', 'B_ANIM_STATUS_SLP',
                                                      'B_ANIM_TURN_TRAP_BIND', 'B_ANIM_TURN_TRAP_CLAMP', 'B_ANIM_TURN_TRAP_FIRE_SPIN',
                                                      'B_ANIM_TURN_TRAP_SAND_TOMB', 'B_ANIM_TURN_TRAP_WHIRLPOOL'])
        psn = self.doc['status']['B_ANIM_STATUS_PSN']['turns'][0]['tasks']
        self.assertEqual([(t['kind'], t['task']) for t in psn], [('mon_shake', 'AnimTask_ShakeMon2'), ('colour_wash', 'AnimTask_BlendColorCycle')])
        self.assertEqual(psn[1]['rgb15'], 30 | 0 << 5 | 31 << 10)       # RGB(30, 0, 31) in Status_Poison

    def test_agility_and_psychic_move_the_body_as_their_scripts_say(self):
        # Move_AGILITY: TranslateMonEllipticalRespectSide, attacker, 24, 6, 4 loops, speed 4; Move_PSYCHIC: ScaleMonAndRestore
        # -6, -6, 15, target, mode 1
        e = self.tasks('MOVE_AGILITY', kind='body_move')[0]
        self.assertEqual((e['how'], e['who'], e['args']['width'], e['args']['loops'], e['frames']),
                         ('ellipse', 'attacker', 24, 4, 63))
        s = self.tasks('MOVE_PSYCHIC', kind='body_move')[0]
        self.assertEqual((s['how'], s['who'], s['args']['x_scale_delta'], s['frames']), ('scale_and_restore', 'target', -6, 30))

    def test_every_unread_task_has_its_reason_and_none_is_a_body_kind(self):
        for name, e in self.doc['unread_tasks'].items():
            self.assertIn(e['why'], ('sprite', 'palette', 'other'), name)
            self.assertNotIn(name, mt.BODY_TASKS)
            self.assertGreaterEqual(e['scripts'], 1)

    def test_both_files_say_the_same_hit_for_all_556_moves(self):
        # ML-12, one rule: the sounds and the screen tasks share the hit; a status move (GLARE, SCARY FACE) has none; FLY and DIG have one
        sounds = json.loads((ROOT / 'data/move-sounds.json').read_text(encoding='utf-8'))['moves']
        self.assertEqual(len(sounds), 556)
        for m, e in self.moves.items():
            for a, b in zip(e['turns'], sounds[m]['turns']):
                self.assertEqual(a['hit'], b['hit'], m)
        for status in ('MOVE_GLARE', 'MOVE_SCARY_FACE'):
            self.assertTrue(all(t['hit'] is None for t in self.moves[status]['turns']), status)
        self.assertIsNotNone(self.moves['MOVE_FLY']['turns'][1]['hit'])
        self.assertIsNotNone(self.moves['MOVE_DIG']['turns'][1]['hit'])

    def test_the_battler_is_read_from_the_tasks_own_argument(self):
        # ROAR and WHIRLWIND blow the TARGET off the screen: AnimTask_SlideOffScreen reads it from argument 0
        for m in ('MOVE_ROAR', 'MOVE_WHIRLWIND'):
            slide = [t for t in self.tasks(m) if t['task'] == 'AnimTask_SlideOffScreen']
            self.assertEqual([t['who'] for t in slide], ['target'], m)

    def test_whole_screen_layers_are_overlays_and_battler_changes_are_not_unread(self):
        self.assertEqual([t['task'] for t in self.tasks('MOVE_FAKE_OUT', kind='screen_overlay')], ['AnimTask_FakeOut'])
        for name in ('AnimTask_AttackerPunchWithTrace', 'AnimTask_RapinSpinMonElevation', 'AnimTask_MoonlightEndFade', 'AnimTask_FakeOut',
                     'AnimTask_ScaryFace', 'AnimTask_CreateSurfWave', 'AnimTask_CreateSpotlight'):
            self.assertNotIn(name, self.doc['unread_tasks'], name)

    def test_an_estimate_is_never_marked_exact(self):
        for e in self.moves.values():
            for turn in e['turns']:
                for t in turn['tasks']:
                    if t['task'] in ('fadetobg', 'fadetobgfromset', 'restorebg') or t['kind'] == 'battler_show' and 'Ball' in t['task']:
                        self.assertFalse(t.get('frames_exact', False), t['task'])

    def test_it_is_what_the_tool_makes_now(self):
        base = pathlib.Path(os.environ.get('FR3D_MS_BASE', ROOT))      # a folder holding reference/ and data/ (CI: the tree)
        decomp, sounds = base / 'reference/pokefirered', base / 'data/move-sounds.json'
        if not (decomp / 'data/battle_anim_scripts.s').exists() or not sounds.exists():
            if os.environ.get('CI'):
                self.fail('CI: the decomposition or the sounds data is missing, so the file cannot be checked (layout drift?)')
            self.skipTest('the decomposition or the sounds data is not on this machine')
        moves, status, unread, cmds = mt.build(decomp, sounds, base / 'data')
        with tempfile.TemporaryDirectory() as d:
            out = pathlib.Path(d) / 'm.json'
            mt.write(moves, status, unread, cmds, out)
            self.assertEqual(out.read_text(encoding='utf-8'), self.path.read_text(encoding='utf-8'))


if __name__ == '__main__':
    unittest.main(verbosity=1)
