import unittest
import area_rules as a


class SeamJoin(unittest.TestCase):
    def test_a_join_has_no_gap(self):
        # Two models of one map meet at x = 10 (model A to its left of it, B to its right): A's seam is 'right', B's is 'left'.
        seam_a, seam_b = {'right': 10.0}, {'left': 10.0}
        # A triangle of A straddling the seam, its middle on B's side (x 10.4): the old middle rule dropped it from A, and B's own triangles
        # (a different triangulation) started further right: the sliver between was drawn by neither.
        straddle_a = [(9.2, 3.0), (10.9, 3.0), (10.5, 4.0)]
        mid = a.centre_of(straddle_a)[0]
        self.assertGreater(mid, 10.0)
        self.assertTrue(a.seam_cuts('ground', a.beyond(seam_a, *a.centre_of(straddle_a))), 'the old rule dropped it')
        self.assertFalse(a.seam_drops('ground', seam_a, straddle_a), 'the surface rule keeps it: the join has no gap')
        self.assertFalse(a.seam_drops('water', seam_a, straddle_a))
        # and B keeps its own straddling triangle too (its corners reach back over the seam): the strip is drawn by both
        straddle_b = [(9.6, 5.0), (11.2, 5.0), (10.2, 6.0)]
        self.assertFalse(a.seam_drops('ground', seam_b, straddle_b))
        # a triangle wholly past the seam goes to the other model, on both sides
        self.assertTrue(a.seam_drops('ground', seam_a, [(10.2, 1.0), (11.0, 1.0), (10.6, 2.0)]))
        self.assertTrue(a.seam_drops('ground', seam_b, [(8.0, 1.0), (9.0, 1.0), (8.5, 2.0)]))
        # a prop is not a surface: it keeps the middle's rule (it belongs to exactly one model)
        self.assertTrue(a.seam_drops('prop', seam_a, straddle_a) == a.seam_cuts('prop', a.beyond(seam_a, *a.centre_of(straddle_a))))
        # a bridge is never dropped
        self.assertFalse(a.seam_drops('bridge', seam_a, [(11.0, 1.0), (12.0, 1.0), (11.5, 2.0)]))


if __name__ == '__main__':
    unittest.main()
