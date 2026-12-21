"""R2 and R3 (harbour_rules.py): the rules on a small made map and a made scene, no game files."""
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402
import terrain  # noqa: E402


def fm_of(rows):
    return dict(tiles=rows, cells=[0] * (len(rows) * len(rows[0])), map_type='MAP_TYPE_CITY')


class R3(unittest.TestCase):
    def test_near_water_cells_are_the_water_within_two_of_a_walkable_cell(self):
        import area_rules
        fm = fm_of(['....WWWWWWWW', '....WWWWWWWW'])
        orig = area_rules.walkable
        area_rules.walkable = lambda f, x, z: f['tiles'][z][x] == '.'
        try:
            near = hr.near_water_cells(fm)
        finally:
            area_rules.walkable = orig
        self.assertEqual(sorted({x for x, _ in near}), [4, 5], "two columns of water, no more")

    def test_only_walk_surfaces_are_dropped(self):
        import area_rules
        fm = fm_of(['.WWW'])
        orig = area_rules.walkable
        area_rules.walkable = lambda f, x, z: f['tiles'][z][x] == '.'
        try:
            drop = hr.drop_far_land(fm)
        finally:
            area_rules.walkable = orig
        self.assertTrue(drop('roadbrige01_area09', (1, 0)))
        self.assertFalse(drop('roadbrige01_area09', (3, 0)), "far water: kept")
        self.assertFalse(drop('town001_00_grass', (1, 0)), "not a walk surface")
        self.assertFalse(drop('roadbrige01_area09', (0, 0)), "dry cell")


class UV(unittest.TestCase):
    def test_uv_rate_of_a_unit_triangle(self):
        r = hr._uv_rate([(0, 0, 0), (1, 0, 0), (0, 0, 1)], [(0, 0), (2, 0), (0, 3)])
        self.assertEqual(r, (2.0, 0.0, 0.0, 3.0))


class OneWater(unittest.TestCase):
    """No cell gets two water surfaces: where the area has its own water, no flat pond sheet is written over it (owner 12-07, Vermilion)."""

    def test_an_area_with_a_sea_writes_no_pond_and_lowers_its_cells_to_a_bed(self):
        ponds = [dict(level=1.0, set={(3, 4)}), dict(level=0.2, set={(8, 8)})]
        written, beds = hr.one_water(True, ponds, [0.5])
        self.assertEqual(written, [])
        self.assertEqual([b['set'] for b in beds], [{(3, 4)}, {(8, 8)}])
        self.assertTrue(all(b['level'] <= 0.5 - 0.12 + 1e-9 for b in beds), beds)

    def test_an_area_without_a_sea_keeps_its_ponds(self):
        ponds = [dict(level=1.0, set={(3, 4)})]
        written, beds = hr.one_water(False, ponds, [])
        self.assertEqual(written, ponds)
        self.assertEqual(beds, ponds)

    def test_census_over_cases_no_cell_is_in_a_pond_and_under_a_sea(self):
        for has_sea in (True, False):
            for levels in ([], [0.3], [0.3, 0.9]):
                written, _ = hr.one_water(has_sea, [dict(level=1.0, set={(1, 1)})], levels)
                self.assertTrue(not (has_sea and written), (has_sea, levels))


class DockPlace(unittest.TestCase):
    """E1-E3 (LOOK-ssanne-exterior.md): the dock's place from its warps, its town side, the backdrop and what stands on the walk."""
    def dock(self):
        rows = ['WWXXXWWWWWWWWWWW'] * 3 + ['WW...WWWWWWWWWWW'] * 4 + ['WWWWWWWWWWWWWWWW'] * 8
        fm = fm_of(rows)
        fm.update(id='dock', warps=[dict(at=[6, 1], map='town', to=[1, 20]), dict(at=[7, 1], map='town', to=[2, 20]), dict(at=[8, 1], map='town', to=[3, 20]),
                                     dict(at=[3, 6], map='ship', to=[0, 0])])
        return fm

    def test_the_place_is_the_warps_agreed_shift(self):
        fm = self.dock()
        self.assertEqual(hr.place_from_warps(fm, 'town'), (5, -19))
        fm['warps'][1]['to'] = [5, 20]
        with self.assertRaises(SystemExit):
            hr.place_from_warps(fm, 'town')

    def test_the_town_lies_on_the_side_of_the_warps_and_stays_off_the_walk(self):
        import area_rules
        fm = self.dock()
        orig = area_rules.walkable
        area_rules.walkable = lambda f, x, z: f['tiles'][z][x] == '.'
        try:
            self.assertEqual(hr.town_side(fm, 'town'), 'up')
            keep = hr.town_backdrop(fm, 'up')
            self.assertTrue(keep(9, 0) and keep(3, -4), 'the rows next to the edge and what lies beyond it are the backdrop')
            self.assertFalse(keep(3, 2), 'within two cells of the walk it is not')
            self.assertFalse(keep(7, 9), 'the far side is not')
        finally:
            area_rules.walkable = orig

    def test_only_a_thing_that_stands_is_taken_off_a_walkable_cell(self):
        walk = {(3, 4)}
        self.assertTrue(hr.stands_on_walk('fence_iron', (3, 4), walk))
        self.assertFalse(hr.stands_on_walk('fence_iron', (5, 4), walk))
        self.assertFalse(hr.stands_on_walk('tile_pier', (3, 4), walk))


class PartialGround(unittest.TestCase):
    """vermilion-jagged-dirt-gap-in-path: a walkable cell that lost only part of its ground (any number of its samples, half or fewer too) gets the quad, as one that lost most does:
    the cells along a slanted edge of the model's ground were filled or left by whether MORE than half of their samples were missing, one bare cell-sized tooth after another."""

    def test_every_walkable_cell_with_a_missing_sample_is_filled_and_a_whole_one_is_not(self):
        res = 4
        fm = fm_of(['.....'])
        tile = 'tile_pier'
        missing = {0: 0, 1: 1, 2: 4, 3: 8, 4: 9}      # cell -> how many of its 16 samples have no ground
        layers = {}
        for x, gone in missing.items():
            samples = [(j, x * res + i) for j in range(res) for i in range(res)]
            for (j, i) in samples[gone:]:
                layers[(j, i)] = [(0.0, 'land', tile)]
        orig = hr.classes
        hr.classes = lambda files, w, h, r: (layers, {})
        try:
            quads, grass, _ = hr.plan_walk(fm, [], [[0.0] * 6], [[False] * (5 * res)] * res, res)
        finally:
            hr.classes = orig
        self.assertEqual(quads, [((x, 0), tile) for x in (1, 2, 3, 4)], 'cells 1 to 4 each lack at least one sample; cell 0 lacks none')
        self.assertEqual(grass, [])


class BridgeWhole(unittest.TestCase):
    """BUG-85f4b3db: the town's bridge goes or stays whole by its deck cells; no piece is cut."""

    def piece(self, group, mats, x0, x1, y=0.0):
        vs = [(x0, y, 2.5), (x1, y, 2.5), (x0, y, 3.5), (x1, y, 3.5), (x0, y - 1.0, 2.5), (x1, y - 1.0, 2.5)]
        return dict(group=group, first=0, mats=mats, verts=vs)

    def test_a_bridge_over_water_goes_whole_and_one_over_dry_land_stays(self):
        dry = {(x, z) for x in range(46, 58) for z in (2, 3)}
        over_water = self.piece(1, ['roadbrige01_area09|roadbrige01'], 34.2, 44.8)
        over_land = self.piece(2, ['roadbrige01_area09|roadbrige01'], 47.2, 55.8)
        not_a_bridge = self.piece(3, ['obj01_area09|obj01'], 34.2, 44.8)
        self.assertEqual(hr.bridge_pieces_off([over_water, over_land, not_a_bridge], dry), {(1, 0)})

    def deck(self, group, x0, x1, z0, z1, y=0.0):
        """A plank piece as the town's glb holds it: the four deck corners and the sides' lower corners."""
        vs = [(x0, y, z0), (x1, y, z0), (x0, y, z1), (x1, y, z1), (x0, y - 0.2, z0), (x1, y - 0.2, z1)]
        return dict(group=group, first=0, mats=['roadbrige01_area09'], verts=vs)

    def test_a_plank_over_water_with_one_end_on_the_jetty_cells_edge_goes_with_the_water(self):
        """BUG-85f4b3db (the jetty's stray planks, S.S. Anne's dock): the jetty's dry cells begin at x 46 (their edge 45.5). The made town kept pieces whose
        deck lay over the water cells 43..45 with the end vertices at x 46.0 (counted as lying over the dry cell 46), seen as boards standing out
        over the sea at the jetty's end."""
        dry = {(x, z) for x in range(46, 55) for z in (2, 3, 4)} | {(x, z) for x in range(31, 34) for z in range(5, 15)}
        long_plank = self.deck(1, 43.0, 46.0, 2.0, 5.0)           # three cells over water, the end vertices on x 46.0
        side_plank = self.deck(2, 44.5, 45.97, 1.53, 1.97)         # a board standing out west of the jetty
        flat_sliver = self.deck(3, 45.55, 45.85, 1.0, 2.0)         # half over the dry cell (46, 2), half over water: a tie goes
        jetty = self.deck(4, 46.0, 55.0, 2.0, 5.0)
        gangway = self.deck(5, 30.03, 32.97, 5.03, 5.47)
        self.assertEqual(hr.bridge_pieces_off([long_plank, side_plank, flat_sliver, jetty, gangway], dry), {(1, 0), (2, 0), (3, 0)})

    def test_deck_dry_share_is_the_share_of_the_decks_box_over_dry_cells(self):
        dry = {(0, 0), (1, 0)}
        self.assertAlmostEqual(hr.deck_dry_share([(-0.5, 0, -0.5), (1.5, 0, 0.4)], dry), 1.0)
        self.assertAlmostEqual(hr.deck_dry_share([(-0.5, 0, -0.5), (2.5, 0, 0.4)], dry), 2 / 3)

    def test_a_triangle_of_a_bridge_piece_the_dock_keeps_is_never_dropped_by_its_cell(self):
        """BUG-85f4b3db (jetty): a piece bridge_pieces_off keeps is drawn whole; the town's dry-cell test (a triangle's middle and corners over dry cells the pier
        leaves bare) is for the town's ground and took 1040 of 1316 triangles of the jetty's planks (276 stayed)."""
        self.assertTrue(hr.bridge_stays_whole('roadbrige01_area09|roadbrige01'))
        self.assertTrue(hr.bridge_stays_whole('roadbrige02_area09'))
        self.assertFalse(hr.bridge_stays_whole('obj01_area09|obj01'), 'the pier planks and every other material keep the town test')
        self.assertFalse(hr.bridge_stays_whole(''))
        self.assertFalse(hr.bridge_stays_whole(None))
        # the same material rule bridge_pieces_off decides a piece by
        over_land = self.piece(2, ['roadbrige01_area09|roadbrige01'], 47.2, 55.8)
        self.assertEqual(hr.bridge_pieces_off([over_land], {(x, z) for x in range(46, 58) for z in (2, 3)}), set())
        self.assertTrue(all(hr.bridge_stays_whole(m) for m in over_land['mats']))

    def test_partly_cut_names_the_pieces_cut_by_more_than_a_third(self):
        full = {'bridge': 1316, 'whole': 100, 'gone': 50, 'nick': 100}
        kept = {'bridge': 296, 'whole': 100, 'nick': 90}
        self.assertEqual(hr.partly_cut(full, kept), [('bridge', 296, 1316)], 'a piece kept whole, left out whole or nicked a little is no sliver maker')

    def test_a_walk_cell_with_no_deck_under_it_is_named(self):
        deck = [[(0, 0), (3, 0), (3, 1)], [(0, 0), (3, 1), (0, 1)]]
        self.assertEqual(hr.undecked([(0, 0), (2, 0), (3, 0), (1, 1)], deck), [(1, 1), (3, 0)])


class Skirt(unittest.TestCase):
    """BUG-1aadb31e: a vertical side face of the block under a quay goes where a FireRed water cell is beside it, stays between land cells."""
    TILES = ['....', '....', 'WWWW', 'WWWW']          # land rows 0-1, water rows 2-3 (cells x 0-3, z 0-3)
    NAME = 'block01_area09_grass01_com'

    def test_a_face_over_water_goes_and_a_face_over_land_stays(self):
        # a face standing along z = 1.5 (the land/water border), x 0.2 .. 2.8: land on one side, water on the other
        self.assertTrue(hr.skirt_over_water(self.NAME, [(0.2, 1.5), (2.8, 1.5), (0.2, 1.5)], self.TILES))
        # a face in the middle of a land row (z = 0.0): land cells both sides
        self.assertFalse(hr.skirt_over_water(self.NAME, [(0.2, 0.0), (2.8, 0.0), (0.2, 0.0)], self.TILES))
        # a face standing mid-cell (z = 1.0) with the water cell 0.75 beyond (z = 1.75 is cell 2): the cell is read from the outer edge, not the middle
        self.assertTrue(hr.skirt_over_water(self.NAME, [(0.0, 1.0), (3.0, 1.0), (3.0, 1.0)], self.TILES))
        # a face deep in the water (water both sides) goes too
        self.assertTrue(hr.skirt_over_water(self.NAME, [(0.2, 3.0), (2.8, 3.0), (0.2, 3.0)], self.TILES))

    def test_a_face_between_two_walked_cells_on_one_level_goes_and_a_step_stays(self):
        # vermilion-pier-end: the quay's end face (z = 0.0 here: the cells either side both walked) is the block's inside, not a bank
        face = [(0.2, 0.0), (2.8, 0.0), (0.2, 0.0)]
        walk = {(x, z) for z in range(-2, 2) for x in range(4)}
        flat = lambda c: 0.0
        self.assertFalse(hr.skirt_over_water(self.NAME, face, self.TILES), "no walk given: land both sides stays, as before")
        self.assertFalse(hr.skirt_over_water(self.NAME, face, self.TILES, walk), "no levels given: it stays")
        self.assertTrue(hr.skirt_over_water(self.NAME, face, self.TILES, walk, flat), "both sides walked, one level: no face")
        self.assertTrue(hr.skirt_over_water(self.NAME, face, self.TILES, walk, lambda c: 0.09 * (c[1] > 0)), "0.09 apart is one level")
        self.assertFalse(hr.skirt_over_water(self.NAME, face, self.TILES, walk, lambda c: 0.3 * (c[1] > 0)), "0.3 apart is a step: the face stays")
        self.assertFalse(hr.skirt_over_water(self.NAME, face, self.TILES, walk - {(x, z) for x in range(4) for z in (1, 2)}, flat), "a land cell one does not walk keeps it")
        self.assertTrue(hr.skirt_over_water(self.NAME, [(0.2, 1.5), (2.8, 1.5), (0.2, 1.5)], self.TILES, walk, lambda c: 5.0 * c[1]), "water past it: still goes, whatever the levels")

    def test_only_the_block_material_and_only_a_vertical_face_is_judged(self):
        over = [(0.2, 1.5), (2.8, 1.5), (0.2, 1.5)]
        self.assertFalse(hr.skirt_over_water('grass01_com_soil01_com', over, self.TILES), "another material stays")
        self.assertFalse(hr.skirt_over_water(self.NAME, [(0.2, 1.5), (2.8, 1.5), (1.5, 2.5)], self.TILES), "a flat triangle (the block's top) stays")
        self.assertFalse(hr.skirt_over_water(self.NAME, [(0.2, 1.5), (0.2, 1.5), (0.2, 1.5)], self.TILES), "no length, no face")


if __name__ == '__main__':
    unittest.main()

class CaveFloor(unittest.TestCase):
    """D-890: a cave floor's hole (the cell a ladder left) is floor of the model's own rock, never the game's fill; a ladder's own opening is kept."""

    def floor(self, cells):
        path = os.path.join(tempfile.mkdtemp(), 'floor.glb')
        hr.write_walk(path, [((x, 0), 'rock01_com') for x in cells], {}, [], [[0.0] * 6], 1)
        return path

    def test_the_cell_a_ladder_left_gets_a_quad_of_the_floors_own_rock(self):
        fm = fm_of(['....'])
        path = self.floor([0, 1, 3])                                  # no ground on cell 2
        holes = [[False] * 4]
        quads, grass, _ = hr.plan_walk(fm, [path], [[0.0] * 6], holes, 1, cave=True)
        self.assertEqual(quads, [((2, 0), 'rock01_com')])
        self.assertEqual(grass, [])
        self.assertEqual(hr.plan_walk(fm, [path], [[0.0] * 6], holes, 1, cave=True, keep={(2, 0)})[0], [], "a ladder's own opening stays the game's")
        self.assertEqual(hr.plan_walk(fm, [path], [[0.0] * 6], holes, 1)[0], [], "outdoors a rock is no walk surface: the rule is a cave's only")


class DockPier(unittest.TestCase):
    """E4 (BUG-f1e51c63): every dry cell of the S.S. ANNE dock is pier. Its blocked cells (the pier's edges and the gangway's top rows, FireRed's
    pier metatiles 0x302 / 0x303) had no Let's Go ground and R2 took only the cells one walks on, so the game drew its own grass there: green squares
    on the sea by the gangway. And sea_00's grass floor under the sea (at -2, seen where the sea is cut for Let's Go's own pier) was taken for ground."""

    def plan(self, rows, cells, **kw):
        res = 2
        layers = {}
        for x, items in cells.items():
            for j in range(res):
                for i in range(res):
                    layers[(j, x * res + i)] = list(items)
        orig = hr.classes
        hr.classes = lambda files, w, h, r: (layers, {})
        try:
            return hr.plan_walk(fm_of(rows), [], [[0.0] * (len(rows[0]) * res + 1)] * (res + 1), [[False] * (len(rows[0]) * res)] * res, res, **kw)[0]
        finally:
            hr.classes = orig

    def test_a_blocked_dry_cell_of_the_dock_takes_the_walk_surface(self):
        tile = [(0.0, 'land', 'tile_pier')]
        cells = {0: tile, 2: [(-0.5, 'water', 'sea_com')]}       # cell 0 walked on, cell 1 the pier's blocked edge with no ground, cell 2 sea
        self.assertEqual(self.plan(['.XW'], cells), [], 'R2 alone: the blocked edge is left to the game (its own grass)')
        self.assertEqual(self.plan(['.XW'], cells, dry=True), [((1, 0), 'tile_pier')], 'E4: the edge is pier; the sea is never filled')

    def test_land_under_the_sea_level_is_its_bed_not_ground(self):
        cells = {0: [(0.0, 'land', 'tile_pier')], 1: [(-2.0, 'land', 'cliff01_com_grass01_com')]}
        self.assertEqual(self.plan(['..'], cells), [], 'the bed at -2 was taken for the ground of the cell over it')
        self.assertEqual(self.plan(['..'], cells, bed=-0.5), [((1, 0), 'tile_pier')])

    def test_a_dock_cell_whose_nearest_land_is_grass_takes_the_pier_not_the_kit_grass(self):
        cells = {0: [(0.0, 'land', 'grass01_com')], 9: [(0.0, 'land', 'tile_pier')]}       # cell 1 beside a lawn, the pier's tiles 8 cells off
        self.assertNotIn((1, 0), [c for c, _ in self.plan(['..........'], cells)], 'R2: the nearest land is grass, the cell is left to the kit grass')
        self.assertIn(((1, 0), 'tile_pier'), self.plan(['..........'], cells, dry=True), 'E4: the dock is pier: the nearest walk surface, at any distance')

    def test_the_dry_cells_are_every_cell_but_water(self):
        self.assertEqual(hr.dry_cells(fm_of(['.XW', 'WX.'])), {(0, 0), (1, 0), (1, 1), (2, 1)})


class MetBlockedCells(unittest.TestCase):
    """BUG-10a0a278 (Vermilion, a thin line of the kit's grass at the foot of the Fan Club's back wall, row 15): R2 set the walkable strip behind
    the Fan Club (row 14) down to the stand-in's floor, and the ring of samples round what it set down reached into the blocked row 15. Let's Go's
    ground there was taken away, R2's quads laid only the walkable cells, and the game drew its kit grass in the blocked row's holes. A blocked
    cell R2 set down is laid as a walkable one is."""

    ROWS = ['....', 'XXXW']     # row 0 the strip one walks (R2 set it down), row 1 the building's blocked back row and a water cell

    def plan(self, rows, **kw):
        res = 2
        layers = {}
        for i in range(res):                      # cell (0, 0) keeps its paving; every other sample of row 0 and row 1 has no ground
            for j in range(res):
                layers[(j, i)] = [(0.0, 'land', 'tile03_01_area09')]
        for i in range(2 * res, 3 * res):         # cell (2, 1): the building stands over the whole cell
            for j in range(res, 2 * res):
                layers[(j, i)] = [(0.5, 'standing', 'bldg_minka')]
        orig = hr.classes
        hr.classes = lambda files, w, h, r: (layers, {})
        try:
            w, h = len(rows[0]), len(rows)
            return hr.plan_walk(fm_of(rows), [], [[0.0] * (w * res + 1)] * (h * res + 1), [[False] * (w * res)] * (h * res), res, **kw)
        finally:
            hr.classes = orig

    def test_a_blocked_cell_r2_set_down_takes_the_walk_surface_not_the_kit_grass(self):
        quads, grass, _ = self.plan(self.ROWS)
        self.assertNotIn((1, 1), [c for c, _ in quads], "today's R2 alone: the blocked row is left to the game's kit grass")
        quads, grass, _ = self.plan(self.ROWS, met={(0, 1), (1, 1), (2, 1), (3, 1)})
        laid = dict(quads)
        self.assertEqual(laid.get((0, 1)), 'tile03_01_area09', 'the blocked cell R2 set down is laid in the nearest walk surface')
        self.assertEqual(laid.get((1, 1)), 'tile03_01_area09')
        self.assertNotIn((2, 1), laid, 'a blocked cell the building covers whole has no bare sample: nothing to lay')
        self.assertNotIn((3, 1), laid, 'a water cell is never laid')
        self.assertEqual(sorted(c for c in laid if c[1] == 0), [(1, 0), (2, 0), (3, 0)], 'the walkable strip as before')

    def test_only_the_blocked_cells_r2_set_down_and_never_in_a_cave(self):
        quads, _, _ = self.plan(self.ROWS, met={(1, 1)})
        self.assertEqual(sorted(c for c, _ in quads if c[1] == 1), [(1, 1)], 'a blocked cell R2 did not reshape is still the game\'s')
        quads, _, _ = self.plan(self.ROWS, met={(1, 1)}, cave=True)
        self.assertNotIn((1, 1), [c for c, _ in quads], "the game draws no ground on a cave's blocked cells")

    def test_met_cells_are_the_blocked_cells_with_a_reshaped_sample(self):
        res = 2
        fm = fm_of(['....', 'XXXW'])
        near = [[False] * 8 for _ in range(4)]
        for i in range(8):
            near[1][i] = near[2][i] = True        # the last sample row of row 0 and the first of row 1 (the ring round a set-down strip)
        self.assertEqual(hr.met_cells(fm, near, res), {(0, 1), (1, 1), (2, 1)}, 'blocked cells only: neither the walkable strip nor the water')


class DockRocks(unittest.TestCase):
    """E5 (BUG-f1e51c63): the dock's town (Vermilion's town006_00) has sea rocks, searock02_com, which the kinds table files as water by their name
    ('^sea'). R1 (one sea) dropped the town's water and the rocks with it, while the harbour sea (sea_00) kept the foam rings it draws round them
    (wave_com): rings with nothing inside all round the dock, read as holes in the sea."""

    @staticmethod
    def part(key, mats, ys, at=(5.0, 5.0)):
        return dict(group=key[0], first=key[1], key=key, mats=mats, verts=[(at[0] + 0.1 * k, y, at[1] + 0.1 * k) for k, y in enumerate(ys)])

    def test_a_water_material_the_sea_does_not_draw_that_rises_out_of_it_is_a_rock(self):
        sea = {'sea_com', 'wave_com', 'cliff01_com_grass01_com'}
        parts = [self.part((1, 0), ['searock02_com'], (-1.9, 0.64, -1.0)), self.part((2, 0), ['sea_com'], (-0.5, -0.5, -0.5)),
                 self.part((3, 0), ['wave_com'], (-0.49, -0.22, -0.3)), self.part((4, 0), ['searock02_com'], (-1.9, -0.27))]
        self.assertEqual(hr.sea_rocks(parts, sea, -0.5), {'searock02_com'}, 'a low piece of a rock material is still that rock')
        self.assertEqual(hr.sea_rocks([self.part((5, 0), ['sea02_quay'], (-0.5, -0.45))], sea, -0.5), set(), 'flat water the sea lacks is water')
        self.assertEqual(hr.sea_rocks(parts, sea, None), set(), 'a sea with no level keeps R1 as it was')

    def test_a_sea_rock_stays_off_the_pier_and_the_town_water_goes(self):
        rocks, dry = {'searock02_com'}, {(3, 4)}
        self.assertFalse(hr.drops_town_water('searock02_com', (9, 9), rocks, dry))
        self.assertTrue(hr.drops_town_water('searock02_com', (3, 4), rocks, dry))
        self.assertTrue(hr.drops_town_water('sea_com', (9, 9), rocks, dry))

    def test_a_rock_piece_with_a_corner_over_the_pier_goes_whole(self):
        rocks, dry = {'searock02_com'}, {(3, 4)}
        parts = [self.part((1, 0), ['searock02_com'], (0.1, 0.2, 0.3), at=(2.6, 3.7)), self.part((2, 0), ['searock02_com'], (0.1, 0.2), at=(9.0, 9.0)),
                 self.part((3, 0), ['searock02_com', 'obj01_area09'], (0.1,), at=(3.0, 4.0))]
        self.assertEqual(hr.pieces_on(parts, rocks, dry), {(1, 0)}, 'a piece with another material is no rock piece; one off the pier stays')

    def test_census_the_docks_town_has_its_sea_rocks_and_every_one_off_the_pier_stands(self):
        romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
        if not romfs or not os.path.isdir(romfs):
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        import import_letsgo_field as field

        class Models(field.Models):
            def texdir(self, area):          # geometry only: no picture is exported
                return os.path.join(self.work, 'tex', area)
        with tempfile.TemporaryDirectory() as work:
            models = Models(romfs, work)
            fm = field.world()['ssanne_exterior']
            shift = hr.place_from_warps(fm, 'vermilion')
            base = field.plan()['vermilion'][0]['root']
            root = (base[0] + shift[0], base[1] + shift[1], field.SCALE)
            town = models.get('area09', 'town006_00', root)
            sea = models.get(*field.SHIPS['vermilion']['sea'], root)
            names = {m['name'] for m in sea['m']['materials']}
            level = max(v[1] for p in sea['wparts'] if 'sea_com' in p['mats'] for v in p['verts'])
            self.assertAlmostEqual(level, -0.5, places=3)
            rocks = hr.sea_rocks(town['wparts'], names, level)
            self.assertEqual(rocks, {'searock02_com'}, 'the only water of the town the sea does not draw is its rocks')
            pieces = [p for p in town['wparts'] if 'searock02_com' in p['mats']]
            off = hr.pieces_on(town['wparts'], rocks, hr.dry_cells(fm))
            self.assertEqual((len(pieces), len(off)), (54, 2), 'two of the 54 rock pieces lie over the pier (50..53, 3..5); the other 52 stand in its sea')


class DockFoam(unittest.TestCase):
    """E6 (BUG-f1e51c63): the harbour sea (sea_00) draws a foam ring round each thing standing in Vermilion's water. Round a thing the dock leaves
    out (the posts of Vermilion's jetty: FireRed has open water there) the ring lay on the sea with nothing in it; it goes with its thing."""

    @staticmethod
    def part(key, mats, box, ys):
        (x0, x1, z0, z1) = box
        n = max(1, int(max(x1 - x0, z1 - z0) / 0.5))
        edge = []
        for i in range(n + 1):
            f = i / n
            edge += [(x0 + (x1 - x0) * f, z0), (x0 + (x1 - x0) * f, z1), (x0, z0 + (z1 - z0) * f), (x1, z0 + (z1 - z0) * f)]
        return dict(group=key[0], first=key[1], mats=mats, verts=[(x, ys[i % 2], z) for i, (x, z) in enumerate(edge)])     # the outline, a vertex every half tile

    def test_a_ring_round_nothing_drawn_goes_and_one_round_a_rock_or_along_a_quay_stays(self):
        ring = (-0.49, -0.22)
        parts = [self.part((1, 0), ['wave_com'], (10.0, 10.6, 4.4, 5.0), ring),          # a post's ring: the post is not drawn
                 self.part((1, 23), ['wave_com'], (20.0, 22.0, 8.0, 10.0), ring),        # round a rock the dock draws
                 self.part((4, 0), ['wave_com'], (0.0, 30.0, 14.8, 15.0), ring),         # a strip along the quay's wall
                 self.part((0, 0), ['sea_com'], (0.0, 30.0, 0.0, 30.0), (-0.5, -0.5)),   # the sea's flat surface: never
                 self.part((5, 0), ['cliff01_com_grass01_com'], (40.0, 41.0, 0.0, 1.0), (-2.0, -2.0))]
        drawn = [(20.4, 8.4), (12.0, 15.6)]
        self.assertEqual(hr.lone_foam(parts, drawn, -0.5), {(1, 0)})
        self.assertEqual(hr.lone_foam(parts, drawn, None), set())

    def test_a_foam_triangle_is_beside_a_thing_only_when_every_corner_is(self):
        """BUG-2bb4ca64: one corner at a pier does not make a strip or a sheet a ring."""
        near = hr.beside_index([(20.0, 8.0), (20.5, 8.0)])
        self.assertTrue(hr.beside_all([(19.6, -0.3, 8.0), (20.4, -0.3, 8.3), (20.2, -0.3, 8.8)], near))
        self.assertFalse(hr.beside_all([(19.6, -0.3, 8.0), (20.4, -0.3, 8.3), (20.2, -0.3, 11.0)], near), 'one corner three tiles out')
        self.assertFalse(hr.beside_all([(30.0, -0.3, 8.0), (30.2, -0.3, 8.3), (30.1, -0.3, 8.1)], near), 'none')

    def test_the_corners_of_a_wall_are_things_in_the_water_as_its_middles_are(self):
        path = os.path.join(tempfile.mkdtemp(), 'quay.glb')
        hr.write_walk(path, [((0, 0), 'tile_pier')], {}, [], [[-1.0] * 2] * 2, 1)
        points = hr.in_the_water_corners([path], -0.5)
        self.assertEqual(len(points), 2 * 4, 'each of two triangles: its middle and its three corners')
        self.assertEqual(hr.in_the_water_corners([path], -1.5), [])

    def test_only_what_reaches_the_water_is_in_it(self):
        path = os.path.join(tempfile.mkdtemp(), 'quay.glb')
        hr.write_walk(path, [((0, 0), 'tile_pier')], {}, [], [[-1.0] * 2] * 2, 1)          # a quad at -1: under the sea
        self.assertEqual(len(hr.in_the_water([path], -0.5)), 2)
        self.assertEqual(hr.in_the_water([path], -0.5, {'tile_pier'}), [], "the sea's own materials are not things in it")
        self.assertEqual(hr.in_the_water([path], -1.5), [], 'a quad over the water is no thing in it')

    def test_a_ring_whose_box_holds_a_pier_triangle_but_whose_outline_holds_nothing_goes(self):
        """BUG-18d92d0a: a rectangle left of the pier and a curved ring right of it lay on open water: the pier's triangles were in their boxes."""
        ring = (-0.49, -0.22)
        parts = [self.part((2, 0), ['wave_com'], (20.0, 28.0, 8.0, 16.0), ring),         # an empty outline 8 tiles wide
                 self.part((2, 1), ['wave_com'], (40.0, 42.0, 8.0, 10.0), ring)]        # a ring round a rock
        drawn = [(24.0, 12.0), (40.4, 8.4)]                                              # a pier triangle in the middle of the first; a rock beside the second
        self.assertEqual(hr.lone_foam(parts, drawn, -0.5), {(2, 0)})

    def test_a_ring_round_a_bridge_the_dock_leaves_out_goes_with_it(self):
        ring = (-0.49, -0.22)
        parts = [self.part((3, 0), ['wave_com'], (36.0, 37.0, 2.0, 3.0), ring)]
        self.assertEqual(hr.lone_foam(parts, [(60.0, 20.0)], -0.5), {(3, 0)}, 'the bridge piece is not drawn: nothing beside its ring')
        self.assertEqual(hr.lone_foam(parts, [(36.5, 2.0)], -0.5), set(), 'drawn, its ring stays')


# Vermilion's quay corner, read from the 1.2.1 made height file: samples x 21.5-22 (cells 21 and 22) by z 38..39 (res 4); cell 21 is water (its bed lowered
# to -2.62 at z 39), cell 22 is land at 0.0. The grid below is the window of cells x 21..22, z 38..39 put into a map of 24 x 40 tiles.
VERM_WINDOW = [[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], [-2.62, -2.62, -2.62, -2.62, 0.0, 0.0, 0.0, 0.0], [-2.62, -2.62, -2.62, -2.62, 0.0, 0.0, 0.0, 0.0], [-2.62, -2.62, -2.62, -2.62, 0.0, 0.0, 0.0, 0.0], [-2.62, -2.62, -2.62, -2.62, 0.0, 0.0, 0.0, 0.0]]
VERM_TILES = ['.' * 24 for _ in range(40)]
VERM_TILES[38] = '.' * 21 + 'W' + '.' * 2
VERM_TILES[39] = '.' * 21 + 'W' + '.' * 2


def _vermilion():
    grid = [[0.0] * 96 for _ in range(160)]
    for r, row in enumerate(VERM_WINDOW):
        for c, v in enumerate(row):
            grid[152 + r][84 + c] = v
    return grid


def _the_quay_corner_stands_at_the_land(read):
    # the corner of the quay's land cell (22, 39) that touches the water cell (21, 39): (21.5, 39.5) is the cell's lower-left corner
    y = read(-0.5, 0.5)
    assert abs(y) < 0.3, f'the land cell corner at the water stands at {y}, the quay is at 0.0'


def test_a_walk_quad_corner_beside_water_is_not_pulled_down_by_the_waters_bed():
    grid = _vermilion()
    _the_quay_corner_stands_at_the_land(lambda dx, dz: hr.corner_height(4, grid, VERM_TILES, 22, 39, dx, dz))
    # corners with no water beside them are read where they are
    assert hr.corner_height(4, grid, VERM_TILES, 22, 38, 0.5, 0.5) == terrain.sample(4, grid, 22.5, 38.5)


def test_the_corner_read_as_1_2_1_did_stands_in_the_sea():
    grid = _vermilion()
    try:
        _the_quay_corner_stands_at_the_land(lambda dx, dz: hr.corner_height(4, grid, None, 22, 39, dx, dz))
    except AssertionError as e:
        assert 'stands at -1.3' in str(e)
    else:
        raise AssertionError('the plain read was expected to pull the corner down')


def test_the_setup_row_for_the_quay_corners_names_the_two_harbour_maps_measured():
    # measured on the 1.2.1 made walk files: of the 15 maps with a walk file only these two have a corner that moves (vermilion 83 cells, ssanne_exterior 28)
    import json
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'harbour-quay-corners-stand-at-the-land.json'), encoding='utf-8'))
    assert sorted(row['areas']) == ['ssanne_exterior', 'vermilion'] and row['at'] == '1.2.2'


class WalkQuadUnderPlayer(unittest.TestCase):
    """The walk quad of a cell never stands above the ground the player is stood on inside that cell (Pallet's shore (7, 16): the quad was -0.26..-0.05
    over a player at -0.5, 24 samples of every way under the drawn ground, 0.41 at worst): a cell whose four corners read the grid higher than its own
    samples is laid on the grid's sample lattice instead."""

    RES = 2

    def read(self, grid, cells, w=3, h=3):
        import world_fit
        path = os.path.join(tempfile.mkdtemp(), 'walk.glb')
        hr.write_walk(path, [(c, 'rock01_com') for c in cells], {}, [], grid, self.RES)
        over = {}
        for _, _, tri in world_fit.glb_triangles(path, materials=True):
            for j, i, y in terrain.cover(tri[0], tri[1], tri[2], self.RES, w * self.RES, h * self.RES):
                over[(j, i)] = max(over.get((j, i), -9.0), y - grid[j][i])
        return over

    def test_a_cell_whose_centre_is_lower_than_its_corners_is_not_drawn_over_the_player(self):
        grid = [[0.0] * 6 for _ in range(6)]
        for j in (2, 3):
            for i in (2, 3):
                grid[j][i] = -0.5                              # the shore's pit in the middle cell
        over = self.read(grid, [(1, 1)])
        self.assertEqual(sorted(over), [(j, i) for j in (2, 3) for i in (2, 3)])
        self.assertLessEqual(max(over.values()), 0.05, over)

    def test_a_cell_that_already_follows_its_grid_is_written_as_before(self):
        import world_fit
        grid = [[0.0] * 6 for _ in range(6)]
        path = os.path.join(tempfile.mkdtemp(), 'walk.glb')
        hr.write_walk(path, [((1, 1), 'rock01_com')], {}, [], grid, self.RES)
        self.assertEqual(len(world_fit.glb_triangles(path, materials=True)), 2, 'one quad, two triangles')


class WalkFloorKeepsToItsOwnCell(unittest.TestCase):
    """A walked cell's floor lies at that cell's own height and joins only the neighbours one can walk to from it. A cell beside a blocked cell (a cave's
    rock, whose samples stand high) read that rock's height across the shared line into its corners and into the edge of its lattice, so the floor
    climbed the rock and folded into steep sheets (Victory Road 1F). A corner shared with a blocked cell is read inside its own cell."""

    RES = 2

    def heights(self, grid, tiles, cells, closed):
        import world_fit
        path = os.path.join(tempfile.mkdtemp(), 'walk.glb')
        hr.write_walk(path, [(c, 'rock01_com') for c in cells], {}, [], grid, self.RES, tiles=tiles, closed=closed)
        return [round(v[1], 3) for _, _, t in world_fit.glb_triangles(path, materials=True) for v in t]

    def rock_beside(self):
        grid = [[0.0] * 6 for _ in range(6)]
        for j in range(6):
            for i in (4, 5):
                grid[j][i] = 2.0                                  # the blocked column at x = 2: rock
        return grid, ['..X', '..X', '..X']

    def test_a_corner_beside_a_blocked_cell_stays_at_the_cells_own_height(self):
        grid, tiles = self.rock_beside()
        ys = self.heights(grid, tiles, [(1, 1)], 'WX')
        self.assertLessEqual(max(ys) - min(ys), 0.01, ys)

    def test_a_corner_beside_a_walked_cell_still_joins_it(self):
        grid, tiles = self.rock_beside()
        tiles = ['...', '...', '...']                             # the same ground, all of it walked: the corner reads across
        ys = self.heights(grid, tiles, [(1, 1)], 'WX')
        self.assertGreater(max(ys) - min(ys), 0.5, ys)

    def test_the_lattice_of_a_cell_beside_a_blocked_cell_stays_at_its_height_too(self):
        grid, tiles = self.rock_beside()
        grid[2][2] = grid[3][2] = grid[2][3] = grid[3][3] = -0.5
        ys = self.heights(grid, tiles, [(1, 1)], 'WX')
        self.assertLessEqual(max(ys) - min(ys), 0.5, ys)


class WalkQuadNotOverTheTownsOwnGround(unittest.TestCase):
    """Vermilion's quay (1.3.1, BUG-ff9383fb): row 29 of the quay keeps half of its cells' samples under the town's own tile03 paving (8 of 16), and R2
    laid the whole cell: a second layer of white-and-orange paving at 0.05, over the town's paving (a slab with a lip at its edge, the tour's pictures of
    the quay). A cell that kept some of the town's ground is laid only over the samples with none."""

    RES = 2

    def test_plan_walk_tells_which_samples_of_a_cell_the_towns_own_ground_covers(self):
        res = self.RES
        layers = {}
        for i in range(res):
            layers[(0, i)] = [(0.0, 'land', 'tile03_01_area09')]       # cell (0, 0): its first row of samples keeps the town's paving, the second has none
        orig = hr.classes
        hr.classes = lambda files, w, h, r: (layers, {})
        try:
            covered = {}
            quads, _, _ = hr.plan_walk(fm_of(['.W']), [], [[0.0] * (2 * res + 1)] * (res + 1), [[False] * (2 * res)] * res, res, covered=covered)
        finally:
            hr.classes = orig
        self.assertEqual(sorted(c for c, _ in quads), [(0, 0)], 'the cell still has bare samples: it is laid')
        self.assertEqual(covered, {(0, 0): {(0, 0), (0, 1)}}, 'but the samples (row 0) the paving covers are named')

    def test_write_walk_lays_no_triangle_over_a_covered_sample(self):
        import world_fit
        res = self.RES
        grid = [[0.0] * (3 * res) for _ in range(3 * res)]
        path = os.path.join(tempfile.mkdtemp(), 'walk.glb')
        covered = {(1, 1): {(0, 0), (0, 1)}}                       # the cell's first row of samples (z side low) is the town's
        hr.write_walk(path, [((1, 1), 'tile03_01_area09')], {}, [], grid, res, covered=covered)
        over = set()
        for _, _, tri in world_fit.glb_triangles(path, materials=True):
            for j, i, y in terrain.cover(tri[0], tri[1], tri[2], res, 3 * res, 3 * res):
                over.add((j, i))
        first_row = {(2, 2), (2, 3)}                               # samples (j, i) of cell (1, 1)'s row dj = 0
        self.assertEqual(over & first_row, set(), 'no walk triangle over the samples the town covers')
        self.assertIn((3, 2), over, 'the bare samples are still laid')
        self.assertIn((3, 3), over)
