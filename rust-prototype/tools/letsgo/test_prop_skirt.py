"""prop_skirt (BUG-3ef82d8b part 3): a column, flowerbed, stone, rock or block whose foot hangs over sloping ground is closed down to it."""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402
import prop_skirt as ps  # noqa: E402
import terrain  # noqa: E402
import test_riser_skirt as riser_tests  # noqa: E402

N = 24
SLOPE = 0.5


def ground(x, z):
    return SLOPE * z - 0.25      # rising to the south: the planter's north end is the high side of the air


def grid():
    g = [[SLOPE * (j + 0.5) - 0.25 - 0.0 for _ in range(N)] for j in range(N)]
    return g


def box(x0, x1, z0, z1, ybot, ytop):
    """Four side walls of a box (open top and bottom), two triangles each."""
    def wall(a, b):
        return [[(a[0], ybot, a[1]), (b[0], ybot, b[1]), (b[0], ytop, b[1])], [(a[0], ybot, a[1]), (b[0], ytop, b[1]), (a[0], ytop, a[1])]]
    pts = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
    return [t for i in range(4) for t in wall(pts[i], pts[(i + 1) % 4])]


def faces_of(mat, tris, node='n'):
    return [(mat, t, [(x / 3.0, y / 3.0) for x, y, z in t], node) for t in tris]


class Plan(unittest.TestCase):
    def test_1_a_planter_whose_north_end_hangs_is_closed_down_on_the_hanging_sides_only(self):
        y = ground(0, 8.0)                                   # level on the south end, 3 tiles over the ramp at the north end it floats
        piece = ps.pieces_of(faces_of('flowerbed01_01_area07_2|x', box(5.0, 6.0, 5.0, 8.0, y, y + 0.9)))
        self.assertEqual(len(piece), 1)
        got = ps.plan_piece(piece[0], ground)
        self.assertEqual(len(got), 3, 'the north edge and the two long edges hang; the south edge touches the ground')
        for a, b, ta, tb, bottom, n, s0, s1 in got:
            self.assertLess(bottom, min(ground(a[0], a[1]), ground(b[0], b[1])), 'it ends under the ground')
            self.assertAlmostEqual(ta, y)
        north = [f for f in got if f[0][1] == f[1][1]]
        self.assertEqual(len(north), 1)
        self.assertAlmostEqual(north[0][5][1], -1.0, msg='faces outward, to the north')

    def test_2_a_piece_that_hangs_on_every_side_a_piece_on_the_ground_and_other_kinds_are_left(self):
        high = ps.pieces_of(faces_of('flowerbed01_01|x', box(5.0, 6.0, 5.0, 6.0, ground(0, 6.0) + 2.0, ground(0, 6.0) + 2.9)))
        self.assertEqual(ps.plan_piece(high[0], ground), [], 'a lamp on a wall, a balcony box: no foot')
        flat = ps.pieces_of(faces_of('flowerbed01_01|x', box(5.0, 6.0, 5.0, 6.0, ground(0, 5.0), ground(0, 5.0) + 0.9)))
        self.assertEqual(ps.plan_piece(flat[0], ground), [], 'a piece that stands on the slope hangs less than 0.35 at most')
        y = ground(0, 8.0)
        for mat in ('fence01_01_area02|x', 'signboard01_01_area02|x', 'grass01_com_plane02|x', 'ship01_05_area09|x', 'tile01_area02|x', 'rooftile02_01_area02|x'):
            self.assertEqual(ps.pieces_of(faces_of(mat, box(5.0, 6.0, 5.0, 8.0, y, y + 0.9))), [], mat)
        for mat in ('column01_01_r023d02|x', 'stone01_area02|x', 'rock01_com|x', 'block01_area06|x', 'bm_flower01_x|x', 'flower01_com|x'):
            self.assertEqual(len(ps.pieces_of(faces_of(mat, box(5.0, 6.0, 5.0, 8.0, y, y + 0.9)))), 1, mat)

    def test_2b_a_planter_with_a_floor_is_closed_along_its_walls_and_not_across_its_floor(self):
        y = ground(0, 8.0)
        tris = box(5.0, 6.0, 5.0, 8.0, y, y + 0.9)
        tris += [[(5.0, y, 5.0), (6.0, y, 5.0), (6.0, y, 8.0)], [(5.0, y, 5.0), (6.0, y, 8.0), (5.0, y, 8.0)]]
        got = ps.plan_piece(ps.pieces_of(faces_of('flowerbed01_01|x', tris))[0], ground)
        self.assertEqual(len(got), 3, 'three wall edges hang; the floor diagonal is no wall')

    def test_2c_a_planter_of_sheets_that_share_no_corner_is_one_piece_and_two_apart_are_two(self):
        y = ground(0, 8.0)
        def sheets(x0):       # four walls with their own corners (nudged by a hair so none is shared)
            return [[(a + 1e-3 * i, b, c) for a, b, c in t] for i, t in enumerate(box(x0, x0 + 1.0, 5.0, 8.0, y, y + 0.9))]
        one = ps.pieces_of(faces_of('flowerbed01_01|x', sheets(5.0)))
        self.assertEqual(len(one), 1)
        got = ps.plan_piece(one[0], ground)
        self.assertGreaterEqual(len(got), 3)
        self.assertEqual(len(ps.pieces_of(faces_of('flowerbed01_01|x', sheets(5.0) + sheets(9.0)))), 2)

    def test_2d_a_loose_flower_a_fifth_of_a_tile_across_is_left(self):
        y = ground(0, 8.0)
        sprig = ps.pieces_of(faces_of('flower01_com|x', box(5.0, 5.2, 5.0, 5.2, ground(0, 5.1) + 0.35, ground(0, 5.1) + 0.45)))
        self.assertEqual(ps.plan_piece(sprig[0], ground), [])

    def test_3_two_pieces_of_one_node_are_two_pieces(self):
        y = ground(0, 8.0)
        tris = box(5.0, 6.0, 5.0, 8.0, y, y + 0.9) + box(10.0, 11.0, 5.0, 8.0, y, y + 0.9)
        self.assertEqual(len(ps.pieces_of(faces_of('flowerbed01_01|x', tris))), 2, 'a merged node of planters is read piece by piece')


class Apply(unittest.TestCase):
    def folder(self, mat, tris, **flags):
        folder = tempfile.mkdtemp()
        riser_tests.WriteAndApply.glb(None, folder, 'cave1_0.glb', {mat: tris})
        entry = dict(scenes=[dict(path='letsgo/cave1_0.glb')], heights='letsgo/cave1_height.json', **flags)
        json.dump(dict(cave1=entry), open(os.path.join(folder, 'scenery.json'), 'w'))
        json.dump(dict(res=1, width=N, height=N, grid=grid(), holes=[], buildings=[]), open(os.path.join(folder, 'cave1_height.json'), 'w'))
        return folder

    fm = dict(id='cave1', tiles=None, map_type='MAP_TYPE_CITY')

    def test_4_the_step_writes_one_file_in_the_pieces_own_material_and_names_it_in_the_entry(self):
        y = terrain.sample(1, grid(), 5.5, 8.0)
        folder = self.folder('flowerbed01_01_area07_2', box(5.0, 6.0, 5.0, 8.0, y, y + 0.9))
        self.assertTrue(ps.apply(folder, 'cave1', self.fm, log=lambda s: None))
        entry = json.load(open(os.path.join(folder, 'scenery.json')))['cave1']
        self.assertEqual(entry['scenes'][-1]['path'], 'letsgo/cave1_propskirt.glb')
        tris = hr.triangles_uv(os.path.join(folder, 'cave1_propskirt.glb'))
        self.assertGreaterEqual(len(tris), 6)
        self.assertEqual({m for m, _, _ in tris}, {'flowerbed01_01_area07_2'})
        for _, t, _ in tris:
            self.assertLessEqual(min(p[1] for p in t), terrain.sample(1, grid(), t[0][0], t[0][2]) + 0.01, 'down to the ground')
        # once: a second call leaves the file and the entry alone
        self.assertFalse(ps.apply(folder, 'cave1', self.fm, log=lambda s: None))
        self.assertEqual(len([e for e in json.load(open(os.path.join(folder, 'scenery.json')))['cave1']['scenes'] if e['path'].endswith('_propskirt.glb')]), 1)

    def test_5_a_fence_a_cave_and_a_map_on_firered_ground_are_left(self):
        y = terrain.sample(1, grid(), 5.5, 8.0)
        self.assertFalse(ps.apply(self.folder('fence01_01_area02', box(5.0, 6.0, 5.0, 8.0, y, y + 0.9)), 'cave1', self.fm, log=lambda s: None))
        for flag in (dict(cave=True), dict(ground='firered')):
            self.assertFalse(ps.apply(self.folder('flowerbed01_01', box(5.0, 6.0, 5.0, 8.0, y, y + 0.9), **flag), 'cave1', self.fm, log=lambda s: None), flag)


if __name__ == '__main__':
    unittest.main()
