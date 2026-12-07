"""0.18.0 (C39 floating scenery, C44 broken fences): seat.py's rule, no game files. usage: python tools/letsgo/test_seat.py"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import seat  # noqa: E402

SLOPE = lambda x, z: 0.5 * x   # the ground change grows along x


class Seat(unittest.TestCase):
    def test_a_trees_crown_and_trunk_move_by_the_same_change_under_its_foot(self):
        trunk = (10.0, 14.0, 10.0, 14.0, 0.0, 60.0)
        crown = (0.0, 24.0, 0.0, 24.0, 55.0, 120.0)       # the crown is wider: its middle is elsewhere on the slope
        dy, runs = seat.seat([trunk, crown], [False, False], SLOPE, gap=5.0)
        self.assertEqual(runs, {})
        self.assertAlmostEqual(dy[0], SLOPE(12.0, 12.0))
        self.assertEqual(dy[0], dy[1], "the crown stays on its trunk")

    def test_two_trees_far_apart_each_stand_on_their_own_ground(self):
        a = (0.0, 4.0, 0.0, 4.0, 0.0, 50.0)
        b = (40.0, 44.0, 0.0, 4.0, 0.0, 50.0)
        dy, _ = seat.seat([a, b], [False, False], SLOPE, gap=5.0)
        self.assertAlmostEqual(dy[1] - dy[0], SLOPE(42.0, 2.0) - SLOPE(2.0, 2.0))

    def test_a_fence_rail_joins_its_posts_and_the_posts_stay_upright(self):
        post_a = (0.0, 2.0, 0.0, 2.0, 0.0, 30.0)
        post_b = (38.0, 40.0, 0.0, 2.0, 0.0, 30.0)
        rail = (0.0, 40.0, 0.5, 1.5, 20.0, 24.0)           # longer than high: a run
        dy, runs = seat.seat([post_a, post_b, rail], [True, True, True], SLOPE, gap=5.0)
        self.assertEqual(list(runs), [2])
        # each post moves by the change under it, whole
        self.assertAlmostEqual(dy[0], SLOPE(1.0, 1.0))
        self.assertAlmostEqual(dy[1], SLOPE(39.0, 1.0))
        # the rail is raised by the change under each end, so its ends meet the posts' own lift to within the slope across a post's width
        left = seat.vertex_dy(2, 1.0, 1.0, dy, runs)
        right = seat.vertex_dy(2, 39.0, 1.0, dy, runs)
        self.assertLess(abs(left - dy[0]), 0.5 * 2.0)
        self.assertLess(abs(right - dy[1]), 0.5 * 2.0)
        # a vertical shift keeps a post upright: every vertex of a post moves by one number
        self.assertEqual(seat.vertex_dy(0, 0.0, 0.0, dy, runs), seat.vertex_dy(0, 2.0, 2.0, dy, runs))

    def test_the_gap_in_model_units_follows_the_roots_scale(self):
        self.assertAlmostEqual(seat.gap((0.0, 0.0, 0.01)), 5.0)
        self.assertAlmostEqual(seat.gap(None), seat.TOUCH)


if __name__ == "__main__":
    unittest.main()
