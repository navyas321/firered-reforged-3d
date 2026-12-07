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


if __name__ == '__main__':
    unittest.main()
