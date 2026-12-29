"""Tests of the Let's Go move-effects reader and importer (lg_timeline.py, lg_particle.py, import_letsgo_effects.py).
usage: python -I tools/letsgo/test_lg_effects.py

The byte tests need no game file: each proved record is built by hand and read back. The real-timeline tests (EMBER ew052, WATER GUN
ew055, VINE WHIP ew022; expected values written below from the decoded examples of the earlier research, not from this reader's
output) run when Let's Go's RomFS is on the machine (env LETSGO_ROMFS, else the planning folder's lg-work/romfs) and are skipped
otherwise. CI does not have the game files, so there they are skipped; a developer's machine runs them and they fail on a wrong
value. The pure tests (everything but TheRealFiles) run in CI."""
import json
import os
import struct
import sys
import unittest

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import lg_particle as P
import lg_timeline as T
import import_letsgo_effects as E

ROMFS = os.environ.get('LETSGO_ROMFS') or r'C:\Users\navya\Downloads\workspace\firered-build\lg-work\romfs'
HAVE_GAME = os.path.isdir(os.path.join(ROMFS, 'bin', 'battle', 'waza', 'sequence'))


def padded(text, size):
    return text.encode('ascii') + b'\0' * (size - len(text))


def rec(start, end, track, op, params=b''):
    """One record: head (start, end, track, opcode) and the parameters padded to the opcode's first size."""
    n = T.OP_SIZES[op]
    return struct.pack('<IIII', start, end, track, op << 16) + params + b'\0' * (4 * n - len(params))


def timeline(records, first=0, last=100):
    return b'SESD' + struct.pack('<III', 3, first, last) + b''.join(records) + struct.pack('<I', 0xFFFFFFFF)


PARTICLE = 'data:/bin/battle/waza/particle/'
MODEL = 'data:/bin/battle/waza/model/'


def particle(start, end, track, path):
    return rec(start, end, track, T.PARTICLE, padded(PARTICLE + path, 256))


def place(frame, track, side, attach):
    return rec(frame, frame, track, T.PLACE, struct.pack('<II', side, attach))


class Records(unittest.TestCase):
    def test_a_particle_file_start(self):
        s = T.summarize(timeline([particle(20, 52, 8, 'ew052/ew052_fire_muzzle.ptcl')]))
        self.assertEqual(s['particles'], [dict(file='ew052/ew052_fire_muzzle.ptcl', start=20, end=52, handle=8, places=[])])
        self.assertEqual((s['first'], s['last']), (0, 100))

    def test_a_place_record_belongs_to_the_particle_of_its_track_running_at_its_frame_and_is_likely_only(self):
        s = T.summarize(timeline([
            particle(21, 74, 9, 'ew052/ew052_bullet.ptcl'), place(21, 9, 0, 2), place(22, 9, 1, 15),
            place(30, 7, 1, 5)]))                         # track 7 runs no particle: counted as skipped, not guessed
        self.assertEqual(s['particles'][0]['places'], [dict(frame=21, side=0, attach=2), dict(frame=22, side=1, attach=15)])
        self.assertEqual(s['skipped'], {'0x3a': 1})

    def test_an_effect_model_with_its_animation(self):
        s = T.summarize(timeline([
            rec(33, 66, 50, T.MODEL, padded(MODEL + 'ew002_hand/ew002_hand.gfbmdl', 256)),
            rec(33, 33, 50, T.MODEL_ANIM, padded(MODEL + 'anm/ew002_hand.gfbanmcfg', 256))]))
        self.assertEqual(s['models'], [dict(file='ew002_hand/ew002_hand.gfbmdl', start=33, end=66, handle=50,
                                           animation='anm/ew002_hand.gfbanmcfg', animation_start=33)])

    def test_a_models_states_are_the_motions_named_after_it(self):
        """A model's other motions stand beside its own, named after it; the move asks for one by name."""
        files = ['made_hand.gfbanm', 'made_hand_open.gfbanm', 'made_hand.gfbanmcfg', 'made_handsmade_clap.gfbanm', 'made_foot.gfbanm']
        self.assertEqual(E.state_anims(files, 'made_hand', 'made_hand.gfbanm'), ['made_hand_open', 'made_handsmade_clap'])
        self.assertEqual(E.state_anims(files, 'made_hand', None), ['made_hand', 'made_hand_open', 'made_handsmade_clap'])

    def test_a_camera_is_named_by_the_text_of_its_path_alone(self):
        """O4 (MO-37): a record whose text is a path under the camera folder names a camera at its frame, whatever its opcode; a record with
        no such text is not taken for one."""
        cam = 'data:/bin/battle/waza/camera/ew056_cam.bcam'
        s = T.summarize(timeline([rec(12, 40, 3, 0x2c, padded(cam, 256)), rec(5, 5, 0, 0x2e, padded('data:/else/ew056_cam.bcam', 256)), particle(1, 9, 1, 'a/a.ptcl')]))
        self.assertEqual(s['cameras'], [dict(frame=12, file='ew056_cam.bcam')])
        self.assertEqual(s['skipped'], {'0x2e': 1})
        self.assertEqual(T.summarize(timeline([particle(1, 9, 1, 'a/a.ptcl')]))['cameras'], [])

    def test_sound_cues_and_labels_are_read_as_timing_marks(self):
        s = T.summarize(timeline([rec(0, 0, 0, T.LABEL, padded('Waza_ew0052', 64)), rec(24, 24, 0, T.SOUND, padded('Play_SE_w0098', 64))]))
        self.assertEqual(s['labels'], [dict(frame=0, text='Waza_ew0052')])
        self.assertEqual(s['sounds'], [dict(frame=24, cue='Play_SE_w0098')])

    def test_every_other_record_is_counted_by_opcode_and_skipped(self):
        s = T.summarize(timeline([rec(0, 0, 0, 0x3e), rec(1, 1, 0, 0x3e), rec(2, 2, 0, 0x7d), particle(3, 9, 1, 'a/a_hit.ptcl')]))
        self.assertEqual(s['skipped'], {'0x3e': 2, '0x7d': 1})
        self.assertEqual(len(s['particles']), 1)

    def test_a_particle_record_whose_text_is_not_a_particle_path_is_not_guessed(self):
        s = T.summarize(timeline([rec(0, 5, 1, T.PARTICLE, padded('somewhere/else.ptcl', 256))]))
        self.assertEqual(s['particles'], [])
        self.assertEqual(s['skipped'], {'0x36': 1})

    def test_the_hit_part_is_the_earliest_part_whose_name_holds_hit_as_a_word(self):
        s = T.summarize(timeline([particle(10, 20, 1, 'x/x_white.ptcl'), particle(38, 60, 2, 'ew052/ew052_hit.ptcl'),
                                  particle(30, 40, 3, 'x/x_df_hit01.ptcl'), particle(12, 20, 4, 'x/x_hitch.ptcl')]))
        self.assertEqual(s['hit'], dict(frame=30, file='x/x_df_hit01.ptcl'))
        self.assertIsNone(T.summarize(timeline([particle(1, 2, 1, 'x/x_bullet.ptcl')]))['hit'])

    def test_a_file_that_does_not_reach_its_end_marker_is_refused(self):
        with self.assertRaises(T.TimelineError):
            T.summarize(timeline([particle(1, 2, 1, 'x/x.ptcl')])[:-8])
        with self.assertRaises(T.TimelineError):
            T.summarize(b'NOPE' + b'\0' * 40)

    def test_a_file_two_walks_reach_the_end_of_is_not_read_never_guessed(self):
        # op 0x05 may be 2 or 6 words long: with 2, the next 16 bytes are an op 0x00 head; with 6 they are its parameters
        head5 = struct.pack('<IIII', 0, 0, 0, 5 << 16)
        d = b'SESD' + struct.pack('<III', 3, 0, 0) + head5 + b'\0' * 8 + b'\0' * 16 + struct.pack('<I', 0xFFFFFFFF)
        with self.assertRaises(T.AmbiguousTimeline):
            T.parse(d, sizes={5: [2, 6], 0: [0]})
        first, last, records = T.parse(d, sizes={5: [2], 0: [0]})      # one length proved: one walk, read
        self.assertEqual([r.op for r in records], [5, 0])
        _f, _l, records = T.parse(d, sizes={5: [6], 0: [0]})
        self.assertEqual([r.op for r in records], [5])

    def test_the_ball_sequences_two_records_are_read_at_their_lengths(self):
        # 0x3d: a particle file put on a trainer's joint (15 words); 0x43: its length stretched to a point (7 words: trg, node,
        # base length, three axis flags, move). Three words would leave the last four read as a record of their own.
        place = struct.pack('<IIII', 11, 11, 7, 0x3d << 16) + struct.pack('<I', 4) + b'Waist'.ljust(56, b'\0')
        stretch = struct.pack('<IIII', 12, 22, 7, 0x43 << 16) + struct.pack('<IIf4I', 0, 15, 50.0, 0, 1, 1, 0)
        _, _, records = T.parse(timeline([place, stretch, stretch]))
        self.assertEqual([(r.op, len(r.params)) for r in records], [(0x3d, 60), (0x43, 28), (0x43, 28)])

    def test_an_opcode_whose_length_is_not_proved_is_an_error_for_that_timeline_only(self):
        with self.assertRaises(T.TimelineError):
            T.summarize(b'SESD' + struct.pack('<III', 3, 0, 0) + struct.pack('<IIII', 0, 0, 0, 0x1ff << 16) + struct.pack('<I', 0xFFFFFFFF))

    def test_every_opcode_has_one_length_and_it_is_one_of_the_candidates(self):
        for op, n in T.OP_SIZES.items():
            self.assertIsInstance(n, int)
            self.assertIn(n, T.OP_CANDIDATES[op])

    def test_the_move_of_a_timeline_by_its_file_name(self):
        self.assertEqual(T.move_of('ew052'), (52, None))
        self.assertEqual(T.move_of('ew013_attack'), (13, 'attack'))
        self.assertEqual(T.move_of('ew732_2'), (732, '2'))
        self.assertEqual(T.move_of('ew280_barrierbreak'), (280, 'barrierbreak'))
        self.assertIsNone(T.move_of('ee006'))


def block(slots, shows=(), cells=()):
    """An emitter block with texture slots [(picture id, count, table)]; `shows`: per slot (wrap across, wrap down, repeat) bytes;
    `cells`: per slot the (across, down) floats of its cells (none written: 0, as a block without them)."""
    b = bytearray(0xa80)
    for k, (pid, count, table) in enumerate(slots):
        struct.pack_into('<Q', b, P.SLOT_ID + P.SLOT_ID_STEP * k, pid)
        if k < len(cells):
            struct.pack_into('<2f', b, P.SLOT_CELLS + P.SLOT_CELLS_STEP * k, *map(float, cells[k]))
        if k < len(shows):
            b[P.SLOT_ID + P.SLOT_ID_STEP * k + P.SLOT_WRAP:P.SLOT_ID + P.SLOT_ID_STEP * k + P.SLOT_WRAP + 2] = bytes(shows[k][:2])
            b[P.SLOT_REPEAT + P.SLOT_REPEAT_STEP * k] = shows[k][2]
        o = P.SLOT_PATTERN + P.SLOT_PATTERN_STEP * k
        struct.pack_into('<ffIf', b, o, float(count), 2.0, 0, 1.0)
        struct.pack_into('<%dI' % len(table), b, o + 0x10, *table)
    return bytes(b)


def section(tag, size, child=None, nxt=None, data=0x20):
    none = 0xFFFFFFFF
    return tag.encode() + struct.pack('<IIIIIIHH', size, none if child is None else child, none if nxt is None else nxt, none, data, 0, 0, 0)


class Particles(unittest.TestCase):
    def test_a_slot_names_its_picture_frames_and_the_layout_square_cells_give(self):
        names = {7: 'fxpt_2_fire005_m', 9: 'fxpt_2_fire008_m'}
        infos = {'fxpt_2_fire005_m': dict(w=1024, h=128), 'fxpt_2_fire008_m': dict(w=1024, h=256)}
        b = block([(7, 8, list(range(8))), (9, 16, list(range(16))), (0, 0, [])])
        s0, s1 = P.slot_of(b, 0, names, infos), P.slot_of(b, 1, names, infos)
        self.assertEqual((s0['picture'], s0['frames'], s0['cells'], s0['across'], s0['down'], s0['layout']), ('fxpt_2_fire005_m', 8, 8, 8, 1, 'likely'))
        self.assertEqual((s1['cells'], s1['across'], s1['down']), (16, 8, 2))
        self.assertIsNone(P.slot_of(b, 2, names, infos))      # id 0 names no picture

    def test_a_picture_whose_cells_no_square_size_gives_is_unknown_never_guessed(self):
        self.assertIsNone(P.cell_layout(512, 512, 8))
        self.assertEqual(P.cell_layout(512, 512, 1), (1, 1))
        self.assertEqual(P.cell_layout(1024, 128, 8), (8, 1))
        b = block([(5, 8, list(range(8)))])
        s = P.slot_of(b, 0, {5: 'p'}, {'p': dict(w=512, h=512)})
        self.assertEqual((s['layout'], s['across'], s['down']), ('unknown', None, None))

    def test_a_slot_says_how_it_shows_its_picture_its_wraps_and_how_many_times_across_and_down(self):
        # FLAMETHROWER's muzzle: the 'flash' (a quarter of a round flash, mirror both ways, repeat 3), the 'fire' strip (clamp, once),
        # and a half drawn twice across (mirror across, clamp down, repeat 1)
        names = {4: 'fxpt_1_circle004_m', 7: 'fxpt_2_fire005_m', 9: 'fxpt_0_blur001_m'}
        infos = {'fxpt_1_circle004_m': dict(w=512, h=512), 'fxpt_2_fire005_m': dict(w=1024, h=128), 'fxpt_0_blur001_m': dict(w=256, h=512)}
        b = block([(4, 0, []), (7, 8, list(range(8))), (9, 0, [])], shows=[(0, 0, 3), (2, 2, 0), (0, 2, 1)])
        s0, s1, s2 = (P.slot_of(b, k, names, infos) for k in range(3))
        self.assertEqual((s0['wrap'], s0['repeat']), (['mirror', 'mirror'], [2, 2]))
        self.assertEqual((s1['wrap'], s1['repeat']), (['clamp', 'clamp'], [1, 1]))
        self.assertEqual((s2['wrap'], s2['repeat']), (['mirror', 'clamp'], [2, 1]))
        # the form each is saved in: the flash whole, the strip as it is (a sheet keeps its cells), the half with its mirror image
        self.assertEqual([E.form_of(s) for s in (s0, s1, s2)], ['mm', '', 'm1'])
        self.assertEqual(E.form_of(dict(s0, wrap=[None, 'mirror'])), '')      # an unknown wrap is never guessed
        b = block([(4, 0, [])], shows=[(5, 0, 0)])
        self.assertEqual(P.slot_of(b, 0, names, infos)['wrap'], [None, 'mirror'])

    def test_a_slot_divides_its_picture_into_the_cells_it_names_not_the_ones_its_frame_table_reaches(self):
        # BUG-740ff713: the fire strip 8 x 1; a round flash whose frame table runs to 8 is one cell; a tall strip of cells that are not square
        names = {7: 'fxpt_2_fire005_m', 4: 'fxpt_1_circle001_m', 9: 'fxpt_2_under004_m'}
        infos = {'fxpt_2_fire005_m': dict(w=1024, h=128), 'fxpt_1_circle001_m': dict(w=512, h=512), 'fxpt_2_under004_m': dict(w=512, h=1024)}
        b = block([(7, 5, list(range(5))), (4, 8, list(range(8))), (9, 6, list(range(6)))], cells=[(8, 1), (1, 1), (1, 8)])
        s0, s1, s2 = (P.slot_of(b, k, names, infos) for k in range(3))
        self.assertEqual((s0['across'], s0['down'], s0['cells'], s0['frames'], s0['layout']), (8, 1, 8, 5, 'read'))
        self.assertEqual((s1['across'], s1['down'], s1['cells'], s1['layout']), (1, 1, 1, 'read'))
        self.assertEqual((s2['across'], s2['down'], s2['cells'], s2['layout']), (1, 8, 8, 'read'))
        # the round flash is one picture, so its slot drawn twice both ways, mirrored, saves it whole (E.form_of); a sheet keeps its cells
        self.assertEqual(E.form_of(dict(s1, wrap=['mirror', 'mirror'], repeat=[2, 2])), 'mm')
        self.assertEqual(E.form_of(dict(s0, wrap=['mirror', 'mirror'], repeat=[2, 2])), '')
        # cells that are not whole numbers dividing the picture are not read: the frame table's guess stands
        b = block([(7, 8, list(range(8)))], cells=[(3, 1)])
        self.assertEqual(P.slot_of(b, 0, names, infos)['layout'], 'likely')

    def test_the_container_walk_and_names(self):
        # ESET at 0x40 holds one EMTR at 0x60; the emitter's block is the rest of its section
        d = bytearray(0x40) + section('ESET', 0x20 + 0x20, child=0x20, data=0x100)
        d[0:4] = b'VFXB'
        d += section('EMTR', 0x20 + 0xa80, data=0x20)
        d += bytearray(0xa80)
        struct.pack_into('<Q', d, 0x80 + P.SLOT_ID, 0)
        d[0x40 + 0x100 + 0x10:0x40 + 0x100 + 0x14] = b'fire'           # the set's name at its data + 0x10
        d[0x80 + 0x10:0x80 + 0x14] = b'ring'                           # the emitter's name at its data + 0x10
        r = P.read(bytes(d))
        self.assertEqual([(e['set'], e['name'], e['slots']) for e in r['emitters']], [('fire', 'ring', [])])
        self.assertEqual(P.texture_names(b'\0' * 16 + struct.pack('<QII', 5, 24, 4) + b'abc\0\0\0\0\0', dict(data=16, at=0, size=16 + 24)), {5: 'abc'})
        with self.assertRaises(P.ParticleError):
            P.read(b'NOPE' * 30)


def tiny_romfs(root):
    """A made-up RomFS: ew001 (a particle file and a sound), ew002 (an opcode whose length is not proved), ee610 (an event, damaged: listed, the import goes on)."""
    waza = os.path.join(root, 'bin', 'battle', 'waza')
    os.makedirs(os.path.join(waza, 'sequence'))
    os.makedirs(os.path.join(waza, 'particle', 'ew001'))
    with open(os.path.join(waza, 'sequence', 'ew001.bseq'), 'wb') as f:
        f.write(timeline([particle(5, 40, 3, 'ew001/ew001_hit.ptcl'), place(5, 3, 1, 5), rec(7, 7, 0, T.SOUND, padded('Play_SE_w0001', 64))]))
    with open(os.path.join(waza, 'sequence', 'ew002.bseq'), 'wb') as f:
        f.write(b'SESD' + struct.pack('<III', 3, 0, 0) + struct.pack('<IIII', 0, 0, 0, 0x1ff << 16) + struct.pack('<I', 0xFFFFFFFF))
    with open(os.path.join(waza, 'sequence', 'ee610.bseq'), 'wb') as f:
        f.write(b'damaged')
    d = bytearray(0x40) + section('ESET', 0x40, child=0x20, data=0x100) + section('EMTR', 0x20 + 0xa80, data=0x20) + bytearray(0xa80)
    d[0:4] = b'VFXB'
    d[0x40 + 0x100 + 0x10:0x40 + 0x100 + 0x14] = b'fire'
    d[0x80 + 0x10:0x80 + 0x14] = b'ring'
    with open(os.path.join(waza, 'particle', 'ew001', 'ew001_hit.ptcl'), 'wb') as f:
        f.write(bytes(d))


class Importer(unittest.TestCase):
    def test_a_second_run_writes_byte_identical_output_and_lists_what_it_could_not_read(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            root = os.path.join(tmp, 'romfs')
            tiny_romfs(root)
            outs = []
            for n in (1, 2):
                out = os.path.join(tmp, f'out{n}')
                os.makedirs(out)
                manifest, _seconds, _tl = E.build(root, out)
                outs.append(out)
            files = [sorted((dp[len(o):], f) for dp, _d, fs in os.walk(o) for f in fs) for o in outs]
            self.assertEqual(files[0], files[1])
            for _dp, f in files[0]:
                with open(os.path.join(outs[0] + _dp, f), 'rb') as a, open(os.path.join(outs[1] + _dp, f), 'rb') as b:
                    self.assertEqual(a.read(), b.read(), f)
            self.assertEqual([x['file'] for x in manifest['timelines_not_read']], ['ew002.bseq', 'ee610.bseq'])
            self.assertEqual(manifest['events'], {})
            self.assertEqual(list(manifest['moves']), ['1'])
            self.assertEqual(manifest['moves']['1']['parts']['main']['hit'], dict(frame=5, file='ew001/ew001_hit.ptcl'))


def status_romfs(root):
    """`tiny_romfs` with a status's own sequence, es006, and its particle file in a folder of its own."""
    tiny_romfs(root)
    waza = os.path.join(root, 'bin', 'battle', 'waza')
    os.makedirs(os.path.join(waza, 'particle', 'es006'))
    with open(os.path.join(waza, 'sequence', 'es006.bseq'), 'wb') as f:
        f.write(timeline([particle(0, 90, 3, 'es006/es006_confusion.ptcl'), place(0, 3, 1, 5)]))
    d = bytearray(0x40) + section('ESET', 0x40, child=0x20, data=0x100) + section('EMTR', 0x20 + 0xac0, data=0x20) + bytearray(0xac0)
    d[0:4] = b'VFXB'
    d[0x40 + 0x100 + 0x10:0x40 + 0x100 + 0x14] = b'fire'
    d[0x80 + 0x10:0x80 + 0x14] = b'duck'
    with open(os.path.join(waza, 'particle', 'es006', 'es006_confusion.ptcl'), 'wb') as f:
        f.write(bytes(d))


class Statuses(unittest.TestCase):
    def test_a_statuss_sequence_and_particle_file_are_taken_beside_the_moves(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            root, out = os.path.join(tmp, 'romfs'), os.path.join(tmp, 'out')
            status_romfs(root)
            os.makedirs(out)
            manifest, _seconds, _tl = E.build(root, out)
            self.assertEqual(list(manifest['statuses']), ['es006'])         # the six with no file are left out
            self.assertEqual(manifest['statuses']['es006']['parts']['main']['particles'][0]['file'], 'es006/es006_confusion.ptcl')
            self.assertIn('es006/es006_confusion.ptcl', manifest['particles'])
            self.assertEqual(list(manifest['moves']), ['1'])

    def test_a_stat_changes_two_sequences_are_taken_as_a_statuss_are(self):
        """Let's Go plays es008 for every stat's rise and es009 for every fall; each is made under its sequence's name."""
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            root, out = os.path.join(tmp, 'romfs'), os.path.join(tmp, 'out')
            status_romfs(root)
            waza = os.path.join(root, 'bin', 'battle', 'waza')
            with open(os.path.join(waza, 'particle', 'es006', 'es006_confusion.ptcl'), 'rb') as f:
                particles = f.read()
            for stem, name in (('es008', 'es008_up'), ('es009', 'es009_down')):
                os.makedirs(os.path.join(waza, 'particle', stem))
                with open(os.path.join(waza, 'particle', stem, name + '.ptcl'), 'wb') as f:
                    f.write(particles)
                with open(os.path.join(waza, 'sequence', stem + '.bseq'), 'wb') as f:
                    f.write(timeline([particle(0, 61, 0, '%s/%s.ptcl' % (stem, name)), place(0, 0, 1, 5)]))
            os.makedirs(out)
            manifest, _seconds, _tl = E.build(root, out)
            self.assertEqual(list(manifest['statuses']), ['es006', 'es008', 'es009'])
            self.assertEqual(manifest['statuses']['es009']['parts']['main']['particles'][0]['file'], 'es009/es009_down.ptcl')

    def test_setups_own_run_writes_both_of_a_stat_changes_made_files(self):
        """The manifest naming a sequence is not the made file: the maker Setup runs, with its gate, writes es008 and es009."""
        import tempfile
        from moves import made
        with tempfile.TemporaryDirectory() as tmp:
            root, out = os.path.join(tmp, 'romfs'), os.path.join(tmp, 'out')
            status_romfs(root)
            waza = os.path.join(root, E.WAZA)
            with open(os.path.join(waza, 'particle', 'es006', 'es006_confusion.ptcl'), 'rb') as f:
                particles = f.read()
            for stem, name in (('es008', 'es008_up'), ('es009', 'es009_down')):
                os.makedirs(os.path.join(waza, 'particle', stem))
                with open(os.path.join(waza, 'particle', stem, name + '.ptcl'), 'wb') as f:
                    f.write(particles)
                with open(os.path.join(waza, 'sequence', stem + '.bseq'), 'wb') as f:
                    f.write(timeline([particle(0, 61, 0, '%s/%s.ptcl' % (stem, name)), place(0, 0, 1, 5)]))
            os.makedirs(out)
            manifest, _seconds, _tl = E.build(root, out)
            done = made.make(waza, out, manifest)
            for stem in ('es008', 'es009'):
                self.assertIn(stem, done)
                self.assertTrue(os.path.isfile(os.path.join(out, 'made', stem + '.json')), stem)

    def test_a_statuss_made_file_is_written_under_its_sequences_name(self):
        import tempfile
        from moves import made
        with tempfile.TemporaryDirectory() as tmp:
            root, out = os.path.join(tmp, 'romfs'), os.path.join(tmp, 'out')
            status_romfs(root)
            os.makedirs(out)
            manifest, _seconds, _tl = E.build(root, out)
            asked, real = [], made.lg_particles.read
            made.lg_particles.read = lambda data, *a, **k: (asked.append(k.get('spins')), real(data, *a, **k))[1]
            try:
                self.assertEqual(made.make(os.path.join(root, E.WAZA), out, manifest, moves=['es006']), ['es006'])
            finally:
                made.lg_particles.read = real
            self.assertEqual(asked, [True])                                # a status's spin fields are read
            with open(os.path.join(out, 'made', 'es006.json'), encoding='utf-8') as f:
                held = json.load(f)
            self.assertEqual(list(held['files']), ['es006_confusion.ptcl'])
            made.prune(out, 'letsgo', set())                                # an older run's status file goes with its moves'
            self.assertEqual([n for n in os.listdir(os.path.join(out, 'made')) if n.endswith('.json')], [])


class Shown(unittest.TestCase):
    """A picture is saved as its slot shows it (FLAMETHROWER's hard-edged patch: the quarter of a flash, drawn as it is, put its
    light on two edges of the particle's square)."""

    @staticmethod
    def quarter():
        """A made-up quarter of a round flash: its light grows to the bottom-right corner (the flash's middle) and is gone well
        before the left and top edges."""
        from PIL import Image
        q = Image.new('L', (8, 8))
        for y in range(8):
            for x in range(8):
                q.putpixel((x, y), max(0, 255 - 50 * ((7 - x) + (7 - y))))
        return q

    def test_a_quarter_drawn_mirrored_twice_both_ways_is_saved_as_the_whole_flash_with_no_light_at_its_edges(self):
        from PIL import Image
        q = self.quarter()
        edges = lambda im: [im.getpixel((x, y)) for x in range(im.width) for y in range(im.height) if x in (0, im.width - 1) or y in (0, im.height - 1)]
        self.assertGreater(max(edges(q)), 200)              # as it is, its light is on its right and bottom edges: a hard edge
        whole = E.shown(q, 'mm')
        self.assertEqual(whole.size, q.size)                 # the picture's own size: it costs what it did
        self.assertEqual(max(edges(whole)), 0)
        self.assertEqual(whole.tobytes(), whole.transpose(Image.Transpose.FLIP_LEFT_RIGHT).tobytes())
        self.assertEqual(whole.tobytes(), whole.transpose(Image.Transpose.FLIP_TOP_BOTTOM).tobytes())
        self.assertEqual(max(whole.tobytes()), whole.getpixel((3, 3)))   # the light in the middle

    def test_an_axis_drawn_twice_is_the_picture_and_by_its_wrap_its_mirror_itself_or_its_edge(self):
        from PIL import Image
        strip = Image.new('L', (4, 1))
        strip.putdata([10, 20, 30, 40])
        twice = lambda form: list(E.shown(strip, form).tobytes())
        self.assertEqual(twice('m1'), [15, 35, 35, 15])     # 10 20 30 40 40 30 20 10, each two averaged
        self.assertEqual(twice('r1'), [15, 35, 15, 35])     # 10 20 30 40 10 20 30 40
        self.assertEqual(twice('c1'), [15, 35, 40, 40])     # 10 20 30 40 40 40 40 40
        self.assertEqual(list(E.shown(strip, "1m").tobytes()), [10, 20, 30, 40])   # down: one row and its mirror, averaged


class Rules(unittest.TestCase):
    def test_type_materials_are_the_pictures_a_types_moves_use_more_than_moves_in_general(self):
        pics = {1: {'fire', 'glow'}, 2: {'fire', 'glow'}, 3: {'fire', 'glow'}, 4: {'glow', 'water'}, 5: {'glow', 'water'}, 6: {'glow'}}
        types = {1: 'FIRE', 2: 'FIRE', 3: 'FIRE', 4: 'WATER', 5: 'WATER', 6: 'NORMAL'}
        m = E.type_materials(pics, types)
        self.assertEqual(m['FIRE']['pictures'], ['fire'])           # glow is used by everyone: no lift
        self.assertEqual(m['WATER']['pictures'], ['water'])
        self.assertEqual(m['NORMAL']['pictures'], [])               # one move: below TYPE_MIN_MOVES
        self.assertEqual(m['FIRE']['moves'], 3)

    def test_the_attach_table_counts_places_and_file_name_words(self):
        tl = {52: {'main': dict(particles=[dict(file='ew052/ew052_fire_muzzle.ptcl', places=[dict(side=0, attach=2)]),
                                           dict(file='ew052/ew052_hit.ptcl', places=[dict(side=1, attach=15)])])}}
        t = E.attach_table(tl)
        self.assertEqual(t[(0, 2)], dict(places=1, moves=1, words=[('fire', 1), ('muzzle', 1)]))
        self.assertEqual(t[(1, 15)]['words'], [('hit', 1)])

    def test_the_shipped_move_table_is_the_games_556_moves_of_eighteen_types(self):
        m = E.shipped_moves()
        self.assertEqual(len(m), 556)   # 536 + the 20 Gen 9 level-up moves of D-1280 (Let's Go has no timeline for them; they are shipped)
        self.assertEqual(len(set(m.values())), 18)
        self.assertEqual((m[52], m[55], m[22]), ('FIRE', 'WATER', 'GRASS'))

    def test_the_shipped_move_table_is_what_the_games_data_makes(self):
        import game_data
        data = game_data.data_dir(os.path.dirname(os.path.dirname(HERE)))
        if not (os.path.exists(os.path.join(data, 'modern.json')) and os.path.exists(os.path.join(data, 'battle_all.json'))):
            if os.environ.get('CI'):
                self.fail('CI has the game data at this step: effects-moves.json cannot be checked')
            self.skipTest('the game data is not on this machine')
        sys.path.insert(0, os.path.dirname(HERE))
        import make_effects_moves as M
        self.assertEqual(M.text(M.table()), open(os.path.join(HERE, 'effects-moves.json'), encoding='utf-8').read())


@unittest.skipUnless(HAVE_GAME, "Let's Go's files are not on this machine (set LETSGO_ROMFS)")
class TheRealFiles(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tl, cls.not_read = E.read_timelines(ROMFS)

    def test_ember(self):
        # decoded example ew052: 115 frames; muzzle 20-52 handle 8 at the attacker's attach 2; bullet 21-74 handle 9, attach 2
        # then, at frame 22, the target's attach 15; hit 38-115 handle 10 at the target's attach 15; sounds w0098 at 24, w0099 at 42
        s = self.tl[52]['main']
        self.assertEqual((s['first'], s['last']), (0, 115))
        got = [(p['file'], p['start'], p['end'], p['handle'], [(x['frame'], x['side'], x['attach']) for x in p['places']]) for p in s['particles']]
        self.assertEqual(got, [('ew052/ew052_fire_muzzle.ptcl', 20, 52, 8, [(20, 0, 2)]),
                               ('ew052/ew052_bullet.ptcl', 21, 74, 9, [(21, 0, 2), (22, 1, 15)]),
                               ('ew052/ew052_hit.ptcl', 38, 115, 10, [(38, 1, 15)])])
        self.assertEqual([(x['frame'], x['cue']) for x in s['sounds']], [(24, 'Play_SE_w0098'), (42, 'Play_SE_w0099')])
        self.assertEqual(s['hit'], dict(frame=38, file='ew052/ew052_hit.ptcl'))
        self.assertEqual(s['models'], [])

    def test_water_gun(self):
        # decoded example ew055: 104 frames; shot 35-104 handle 10 at the attacker's attach 2, then the target's attach 5 from
        # frame 36; df_hit 50-104 handle 8 at the target's attach 5; sounds w0104 at 31, w0105 at 50
        s = self.tl[55]['main']
        self.assertEqual((s['first'], s['last']), (0, 104))
        got = [(p['file'], p['start'], p['end'], [(x['frame'], x['side'], x['attach']) for x in p['places']]) for p in s['particles']]
        self.assertEqual(got, [('ew055/ew055_at_shot01.ptcl', 35, 104, [(35, 0, 2), (36, 1, 5)]), ('ew055/ew055_df_hit.ptcl', 50, 104, [(50, 1, 5)])])
        self.assertEqual([(x['frame'], x['cue']) for x in s['sounds']], [(31, 'Play_SE_w0104'), (50, 'Play_SE_w0105')])
        self.assertEqual(s['hit'], dict(frame=50, file='ew055/ew055_df_hit.ptcl'))

    def test_vine_whip(self):
        # decoded example ew022: 110 frames; the mazzle particle twice (two conditions) 18-56 at the attacker's attach 5; the
        # whip model twice, 20-85, with its animation; hit 61-91 at the target's attach 5; sounds w0046 at 20, w0047 at 56, w0048 at 62
        s = self.tl[22]['main']
        self.assertEqual((s['first'], s['last']), (0, 110))
        self.assertEqual([(p['file'], p['start'], p['end']) for p in s['particles']],
                         [('ew022/ew022_mazzle.ptcl', 18, 56)] * 2 + [('ew022/ew022_hit.ptcl', 61, 91)])
        self.assertEqual([[(x['frame'], x['side'], x['attach']) for x in p['places']] for p in s['particles']],
                         [[(18, 0, 5)], [(18, 0, 5)], [(61, 1, 5)]])
        self.assertEqual([(m['file'], m['start'], m['end'], m['animation']) for m in s['models']],
                         [('ew022_whip00_u/ew022_whip00_u.gfbmdl', 20, 85, 'anm/ew022_whip00_u.gfbanmcfg')] * 2)
        self.assertEqual([(x['frame'], x['cue']) for x in s['sounds']], [(20, 'Play_SE_w0046'), (56, 'Play_SE_w0047'), (62, 'Play_SE_w0048')])
        self.assertEqual(s['hit'], dict(frame=61, file='ew022/ew022_hit.ptcl'))

    def test_every_move_timeline_is_read_and_the_lengths_are_the_proved_ones(self):
        self.assertEqual(self.not_read, [])
        self.assertEqual(sum(len(parts) for parts in self.tl.values()), 253)
        seq = os.path.join(ROMFS, 'bin', 'battle', 'waza', 'sequence')
        files = []
        for name in sorted(os.listdir(seq)):
            with open(os.path.join(seq, name), 'rb') as f:
                files.append(f.read())
        self.assertEqual(T.derive_sizes(files), {op: [n] for op, n in T.OP_SIZES.items()})
        bad = []
        for name, data in zip(sorted(os.listdir(seq)), files):
            try:
                T.parse(data)
            except T.TimelineError:
                bad.append(name)
        self.assertEqual(bad, ['ee301.bseq'])
        read = {n: T.parse(d) for n, d in zip(sorted(os.listdir(seq)), files) if n in ('ee410.bseq', 'ee610.bseq', 'ee620.bseq')}
        self.assertEqual({n: (len(r[2]), r[1]) for n, r in read.items() if n != 'ee410.bseq'}, {'ee610.bseq': (67, 87), 'ee620.bseq': (71, 150)})
        self.assertEqual(len(read['ee410.bseq'][2]), 57)

    def test_flamethrowers_flash_is_a_quarter_drawn_mirrored_twice_both_ways_and_is_saved_whole(self):
        import tempfile
        r, m = E.read_particle(ROMFS, 'ew053/ew053_fire_muzzle.ptcl')
        try:
            flash = next(e for e in r['emitters'] if e['name'] == 'flash')['slots'][0]
            fire = next(e for e in r['emitters'] if e['name'] == 'fire')['slots'][0]
            self.assertEqual((flash['picture'], flash['wrap'], flash['repeat'], E.form_of(flash)), ('fxpt_1_circle004_m', ['mirror', 'mirror'], [2, 2], 'mm'))
            self.assertEqual((fire['picture'], fire['wrap'], fire['repeat'], E.form_of(fire)), ('fxpt_2_fire005_m', ['clamp', 'clamp'], [1, 1], ''))
            with tempfile.TemporaryDirectory() as tmp:
                saved = {}
                files = E.export_pictures(m, r, {('fxpt_1_circle004_m', 'mm')}, tmp, {}, saved)
                self.assertEqual(files, {('fxpt_1_circle004_m', 'mm'): 'fxpt_1_circle004_m-mm'})
                self.assertEqual(saved, {'fxpt_1_circle004_m-mm': dict(w=512, h=512)})
                from PIL import Image
                with Image.open(os.path.join(tmp, 'fxpt_1_circle004_m-mm.png')) as im:
                    light = im.convert('RGBA').split()[0]
                w, h = light.size
                edges = [light.getpixel((x, y)) for x in range(w) for y in (0, h - 1)] + [light.getpixel((x, y)) for x in (0, w - 1) for y in range(h)]
                self.assertLessEqual(max(edges), 8)             # no light at any edge of the particle's square
                self.assertGreater(light.getpixel((w // 2, h // 2)), 200)   # the flash's middle in the middle
        finally:
            m.close()

    def test_ember_particle_pictures_and_their_sheets(self):
        # fxpt_2_fire005_m is a 1024 x 128 strip of eight flames (the extracted picture shows eight): its emitter's slot says 8 frames
        r, m = E.read_particle(ROMFS, 'ew052/ew052_fire_muzzle.ptcl')
        try:
            fire = next(e for e in r['emitters'] if e['name'] == 'fire')
            sl = fire['slots'][0]
            self.assertEqual((sl['picture'], sl['frames'], sl['across'], sl['down'], sl['layout']), ('fxpt_2_fire005_m', 8, 8, 1, 'read'))
            self.assertEqual((r['pictures']['fxpt_2_fire005_m']['w'], r['pictures']['fxpt_2_fire005_m']['h']), (1024, 128))
        finally:
            m.close()

@unittest.skipUnless(HAVE_GAME, "Let's Go's files are not on this machine (set LETSGO_ROMFS)")
def test_no_made_card_says_its_emitter_s_turn_twice(tmp_path):
    """The world's and the moves' own files: a card with a `plane` holds in its `turn3` no turn equal to that plane's about x and y
    (BUG-5e1a7bb5: the leaving ship's stern sheet stood upright, its emitter's turn laid twice)."""
    import glob
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'world'))     # the maker's own modules
    from moves import lg_particles
    from world import made_effects

    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 't006gym01.json').write_text(json.dumps({'effects': [
        {'name': 'ef_gym03_spark_loop', 'file': 'bin/field/effect/particle/03_kuchiba/ef_gym03_spark_loop.ptcl'}]}), encoding='utf-8')
    made_effects.make(ROMFS, str(tmp_path), log=lambda line: None)
    told = json.loads((tmp_path / 'effects.json').read_text(encoding='utf-8'))
    rows = [(name, e) for name, effect in told['effects'].items() for e in effect['emitters']]
    for stem in ('ew019_gamen_line', 'ew059_gamen_line', 'ew060_at_beam', 'ew060_df_beam', 'ew103_df_hit01'):    # (ew143's winds hold the particle's own turn, 0x700, equal to the plane: said twice by the file)
        path, = glob.glob(os.path.join(ROMFS, 'bin', 'battle', 'waza', 'particle', stem.split('_')[0], stem + '.ptcl'))
        with open(path, 'rb') as f:
            rows += [(stem, e) for e in lg_particles.read(f.read())]
    assert any('plane' in e for _, e in rows)
    twice = [(name, e['name']) for name, e in rows if 'plane' in e and 'mesh' not in e and 'turn3' in e
             and all(abs(e['turn3'][k][0] - e['plane'][k]) < 0.001 and e['turn3'][k][1] == 0 for k in (0, 1))]
    assert not twice



if __name__ == '__main__':
    unittest.main(verbosity=1)


def test_the_manifest_keeps_an_emitters_fade_by_depth():
    """The particle file says smoke_out thins within 0.5 m of what is behind it; the manifest dropped it, so no made move held it."""
    smoke = E.manifest_emitter(dict(set='s', name='smoke_out', slots=[], soft=0.5), {})
    assert smoke == dict(set='s', name='smoke_out', slots=[], soft=0.5)
    assert 'soft' not in E.manifest_emitter(dict(set='s', name='flash', slots=[]), {})


def test_one_motion_not_named_play_is_recorded_for_the_move_that_asks_for_it():
    assert E.named_motions(['made_handsmade_clap']) == ['made_handsmade_clap']
    assert E.named_motions(['Play', 'made_open']) == ['Play', 'made_open']
    assert E.named_motions(['Play']) == [] and E.named_motions([]) == []


@pytest.mark.skipif(not os.path.isdir(os.path.join(ROMFS, 'bin')), reason="needs the game's files")
def test_superpower_s_strips_draw_no_card():
    """The one strip emitter of SUPERPOWER's muzzle set reads buf9 (BUG-5e1a7bf6)."""
    from moves import lg_particles
    with open(os.path.join(ROMFS, 'bin', 'battle', 'waza', 'particle', 'ew276', 'ew276_muzzle_under.ptcl'), 'rb') as f:
        made, = [e for e in lg_particles.read(f.read()) if e['name'] == 'Electric_Cylinder']
    assert made['draw'] == 'none' and made['trail']


def test_a_piece_that_only_carries_points_is_not_reported_as_a_model_not_made(tmp_path, monkeypatch, capsys):
    import import_letsgo_effects as fx
    def record(stem):
        return dict(file='model/%s.gfbmdl' % stem, animation=None, start=0, end=1)
    stems = ('made_locator00', 'made_locator', 'made_null_move01', 'made_ball')
    part = dict(first=0, last=1, hit=False, particles=[], models=[record(s) for s in stems], cameras=[], skipped={})
    monkeypatch.setattr(fx, 'shipped_moves', lambda: {1: 'normal'})
    monkeypatch.setattr(fx, 'read_timelines', lambda romfs: ({1: {'attack': part}}, []))
    monkeypatch.setattr(fx, 'read_status_timelines', lambda romfs, not_read: {})
    monkeypatch.setattr(fx, 'read_sequence_timelines', lambda romfs, names, not_read: {})
    monkeypatch.setattr(fx, 'make_models', lambda romfs, out, wanted: ({}, {s: 'picture is L' for s in wanted}))
    manifest = fx.build(str(tmp_path), str(tmp_path / 'out'))[0]
    said = capsys.readouterr().out
    assert manifest['models_not_made'] == ['made_ball']
    assert 'made_ball' in said
    assert 'locator' not in said and '_null' not in said
