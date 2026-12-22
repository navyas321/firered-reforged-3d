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


class PerRunPick(unittest.TestCase):
    """furn-never-left-out steps 1 to 3: a kind with runs of 0.92 and 5.92 cells has a piece for both, each the one that fits ITS run."""

    @staticmethod
    def e(w, d, h=0.8):
        import import_letsgo_rooms as R
        u = R.UNIT
        return ((0.0, w * u), (0.0, h * u), (0.0, d * u))

    def test_each_run_takes_the_piece_that_fits_it_though_no_one_piece_fits_both(self):
        import import_letsgo_rooms as R
        tried = [dict(e=self.e(0.92, 0.92), q=0, order=0, name="one"), dict(e=self.e(5.92, 0.92), q=0, order=1, name="long")]
        runs = [(5.92, 0.92), (0.92, 0.92)]
        for t in tried:     # neither piece alone fits both runs within the bound
            self.assertFalse(all(R.squeeze(t["e"], t["q"], r)[2] for r in runs), t["name"])
        picks = R.per_run_picks(runs, tried)
        self.assertEqual({r: p["name"] for r, p in picks.items()}, {(5.92, 0.92): "long", (0.92, 0.92): "one"})

    def test_a_run_no_piece_fits_gives_none_so_the_nearest_is_drawn_whole(self):
        import import_letsgo_rooms as R
        self.assertIsNone(R.per_run_picks([(0.92, 0.92), (5.92, 0.92)], [dict(e=self.e(0.92, 0.92), q=0, order=0)]))

    def test_the_nearer_in_size_wins_and_an_earlier_place_breaks_a_tie(self):
        import import_letsgo_rooms as R
        tried = [dict(e=self.e(1.3, 0.92), q=0, order=0, name="far"), dict(e=self.e(0.92, 0.92), q=0, order=2, name="exact"), dict(e=self.e(0.92, 0.92), q=0, order=1, name="exact_earlier")]
        self.assertEqual(R.per_run_picks([(0.92, 0.92)], tried)[(0.92, 0.92)]["name"], "exact_earlier")


class TwoGroupsOfAWholeCounter(unittest.TestCase):
    """BUG-ed438ef8 (the Indigo Plateau Center's counter drawn twice): a room with two groups of a kind laid whole and a single cell of it. The piece is measured over EACH group on its
    own box, stands only on a group it fits, and a counter's other cells are its bar's."""

    def test_each_group_is_measured_on_its_own_box_and_a_group_too_small_for_the_piece_is_left_to_the_bar(self):
        folder = tempfile.mkdtemp()
        # A U seven cells wide and three deep, its arms back, its front bar at +z.
        test_rooms.FrameCounterBar.boxes_glb(os.path.join(folder, "counter.glb"), [(-3.46, -2.54, -1.46, 1.46, 0.7), (2.54, 3.46, -1.46, 1.46, 0.7), (-2.54, 2.54, 0.54, 1.46, 0.7)])
        small_head, small = [[1, 7], [1, 8]], [[0, 8]]
        big_head, big = [[10, 9], [10, 10], [10, 11]], [[[16, 9], [16, 10], [16, 11]], [[11, 11], [12, 11], [13, 11], [14, 11], [15, 11]]]
        part = lambda cells, **more: dict(kind="counter", cells=cells, side="south", **more)
        plan = [part([[0, 5]]), part(small_head, group=[2.0, 2.0]), part(small), part(big_head, group=[7.0, 3.0])] + [part(c) for c in big]
        entry = {"pieces": {"counter": {"path": "letsgo/rooms/counter.glb", "size": [6.92, 0.7, 2.92], "whole": True, "squeeze": [1.0, 1.0]}}}
        cells = {tuple(c) for q in plan for c in q["cells"]}
        old = room_cover.blocked_cells
        room_cover.blocked_cells = lambda m: cells
        try:
            bare = room_cover.bare_cells({}, plan, entry, {"counter": {"class": "piece"}}, folder, released=False)
        finally:
            room_cover.blocked_cells = old
        self.assertEqual(sorted(bare), [(0, 5), (0, 8), (1, 7), (1, 8)], "the U stands over all its own cells; the small group and the single are the bar's")


class WholeGroupPieceAndItsSingles(unittest.TestCase):
    """furn-fill-true-size (C iii): a piece laid whole over a group is never the art for the single cells of its kind elsewhere in the room: each single run takes a variant of its own size."""

    def setUp(self):
        self.folder = tempfile.mkdtemp()
        test_rooms.CounterCorner.box_glb(self.folder, "room_machine.glb", 3.0, 0.8, 1.0)
        self.src = os.path.join(self.folder, "room_machine.glb")

    def test_a_single_cell_of_a_whole_kind_takes_a_variant_of_its_own_size_and_the_group_keeps_the_whole_piece(self):
        item = {"path": "letsgo/rooms/room_machine.glb", "size": [3.0, 0.8, 1.0], "whole": True, "squeeze": [0.9, 0.9]}
        made = room_cover.single_runs_of_whole(item, self.src, self.folder, "room_machine", [(0.92, 0.92), (0.92, 0.92), (1.92, 0.92)])
        self.assertEqual([m["want"] for m in made], [[1.92, 0.92], [0.92, 0.92]], "one file for each distinct single run, the larger first")
        self.assertEqual(item["fitted"], made)
        self.assertEqual(item["path"], "letsgo/rooms/room_machine.glb", "the group still has the whole piece")
        self.assertAlmostEqual(made[1]["size"][0], 0.92, places=2, msg="the single is the piece at the single's size, not the group's")

    def test_a_kind_with_no_single_run_or_not_laid_whole_is_left_alone(self):
        item = {"path": "letsgo/rooms/room_machine.glb", "size": [3.0, 0.8, 1.0], "whole": True}
        self.assertEqual(room_cover.single_runs_of_whole(item, self.src, self.folder, "room_machine", []), [])
        self.assertNotIn("fitted", item)
        plain = {"path": "x.glb", "size": [3.0, 0.8, 1.0]}
        self.assertEqual(room_cover.single_runs_of_whole(plain, self.src, self.folder, "room_machine", [(0.92, 0.92)]), [])
        self.assertNotIn("fitted", plain)
