"""shelf-whole-cuts: a shelf (bookshelf, shelf, cupboard, display case) is never cut through its middle (Copycat's 2F bookcase was a 0.93 window cut
out of a bookcase 1.82 wide: half books, bare slabs). Its pick takes a whole piece that fits the slot, a cut that ends on one of the piece's own
upright boards, or the piece squeezed by at most a fifth. No game files needed."""
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as R  # noqa: E402

H = 227.0


def lump(z0, z1, y0=0.0, y1=H, x0=7915.0, x1=7975.0):
    return ([x0, x1, z0, z1], (y0, y1))


def two_bays():
    """A made-up shelf of two bays 100 wide along z (0..210): upright boards at 0..3, 103..106 and 207..210, a board at each shelf height across, books."""
    uprights = [lump(0, 3), lump(103, 106), lump(207, 210)]
    boards = [lump(3, 207, y, y + 8) for y in (20, 80, 140, 200)]
    books = [lump(10 + 12 * i, 20 + 12 * i, 28, 70) for i in range(8)] + [lump(115 + 12 * i, 125 + 12 * i, 28, 70) for i in range(8)]
    return uprights + boards + books


def inside(whole, z0, z1):
    return [l for l in whole if l[0][2] >= z0 - 1 and l[0][3] <= z1 + 1]


class ShelfCuts(unittest.TestCase):
    def test_a_window_cut_out_of_the_middle_of_a_bay_is_a_cut_through(self):
        whole = two_bays()
        group = inside(whole, 60, 150)       # half of each bay: no upright at either end
        self.assertIsNotNone(R.shelf_cut(group, whole))

    def test_a_cut_from_one_upright_board_to_the_next_is_closed_on_both_sides(self):
        whole = two_bays()
        self.assertIsNone(R.shelf_cut(inside(whole, 0, 106), whole), "the first bay: end board and middle board")
        self.assertIsNone(R.shelf_cut(inside(whole, 103, 210), whole), "the second bay")

    def test_a_cut_that_ends_on_an_upright_on_one_side_only_is_a_cut_through(self):
        whole = two_bays()
        self.assertIsNotNone(R.shelf_cut(inside(whole, 40, 210), whole), "its left end is in the middle of a bay")
        self.assertEqual(R.shelf_cut(inside(whole, 40, 210), whole), (1, 0))

    def test_a_window_that_only_parts_one_case_from_the_next_cuts_no_shelf(self):
        # two cases touching, each with its own boards: nothing runs across the edge between them
        a = [lump(0, 3), lump(97, 100), lump(3, 97, 80, 88)]
        b = [lump(100, 103), lump(197, 200), lump(103, 197, 80, 88)]
        self.assertIsNone(R.shelf_cut(a, a + b))
        self.assertIsNone(R.shelf_cut([lump(10, 90, 28, 70)], a + b + [lump(10, 90, 28, 70)]), "books alone: no board of the shelf is left out across their edge")

    def test_the_whole_shelf_is_no_cut(self):
        whole = two_bays()
        self.assertIsNone(R.shelf_cut(whole, whole))

    def test_a_back_panel_is_no_upright_board(self):
        back = [lump(0, 210, 0, H, 7973, 7975)]      # a back wall across the whole shelf, as far as the cut reaches in the group
        whole = two_bays() + back
        group = inside(whole, 60, 150) + [lump(60, 150, 0, H, 7973, 7975)]
        self.assertIsNotNone(R.shelf_cut(group, whole))

    def test_a_kitchen_unit_is_never_cut_either(self):
        self.assertIn("kitchen", R.NEVER_CUT)
        self.assertTrue(set(R.SHELF_PICK) <= set(R.NEVER_CUT))

    def test_the_shelf_kinds_are_the_kind_table_names(self):
        import json
        kinds = json.load(open(os.path.join(os.path.dirname(os.path.dirname(HERE)), "room-kinds.json"), encoding="utf-8"))["kinds"]
        for k in R.NEVER_CUT:
            self.assertIn(k, kinds)

    def test_a_shelf_squeezed_past_a_fifth_to_a_narrower_slot_is_no_fit(self):
        copycat = ([0, 182], [0, 230], [0, 90])        # the bookcase: 1.82 wide on a slot of 0.92 (a cell is 100 units)
        self.assertFalse(R.repeat_squeeze(copycat, 0, (0.92, 0.92), shelf=True)[2])
        self.assertTrue(R.repeat_squeeze(copycat, 0, (0.92, 0.92))[2], "the other kinds keep the bound of a half")
        slightly = ([0, 110], [0, 230], [0, 90])       # 0.92 / 1.10 = 0.84: within a fifth
        self.assertTrue(R.repeat_squeeze(slightly, 0, (0.92, 0.92), shelf=True)[2])


if __name__ == "__main__":
    unittest.main()
