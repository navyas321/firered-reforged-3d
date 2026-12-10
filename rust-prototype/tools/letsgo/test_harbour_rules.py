"""R2 and R3 (harbour_rules.py): the rules on a small made map and a made scene, no game files."""
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402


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
