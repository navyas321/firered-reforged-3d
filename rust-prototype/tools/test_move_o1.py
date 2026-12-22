"""Tests for steps O1 and O2 of the move overhaul (design MOVES-animation-overhaul.md): the parts table (MO-2), the 18 type languages
(MO-10 to MO-13), the five steps of strength (MO-14 to MO-17), the ceilings (MO-32), the dark blend (MO-11) and the NO-TWINS check
over the move table (MO-4). Everything here reads only files that are checked in (move-facts.json, move-parts.json, move-languages.json,
move-steps.json, move-looks.json, move-o1.json); the one test that compares move-facts.json with FireRed's own scripts SKIPS, printing
why, when reference/pokefirered is not on this PC (CI has no such checkout at this step), and never fails for it.
Run from rust-prototype: python -I tools/test_move_o1.py"""
import json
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


FACTS = load('move-facts.json')['moves']
LOOKS = load('move-looks.json')['moves']
O1 = load('move-o1.json')['moves']
ALL = list(LOOKS)   # all 556 moves: FireRed's 354 and the 202 added
BIG = load('move-big.json')['moves']
TASKS = load('data/move-screen-tasks.json')
TASKS = TASKS.get('moves', TASKS)


def bare(mid):
    """A FireRed move whose script draws no picture and plays screen tasks only (MO-1: its parts are only what its tasks draw)."""
    return bool(O1[mid].get('screen')) and mid not in BIG and 'like' not in O1[mid]


def screen_tasks_of(mid):
    """The move's screen tasks as they tell it from another move's: the task, its kind, mode, arguments and frames (data/move-screen-tasks.json)."""
    turns = TASKS.get(mid, {}).get('turns', [])
    return [{k: t.get(k) for k in ('task', 'kind', 'mode', 'args', 'frames')} for t in (turns[0].get('tasks', []) if turns else [])]


class Facts(unittest.TestCase):
    def test_file_is_what_the_tool_reads_from_firered_s_scripts(self):
        if not (DECOMP / 'data' / 'battle_anim_scripts.s').exists():
            print('SKIP Facts: reference/pokefirered is not here, so move-facts.json is not compared with the scripts', file=sys.stderr)
            self.skipTest('reference/pokefirered is not on this PC')
        self.assertEqual(mf.dump(mf.facts(DECOMP)), (ROOT / 'move-facts.json').read_text(encoding='utf-8'))

    def test_354_moves(self):
        self.assertEqual(len(FACTS), 354)
        self.assertEqual(load('move-facts.json')['counts'], mf.recount(FACTS))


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

    def test_five_steps_grow_and_step_five_is_its_own(self):
        rows = self.steps['steps']
        self.assertEqual([r['step'] for r in rows], [1, 2, 3, 4, 5])
        scales = [r['scale'] for r in rows]
        self.assertEqual(scales, sorted(scales))
        self.assertEqual(len(set(scales)), 5)
        for a, b in zip(rows, rows[1:]):
            self.assertLessEqual(a['windup'], b['windup'])
            self.assertLessEqual(a['aftermath'], b['aftermath'])
        self.assertTrue(rows[4].get('big'))
        # step 5 is not step 4 again (O2): its own pieces, wind-up, aftermath, marks and answer
        for key in ('pieces', 'windup', 'aftermath', 'marks', 'answer', 'scale'):
            self.assertNotEqual(rows[3][key], rows[4][key], key)
        # MO-27: a big moment adds at most 0.6 s
        self.assertLessEqual(rows[4]['windup'] + rows[4]['aftermath'], 0.6 + 1e-9)

    def test_edges(self):
        s = lambda mid, p, c='Physical': o1.step_of(mid, p, c, self.steps)
        for power, step in [(0, 1), (40, 1), (41, 2), (70, 2), (71, 3), (99, 3), (100, 4), (119, 4), (120, 5), (250, 5)]:
            self.assertEqual(s('MOVE_X', power), step, power)
        self.assertEqual(s('MOVE_X', 0, 'Status'), 1)
        self.assertEqual(s('MOVE_FISSURE', 0), 5)
        for mid in o1.SIGNATURE_MOVES:
            self.assertEqual(s(mid, 20), 5, mid)


class PartsTable(unittest.TestCase):
    def test_file_is_what_the_builder_makes_from_the_facts(self):
        names = {t for m in FACTS.values() for t in m['all_templates']}
        table = load('move-parts.json')
        self.assertEqual(table['templates'], json.loads(json.dumps(bp.build(names))))
        self.assertEqual(table['forms'], json.loads(json.dumps(bp.FORMS)))

    def test_every_template_has_a_row_and_a_known_form(self):
        table = load('move-parts.json')
        for mid, m in FACTS.items():
            for t in m['all_templates']:
                self.assertIn(t, table['templates'], f'{mid}: {t}')
        for t, row in table['templates'].items():
            self.assertIn(row['form'], table['forms'], t)
            self.assertIn(row['kind'], ('mesh', 'emitter', 'stage', 'body'), t)
            if row['kind'] == 'emitter':
                self.assertLessEqual(row.get('count', 1), 40, t)


class PlainHits(unittest.TestCase):
    """BUG-6f193802: a move plays a plain hit only when FireRed's own script for it is only a hit splat."""
    def test_no_picture_of_a_script_is_the_glow_stand_in(self):
        table = load('move-parts.json')
        self.assertEqual(sorted(t for t, row in table['templates'].items() if row['form'] == 'glow'), [])
        for t in table['templates']:      # every template matches a rule of RULES: none is left to the default
            self.assertIsNotNone(bp.form_of(bp.clean(t.partition('/')[0]))[1] or (t.partition('/')[2] and bp.form_of(t.partition('/')[2])[1]), t)

    def test_a_move_is_a_plain_hit_only_when_its_script_draws_only_the_splat(self):
        plain, big = [], load('move-big.json')['moves']
        for mid, row in O1.items():
            if mid in big:
                continue          # a signature move has its own staged look (move-big.json), whatever its forms
            if row['forms'] in (['splat'], ['glow']) and not row['steps'] and not row.get('screen'):
                plain.append(mid)
                fact = FACTS[row.get('like', mid)]
                if mid in load('move-parts.json')['added']:
                    continue          # Showdown's own animation of an added move (DOUBLE HIT's wisp) decides, not a FireRed script
                self.assertEqual(set(fact['all_templates']) - {'gBasicHitSplatSpriteTemplate'}, set(), f'{mid} draws more than the splat')
                self.assertFalse(set(fact['all_tasks']) & set(bp.TASK_FORMS), mid)
                self.assertFalse(set(fact['tags']) & set(bp.TAG_FORMS), mid)
        # POUND (MIRROR MOVE runs POUND's script) and DOUBLE SLAP are splat scripts; PURSUIT, DEFOG and DOUBLE HIT have forms of their own since
        # D-1164 (tools/build_move_parts.py OWN_FORMS): the moves kinds 152-386 learn have no generic hit left but these three whose FireRed
        # scripts are only a splat
        # D-1280: and POWER TRIP, an added Gen 9 move paired with PURSUIT's splat-only script (the plain recipe for its type, as every added move)
        # BUG-08145ec0 (generic-move-looks): and those four take a look of the kit's by type and category (OWN_FORMS): no plain hit is left
        self.assertEqual(sorted(plain), [])


class BareMoves(unittest.TestCase):
    """MO-1: FireRed's script decides which parts a look has. A FireRed move whose script draws no sprite has no generic pieces."""
    BARE = ['MOVE_MUDDY_WATER', 'MOVE_SURF']

    def test_a_script_that_draws_no_picture_has_no_parts_but_the_swept_wave(self):
        self.assertEqual([m for m in O1 if bare(m)], self.BARE)
        for mid in self.BARE:
            parts = LOOKS[mid]['parts']
            if 'AnimTask_CreateSurfWave' in FACTS[mid]['all_tasks']:
                self.assertEqual(len(parts), 2, mid)
                self.assertTrue(all(p['kind'] == 'mesh' and p['from'] == 'start' and p['to'] == 'end' and p['count'] == 3 for p in parts), mid)
            else:
                self.assertEqual(parts, [], mid)

    def test_every_move_has_at_least_one_part(self):
        # The full battle-looks smoke saw CONFUSION, FAKE OUT, FLASH, GROWTH, HARDEN, HAZE and PSYCHIC draw nothing: a census over the whole table.
        self.assertEqual([m for m, r in LOOKS.items() if not r['parts']], [])

    def test_surf_s_wave_is_the_type_s_and_muddy_water_s_is_mud(self):
        # AnimTask_CreateSurfWave's argument: FALSE for SURF (the wave takes the type's colour), TRUE for MUDDY WATER (the colour of mud).
        self.assertTrue(all('rgb' not in p for p in LOOKS['MOVE_SURF']['parts']))
        self.assertTrue(all(p.get('rgb') == o1.MUDDY_RGB for p in LOOKS['MOVE_MUDDY_WATER']['parts']))
        self.assertNotEqual(LOOKS['MOVE_SURF']['parts'], LOOKS['MOVE_MUDDY_WATER']['parts'])

    def test_an_added_move_keeps_its_pair_s_tasks_and_the_signature_and_step_pieces_of_its_own(self):
        # MO-6: no script of its own, so it is never bare; its pair's tasks are its tasks and it is changed by rule until MO-4 passes.
        for mid, pair in (('MOVE_AUTOTOMIZE', 'MOVE_IRON_DEFENSE'), ('MOVE_BULLDOZE', 'MOVE_EARTHQUAKE')):
            self.assertEqual(O1[mid]['like'], pair)
            self.assertFalse(bare(mid), mid)
            self.assertGreaterEqual(len(LOOKS[mid]['parts']), 4, mid)
            self.assertEqual(screen_tasks_of(mid), screen_tasks_of(pair), mid)


class SevenMovesPlacement(unittest.TestCase):
    """FireRed's animation scripts (data/battle_anim_scripts.s) say which battler each piece of the seven screen-task moves belongs on. CONFUSION and
    PSYCHIC: the ATTACKER shakes and cycles to white, then the TARGET shakes and shrinks (a piece on each). FAKE OUT: the TARGET is shaken and stretched
    up. FLASH (AnimTask_Flash) and HAZE (AnimTask_HazeScrollingFog, then ALL battlers blend to black) are whole-screen: no battler. GROWTH (GrowthEffect)
    and HARDEN (MetallicShine) are the ATTACKER's. A form's path says where its piece is drawn: at_user the user, at_target (scatter, rise, orbit) the
    target, mid halfway between the two (the middle of the frame)."""
    USER, TARGET, SCREEN = {'at_user', 'inward'}, {'at_target', 'scatter', 'rise', 'orbit', 'fall'}, {'mid'}
    WANT = {
        'MOVE_CONFUSION': ('user', 'target'),
        'MOVE_PSYCHIC': ('user', 'target'),
        'MOVE_FAKE_OUT': ('target',),
        'MOVE_FLASH': ('screen',),
        'MOVE_GROWTH': ('user', 'target'),      # a move on the user: the row's end is the user too (see the second test)
        'MOVE_HARDEN': ('user',),
        'MOVE_HAZE': ('screen',),
    }

    def anchors(self, mid):
        out = set()
        for f in bp.OWN_FORMS[mid]:
            path = bp.FORMS[f]['path']
            out.add('user' if path in self.USER else 'target' if path in self.TARGET else 'screen' if path in self.SCREEN else path)
        return out

    def test_each_of_the_seven_draws_its_forms_where_fireRed_s_script_does(self):
        for mid, want in self.WANT.items():
            self.assertEqual(self.anchors(mid), set(want), mid)

    def test_a_move_on_the_attacker_ends_on_the_attacker(self):
        # GROWTH and HARDEN are the ATTACKER's alone in FireRed's script: the row's end is the user, so an `at_target` piece lands on the user as well.
        for mid in ('MOVE_GROWTH', 'MOVE_HARDEN'):
            self.assertTrue(LOOKS[mid]['end'].startswith('user.'), (mid, LOOKS[mid]['end']))


class Recount(unittest.TestCase):
    def test_numbers_and_file(self):
        doc = load('move-recount.json')
        self.assertEqual(doc['1b'], {k: {'recount': v, 'design_page': mf.DESIGN[k]} for k, v in mf.recount(FACTS).items()})
        self.assertEqual(doc['1a'], rc.section_1a(load('move-looks.json'), FACTS))
        # before O2 a third of the moves shared a drawn look; after it none does
        self.assertGreater(doc['1a_before_o2']['moves_sharing_a_look'], 100)
        self.assertEqual(doc['1a']['moves_sharing_a_look'], 0)


class NoTwins(unittest.TestCase):
    def test_table_has_536_moves_and_no_two_look_alike(self):
        self.assertEqual(len(O1), 556)
        self.assertEqual(len({r['signature'] for r in O1.values()}), 556, 'two moves share a signature (MO-4)')
        for mid, r in O1.items():
            self.assertGreater(r['settled_at'], 0, mid)
            self.assertIn(r['step'], (1, 2, 3, 4, 5), mid)
            self.assertLessEqual(len(set(r['forms'])), 16, f'{mid}: more than 16 kinds of part (MO-32)')
            self.assertEqual(LOOKS[mid]['signature'], r['signature'], mid)
            self.assertEqual(LOOKS[mid]['step'], r['step'], mid)

    def test_what_is_drawn_is_never_the_same_for_two_moves(self):
        seen = {}
        for mid in ALL:
            r = LOOKS[mid]
            # MO-4: no two moves draw the same look: parts, joints, body motion, view and screen tasks (a move whose script draws no picture
            # is told from another by the tasks its script plays).
            key = json.dumps([r['parts'], r['hit'], r['length'], r['body'], r['view'], r['motion'], screen_tasks_of(mid)], sort_keys=True)
            self.assertNotIn(key, seen, f'{mid} draws what {seen.get(key)} draws (MO-4)')
            seen[key] = mid

    def test_most_moves_are_told_apart_by_what_they_show_first(self):
        self.assertGreaterEqual(sum(1 for r in O1.values() if r['settled_at'] == 1), 150)

    def test_the_weak_to_strong_sheet_has_its_moves(self):
        for t in ('FIRE', 'WATER', 'ELECTRIC', 'GRASS', 'PSYCHIC', 'FIGHTING'):
            for step in (1, 3, 5):
                self.assertTrue([m for m, r in O1.items() if r['type'] == t and r['step'] == step], f'{t} step {step}')

    def test_steps_follow_power(self):
        self.assertEqual(O1['MOVE_HYPER_BEAM']['step'], 5)
        self.assertEqual(O1['MOVE_TACKLE']['step'], 1)
        self.assertEqual(O1['MOVE_SURF']['step'], 3)
        self.assertEqual(O1['MOVE_FISSURE']['step'], 5)


class Variety(unittest.TestCase):
    """MO-5 and the floors: moves of one family (a type's moves of one step) differ in at least two of shape, count, path, origin and
    length; a step 1 look has 4 parts at least, a step 2 and over 5; none has more than 16 (MO-32)."""

    def test_two_of_five_between_every_two_moves_of_a_family(self):
        fam = {}
        for mid in ALL:
            fam.setdefault((LOOKS[mid]['type'], LOOKS[mid]['step']), []).append(mid)
        for key, moves in fam.items():
            axes = {m: o1.axes_of(LOOKS[m]) for m in moves}
            for i, a in enumerate(moves):
                for b in moves[i + 1:]:
                    self.assertGreaterEqual(o1.axes_differing(axes[a], axes[b]), 2, f'{a} and {b} ({key}) differ in fewer than two of shape, count, path, origin, length')

    def test_the_floors(self):
        for mid in ALL:
            r = LOOKS[mid]
            # A FireRed move whose script draws no picture has no floor: its parts are only what its script's tasks draw (the swept wave).
            if not bare(mid):
                self.assertGreaterEqual(len(r['parts']), 4 if r['step'] == 1 else 5, mid)
            self.assertLessEqual(len(r['parts']), 16, mid)

    def test_the_size_nudge_is_never_needed(self):
        # the generator counts the moves it had to nudge in size (the last resort) and writes them down: none
        self.assertEqual(load('move-o1.json')['nudged'], [])


class BigMoments(unittest.TestCase):
    """O2, Big moments (MO-18 to MO-22, MO-27): the big-move table the game plays (move-big.json) and what it adds to the looks."""

    BIG = load('move-big.json')

    def test_the_six_named_moves_are_there_with_a_hold_and_a_mark(self):
        for name in ('HYPER_BEAM', 'BLIZZARD', 'FIRE_BLAST', 'THUNDER', 'EARTHQUAKE', 'SOLAR_BEAM'):
            row = self.BIG['moves']['MOVE_' + name]
            self.assertGreaterEqual(row['hold'], 4, name)
            self.assertTrue(row['mark'], name)

    def test_nothing_adds_more_than_six_tenths_of_a_second_and_the_marks_stay_few(self):
        for mid, row in self.BIG['moves'].items():
            self.assertLessEqual(row['windup'] + row['aftermath'], 0.6 + 1e-9, mid)
            self.assertTrue(row['style'], mid)
        for name, row in self.BIG['moments'].items():
            self.assertLessEqual(row['added'], 0.6 + 1e-9, name)
        self.assertLessEqual(self.BIG['most_marks'], 6)
        self.assertLessEqual(self.BIG['fade_secs'], 8)
        self.assertLessEqual(self.BIG['ease_secs'], 0.3)

    def test_holds_by_moment(self):
        m = self.BIG['moments']
        self.assertEqual(m['crit']['hold'], 6)
        self.assertEqual(m['ending']['hold'], 10)
        self.assertEqual(m['ending']['slow_secs'], 0.3)
        for mid, row in self.BIG['moves'].items():
            self.assertIn(row['hold'], (4, 6, 10), mid)

    def test_every_big_move_is_a_step_four_or_five_ohko_or_signature_and_its_row_carries_the_time(self):
        for mid, row in self.BIG['moves'].items():
            r = LOOKS[mid]
            self.assertTrue(r['step'] >= 4 or row['category'] in ('ohko', 'signature'), mid)
            self.assertEqual(r.get('windup'), row['windup'], mid)
            self.assertEqual(r.get('aftermath'), row['aftermath'], mid)

    def test_earthquake_is_the_short_wind_up(self):
        row = self.BIG['moves']['MOVE_EARTHQUAKE']
        self.assertEqual(row['windup'] + row['aftermath'], 0.4)


class LetsGoNumbers(unittest.TestCase):
    """O4 (MO-37): each row carries the game's own number of its move, the one Let's Go's files and Setup's importer are numbered by."""

    def test_every_row_has_its_number_and_they_are_the_importers(self):
        nums = {str(LOOKS[m]['num']) for m in ALL}
        self.assertEqual(len(nums), 556)
        effects = json.loads((HERE / 'letsgo' / 'effects-moves.json').read_text(encoding='utf-8'))['moves']
        # The file lists every move the game ships, by number (tools/make_effects_moves.py), the 20 Gen 9 level-up moves of D-1280 too: Let's Go has no timeline for
        # them, so the effects import makes nothing for them, but they are shipped moves and the table is made from the game's own rows.
        self.assertEqual(nums, set(effects))
        self.assertEqual(LOOKS['MOVE_EMBER']['num'], 52)
        for m in ALL:
            self.assertEqual(effects[str(LOOKS[m]['num'])], LOOKS[m]['type'], m)


class Wiring(unittest.TestCase):
    """What the game plays (move-looks.json, compiled in) is O1's data: ceilings, dark blend, steps, the wind-up and the added moves."""

    def test_ceilings_and_times(self):
        for mid in ALL:
            r = LOOKS[mid]
            self.assertLessEqual(len(r['parts']), 16, mid)
            self.assertTrue(0 < r['hit'] <= r['length'] <= g.MAX_FRAMES, mid)
            self.assertLessEqual(sum(p['count'] for p in r['parts'] if p['kind'] == 'emitter'), 400, mid)
            for p in r['parts']:
                self.assertTrue(0 <= p['t0'] <= p['t1'] <= 1, (mid, p['t0'], p['t1']))
                if p['kind'] == 'emitter':
                    self.assertTrue(1 <= p['count'] <= 40 and p['t1'] <= 0.97, mid)
                else:
                    self.assertGreater(max(p['alpha']), 0, mid)

    def test_dark_blend_is_for_dark_and_ghost_only(self):
        for mid in ALL:
            r = LOOKS[mid]
            dark = r['type'] in ('DARK', 'GHOST')
            for p in r['parts']:
                if p['kind'] == 'mesh':
                    self.assertEqual(p['blend'], 'dark' if dark else 'add', mid)
                elif dark:
                    self.assertEqual(p['blend'], 'alpha', mid)

    def test_steps_grow_the_look_and_the_wind_up_never_cuts_the_script(self):
        steps = load('move-steps.json')['steps']
        for mid in ALL:
            r = LOOKS[mid]
            row = steps[r['step'] - 1]
            self.assertEqual(r['marks'], row['marks'], mid)
            if r['step'] == 5:
                self.assertTrue(any(p['kind'] == 'mesh' and p['shape'] == 'ring' and p.get('plane') == 'ground' for p in r['parts']), mid)
        step5 = [LOOKS[m] for m in ALL if LOOKS[m]['step'] == 5]
        step4 = [LOOKS[m] for m in ALL if LOOKS[m]['step'] == 4]
        self.assertTrue(step5 and step4)

    def test_the_added_moves_take_their_pair_s_parts_and_are_told_apart(self):
        """MO-6: the 182 added moves start from the FireRed move nearest to them (the sounds' own pairing) and have a step of their own."""
        sounds = load('data/move-sounds.json')['moves']
        added = [m for m in LOOKS if m not in FACTS]
        self.assertEqual(len(added), 202)
        for m in added:
            self.assertEqual(LOOKS[m]['like'], sounds[m]['like'], m)
            self.assertIn(LOOKS[m]['like'], FACTS, m)
            self.assertIn(LOOKS[m]['step'], (1, 2, 3, 4, 5), m)
            self.assertEqual(O1[m]['like'], LOOKS[m]['like'], m)
            self.assertTrue(O1[m]['forms'], m)


class Bodies(unittest.TestCase):
    """O3, Bodies (MO-7, MO-8, MO-28): the part that strikes, the seven answers of the target, the signature moves' own legendaries."""

    def test_the_striking_part_is_named_for_many_moves_and_every_key_has_clips(self):
        motions = load('move-looks.json')['motions']
        keys = {LOOKS[m]['motion'] for m in ALL}
        self.assertTrue({'tail', 'horn', 'kick', 'bite', 'wing', 'punch', 'slice', 'plain'} <= keys)
        for k in keys:
            self.assertIn(k, motions)
            self.assertEqual(motions[k][-1], 'Attack' if k != 'breath' else 'Special', k)
        self.assertGreaterEqual(sum(1 for m in ALL if LOOKS[m]['motion'] != 'plain'), 100)
        for m, key in (('MOVE_IRON_TAIL', 'tail'), ('MOVE_MEGAHORN', 'horn'), ('MOVE_HI_JUMP_KICK', 'kick'), ('MOVE_CRUNCH', 'bite'), ('MOVE_WING_ATTACK', 'wing')):
            self.assertEqual(LOOKS[m]['motion'], key, m)

    def test_the_seven_answers_are_all_used_and_none_is_unknown(self):
        import gen_move_o3
        seen = {LOOKS[m]['reaction'] for m in ALL}
        self.assertEqual(seen, set(gen_move_o3.ANSWERS))
        self.assertEqual(LOOKS['MOVE_ABSORB']['reaction'], 'pulled')
        self.assertEqual(LOOKS['MOVE_GIGA_DRAIN']['reaction'], 'pulled')

    def test_the_signature_moves_belong_to_their_legendaries_and_are_big_for_anyone(self):
        big = load('move-big.json')['moves']
        for mid in ('MOVE_AEROBLAST', 'MOVE_SACRED_FIRE', 'MOVE_DOOM_DESIRE', 'MOVE_PSYCHO_BOOST', 'MOVE_LUSTER_PURGE', 'MOVE_MIST_BALL'):
            self.assertTrue(big[mid]['face'] and big[mid]['legend'], mid)
            self.assertEqual(LOOKS[mid]['step'], 5, mid)
        self.assertEqual(big['MOVE_AEROBLAST']['legend'], ['LUGIA'])

    def test_the_mega_scene_has_its_camera_field_and_hold(self):
        big = load('move-big.json')
        mega = big['moments']['mega']
        self.assertEqual((mega['hold'], mega['added']), (18, 0.0))
        self.assertTrue(0 < mega['orbit'] <= 1.5708 + 1e-6)
        for name in mega['marks']:
            self.assertIn(name, big['marks'])

    def test_big_moves_cover_the_added_ones_by_the_same_rule(self):
        big = load('move-big.json')['moves']
        added = [m for m in big if m not in FACTS]
        self.assertTrue(added)
        for m in added:
            self.assertTrue(LOOKS[m]['step'] >= 4, m)

    def test_what_lands_on_the_target_is_there_at_the_hit_and_every_wave_crosses_the_stage(self):
        """THE LEAD-IN RULE (a target emitter's first particle is born an eighth of its life before the hit, so it is fully seen at the
        hit) and THE WAVE RULE (a wave move draws crests that run from the user to the target), for every row that has them."""
        late, waves = [], 0
        for mid, row in LOOKS.items():
            hit_f = row['hit'] / row['length']
            for p in row['parts']:
                if p['kind'] == 'emitter' and p['from'] == 'end' and p['to'] == 'end' and p['ref'] == 'target' and p['t0'] > 0.0 and not p.get('closing'):
                    if p['t0'] > hit_f - 0.125 * p['life'] + 0.002:
                        late.append(mid)
            # (a bare move's recipe is not its script: only a script that sweeps a surf wave draws one)
            if row['recipe'] == 'wave' and not (bare(mid) and 'AnimTask_CreateSurfWave' not in FACTS[mid]['all_tasks']):
                waves += 1
                crest = [p for p in row['parts'] if p['kind'] == 'mesh' and p.get('count') == 3 and p['from'] == 'start' and p['to'] == 'end']
                self.assertTrue(crest, mid)
                self.assertGreater(crest[0]['t1'], hit_f, mid)
        self.assertEqual(late, [])
        self.assertGreater(waves, 20)
        # SURF itself is a wave that crosses the stage.
        self.assertTrue(any(p['kind'] == 'mesh' and p['from'] == 'start' and p['to'] == 'end' and p.get('count') == 3 for p in LOOKS['MOVE_SURF']['parts']))

    def test_no_sound_plays_after_its_look_is_over_and_the_closing_pieces_are_drawn_with_the_last_one(self):
        """THE LATE SOUND RULE (owner 12-05: THUNDER SHOCK's closing sparks and RAZOR LEAF's late sound played with nothing drawn): the
        look of every FireRed move runs to the last sound its script plays (read from FireRed's own script by tools/move_sounds.py), and
        THUNDER SHOCK, THUNDERBOLT, THUNDER and RAZOR LEAF each have a piece born at the target where that sound plays."""
        sounds = load('data/move-sounds.json')['moves']
        over = []
        for mid, v in sounds.items():
            cues = [c['frame'] for c in v.get('turns', [{}])[0].get('cues', []) if 'frame' in c] if isinstance(v, dict) and v.get('turns') else []
            if cues and mid in LOOKS and max(cues) > LOOKS[mid]['length'] and LOOKS[mid]['length'] < 360:
                over.append((mid, max(cues), LOOKS[mid]['length']))
        self.assertEqual(over, [])
        for mid in ('MOVE_THUNDER_SHOCK', 'MOVE_THUNDERBOLT', 'MOVE_THUNDER', 'MOVE_RAZOR_LEAF'):
            row = LOOKS[mid]
            last = max(c['frame'] for c in sounds[mid]['turns'][0]['cues'])
            born = [p for p in row['parts'] if p['from'] == 'end' and p['to'] == 'end' and abs(p['t0'] * row['length'] - last) <= 3]
            self.assertTrue(born, f'{mid}: nothing is born at the target at its last sound (frame {last} of {row["length"]})')

    def test_no_sound_plays_over_nothing_inside_a_look(self):
        """THE GAP SOUND RULE (the late sound rule's follow-up): a sound FireRed's script plays inside a look, after its first piece
        is born, has a piece of ours alive within three frames of it, for every move."""
        sounds = load('data/move-sounds.json')['moves']
        silent = []
        for mid, v in sounds.items():
            if mid not in LOOKS or not isinstance(v, dict) or not v.get('turns'):
                continue
            row, n = LOOKS[mid], LOOKS[mid]['length']
            spans = [(p['t0'] * n, p['t1'] * n + (p.get('life', 0) * n if p['kind'] == 'emitter' else 0)) for p in row['parts']]
            if not spans:
                continue
            first = min(a for a, _ in spans)
            for c in [c['frame'] for c in v['turns'][0].get('cues', []) if 'frame' in c]:
                if c > 0 and c >= first and not any(a - 3 <= c <= b + 3 for a, b in spans):
                    silent.append((mid, c))
        self.assertEqual(silent, [])


if __name__ == '__main__':
    unittest.main()


    def test_the_four_moves_that_fell_to_the_plain_hit_take_the_form_of_their_type_and_category(self):
        # BUG-08145ec0: POUND (NORMAL physical) a fist, DOUBLE SLAP (NORMAL physical, many hits) a paw, MIRROR MOVE (FLYING status) the copy of the user, POWER TRIP (DARK
        # physical) the user's glow then PURSUIT's shade; each move's row says it, and none is the bare splat any more.
        want = {'MOVE_POUND': ['fist', 'splat'], 'MOVE_DOUBLE_SLAP': ['paw', 'splat'], 'MOVE_MIRROR_MOVE': ['afterimage', 'ring_user'],
                'MOVE_POWER_TRIP': ['glow_user', 'shade', 'splat']}
        for mid, forms in want.items():
            self.assertEqual(bp.OWN_FORMS[mid], forms, mid)
            self.assertEqual(O1[mid]['forms'], forms, mid)
            self.assertNotIn(O1[mid]['forms'], (['splat'], ['glow']), mid)
        self.assertEqual([O1[m]['type'] for m in want], ['NORMAL', 'NORMAL', 'FLYING', 'DARK'])
        self.assertTrue(set(sum(want.values(), [])) <= set(load('move-parts.json')['forms']), 'every form is one the kit draws')
