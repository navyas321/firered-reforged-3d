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


class Actors(unittest.TestCase):
    def test_a_motion_worn_by_a_taller_person_keeps_its_way_and_raises_the_waist(self):
        motion = dict(frames=2, bones={'Origin': dict(trans=[(0, (723.0, 0.0, 784.0)), (1, (723.0, 0.0, 855.0))], rot=None),
                                       'Waist': dict(trans=[(0, (1.0, 50.0, 2.0))], rot=[(0, (0, 0, 0, 1))]), 'LLip': dict(trans=[(0, (9.0, 9.0, 9.0))], rot=None)})
        worn = T.worn_by(motion, 60.0, 50.0)['bones']
        self.assertEqual(worn['Origin']['trans'][1], (1, (723.0, 0.0, 855.0)))
        self.assertEqual(worn['Waist'], dict(trans=[(0, (1.0, 60.0, 2.0))], rot=[(0, (0, 0, 0, 1))]))
        self.assertIsNone(worn['LLip']['trans'])

    @unittest.skipUnless(HAVE_GAME, "no Let's Go here")
    def test_bill_comes_forward_out_of_the_smoke(self):
        import json
        with tempfile.TemporaryDirectory() as folder:
            out = os.path.join(folder, 'bill.glb')
            res = os.path.join(ROMFS, 'bin', 'demo', 'res', 'ev0330_masaki', 'tr0006', 'anime', 'ev0330_tr0006_motion01.gfbanm')
            T.actor(os.path.join(ROMFS, 'bin', 'archive', *T.ACTORS['tr0006'].split('/')) + '.gfpak', res, out)
            data = open(out, 'rb').read()
        size = struct.unpack_from('<I', data, 12)[0]
        doc, body = json.loads(data[20:20 + size]), data[28 + size:]
        origin = next(i for i, n in enumerate(doc['nodes']) if n.get('name') == 'Origin')
        clip = doc['animations'][0]
        way = next(c for c in clip['channels'] if c['target'] == dict(node=origin, path='translation'))
        a = doc['accessors'][clip['samplers'][way['sampler']]['output']]
        at = doc['bufferViews'][a['bufferView']].get('byteOffset', 0) + a.get('byteOffset', 0)
        first, last = struct.unpack_from('<3f', body, at), struct.unpack_from('<3f', body, at + 12 * (a['count'] - 1))
        self.assertAlmostEqual(first[0], 723.1, delta=0.2)
        self.assertGreater(last[2] - first[2], 60)


class AfterTheFirstFilm(unittest.TestCase):
    """What the stage moves, what it adds and who beside RED is drawn."""

    BONES = [dict(name='root', parent=-1), dict(name='cup01_01', parent=0, trans=(0.0, 0.0, 0.0)), dict(name='demo_model', parent=0, trans=(0.0, 0.0, 0.0)),
             dict(name='wall_edge', parent=2), dict(name='floor_00', parent=0), dict(name='lamp01_01', parent=0, trans=(0.0, 0.0, 0.0))]

    def test_every_part_under_demo_model_is_added_and_nothing_else(self):
        model = dict(bones=self.BONES, groups=[dict(bone=1), dict(bone=3), dict(bone=4)])
        self.assertEqual(T.added_parts(model), {'mesh_wall_edge'})

    def test_what_the_stage_moves_is_named_with_its_keys_in_metres(self):
        model = dict(bones=self.BONES, groups=[dict(bone=1), dict(bone=3), dict(bone=5)])
        still = lambda v: dict(trans=[(f, v) for f in (0, 1)])
        motion = dict(bones={'cup01_01': dict(trans=[(0, (800.0, 0.0, 0.0)), (135, (800.0, 0.0, 0.0)), (136, (0.0, 0.0, 0.0))]),
                             'demo_model': still((0.0, 0.0, 0.0)), 'lamp01_01': dict(trans=[(0, (0.0, 0.0, 0.0)), (538, (0.0, 0.0, 500.0))])})
        moved = T.stage_moves(model, motion)
        self.assertEqual(moved, [dict(nodes=['cup01_01'], keys=[[0, 8.0, 0.0, 0.0], [136, 0.0, 0.0, 0.0]]),
                                 dict(nodes=['lamp01_01', T.LAMP_IN_THE_ROOM], keys=[[0, 0.0, 0.0, 0.0], [538, 0.0, 0.0, 5.0]])])

    def test_an_added_part_wears_the_picture_of_its_material(self):
        from PIL import Image
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, 'a.glb')
            T.glb_write(path, dict(asset=dict(version='2.0'), buffers=[dict(byteLength=4)], bufferViews=[], materials=[dict(name='paper'), dict(name='glass')],
                                   meshes=[dict(primitives=[dict(material=0, attributes={})])], nodes=[dict(name='mesh_paper', mesh=0)]), bytearray(4))
            T.dress_parts(path, {'paper': Image.new('RGBA', (2, 2), (9, 9, 9, 255))})
            doc, body = T.glb_read(path)
        texture = doc['materials'][0]['pbrMetallicRoughness']['baseColorTexture']['index']
        view = doc['bufferViews'][doc['images'][doc['textures'][texture]['source']]['bufferView']]
        self.assertEqual(bytes(body[view['byteOffset']:view['byteOffset'] + 4]), b'\x89PNG')
        self.assertNotIn('pbrMetallicRoughness', doc['materials'][1])

    def test_pikachu_is_one_of_the_scenes_actors_with_its_own_motion(self):
        self.assertEqual(T.ACTORS.get('bd0001'), 'chara/data/bd/bd0001_00_pikachu')
        self.assertEqual(T.motion_name('bd0001', 'ev0330_bd0001'), 'ev0330_bd0001_motion01.gfbanm')
        self.assertEqual(T.motion_name('tr0001', 'ev0330_tr0001'), 'ev0330_tr0001_motion01_p.gfbanm')

    def test_a_plain_partner_wears_no_hairstyle_and_its_eyelids_are_up(self):
        names = ['bd0001_00_bodySkin', 'bd0001_00_eyelid00Skin', 'bd0001_00_tailSkin_vis', 'bd0001_01_tailSkin_vis',
                 'bd0001_00_hair00Skin_vis', 'bd0001_00_hair07Skin_vis']
        standing = {'bd0001_00_eyelid00Skin': False, 'bd0001_00_bodySkin': True}
        self.assertEqual(sorted(T.not_worn(names, standing)),
                         ['bd0001_00_eyelid00Skin', 'bd0001_00_hair00Skin_vis', 'bd0001_00_hair07Skin_vis', 'bd0001_01_tailSkin_vis'])
        self.assertEqual(T.not_worn(['tr0006_00_hairSkin', 'pm0033_00_bodySkin'], {}), set())

    def test_lets_gos_own_camera_is_kept_beside_the_turned_one(self):
        manifest = dict(camera=dict(position=[[0.0, 0.0, 0.0]] * 700, rotation=[[0.0, 0.0, 0.0, 1.0]] * 700), clips=[])
        T.own_camera(manifest)
        self.assertEqual(sorted(manifest['camera_own']), ['first', 'rotation'])
        self.assertEqual((manifest['camera_own']['first'], len(manifest['camera_own']['rotation'])), (600, 100))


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
