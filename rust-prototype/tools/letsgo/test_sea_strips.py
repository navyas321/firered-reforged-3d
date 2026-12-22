"""card sea-past-the-edge (BUG-bb4a0f42): the donor's sea has holes that end part way into a cell; whole-cell quads left strips of bed at their ends (the S.S. Anne
deck's sea in flat plates). The bare part of such a cell is named too. A made-up sheet."""
import unittest
from unittest import mock

import wet_rules


def quad(x0, x1, z0, z1):
    a, b, c, d = ((x0, -0.5, z0), (x1, -0.5, z0), (x1, -0.5, z1), (x0, -0.5, z1))
    return [(a, c, b), (a, d, c)]


class SeaStrips(unittest.TestCase):
    def test_the_bare_ends_of_a_hole_that_cuts_cells_are_laid(self):
        # a sheet over x -0.5..2.5 with a hole from z 15.1 to 17.95
        sheet = quad(-0.5, 2.5, 11.5, 15.1) + quad(-0.5, 2.5, 17.95, 20.5)
        with mock.patch.object(wet_rules, "_sea_sheet", lambda path: ("sea_com", sheet)):
            cells = [(1, z) for z in range(12, 21)]
            self.assertEqual(wet_rules.sea_holes("sea.glb", cells), [(1, 16), (1, 17)])
            got = [tuple(round(v, 3) for v in r) for r in wet_rules.sea_strips("sea.glb", cells)]
        self.assertEqual(got, [(0.5, 1.5, 15.1, 15.5), (0.5, 1.5, 17.5, 17.95)])


if __name__ == "__main__":
    unittest.main()
