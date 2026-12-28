"""Tests for move_sounds.py. Run: python -I tools/test_move_sounds.py
The walker is checked on hand-written scripts whose frames were counted by hand from FireRed's own code (battle_anim.c:
`delay n` is n + 2 frames, loopsewithpan plays every `gap` frames, panse slides every delay + 1 frames, the sound tasks as
their code runs). Three real moves (EMBER, SURF, THUNDERBOLT) are checked against the checked-in data/move-sounds.json
with cues written here from reading their scripts. Where the decomposition, the game's data and Showdown's file are on
disk (CI, a developer's machine) the file is also checked to be exactly what the tool makes now."""
import json
import os
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / 'letsgo'))
import game_data  # noqa: E402
import move_sounds as ms

ROOT = pathlib.Path(__file__).resolve().parents[1]
DEFINES = {'SOUND_PAN_ATTACKER': '-64', 'SOUND_PAN_TARGET': '63', 'ANIM_ATTACKER': '0', 'ANIM_TARGET': '1', 'TRUE': '1',
           'FALSE': '0', 'DOUBLE_CRY_GROWL': '0', 'DOUBLE_CRY_ROAR': '1', 'F_PAL_BG': '4', 'RGB_BLACK': '0'}
SONGS = {'SE_A': 10, 'SE_B': 11, 'SE_C': 12}


def run(text, label='Move_X', turn=0, answers=None):
    script = ms.Script(text)
    return ms.Walk(script, ms.Env(dict(DEFINES)), SONGS, label, turn=turn, answers=answers).run()


def cues(w):
    return [(c['frame'], c['se'], c['pan']) for c in w.cues]


class Walker(unittest.TestCase):
    def test_delay_is_n_plus_two(self):
        w = run('Move_X:\n\tplaysewithpan SE_A, SOUND_PAN_ATTACKER\n\tdelay 3\n\tplaysewithpan SE_B, SOUND_PAN_TARGET\n\tend\n')
        self.assertEqual(cues(w), [(0, 'SE_A', -64), (5, 'SE_B', 63)])
        self.assertTrue(all(c['exact'] for c in w.cues))

    def test_call_and_return_run_the_called_cues_each_time(self):
        w = run('Move_X:\n\tcall Hit\n\tcall Hit\n\tend\nHit:\n\tplaysewithpan SE_A, SOUND_PAN_TARGET\n\tdelay 0\n\treturn\n')
        self.assertEqual(cues(w), [(0, 'SE_A', 63), (2, 'SE_A', 63)])

    def test_loopsewithpan_is_one_cue_with_count_and_gap(self):
        w = run('Move_X:\n\tloopsewithpan SE_A, SOUND_PAN_ATTACKER, 5, 2\n\tend\n')
        self.assertEqual(cues(w), [(0, 'SE_A', -64)])
        self.assertEqual((w.cues[0]['count'], w.cues[0]['gap']), (2, 5))
        self.assertEqual(w.length, 5)               # the script ends when the last of the two plays has run

    def test_panse_slide(self):
        w = run('Move_X:\n\tdelay 24\n\tpanse SE_A, SOUND_PAN_ATTACKER, SOUND_PAN_TARGET, +2, 0\n\tend\n')
        c = w.cues[0]
        self.assertEqual((c['frame'], c['pan'], c['pan_to'], c['step'], c['pan_delay']), (26, -64, 63, 2, 0))
        self.assertEqual(c['slide_frames'], 63)       # 64 steps of 2 from -64 to 63, one a frame
        self.assertEqual(w.length, 26 + 63)

    def test_waitplaysewithpan_plays_later(self):
        w = run('Move_X:\n\twaitplaysewithpan SE_A, SOUND_PAN_TARGET, 7\n\tend\n')
        self.assertEqual(cues(w), [(7, 'SE_A', 63)])
        self.assertEqual(w.cues[0]['delay'], 7)

    def test_a_wait_takes_the_palette_blends_real_length(self):
        # BeginNormalPaletteFade, delay 4, 0 to 16: 8 steps of 2, each two calls and 4 waits, then the finish: active clears
        # after 55 frames; the sound after waitforvisualfinish is at 55 and exact (it was a 20 frame estimate before)
        self.assertEqual(ms.normal_fade_frames(4, 0, 16), 55)
        w = run('Move_X:\n\tcreatesprite gSimplePaletteBlendSpriteTemplate, ANIM_ATTACKER, 2, F_PAL_BG, 4, 0, 16, RGB_BLACK\n'
                '\twaitforvisualfinish\n\tplaysewithpan SE_A, SOUND_PAN_TARGET\n\tend\n')
        self.assertEqual([(c['frame'], c['exact']) for c in w.cues], [(55, True)])
        self.assertEqual(w.waits[0]['unread'], [])

    def test_a_wait_on_an_unread_sprite_stays_an_estimate_and_names_it(self):
        w = run('Move_X:\n\tcreatesprite gSomeParticleSpriteTemplate, ANIM_ATTACKER, 2, 0\n\twaitforvisualfinish\n'
                '\tplaysewithpan SE_A, SOUND_PAN_TARGET\n\tend\n')
        self.assertEqual([(c['frame'], c['exact']) for c in w.cues], [(20, False)])
        self.assertEqual(w.waits[0]['unread'], ['gSomeParticleSpriteTemplate'])

    def test_loadspritegfx_costs_what_delay_1_costs(self):
        # Cmd_loadspritegfx: sAnimFramesToWait = 1, WaitAnimFrameCount: the next command runs 3 frames later, as after `delay 1`
        w = run('Move_X:\n\tloadspritegfx ANIM_TAG_X\n\tplaysewithpan SE_A, SOUND_PAN_TARGET\n\tdelay 1\n\tplaysewithpan SE_B, SOUND_PAN_TARGET\n\tend\n')
        self.assertEqual(cues(w), [(3, 'SE_A', 63), (6, 'SE_B', 63)])

    def test_the_hops_of_a_sprite_s_callbacks_are_counted_from_the_c(self):
        # Each is the call that destroys the sprite plus one (the script runs before the sprites in a frame):
        #  lunge, D = 6: call 0 sets up, 1..6 move, 7 sets Reverse, 8 reverses, 9..14 move, 15 sets DestroyAnimSprite, 16 destroys: 17
        self.assertEqual(ms.sprite_frames('gHorizontalLungeSpriteTemplate', [6, 4]), 17)
        #  slide to offset, D = 10: call 0 sets the translation, 1..10 move, 11 sets DestroyAnimSprite, 12 destroys: 13
        self.assertEqual(ms.sprite_frames('gSlideMonToOffsetSpriteTemplate', [0, 8, 0, 0, 10]), 13)
        #  slide to the original place, D = 10: 0 sets, 1..10 move, 11 destroys: 12
        self.assertEqual(ms.sprite_frames('gSlideMonToOriginalPosSpriteTemplate', [0, 0, 10]), 12)
        #  complex blend, d = 3, n = 2: blends at calls 4 and 8, call 12 sets Step2, call 13 destroys: 14
        self.assertEqual(ms.sprite_frames('gComplexPaletteBlendSpriteTemplate', [1, 3, 2]), 14)
        #  the basic hit splat: anim 0 ends in call 9 (an 8 frame command begun in call 0), the callback sets Destroy in 10, destroys in 11: 12
        self.assertEqual((ms.sprite_frames('gBasicHitSplatSpriteTemplate', [0, 0, 1, 0]), ms.sprite_frames('gBasicHitSplatSpriteTemplate', [0, 0, 1, 2])), (12, 13))
        # PSYCHIC's two blends of BlendColorCycle (delay 0, 0 to 8 and back): the fades (15 frames each) add less one frame each: 28
        self.assertEqual(ms.task_frames('AnimTask_BlendColorCycle', [0, 0, 2, 0, 8]), 28)

    def test_a_wait_with_one_estimated_item_makes_what_follows_an_estimate(self):
        # the blend's length is read (55), the particle's is not: the wait is on both, so its cue is an estimate
        w = run('Move_X:\n\tcreatesprite gSimplePaletteBlendSpriteTemplate, ANIM_ATTACKER, 2, F_PAL_BG, 4, 0, 16, RGB_BLACK\n'
                '\tcreatesprite gSomeParticleSpriteTemplate, ANIM_ATTACKER, 2, 0\n\twaitforvisualfinish\n\tplaysewithpan SE_A, SOUND_PAN_TARGET\n\tend\n')
        self.assertEqual([(c['frame'], c['exact']) for c in w.cues], [(55, False)])

    def test_the_hit_is_the_first_shake_of_the_target_or_a_splat_aimed_at_it(self):
        self.assertTrue(ms.is_hit_task('AnimTask_ShakeMonInPlace', [1]) and ms.is_hit_task('AnimTask_HorizontalShake', [1]))
        self.assertFalse(ms.is_hit_task('AnimTask_ShakeMon2', [0]))
        self.assertTrue(ms.is_hit_task('AnimTask_ShakeTargetInPattern', [20]))
        # FLY and DIG: the splat is anchored on the attacker and names the target in its argument 2
        self.assertTrue(ms.is_hit_sprite('gBasicHitSplatSpriteTemplate', 0, [0, 0, 1, 0]))
        self.assertFalse(ms.is_hit_sprite('gBasicHitSplatSpriteTemplate', 0, [0, 0, 0, 0]))
        self.assertEqual((ms.hit_for(0, {'frame': 3}), ms.hit_for(40, {'frame': 3})), (None, {'frame': 3}))

    def test_two_turn_move_has_each_turns_own_cues(self):
        text = ('Move_X:\n\tchoosetwoturnanim Charge, Release\nCharge:\n\tplaysewithpan SE_A, SOUND_PAN_ATTACKER\n\tend\n'
                'Release:\n\tdelay 1\n\tplaysewithpan SE_B, SOUND_PAN_TARGET\n\tend\n')
        script = ms.Script(text)
        turns = ms.walk_move(script, ms.Env(dict(DEFINES)), SONGS, 'Move_X')
        self.assertEqual([t['turn'] for t in turns], [0, 1])
        self.assertEqual([[(c['frame'], c['se']) for c in t['cues']] for t in turns], [[(0, 'SE_A')], [(3, 'SE_B')]])

    def test_createsoundtask_loop_with_panning_slides_the_pan(self):
        # inc 4, 3 plays, pan moves every frame (0), 10 frames between plays: plays at the calls whose counter reaches 10
        w = run('Move_X:\n\tcreatesoundtask SoundTask_LoopSEAdjustPanning, SE_A, SOUND_PAN_ATTACKER, SOUND_PAN_TARGET, 4, 3, 0, 10\n\tend\n')
        self.assertEqual(cues(w), [(0, 'SE_A', -64), (10, 'SE_A', -20), (21, 'SE_A', 24)])

    def test_createsoundtask_fireblast_loops_then_ends_twice(self):
        w = run('Move_X:\n\tcreatesoundtask SoundTask_FireBlast, SE_A, SE_B\n\tend\n')
        loops = [c for c in w.cues if c['se'] == 'SE_A']
        ends = [c for c in w.cues if c['se'] == 'SE_B']
        self.assertEqual([c['frame'] for c in loops], list(range(0, 100, 11)))
        self.assertEqual([c['pan'] for c in loops][:3], [-64, -42, -20])       # 2 a frame, 11 frames apart
        self.assertEqual([(c['frame'], c['pan']) for c in ends], [(111, 63), (117, 63)])

    def test_sound_task_cues_and_cries(self):
        w = run('Move_X:\n\tcreatevisualtask SoundTask_PlaySE1WithPanning, 5, SE_C, SOUND_PAN_TARGET\n'
                '\tcreatevisualtask SoundTask_PlayDoubleCry, 2, ANIM_ATTACKER, DOUBLE_CRY_GROWL\n\tend\n')
        self.assertEqual(w.cues[0]['se'], 'SE_C')
        self.assertEqual([(c['kind'], c.get('mode')) for c in w.cues[1:]], [('cry', 'growl_1'), ('cry', 'growl_2')])

    def test_known_task_lengths_make_the_wait_exact_and_unknown_ones_do_not(self):
        known = run('Move_X:\n\tcreatevisualtask AnimTask_BlendBattleAnimPal, 10, F_PAL_BG, 0, 0, 6, RGB_BLACK\n'
                    '\twaitforvisualfinish\n\tdelay 10\n\tplaysewithpan SE_A, SOUND_PAN_TARGET\n\tend\n')
        self.assertEqual(cues(known), [(18, 'SE_A', 63)])
        self.assertTrue(known.cues[0]['exact'])
        unknown = run('Move_X:\n\tcreatesprite gSomeSpriteTemplate, ANIM_TARGET, 2, 0\n\twaitforvisualfinish\n'
                      '\tplaysewithpan SE_A, SOUND_PAN_TARGET\n\tend\n')
        self.assertEqual(cues(unknown), [(ms.SPRITE_FRAMES, 'SE_A', 63)])
        self.assertFalse(unknown.cues[0]['exact'])

    def test_hit_frame_is_the_first_target_shake_or_hit_sprite(self):
        shake = run('Move_X:\n\tdelay 4\n\tcreatevisualtask AnimTask_ShakeMon, 5, ANIM_TARGET, 3, 0, 5, 1\n\tend\n')
        self.assertEqual((shake.hit['frame'], shake.hit['by']), (6, 'shake'))
        sprite = run('Move_X:\n\tdelay 1\n\tcreatesprite gBasicHitSplatSpriteTemplate, ANIM_TARGET, 2, 0, 0, ANIM_TARGET, 2\n'
                     '\tcreatevisualtask AnimTask_ShakeMon, 5, ANIM_TARGET, 3, 0, 5, 1\n\tend\n')
        self.assertEqual((sprite.hit['frame'], sprite.hit['by']), (3, 'sprite'))
        own = run('Move_X:\n\tcreatevisualtask AnimTask_ShakeMon, 5, ANIM_ATTACKER, 3, 0, 5, 1\n\tend\n')
        self.assertIsNone(own.hit)               # a shake of the user is not the target's hit

    def test_a_branch_on_a_query_takes_the_default_and_lists_the_others_as_variants(self):
        text = ('Move_X:\n\tcreatevisualtask AnimTask_GetReturnPowerLevel, 2\n\tjumpreteq 0, Weak\n\tjumpreteq 1, Strong\nWeak:\n'
                '\tplaysewithpan SE_A, SOUND_PAN_TARGET\n\tend\nStrong:\n\tplaysewithpan SE_B, SOUND_PAN_TARGET\n\tend\n')
        turns = ms.walk_move(ms.Script(text), ms.Env(dict(DEFINES)), SONGS, 'Move_X')
        self.assertEqual(turns[0]['cues'][0]['se'], 'SE_A')
        self.assertEqual(turns[0]['variants']['AnimTask_GetReturnPowerLevel=1']['cues'][0]['se'], 'SE_B')

    def test_a_branch_nothing_answered_is_an_error_never_a_guess(self):
        with self.assertRaises(ms.ScriptError):
            run('Move_X:\n\tjumpreteq 0, Weak\nWeak:\n\tend\n')


class Pairing(unittest.TestCase):
    def test_nearest_is_ordered_category_contact_target_effect_type_power(self):
        base = dict(category='Physical', contact=True, target='one', effect='damage', type='FIRE', power=80, num=10)
        near = dict(base, num=20)
        worse_power = dict(base, power=40, num=5)
        worse_type = dict(base, type='ICE', power=80, num=1)
        worse_effect = dict(base, effect='heal', type='FIRE', num=2)
        worse_target = dict(base, target='foes', effect='damage', num=3)
        worse_contact = dict(base, contact=False, num=4)
        worse_category = dict(base, category='Special', num=6)
        order = [near, worse_power, worse_type, worse_target, worse_contact, worse_category, worse_effect]
        self.assertEqual(min(reversed(order), key=lambda o: ms.distance(base, o)), near)
        for a, b in zip(order, order[1:]):
            self.assertLess(ms.distance(base, a), ms.distance(base, b))

    def test_a_recipe_when_given_decides_before_everything(self):
        a = dict(id='A', category='Status', contact=False, target='self', effect='heal', type='NORMAL', power=0, num=300)
        same_all = dict(a, id='B', num=1)
        other_recipe = dict(a, id='C', num=2)
        recipes = {'A': 'heal', 'B': 'cloud', 'C': 'heal'}
        self.assertEqual(min([same_all, other_recipe], key=lambda o: ms.distance(a, o, recipes)), other_recipe)

    def test_a_move_that_sets_the_weather_is_a_weather_effect_apart_from_the_other_field_effects(self):
        # D-1280 (Q3): SNOWSCAPE and CHILLY RECEPTION pair with HAIL, not with MIST.
        for e in ('EFFECT_HAIL', 'EFFECT_RAIN_DANCE', 'EFFECT_SUNNY_DAY', 'EFFECT_SANDSTORM'):
            self.assertEqual(ms.effect_class_firered(e, 0), 'weather', e)
        self.assertEqual(ms.effect_class_firered('EFFECT_MIST', 0), 'field')
        self.assertEqual(ms.effect_class_showdown({'keys': {'weather', 'selfSwitch'}, 'target': 'all'}, 0), 'weather')
        self.assertEqual(ms.effect_class_showdown({'keys': {'terrain'}, 'target': 'all'}, 0), 'field')
        self.assertEqual(ms.effect_class_showdown({'keys': {'sideCondition'}, 'target': 'allySide'}, 0), 'field')

    def test_equal_candidates_take_the_lower_move_number(self):
        base = dict(category='Status', contact=False, target='self', effect='stat_up', type='NORMAL', power=0, num=300)
        a, b = dict(base, num=14), dict(base, num=15)
        self.assertEqual(min([b, a], key=lambda o: ms.distance(base, o)), a)


class TheFile(unittest.TestCase):
    path = ROOT / 'data/move-sounds.json'

    @classmethod
    def setUpClass(cls):
        cls.doc = json.loads(cls.path.read_text(encoding='utf-8'))
        cls.moves = cls.doc['moves']

    def turn(self, move, i=0):
        return self.moves[move]['turns'][i]

    def test_ember_as_its_script_reads(self):
        # loadspritegfx (3 frames, like delay 1), then loopsewithpan SE_M_EMBER (144), attacker, every 5 frames, twice; delay 4 + 4 + 16 = 3 + 3 + 18 frames; then
        # playsewithpan SE_M_FLAME_WHEEL (137) at the target
        got = [(c['frame'], c['number'], c['pan'], c.get('count'), c.get('gap')) for c in self.turn('MOVE_EMBER')['cues']]
        self.assertEqual(got, [(3, 144, -64, 2, 5), (33, 137, 63, None, None)])

    def test_a_borrowed_look_is_of_the_same_limb(self):
        # HAMMER ARM landed as JUMP KICK's glowing foot (BUG-5e1a7bce). Over every borrowed move: a move that strikes with a fist, a
        # kick, a bite, a tail or the head borrows one that strikes with the same.
        src = (ROOT / 'reference/pokemon-showdown/data/moves.ts')
        if not src.exists():
            self.skipTest("Showdown's file is not on disk")
        sd = ms.parse_showdown(src)
        limb = lambda mid: ms.limb_of(mid, sd.get(mid[5:].replace('_', '').lower()))
        # (A move move_borrow.json names by hand may borrow one that strikes with no limb, HEADLONG RUSH as TAKE DOWN; never another limb.)
        named = {m for m, row in ms.borrowed().items() if row.get('like')}
        wrong = [(m, e['like']) for m, e in self.moves.items() if e['source'] == 'pairing' and limb(m) and limb(e['like']) != limb(m)
                 and not (m in named and limb(e['like']) is None)]
        self.assertEqual(wrong, [])
        self.assertEqual([limb(self.moves[m]['like']) for m in ('MOVE_HAMMER_ARM', 'MOVE_ZEN_HEADBUTT', 'MOVE_BULLET_PUNCH')], ['fist', 'head', 'fist'])

    def test_surf_as_its_script_reads(self):
        # createvisualtask the wave, delay 24 (26 frames), panse SE_M_SURF (156) from -64 to 63, +2, delay 0
        c = self.turn('MOVE_SURF')['cues']
        self.assertEqual([(x['frame'], x['number'], x['pan'], x['pan_to'], x['step'], x['pan_delay']) for x in c],
                         [(26, 156, -64, 63, 2, 0)])

    def test_thunderbolt_as_its_script_reads(self):
        # three loadspritegfx (9 frames), a 6-step palette blend (6 frames), delay 10 (12): the bolt at 27, then every delay 7 (9 frames): 36, 45; the
        # three SE_M_THUNDERBOLT (111) are at the target; the later ones come after waits on unread sprites (estimated)
        c = self.turn('MOVE_THUNDERBOLT')['cues']
        self.assertEqual([(x['frame'], x['number'], x['pan'], x['exact']) for x in c[:3]],
                         [(27, 111, 63, True), (36, 111, 63, True), (45, 111, 63, True)])
        self.assertEqual([x['number'] for x in c[3:]], [208, 112, 112])
        # the later cues come after waits with the ELECTRIC BOLT tasks still outstanding (their length is not read): estimates
        self.assertFalse(c[3]['exact'])

    def test_every_move_has_a_cue_and_a_made_sound(self):
        self.assertEqual(len(self.moves), 556)
        for move, e in self.moves.items():
            for t in e['turns']:
                self.assertTrue(t['cues'], move)
                for c in t['cues']:
                    if c['kind'] == 'se':
                        self.assertLess(c['number'], 347, move)

    def test_moves_whose_sprite_code_plays_sounds_are_flagged(self):
        flagged = [m for m, e in self.moves.items() if e['sprite_sounds_unread'] and e['source'] != 'pairing']
        self.assertIn('MOVE_CONFUSE_RAY', flagged)             # its sprites play SE in C (AnimConfuseRayBallBounce)
        for plain in ('MOVE_EMBER', 'MOVE_SURF', 'MOVE_THUNDERBOLT'):
            self.assertFalse(self.moves[plain]['sprite_sounds_unread'])
        for m, e in self.moves.items():
            if e['source'] == 'pairing':
                self.assertEqual(e['sprite_sounds_unread'], self.moves[e['like']]['sprite_sounds_unread'], m)

    def test_added_moves_carry_the_pairing_and_its_reason(self):
        paired = {m: e for m, e in self.moves.items() if e['source'] == 'pairing'}
        self.assertGreaterEqual(len(paired), 202)
        for m, e in paired.items():
            self.assertIn(self.moves[e['like']]['source'], ('script', 'task', 'override'), m)
            self.assertTrue(e['reason'], m)

    def test_the_two_snow_moves_sound_as_the_move_whose_animation_they_play(self):
        # Chilly Reception plays Baton Pass in ice colours (move_borrow.json: the user leaves the field), so it is heard as Baton Pass.
        self.assertEqual(self.moves['MOVE_SNOWSCAPE']['like'], 'MOVE_HAIL')
        self.assertEqual(self.moves['MOVE_CHILLY_RECEPTION']['like'], 'MOVE_BATON_PASS')

    def test_it_is_what_the_tool_makes_now(self):
        base = pathlib.Path(os.environ.get('FR3D_MS_BASE', ROOT))      # a folder holding reference/ and data/ (CI: the tree)
        decomp, data = base / 'reference/pokefirered', pathlib.Path(game_data.data_dir(base))
        showdown = base / 'reference/pokemon-showdown/data/moves.ts'
        if not (decomp / 'data/battle_anim_scripts.s').exists() or not (data / 'modern.json').exists() \
                or not (data / 'battle_all.json').exists() or not showdown.exists():
            if os.environ.get('CI'):
                self.fail('CI: the decomposition, the game data or Showdown is missing, so the file cannot be checked (layout drift?)')
            self.skipTest('the decomposition, the game data or Showdown is not on this machine')
        moves, made, _songs, feats = ms.build(decomp, data, showdown, ROOT / 'tools/move_sounds_overrides.json',
                                              ROOT / 'src/sound_names.rs')
        self.assertEqual(ms.check(moves, made, list(feats)), [])
        with tempfile.TemporaryDirectory() as d:
            out = pathlib.Path(d) / 'm.json'
            ms.write(moves, out, self.doc['source'])
            self.assertEqual(out.read_text(encoding='utf-8'), self.path.read_text(encoding='utf-8'))


if __name__ == '__main__':
    unittest.main(verbosity=1)
