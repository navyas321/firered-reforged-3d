"""BL-3269, BL-3277: a piece's surface measured from its mesh (piece_tops.py), on small hand-made pieces."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import piece_tops as P


def box(x0, x1, y1, z0, z1, y0=0.0):
    """The top face of a box (two triangles) at height y1."""
    a, b, c, d = (x0, y1, z0), (x1, y1, z0), (x1, y1, z1), (x0, y1, z1)
    return [(a, b, c), (a, c, d)]


class Surface(unittest.TestCase):
    def test_a_desk_with_a_lamp_rests_at_the_desk_top_not_the_lamp(self):
        desk = box(-1, 1, 0.78, -0.4, 0.4) + box(0.6, 0.9, 1.57, -0.1, 0.1)
        self.assertEqual(P.rest(desk), 0.78)
        t = P.tops(desk)
        self.assertEqual((t["nx"], t["nz"], len(t["h"])), (P.NX, P.NZ, P.NX * P.NZ))
        # Over the desk's left the top is the desk's; over the lamp (right, middle) it is the lamp's.
        self.assertEqual(t["h"][3 * P.NX + 2], 0.78)
        self.assertEqual(max(t["h"]), 1.57)

    def test_a_machine_with_a_back_panel_and_a_falling_tray_has_a_top_per_row(self):
        # Rows from the back (z = -0.5) to the front (z = +0.5): a panel at 0.95 and a tray at 0.7, 0.6, 0.5.
        tris = box(-1, 1, 0.95, -0.5, -0.3) + box(-1, 1, 0.7, -0.3, -0.1) + box(-1, 1, 0.6, -0.1, 0.2) + box(-1, 1, 0.5, 0.2, 0.5)
        t = P.tops(tris)
        col = [t["h"][j * P.NX + P.NX // 2] for j in range(P.NZ)]
        self.assertEqual(col[0], 0.95)
        self.assertEqual(col[-1], 0.5)
        self.assertEqual(col, sorted(col, reverse=True), "never rising toward the front")
        self.assertNotEqual(P.rest(tris), 0.95)

    def test_a_hole_takes_the_rest_and_nothing_gives_none(self):
        ring = box(-1, 1, 0.6, -1, -0.5) + box(-1, 1, 0.6, 0.5, 1) + box(-1, -0.5, 0.6, -0.5, 0.5) + box(0.5, 1, 0.6, -0.5, 0.5)
        self.assertEqual(set(P.tops(ring)["h"]), {0.6})
        self.assertIsNone(P.tops([]))
        self.assertIsNone(P.rest([]))


if __name__ == "__main__":
    unittest.main()
