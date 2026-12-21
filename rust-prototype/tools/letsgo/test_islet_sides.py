"""route21-shards: the sides and slopes of an islet in the sea go whole (ground_cut.islet_groups_that_go).

A made-up islet of two cells in water (cells x 3 and 4, row 3, the rest of the 9 x 7 sea): the donor's block under it has four vertical sides from the
sea's bed up to just under its grass top, and a sloped sand face on its south. The top (flat, grass) is the island's ground and stays. A cliff that
stands on a coast (one foot on dry land away from the water) stays."""
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import ground_cut  # noqa: E402

W, H = 9, 7
LAND = {(3, 3), (4, 3)}                                        # the islet
COAST = {(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2)}      # a coast: dry land (x 0..1, z 0..2)


def wet(x, z):
    """Whether a point's cell, or any cell within half a tile of it, is water (the callback the importer gives: a foot at a cell's edge beside the sea)."""
    cells = {(int(round(x + dx)), int(round(z + dz))) for dx in (-0.45, 0.45) for dz in (-0.45, 0.45)}
    return any(0 <= cx < W and 0 <= cz < H and (cx, cz) not in LAND | COAST for cx, cz in cells)


def wall(p, q, bottom, top):
    (x0, z0), (x1, z1) = p, q
    return [[(x0, bottom, z0), (x1, bottom, z1), (x1, top, z1)], [(x0, bottom, z0), (x1, top, z1), (x0, top, z0)]]


def islet():
    x0, x1, z0, z1 = 2.5, 4.5 + 0.5, 2.5, 3.5          # the islet's two cells: x 2.5 .. 5.0 would be three; the cells are 3 and 4: x 2.5 .. 4.5
    x1 = 4.5
    tris = []
    for p, q in (((x0, z0), (x1, z0)), ((x1, z0), (x1, z1)), ((x1, z1), (x0, z1)), ((x0, z1), (x0, z0))):
        tris += wall(p, q, -2.0, -0.12)
    # a sloped sand face on the south: from the foot (z 3.5, y -2) up to the rim (z 3.0, y -0.12), not steep, not flat
    tris.append([(x0, -2.0, z1), (x1, -2.0, z1), (x1, -0.12, z1 - 0.9)])
    tris.append([(x0, -2.0, z1), (x1, -0.12, z1 - 0.9), (x0, -0.12, z1 - 0.9)])
    return tris


def top():
    return [[(2.5, 0.0, 2.5), (4.5, 0.0, 2.5), (4.5, 0.0, 3.5)], [(2.5, 0.0, 2.5), (4.5, 0.0, 3.5), (2.5, 0.0, 3.5)]]


def coast_cliff():
    # a cliff face along the coast's east edge (x 1.5), z 0.0 .. 2.5, from y -1 up to 0.5; its west end foot stands over land, away from the water
    return wall((1.5, -0.5), (1.5, 2.5), -1.0, 0.5)


SAND = ['cliff06_com_sand01_com|cliff06_com']


class IsletSides(unittest.TestCase):
    def test_the_sides_and_slope_of_an_islet_in_the_sea_all_go(self):
        tris = islet() + top() + coast_cliff()
        gone = ground_cut.islet_groups_that_go(tris, SAND * len(tris), wet)
        side = set(range(len(islet())))
        self.assertTrue(side <= gone, "no triangle of the islet's sides or its sand slope is left above the sea")

    def test_the_islets_own_top_stays(self):
        tris = islet() + top()
        gone = ground_cut.islet_groups_that_go(tris, SAND * len(tris), wet)
        self.assertFalse(gone & set(range(len(islet()), len(tris))), "the grass top the player walks on is no side")

    def test_a_cliff_with_a_foot_on_dry_land_stays(self):
        tris = islet() + coast_cliff()
        gone = ground_cut.islet_groups_that_go(tris, SAND * len(tris), wet)
        self.assertFalse(gone & set(range(len(islet()), len(tris))), "a coast's cliff keeps its face")

    def test_a_ring_of_grass_cliff_stays(self):
        tris = islet()
        gone = ground_cut.islet_groups_that_go(tris, ['cliff01_com_grass01_com|grass01_com'] * len(tris), wet)
        self.assertFalse(gone, "only the donor's sand cliff and block are an islet's pieces")

    def test_a_piece_goes_whole_or_stays_whole(self):
        tris = islet()
        gone = ground_cut.islet_groups_that_go(tris, SAND * len(tris), wet)
        self.assertIn(len(gone), (0, len(tris)))


if __name__ == "__main__":
    unittest.main()
