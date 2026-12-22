"""route12-pier: the sea lies under a pier's deck and its arm (wet_rules.pier_sea_cells)."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wet_rules  # noqa: E402


class PierSea(unittest.TestCase):
    def test_a_walkable_cell_between_water_on_two_sides_has_sea_under_it(self):
        tiles = ['WWWWWWW',
                 'WW..WWW',     # a pier two cells wide running north-south
                 'WW..WWW',
                 'WW..WWW',
                 'WWWWWWW']
        got = wet_rules.pier_sea_cells(tiles)
        self.assertEqual(got, [(2, 1), (3, 1), (2, 2), (3, 2), (2, 3), (3, 3)])

    def test_land_with_water_on_one_side_has_none(self):
        tiles = ['XXXXXXX',
                 '.......',
                 '.......',
                 'WWWWWWW']
        self.assertEqual(wet_rules.pier_sea_cells(tiles), [])

    def test_a_wide_shore_is_no_pier(self):
        tiles = ['W.........W']
        self.assertEqual(wet_rules.pier_sea_cells(tiles), [])


if __name__ == '__main__':
    unittest.main()
