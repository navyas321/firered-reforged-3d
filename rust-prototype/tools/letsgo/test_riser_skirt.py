"""The riser skirt (riser_skirt.py, design RISER-SKIRT-1221 section 4) on made-up meshes: plates of ground, walls, FireRed tiles. No game files."""
import hashlib
import json
import math
import os
import random
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glb_merge  # noqa: E402
import harbour_rules as hr  # noqa: E402
import riser_skirt as rs  # noqa: E402
import wet_rules  # noqa: E402

N = 24


def quad(x0, z0, x1, z1, y):
    """Two up-facing triangles."""
    return [[(x0, y, z0), (x0, y, z1), (x1, y, z0)], [(x1, y, z1), (x1, y, z0), (x0, y, z1)]]


def wall(x0, z0, x1, z1, ya, yb, yc=None, yd=None):
    """A vertical (or leaning) quad from the line (x0,z0)-(x1,z1) at heights ya (a) .. yb (top); (yc, yd): the bottom's x shift not used."""
    a, b = (x0, ya, z0), (x1, ya, z1)
    c, d = (x1, yb, z1), (x0, yb, z0)
    return [[a, b, c], [a, c, d]]


def tiles(walkable_under=False, patch=None):
    rows = [['.'] * N for _ in range(N)]
    for z in range(8, 12):
        for x in range(8, 12):
            rows[z][x] = '.' if walkable_under else 'X'
    for (x, z), ch in (patch or {}).items():
        rows[z][x] = ch
    return [''.join(r) for r in rows]


def map_of(plates, solid, rows=None, ground=0.0, buildings=(), holes=(), grid=None, lips=()):
    fm = dict(id='t', tiles=rows or tiles(), map_type='MAP_TYPE_CITY')
    g = grid or [[ground] * N for _ in range(N)]
    return rs.Map(fm, plates, solid + plates + list(lips), g, 1, holes, buildings, lips)


def _cave(m):
    m.seams_only = True
    return m


def hill(y=2.0, x0=7.5, z0=7.5, x1=11.5, z1=11.5):
    return quad(x0, z0, x1, z1, y)


def sides(faces):
    out = set()
    for f in faces:
        nx, nz = f[5]
        out.add((round(nx), round(nz)))
    return out


def lean(x0, x1, z0, z1, y0, y1, gap=0.0):
    """A leaning band from (z0, y0) at its foot up to (z1, y1) at its top over x0..x1, in two pieces with `gap` between them (the cracks of a cliff's lip)."""
    mid = (x0 + x1) / 2
    out = []
    for xa, xb in ((x0, mid - gap / 2), (mid + gap / 2, x1)):
        out += [[(xa, y0, z0), (xb, y0, z0), (xb, y1, z1)], [(xa, y0, z0), (xb, y1, z1), (xa, y1, z1)]]
    return out


class LipSheet(unittest.TestCase):
    """Route 4's crack: a lower plate with an open rim (it gets a skirt), a higher plate behind it whose edge is a leaning band of pieces with cracks between them."""

    def stack(self, gap=0.03, upper_to=10.5, lip_z=(10.5, 11.0), lip_y=(3.0, 2.0)):
        low = quad(7.5, 7.5, 15.5, 13.5, 2.0)
        up = quad(7.5, 7.5, 15.5, upper_to, 3.0)
        lip = lean(7.5, 15.5, lip_z[1], lip_z[0], lip_y[1], lip_y[0], gap)
        return low + up, lip

    def rows(self):
        return tiles(patch={(x, z): 'X' for x in range(8, 16) for z in range(8, 14)})

    def sheets(self, faces, plates=None, lip=None):
        """The faces the lips added: the plan with the lip's pieces as leaning pieces minus the plan with them as plain solids."""
        base = rs.plan(map_of(plates, lip, rows=self.rows())) if plates is not None else []
        key = lambda f: f[:8]
        have = {key(f) for f in base}
        return [f for f in faces if key(f) not in have and f[4] == 2.0]

    def test_a_lip_band_over_a_skirted_rim_gets_a_sheet_behind_it_from_the_rim_up_to_the_lips_top(self):
        plates, lip = self.stack()
        faces = rs.plan(map_of(plates, [], rows=self.rows(), lips=lip))
        south = [f for f in faces if f[5] == (0.0, 1.0) or tuple(round(c, 6) for c in f[5]) == (0.0, 1.0)]
        self.assertTrue([f for f in south if f[4] == 0.0], 'the rim over the ground still has its skirt')
        sh = self.sheets(south, plates, lip)
        self.assertTrue(sh, 'a sheet stands behind the lip')
        for a, b, ta, tb, bottom, n, s0, s1, tri in sh:
            self.assertEqual((ta, tb), (3.0, 3.0))
            self.assertAlmostEqual(a[1], 10.5 - 0.03, 2, 'behind the highest piece of the lip, looking out')
            self.assertGreater(a[1], 9.0)

    def test_the_sheet_covers_every_crack_of_the_band_along_its_length(self):
        plates, lip = self.stack(gap=0.05)
        sh = self.sheets(rs.plan(map_of(plates, [], rows=self.rows(), lips=lip)), plates, lip)
        crack = 11.5
        self.assertTrue(any(min(f[0][0], f[1][0]) <= crack <= max(f[0][0], f[1][0]) for f in sh), 'a ray through the crack at x %g meets a sheet' % crack)
        xs = sorted(x for f in sh for x in (f[0][0], f[1][0]))
        self.assertLessEqual(xs[0], 8.5)
        self.assertGreaterEqual(xs[-1], 14.5)

    def test_no_lip_no_sheet_and_a_wall_is_no_lip(self):
        plates, _ = self.stack()
        self.assertEqual(self.sheets(rs.plan(map_of(plates, [], rows=self.rows())), plates, []), [])
        wall_up = wall(7.5, 10.5, 15.5, 10.5, 2.0, 3.0)
        self.assertEqual(self.sheets(rs.plan(map_of(plates, wall_up, rows=self.rows(), lips=wall_up)), plates, wall_up), [], 'a wall is no band of leaning pieces')

    def test_the_sheet_stays_inside_the_hill_never_over_the_ground_it_stands_under(self):
        plates, lip = self.stack(upper_to=9.0, lip_z=(10.5, 11.0))   # the upper plate ends before the lip's top: no plate over the sheet's place
        self.assertEqual(self.sheets(rs.plan(map_of(plates, [], rows=self.rows(), lips=lip)), plates, lip), [])
        low = quad(7.5, 7.5, 15.5, 13.5, 2.0)
        up = quad(7.5, 7.5, 15.5, 10.5, 2.5)
        lip = lean(7.5, 15.5, 11.0, 10.5, 2.0, 3.0, 0.03)             # a lip that rises over the plate behind it
        top = {f[2] for f in self.sheets(rs.plan(map_of(low + up, [], rows=self.rows(), lips=lip)), low + up, lip)}
        self.assertTrue(top and max(top) <= 2.5 + 1e-9, 'cut off at the plate it stands under: %s' % top)

    def test_a_lip_far_from_any_skirt_gets_none(self):
        plates, lip = self.stack(lip_z=(7.9, 8.4))                    # the band stands 5 tiles inside the skirted rim
        plates = quad(7.5, 7.5, 15.5, 13.5, 2.0) + quad(7.5, 7.5, 15.5, 7.9, 3.0)
        self.assertEqual(self.sheets(rs.plan(map_of(plates, [], rows=self.rows(), lips=lip)), plates, lip), [])

    def test_1_a_plate_over_a_lower_one_with_no_face_between_gets_a_skirt_from_rim_to_foot_looking_outward(self):
        m = map_of(hill(), [])
        faces = rs.plan(m)
        self.assertEqual(sides(faces), {(1, 0), (-1, 0), (0, 1), (0, -1)})
        self.assertGreaterEqual(len(faces), 60)
        for a, b, ta, tb, bottom, n, s0, s1, tri in faces:
            self.assertEqual((ta, tb, bottom), (2.0, 2.0, 0.0))
            mx, mz = (a[0] + b[0]) / 2 - 9.5, (a[1] + b[1]) / 2 - 9.5
            self.assertGreater(mx * n[0] + mz * n[1], 1.9, 'the face stands on the rim and looks away from the plate')

    def test_a_bend_of_the_rim_shares_one_point_between_the_two_faces_it_joins(self):
        # route4-gate-sky: each piece stood 0.03 inside the rim along ITS OWN normal, so two pieces of different normals met a bend with their ends 0.012 apart: a
        # crack of sky between the faces beside Route 4's gate (and an overlap at a corner of the other turn). The two ends are one point, the mitre of the two insets.
        for plates in (hill(), quad(7.5, 7.5, 11.5, 11.5, 2.0) + [[(11.5, 2.0, 11.5), (13.5, 2.0, 9.5), (11.5, 2.0, 9.5)]]):
            faces = rs.plan(map_of(plates, []))
            ends = [(i, p) for i, f in enumerate(faces) if len(f) == 9 and f[4] is not None for p in (f[0], f[1])]
            near = 0
            for i, p in ends:
                for j, q in ends:
                    if i < j and math.dist(p, q) < 0.1:
                        near += 1
                        self.assertLess(math.dist(p, q), 1e-9, 'two faces of one rim meet at a bend and their ends are %.4f apart: %s %s' % (math.dist(p, q), p, q))
            self.assertGreater(near, 0)

    def test_2_a_rim_with_a_riser_gets_none_straight_leaning_out_or_set_back(self):
        for lo_x, back in ((7.5, 7.5), (7.0, 7.5), (7.8, 7.8)):
            risers = []
            for (x0, z0, x1, z1) in ((None,) * 4,):
                pass
            # four walls round the plate: each from the foot (x lo) to the rim (x back)
            def side(px, qx, z0, z1):
                a, b = (px, 0.0, z0), (px, 0.0, z1)
                c, d = (qx, 2.0, z1), (qx, 2.0, z0)
                return [[a, b, c], [a, c, d]]
            solid = side(lo_x, back, 7.5, 11.5) + side(11.5 + (7.5 - lo_x), 11.5 + (7.5 - back) if back != 7.8 else 11.2, 7.5, 11.5)
            solid += [[(x, y, z) for (x, y, z) in (t[0][2], t[0][0], t[0][1])] for t in []]
            # the north and south sides
            def zside(pz, qz, x0, x1):
                a, b = (x0, 0.0, pz), (x1, 0.0, pz)
                c, d = (x1, 2.0, qz), (x0, 2.0, qz)
                return [[a, b, c], [a, c, d]]
            solid += zside(lo_x, back, 7.5, 11.5) + zside(11.5 + (7.5 - lo_x), 11.5 + (7.5 - back) if back != 7.8 else 11.2, 7.5, 11.5)
            m = map_of(hill(), solid)
            self.assertEqual(rs.plan(m), [], 'riser from %s to %s' % (lo_x, back))

    def test_3_routes_4_shape_one_skirt_top_to_ground_none_on_the_middle_rim(self):
        top = hill(3.0)
        mid = quad(8.0, 8.0, 11.0, 11.0, 2.0)
        m = map_of(top + mid, [])
        faces = rs.plan(m)
        self.assertTrue(faces)
        self.assertEqual({(f[2], f[4]) for f in faces}, {(3.0, 0.0)}, 'from the top rim to the ground; none from the middle plate (it lies under the top one)')

    def test_4_the_property_no_ray_from_under_a_plate_leaves_and_a_plate_with_all_its_risers_makes_no_face(self):
        plate = hill()
        faces = rs.plan(map_of(plate, []))
        closed = plate + _skirt_tris(faces)
        open_ = plate
        eyes = [(9.5, y, 9.5) for y in (0.5, 1.0, 1.5)] + [(8.2, 1.0, 8.2), (10.8, 0.6, 10.8)]
        self.assertTrue(_leaks(open_, eyes), 'without the skirt rays leave under the plate (the stub makes no face)')
        self.assertFalse(_leaks(closed, eyes), 'with it none does')

    def test_5_a_seam_at_one_height_is_no_rim_and_a_step_of_a_quarter_or_less_gets_none(self):
        two = quad(7.5, 7.5, 9.5, 11.5, 2.0) + quad(9.5, 7.5, 11.5, 11.5, 2.0)
        three = quad(7.5, 7.5, 9.25, 11.5, 2.0) + quad(9.5, 7.5, 11.5, 11.5, 2.0)      # shared line not at the same vertices
        for plates in (two, quad(7.5, 7.5, 9.5, 11.5, 2.0) + [t for t in quad(9.5, 7.5, 11.5, 11.5, 2.0)] + quad(9.25, 7.5, 9.5, 11.5, 2.0)):
            faces = rs.plan(map_of(plates, []))
            self.assertFalse([f for f in faces if 9.2 <= f[0][0] <= 9.8 and abs(f[0][0] - f[1][0]) < 1e-6], 'no skirt along the seam')
        self.assertEqual(rs.plan(map_of(hill(0.25), [])), [])
        self.assertEqual(rs.plan(map_of(hill(0.2), [])), [])

    def test_5a_outdoors_a_small_step_between_two_plates_stays_a_seam(self):
        faces = rs.plan(map_of(quad(7.5, 7.5, 9.5, 11.5, 2.0) + quad(9.5, 7.5, 11.5, 11.5, 2.09), []))
        self.assertFalse([f for f in faces if 9.3 <= f[0][0] <= 9.7 and abs(f[0][0] - f[1][0]) < 1e-6], 'no skirt outdoors')

    def test_5b_two_floor_pieces_that_meet_at_a_small_step_get_a_thin_skirt_on_the_higher_piece(self):
        """vr3f-crack: Victory Road 3F's two floor pieces meet at z 11.5 with 0.09 between them; nothing closed the step and a ray under the higher piece saw the dark."""
        low, high = quad(7.5, 7.5, 9.5, 11.5, 2.0), quad(9.5, 7.5, 11.5, 11.5, 2.09)
        cave = map_of(low + high, [])
        cave.seams_only = True
        faces = rs.plan(cave)
        along = [f for f in faces if 9.3 <= f[0][0] <= 9.7 and abs(f[0][0] - f[1][0]) < 1e-6]
        self.assertTrue(along, 'a skirt along the step')
        self.assertTrue(all(f[5] == (-1, 0) for f in along), 'looking toward the lower piece')
        self.assertTrue(all(abs(f[2] - 2.09) < 1e-6 and f[4] <= 2.0 for f in along), 'from the higher rim down to the lower piece')
        for hairline in (2.01, 2.0):
            self.assertFalse([f for f in rs.plan(_cave(map_of(low + quad(9.5, 7.5, 11.5, 11.5, hairline), []))) if 9.3 <= f[0][0] <= 9.7 and abs(f[0][0] - f[1][0]) < 1e-6], 'a step of a hair or none is a seam')

    def test_5c_a_cave_gets_only_the_small_step_skirt_and_no_rim_skirt(self):
        low, high = quad(7.5, 7.5, 9.5, 11.5, 2.0), quad(9.5, 7.5, 11.5, 11.5, 2.09)
        cave = map_of(low + high, [])
        cave.seams_only = True
        faces = rs.plan(cave)
        self.assertTrue([f for f in faces if 9.3 <= f[0][0] <= 9.7 and abs(f[0][0] - f[1][0]) < 1e-6], 'the step is closed in a cave too')
        self.assertEqual([f for f in faces if not (9.3 <= f[0][0] <= 9.7 and abs(f[0][0] - f[1][0]) < 1e-6)], [], 'a cave plate rim over a drop gets no skirt')
        hill_cave = map_of(hill(), [])
        hill_cave.seams_only = True
        self.assertEqual(rs.plan(hill_cave), [])
        self.assertTrue(rs.cave_of({'cave': True}, {}) and rs.cave_of({}, {'map_type': 'MAP_TYPE_UNDERGROUND'}) and not rs.cave_of({'cave': True, 'ground': 'firered'}, {}) and not rs.cave_of({}, {'map_type': 'MAP_TYPE_CITY'}))

    def test_5d_the_setup_row_names_the_caves_whose_files_have_a_small_step(self):
        """THE RULE THAT NAMES THE ROW'S MAPS: a cave whose floor pieces meet at a step over SEAM_STEP and within CONT_TOL (read_map and plan over the files 1.3.0 made, with
        and without the rule): cerulean_cave_1f/2f, mt_moon_b2f, rock_tunnel_b1f, seafoam_islands_1f/b1f/b2f/b3f, victory_road_1f/2f/3f."""
        row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                           'two-floor-pieces-of-a-cave-that-meet-at-a-small-step-are-closed.json')
        j = json.load(open(row, encoding='utf-8'))
        self.assertEqual(j['at'], '1.3.2')
        self.assertEqual(j['areas'], ['cerulean_cave_1f', 'cerulean_cave_2f', 'mt_moon_b2f', 'rock_tunnel_b1f', 'seafoam_islands_1f', 'seafoam_islands_b1f',
                                      'seafoam_islands_b2f', 'seafoam_islands_b3f', 'victory_road_1f', 'victory_road_2f', 'victory_road_3f'])

    def test_6_water_a_walked_cell_or_warp_under_a_door_box_and_a_ledge_stop_it(self):
        west = lambda faces: [f for f in faces if f[5] == (-1, 0)]
        self.assertEqual(west(rs.plan(map_of(hill(), [], rows=tiles(patch={(7, z): 'W' for z in range(7, 13)})))), [], 'water')
        self.assertEqual(rs.plan(map_of(hill(), [], rows=tiles(walkable_under=True))), [], 'a walked cell 2 under the plate: a way under')
        self.assertEqual(rs.plan(map_of(hill(), [], buildings=[(7.0, 12.0, 7.0, 12.0, 5.0)])), [], 'inside a placed building')
        self.assertEqual(west(rs.plan(map_of(hill(), [], rows=tiles(patch={(7, z): 'L' for z in range(7, 13)})))), [], 'a ledge')
        warp = map_of(hill(), [])
        warp.warps = {(8, 9)}                                     # a blocked cell with a warp (a cave mouth) under the rim's inner side
        got = west(rs.plan(warp))
        self.assertTrue(got and not [f for f in got if 8.5 <= (f[0][1] + f[1][1]) / 2 < 9.5], 'none where the warp is, the rest stays')

    def test_7_a_fill_stone_or_leaves_in_front_do_not_close_a_rim(self):
        # the made file is read by apply (class test below); here: what Map is handed as `solid` decides, and apply leaves stones and leaves out of it
        stone = quad(6.0, 7.5, 7.0, 11.5, 1.0)          # a flat stone beside the rim at one height only
        faces = rs.plan(map_of(hill(), stone))
        self.assertTrue([f for f in faces if f[5] == (-1, 0)], 'a stone that fills one height leaves the others open')

    def test_9_a_rim_that_faces_no_walked_cell_within_twelve_tiles_gets_none(self):
        rows = [''.join('X' if (x < 8 or x > 11 or z < 8 or z > 11) else 'X' for x in range(N)) for z in range(N)]
        self.assertEqual(rs.plan(map_of(hill(), [], rows=rows)), [])

    def test_10_over_a_hole_the_game_fills_the_foot_is_the_height_grid_and_past_the_edge_the_edges_height(self):
        grid = [[0.0] * N for _ in range(N)]
        for z in range(N):
            for x in range(0, 8):
                grid[z][x] = 1.0                            # the game's ground west of the plate stands at 1
        faces = rs.plan(map_of(hill(), [], grid=grid))
        west = [f for f in faces if f[5] == (-1, 0)]
        self.assertTrue(west and {f[4] for f in west} == {1.0})
        self.assertEqual(map_of(hill(), [], grid=grid).foot(-3.0, 4.0, 1.9), 1.0, "past the map's edge the edge's own height (the game's border ground)")

    def test_10a_the_height_grid_is_no_foot_where_a_drawn_sheet_lies_far_under_it_and_no_hole_is_filled(self):
        """Route 4 (card route4-ground): the game's height grid climbs a cliff as a slope (here 1.9, a hand's breadth under the rim) where the model's own sheet lies 1.5 lower
        and nothing is drawn between. The grid was taken for the foot, the rim read as a step of 0.1 ('low') and got no skirt: the sky shows between the two sheets."""
        grid = [[0.0] * N for _ in range(N)]
        for z in range(N):
            for x in range(0, 8):
                grid[z][x] = 1.9                            # the walked slope west of the plate, not drawn
        low = quad(3.5, 7.5, 7.4, 11.5, 0.5)                # the model's own sheet down there
        m = map_of(hill() + low, [], grid=grid)
        self.assertEqual(m.foot(7.0, 9.0, 1.98), 0.5, 'the drawn sheet is the foot, not the grid over it')
        west = [f for f in rs.plan(m) if f[5] == (-1, 0)]
        self.assertTrue(west and {f[4] for f in west} == {0.5}, 'the west rim gets a skirt down to the drawn sheet')
        filled = map_of(hill() + low, [], grid=grid, holes=[[x < 8 for x in range(N)] for _ in range(N)])
        self.assertEqual(filled.foot(7.0, 9.0, 1.98), 1.9, 'where the game fills the ground the grid is still the foot')

    def test_10b_a_rim_over_ground_the_game_fills_gets_a_skirt_when_the_fill_lies_lower_than_a_step(self):
        """Route 4 (card route4-ground): the game draws its own ground over the model's holes, at the height grid; a rim that stands a step or less over it needs no wall,
        but one that stands more over it (1.0 here) was skipped as 'game ground' too, and a ray between the rim and the fill went on under the plate to the sky."""
        holes = [[x < 8 for x in range(N)] for _ in range(N)]
        for drop, expect in ((1.0, True), (0.2, False)):
            grid = [[0.0] * N for _ in range(N)]
            for z in range(N):
                for x in range(0, 8):
                    grid[z][x] = 2.0 - drop
            west = [f for f in rs.plan(map_of(hill(), [], grid=grid, holes=holes)) if f[5] == (-1, 0)]
            if expect:
                self.assertTrue(west and {f[4] for f in west} == {0.75}, 'a rim 1.0 over the fill gets a skirt down to the grid under it (0.75 a quarter tile out, the grid is interpolated)')
            else:
                self.assertFalse(west, 'a rim 0.2 over the fill (a step) gets none')

    def test_a_rim_longer_than_half_a_tile_only(self):
        small = quad(7.5, 7.5, 8.5, 8.5, 2.0)               # a 1 tile plate: kept (MIN_PLATE), its sides 1 tile each
        self.assertTrue(rs.plan(map_of(small, [])))
        tiny = quad(7.5, 7.5, 8.0, 8.0, 2.0)                # under a tile: no plate
        self.assertEqual(rs.plan(map_of(tiny, [])), [])


def _skirt_tris(faces):
    out = []
    for a, b, ta, tb, bottom, n, s0, s1, tri in faces:
        out += [[(a[0], bottom, a[1]), (b[0], bottom, b[1]), (b[0], tb, b[1])], [(a[0], bottom, a[1]), (b[0], tb, b[1]), (a[0], ta, a[1])]]
    return out


def _hit(tris, o, d, far=20.0):
    for t in tris:
        e1 = [t[1][i] - t[0][i] for i in range(3)]
        e2 = [t[2][i] - t[0][i] for i in range(3)]
        p = (d[1] * e2[2] - d[2] * e2[1], d[2] * e2[0] - d[0] * e2[2], d[0] * e2[1] - d[1] * e2[0])
        det = sum(e1[i] * p[i] for i in range(3))
        if abs(det) < 1e-12:
            continue
        s = [o[i] - t[0][i] for i in range(3)]
        u = sum(s[i] * p[i] for i in range(3)) / det
        q = (s[1] * e1[2] - s[2] * e1[1], s[2] * e1[0] - s[0] * e1[2], s[0] * e1[1] - s[1] * e1[0])
        v = sum(d[i] * q[i] for i in range(3)) / det
        w = sum(e2[i] * q[i] for i in range(3)) / det
        if u >= -1e-9 and v >= -1e-9 and u + v <= 1 + 1e-9 and 1e-6 < w < far:
            return True
    return False


def _leaks(tris, eyes):
    ground = quad(-3.0, -3.0, 27.0, 27.0, 0.0)
    for eye in eyes:
        for k in range(16):
            for slope in (-0.1, 0.0, 0.1, 0.25, 0.5):
                a = k * math.pi / 8
                d = (math.cos(a), slope, math.sin(a))
                if not _hit(tris + ground, eye, d, far=30.0):
                    return True
    return False


class WriteAndApply(unittest.TestCase):
    def glb(self, folder, name, tris_by_material):
        """A glb of triangles with named materials (no picture) and uv = (x, z) / 3 on the flat ones, (x + z, -y) / 3 on the walls."""
        out = glb_merge.Out()
        prims = []
        for mat, tris in tris_by_material.items():
            pos, uv, idx = [], [], []
            for t in tris:
                base = len(pos)
                for x, y, z in t:
                    pos.append((x, y, z))
                    uv.append((x / 3.0, -z / 3.0) if abs(y) < 1e-9 or True else (0.0, 0.0))
                idx += [base, base + 1, base + 2]
            out.j['materials'].append(dict(name=mat, pbrMetallicRoughness={}))
            prims.append(dict(attributes=dict(POSITION=wet_rules._acc(out, pos, 'VEC3', 5126, 34962, True), NORMAL=wet_rules._acc(out, [(0.0, 1.0, 0.0)] * len(pos), 'VEC3', 5126, 34962),
                                              TEXCOORD_0=wet_rules._acc(out, uv, 'VEC2', 5126, 34962)),
                              indices=wet_rules._acc(out, [(k,) for k in idx], 'SCALAR', 5125, 34963), material=len(out.j['materials']) - 1, mode=4))
        out.j['meshes'].append(dict(name='m', primitives=prims))
        out.j['nodes'].append(dict(name='hill', mesh=0))
        out.j['scenes'][0]['nodes'].append(0)
        path = os.path.join(folder, name)
        out.save(path)
        return path

    def setup_map(self, tris_by_material, extra=None):
        folder = tempfile.mkdtemp()
        self.glb(folder, 'cave1_0.glb', tris_by_material)
        entry = dict(scenes=[dict(path='letsgo/cave1_0.glb')], heights='letsgo/cave1_height.json')
        json.dump(dict(cave1=entry), open(os.path.join(folder, 'scenery.json'), 'w'))
        json.dump(dict(res=1, width=N, height=N, grid=[[0.0] * N for _ in range(N)], holes=[], buildings=[]), open(os.path.join(folder, 'cave1_height.json'), 'w'))
        return folder

    def fm(self):
        return dict(id='cave1', tiles=tiles(), map_type='MAP_TYPE_CITY')

    def test_7_a_bridge_deck_a_roof_and_a_fill_stone_are_no_plate_and_the_skirt_wears_the_models_steep_material(self):
        plate = quad(7.5, 7.5, 11.5, 11.5, 2.0)
        cliff = wall(7.5, 3.0, 7.5, 4.0, 0.0, 2.0)                           # a bit of steep cliff far from the rim pieces the plan judges: the model's wall
        folder = self.setup_map({'grass01_com': plate, 'cliff04_com': [t for t in cliff]})
        self.assertTrue(rs.apply(folder, 'cave1', self.fm()))
        entry = json.load(open(os.path.join(folder, 'scenery.json')))['cave1']
        self.assertEqual(entry['scenes'][-1]['path'], 'letsgo/cave1_skirt.glb')
        tris = hr.triangles_uv(os.path.join(folder, 'cave1_skirt.glb'))
        self.assertEqual({m for m, _, _ in tris}, {'cliff04_com'}, "the plate's own steep picture, not its grass")
        for _, t, uv in tris:
            self.assertLess(abs(_ny(t)), 0.01, 'vertical')
        # a roof and a bridge are no plate
        for mat in ('roof01', 'bridge01'):
            folder = self.setup_map({mat: plate})
            self.assertFalse(rs.apply(folder, 'cave1', self.fm()), mat)
        # the step runs once: a second call leaves the file and the entry alone
        folder = self.setup_map({'grass01_com': plate, 'cliff04_com': cliff})
        rs.apply(folder, 'cave1', self.fm())
        h = hashlib.sha256(open(os.path.join(folder, 'cave1_skirt.glb'), 'rb').read()).hexdigest()
        self.assertFalse(rs.apply(folder, 'cave1', self.fm()))
        self.assertEqual(h, hashlib.sha256(open(os.path.join(folder, 'cave1_skirt.glb'), 'rb').read()).hexdigest())
        self.assertEqual(len([e for e in json.load(open(os.path.join(folder, 'scenery.json')))['cave1']['scenes'] if e['path'].endswith('_skirt.glb')]), 1)

    def test_8_the_picture_runs_along_the_rim_and_up_at_the_models_rate(self):
        plate = quad(7.5, 7.5, 11.5, 11.5, 2.0)
        cliff = wall(7.5, 3.0, 7.5, 4.0, 0.0, 2.0)
        folder = self.setup_map({'grass01_com': plate, 'cliff04_com': cliff})
        rs.apply(folder, 'cave1', self.fm())
        tris = hr.triangles_uv(os.path.join(folder, 'cave1_skirt.glb'))
        for _, t, uv in tris:
            ys = sorted({round(p[1], 3) for p in t})
            vs = sorted({round(q[1], 3) for q in uv})
            if len(ys) == 2:
                self.assertEqual(len(vs), 2, 'the picture changes up the wall')

    def test_11_the_walls_step_reads_the_skirt_as_a_shown_side_through_the_entry(self):
        plate = quad(7.5, 7.5, 11.5, 11.5, 2.0)
        folder = self.setup_map({'grass01_com': plate, 'cliff04_com': wall(7.5, 3.0, 7.5, 4.0, 0.0, 2.0)})
        rs.apply(folder, 'cave1', self.fm())
        entry = json.load(open(os.path.join(folder, 'scenery.json')))['cave1']
        # wall_faces reads the scenes the entry names: the skirt is one of them
        self.assertIn('letsgo/cave1_skirt.glb', [e['path'] for e in entry['scenes']])
        self.assertTrue(os.path.exists(os.path.join(folder, 'cave1_skirt.glb')))

    def test_a_cave_and_a_map_on_firered_ground_are_left(self):
        plate = quad(7.5, 7.5, 11.5, 11.5, 2.0)
        for flag in (dict(cave=True), dict(ground='firered')):
            folder = self.setup_map({'grass01_com': plate, 'cliff04_com': wall(7.5, 3.0, 7.5, 4.0, 0.0, 2.0)})
            p = os.path.join(folder, 'scenery.json')
            m = json.load(open(p))
            m['cave1'].update(flag)
            json.dump(m, open(p, 'w'))
            self.assertFalse(rs.apply(folder, 'cave1', self.fm()))


def _ny(t):
    return rs._normal_y(t)


class SkirtRow(unittest.TestCase):
    def test_the_setup_row_names_the_maps_the_rule_makes_a_skirt_on_in_the_1_2_1_files(self):
        # measured with riser_skirt.read_map + plan over the 1.2.1 made files of every map (read only); the release's one import confirms it
        row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                          'an-open-cliff-edge-gets-a-wall-down-to-the-ground.json'), encoding='utf-8'))
        self.assertEqual(row['at'], '1.2.2')
        self.assertEqual(row['areas'], ['cerulean', 'cinnabar_island', 'fuchsia', 'lavender', 'pallet', 'route10', 'route15', 'route16', 'route17', 'route22', 'route23', 'route24',
                                        'route25', 'route3', 'route4', 'route9', 'safari_zone_center', 'safari_zone_east', 'safari_zone_north', 'saffron', 'saffron_connection',
                                        'ssanne_exterior', 'vermilion'])


class SlopeRow(unittest.TestCase):
    def test_the_setup_row_names_the_maps_where_the_grid_foot_and_the_fill_rule_change_the_skirt_in_the_1_3_1_files(self):
        # measured with riser_skirt.read_map + plan, the old foot and fill rules against the new, over the 1.3.1 made files of every outdoor map (read only)
        row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                          'a-cliff-edge-over-a-slope-or-the-games-ground-gets-its-wall.json'), encoding='utf-8'))
        self.assertEqual(row['at'], '1.3.2')
        self.assertEqual(len(row['areas']), 24)
        self.assertIn('route4', row['areas'])


class LipRow(unittest.TestCase):
    def test_the_setup_row_names_the_maps_the_lip_sheet_is_made_on_in_the_line_files(self):
        # measured with riser_skirt.read_map + plan over the made files of every outdoor map (read only); the release's one import confirms it
        row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                          'a-cliffs-lip-has-a-wall-behind-it.json'), encoding='utf-8'))
        self.assertEqual(row['at'], '1.3.0')
        self.assertEqual(len(row['areas']), 19)
        self.assertIn('route4', row['areas'])


if __name__ == '__main__':
    unittest.main()


class SkirtWinding(unittest.TestCase):
    def test_a_skirt_face_looks_outward_in_all_four_directions(self):
        # cerulean-cave-1f: the winding was tested on the cross product's y where its z was meant (the same slip as the bank's): a face looking north or south
        # was never turned, so one of the two looked into the rock.
        folder = tempfile.mkdtemp()
        src = os.path.join(folder, 'soil.glb')
        hr.write_walk(src, [((0, 0), 'soil05_com')], {}, [], [[0.0] * 8], 1)
        for n in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            for swap in (False, True):
                a, c = ((1.5, -0.5), (1.5, 0.5)) if n[0] else ((-0.5, 1.5), (0.5, 1.5))
                a, c = (c, a) if swap else (a, c)
                dst = os.path.join(folder, 'skirt.glb')
                rs.write_skirt(dst, [((src, 'soil05_com'), [(a, c, 0.0, 0.0, -0.8, n, 0.0, 1.0)], 1.0)])
                for _, tri, _ in hr.triangles_uv(dst):
                    p, q, r = tri
                    e1 = [q[k] - p[k] for k in range(3)]
                    e2 = [r[k] - p[k] for k in range(3)]
                    cross = (e1[1] * e2[2] - e1[2] * e2[1], e1[0] * e2[1] - e1[1] * e2[0])
                    self.assertGreater(cross[0] * n[0] + cross[1] * n[1], 0, 'normal %s, swap %s' % (n, swap))



def test_the_banks_material_is_read_once_for_a_level_not_once_for_a_face():
    """Import clock 1.3.1: the skirt's fallback pick (wet_rules.bank_material over every triangle of every file) was asked once for each face: it is asked once for each level."""
    real, asked = wet_rules.bank_material, []
    wet_rules.bank_material = lambda files, level, **k: asked.append(level) or ('f.glb', 'cliff_%s' % level)
    try:
        pick = rs.bank_pick_by_level(['a.glb', 'b.glb'])
        faces = [((0, 0), (1, 0), 0, 1, 0.0), ((1, 0), (2, 0), 0, 1, 0.0), ((2, 0), (3, 0), 0, 1, 1.5), ((3, 0), (4, 0), 0, 1, 0.0), ((4, 0), (5, 0), 0, 1, 1.5)]
        got = [pick(f) for f in faces]
        assert got == [('f.glb', 'cliff_0.0')] * 2 + [('f.glb', 'cliff_1.5')] + [('f.glb', 'cliff_0.0'), ('f.glb', 'cliff_1.5')]
        assert asked == [0.0, 1.5]      # today's code: five calls, one for each face
    finally:
        wet_rules.bank_material = real
    assert 'fallback = bank_pick_by_level(files, ' in open(rs.__file__, encoding='utf-8').read()


def test_a_skirt_face_by_a_planned_shore_wears_that_runs_material(tmp_path):
    import harbour_rules as hr
    import riser_skirt as rs
    import wet_rules
    src, bank = str(tmp_path / 'src.glb'), str(tmp_path / 'm_bank.glb')
    hr.write_walk(src, [((0, 0), 'soil05_com'), ((1, 0), 'sand01_com')], {}, [], [[0.0] * 3], 1)
    wet_rules.write_banks(bank, [([((0.0, 0.5), (1.0, 0.5), 0.0, 0.0, -0.8, (0, 1))], src, 'soil05_com', None),
                                 ([((8.0, 0.5), (9.0, 0.5), 0.0, 0.0, -0.8, (0, 1))], src, 'sand01_com', None)])
    pick = rs.bank_pick_by_level([], bank)
    assert pick(((0.0, 1.0), (1.0, 1.0), 0.0, 0.0, -0.8)) == (bank, 'soil05_com')
    assert pick(((8.0, 1.0), (9.0, 1.0), 0.0, 0.0, -0.8)) == (bank, 'sand01_com')
