"""Tests of the Let's Go trade scene reader (import_letsgo_trade.py): what the sequence names and the cameras' tracks.
usage: python -I tools/letsgo/test_lg_trade.py

The byte tests need no game file. The real-file test (the scene's three cameras join up end to start, which the game's own cut needs)
runs when Let's Go's RomFS is on the machine (env LETSGO_ROMFS, else the planning folder's lg-work/romfs) and is skipped otherwise; CI
has no game files."""
import os
import struct
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_trade as T

ROMFS = os.environ.get('LETSGO_ROMFS') or r'C:\Users\navya\Downloads\workspace\firered-build\lg-work\romfs'
HAVE_GAME = os.path.isfile(os.path.join(ROMFS, 'bin', 'demo', 'sequence', 'sd9130_trade.bseq'))


def text(s):
    b = s.encode('ascii') + b'\0'
    return b + b'\0' * (-len(b) % 4)


def head(start, end, track, op):
    return struct.pack('<IIII', start, end, track, op << 16)


class Sequence(unittest.TestCase):
    def test_a_path_belongs_to_the_record_before_it(self):
        d = b'SESD' + struct.pack('<III', 3, 0, 1095)
        d += head(5, 335, 10, 0x30) + text('data:/bin/demo/res/effect/sd9130_trade/a/model/a.gfbmdl')
        d += head(625, 1095, 12, 0x30) + text('data:/bin/demo/res/sd9130_trade/camera/sd9130_p1_s03_cam.gfbcama')
        d += head(129, 335, 50, 0x31) + text('Play_sd9130_trade_01') + struct.pack('<I', 0xFFFFFFFF)
        s = T.sequence(d)
        self.assertEqual(s['frames'], 1095)
        self.assertEqual([(p['path'].split('/')[-1], p['start'], p['end'], p['track']) for p in s['paths']],
                         [('a.gfbmdl', 5, 335, 10), ('sd9130_p1_s03_cam.gfbcama', 625, 1095, 12)])
        self.assertEqual([(c['name'], c['start']) for c in s['cues']], [('Play_sd9130_trade_01', 129)])


class Tracks(unittest.TestCase):
    def test_a_keyed_track_holds_each_key_until_the_next(self):
        self.assertEqual([v for _f, v in T.expand([(0, 1.), (3, 2.)], 5)], [1., 1., 1., 2., 2.])
        self.assertEqual([v for _f, v in T.expand([(0, 7.)], 3)], [7., 7., 7.])


@unittest.skipUnless(HAVE_GAME, "Let's Go's files are not on this machine")
class TheRealFiles(unittest.TestCase):
    def test_the_cameras_join_where_the_scene_cuts(self):
        """The sequence is one run of three parts: the first camera ends where the third begins and the third ends where the first began
        (the Pokemon goes out and comes back to the same stage), and each player's s03 starts where its s01 ended."""
        with tempfile.TemporaryDirectory() as out:
            m = T.build(ROMFS, out)
        self.assertEqual(m['frames'], 1095)
        c = m['cameras']
        near = lambda a, b: all(abs(x - y) < 0.02 for x, y in zip(a, b))
        for p in ('p1', 'p2'):
            self.assertTrue(near(c[p + '_s01']['position'][-1], c[p + '_s03']['position'][0]), p)
            self.assertTrue(near(c[p + '_s03']['position'][-1], c[p + '_s01']['position'][0]), p)
        self.assertEqual((c['p1_s01']['start'], c['p1_s02']['start'], c['p1_s03']['start']), (5, 335, 625))


class Present(unittest.TestCase):
    def test_no_scene_is_none_and_a_broken_one_raises(self):
        with tempfile.TemporaryDirectory() as romfs, tempfile.TemporaryDirectory() as out:
            self.assertIsNone(T.build_if_present(romfs, out))
            seq = os.path.join(romfs, T.DEMO, T.SEQUENCE)
            os.makedirs(os.path.dirname(seq))
            open(seq, 'wb').write(b'not a sequence')
            with self.assertRaises(Exception):
                T.build_if_present(romfs, out)


if __name__ == '__main__':
    unittest.main()
