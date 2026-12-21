"""pallet-bank-end: the bank's end piece matched to the lip and its toe squared (bank_end.py) on a made-up piece. No game files."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bank_end as be  # noqa: E402


def end_piece():
    """Pallet's block05_area02 as read from the made file: x 4.14 to 5.14, z 15.04 to 15.44, top 0.35, the toe going from x 4.96 (z 15.08) to 5.14 (z 15.44)."""
    return [[(4.14, 0.35, 15.04), (4.14, 0.35, 15.44), (4.96, 0.35, 15.08)], [(4.96, 0.35, 15.08), (4.14, 0.35, 15.44), (5.14, 0.35, 15.44)],
            [(4.14, 0.0, 15.04), (4.96, 0.0, 15.08), (4.14, 0.0, 15.44)]]


class BankEnd(unittest.TestCase):
    def test_the_top_is_raised_to_a_lip_a_step_over_it_and_the_toe_is_squared(self):
        out = be.square_toe(end_piece(), 0.5)
        tops = {v[1] for t in out for v in t if v[1] > 0.3}
        self.assertEqual(tops, {0.5}, 'the cap top matched to the lip')
        self.assertEqual(min(v[1] for t in out for v in t), 0.0, 'the foot stays where it was')
        self.assertEqual({v[0] for t in out for v in t if v[2] == 15.08}, {5.14}, 'the toe is one line, not a diagonal')

    def test_a_lip_far_over_it_or_none_over_it_is_left_alone_for_the_height(self):
        self.assertEqual({v[1] for t in be.square_toe(end_piece(), 0.9) for v in t if v[1] > 0.3}, {0.35}, 'a 0.55 step is no lip to match')
        self.assertEqual({v[1] for t in be.square_toe(end_piece(), 0.35) for v in t if v[1] > 0.3}, {0.35})

    def test_nothing_else_moves(self):
        before, after = end_piece(), be.square_toe(end_piece(), 0.5)
        self.assertEqual(len(before), len(after))
        self.assertEqual([(v[0], v[2]) for t in before for v in t if v[0] == 4.14], [(v[0], v[2]) for t in after for v in t if v[0] == 4.14], 'the far end keeps its place')


if __name__ == '__main__':
    unittest.main()
