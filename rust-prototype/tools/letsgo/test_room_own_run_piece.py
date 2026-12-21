"""furn-never-left-out (cause B): each run of a kind takes its own piece; a piece under the bound is drawn scaled whole, never left out."""
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import room_cover  # noqa: E402
import test_rooms  # noqa: E402


class OwnRunPiece(unittest.TestCase):
    def test_a_run_scale_keeps_proportions_and_never_enlarges_past_a_quarter(self):
        size = (3.0, 0.8, 1.0)                                    # a machine that is 3 cells long
        self.assertAlmostEqual(room_cover.run_scale(size, (0.92, 0.92)), 0.92 / 3.0, places=6)      # the one cell run: scaled whole to its length, not squeezed to one cell on one side
        self.assertAlmostEqual(room_cover.run_scale(size, (5.92, 0.92)), 0.92, places=6)            # the long run: as deep as its cells
        self.assertEqual(room_cover.run_scale((0.3, 0.5, 0.3), (5.92, 5.92)), 1.25)                 # a small piece is not blown up past a quarter

    def test_a_kind_with_runs_of_one_cell_and_six_cells_gets_a_piece_for_each_and_none_is_left_out(self):
        folder = tempfile.mkdtemp()
        test_rooms.CounterCorner.box_glb(folder, "room_rubble.glb", 3.0, 0.8, 1.0)
        src = os.path.join(folder, "room_rubble.glb")
        made = room_cover.run_pieces(src, folder, "room_rubble", [(5.92, 0.92), (0.92, 0.92)])
        self.assertEqual([m["want"] for m in made], [[5.92, 0.92], [0.92, 0.92]])
        self.assertEqual(len({m["path"] for m in made}), 2, "one file for each run")
        for m in made:
            self.assertTrue(os.path.exists(os.path.join(folder, os.path.basename(m["path"]))))
        big, small = made
        self.assertAlmostEqual(big["size"][0], 2.76, places=2)
        self.assertAlmostEqual(small["size"][0], 0.92, places=2)
        self.assertGreater(small["size"][1], 0.0)
