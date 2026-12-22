"""BUG-cf3f1557, BUG-66a5e4aa (the owner's ruling, 12-14: made pieces, chosen by rule): a piece the room would leave out, whose own building
holds the kind's part on a base (Silph Co. 9F's telephone on its table), is made from that piece fitted to each of its runs
(room_cover.fitted_piece): the base cut to the run's length, turned a quarter along a run into the room, the part kept whole. rooms.json
lists the files (`fitted`); the game and room_cover lay each run's own (rooms.rs fitted_index, room_cover.fitted_for), and a kind without
the list lays its own file as before. The first tests need no game files; the last makes Silph Co. 2F and the Rocket Warehouse from your
own Let's Go files (FIRERED_LETSGO_ROMFS), else it is skipped.
usage: python tools/letsgo/test_room_fitted.py"""
import json
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
import room_cover  # noqa: E402


def box(x0, x1, y0, y1, z0, z1):
    """The six faces of a box as triangles of (x, y, z) vertices."""
    c = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
    quads = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    return [t for a, b, cc, d in quads for t in ((c[a], c[b], c[cc]), (c[a], c[cc], c[d]))]


def phone_on_table(path):
    """A made piece file like Silph Co. 9F's: a table 2.95 long and 0.92 deep, 0.65 high, and a phone near its left end."""
    j = {"asset": {"version": "2.0"}, "materials": [{"name": "bm_extension01_02"}, {"name": "bm_table04_01"}]}
    prims = [({"material": 0}, ["POSITION"], [3], box(-1.18, -0.82, 0.65, 0.82, -0.23, 0.23)),
             ({"material": 1}, ["POSITION"], [3], box(-1.473, 1.473, 0.0, 0.65, -0.46, 0.46))]
    room_cover._write_glb(path, j, b"", prims, "phone")


class Fitted(unittest.TestCase):
    def test_the_base_is_cut_to_the_run_and_turned_into_the_room_the_phone_kept_whole(self):
        d = tempfile.mkdtemp()
        src = os.path.join(d, "src.glb")
        phone_on_table(src)
        words = ["telephone", "phone", "extension"]
        along = room_cover.fitted_piece(src, os.path.join(d, "along.glb"), (1.92, 0.92), words)
        into = room_cover.fitted_piece(src, os.path.join(d, "into.glb"), (0.92, 1.92), words)
        one = room_cover.fitted_piece(src, os.path.join(d, "one.glb"), (0.92, 0.92), words)
        self.assertEqual(along, [1.92, 0.82, 0.92], "a run along the wall: the table cut to its width")
        self.assertEqual(into, [0.92, 0.82, 1.92], "a run into the room: the table turned a quarter, cut to its depth")
        self.assertEqual(one, [0.92, 0.82, 0.92])
        for name in ("along.glb", "into.glb", "one.glb"):
            _, _, prims = room_cover._glb_prims(os.path.join(d, name))
            phone = [v for _, m, _, _, tris in prims if "extension" in m for t in tris for v in t]
            # the phone whole: its own 0.36 x 0.46, standing on the table's top
            self.assertAlmostEqual(max(v[0] for v in phone) - min(v[0] for v in phone), 0.36, places=3, msg=name)
            self.assertAlmostEqual(max(v[2] for v in phone) - min(v[2] for v in phone), 0.46, places=3, msg=name)
            self.assertAlmostEqual(min(v[1] for v in phone), 0.65, places=3, msg=name)
        self.assertIsNone(room_cover.fitted_piece(src, os.path.join(d, "none.glb"), (0.92, 0.92), ["cupboard"]), "no part of the kind: nothing made")

    def test_a_run_lays_its_own_file_and_a_kind_without_fitted_lays_its_own(self):
        art = {"path": "letsgo/rooms/a_fit_192x92.glb", "size": [1.92, 0.82, 0.92], "base_back": 0.1,
               "fitted": [{"want": [1.92, 0.92], "path": "letsgo/rooms/a_fit_192x92.glb", "size": [1.92, 0.82, 0.92]},
                          {"want": [0.92, 1.92], "path": "letsgo/rooms/a_fit_92x192.glb", "size": [0.92, 0.82, 1.92]}]}
        self.assertEqual(room_cover.fitted_for(art, 0.92, 1.92)["path"], "letsgo/rooms/a_fit_92x192.glb")
        self.assertNotIn("base_back", room_cover.fitted_for(art, 0.92, 1.92))
        self.assertIs(room_cover.fitted_for(art, 2.92, 0.92), art, "a run with no file of its own: the kind's own")
        plain = {"path": "letsgo/rooms/b.glb", "size": [1.0, 1.0, 1.0]}
        self.assertIs(room_cover.fitted_for(plain, 0.92, 1.92), plain, "no fitted list: the kind's own on every run")

    def test_a_part_on_a_base_fits_a_run_when_its_cut_covers_half_of_it(self):
        import import_letsgo_rooms as R
        u = R.UNIT
        table = ((-1.473 * u, 1.473 * u), (0.0, 0.82 * u), (-0.46 * u, 0.46 * u))
        for run in ((1.92, 0.92), (0.92, 1.92), (0.92, 0.92)):
            self.assertTrue(R.fitted_run_fits(table, 0, run), run)
        # a cupboard run of eight cells: no cut of a 2.95 long piece covers half of it
        self.assertFalse(R.fitted_run_fits(table, 0, (7.92, 0.92)))

    def test_silph_co_2f_and_the_rocket_warehouse_take_the_phone_fitted_to_each_run(self):
        romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
        if not os.path.isdir(os.path.join(romfs, "bin", "field", "model", "t011r04")):
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        import import_letsgo_rooms as R
        self.assertFalse(R.ONLY, "FR3D_ONLY_ROOMS is not set for the tests")
        rows = {r["map"]: r for r in json.load(open(os.path.join(PROTO, "rooms.json"), encoding="utf-8"))["rooms"]}
        tmp = tempfile.mkdtemp()
        run = R.RoomRun(romfs, os.path.join(tmp, "out"), PROTO, os.path.join(tmp, "work"))
        made = R.make_rooms(run, [rows["SilphCo_2F"], rows["FiveIsland_RocketWarehouse"]], log=lambda *a: None)
        for room, runs in (("SilphCo_2F", {(1.92, 0.92), (0.92, 1.92)}), ("FiveIsland_RocketWarehouse", {(0.92, 0.92), (1.92, 0.92)})):
            phone = made["rooms"][room]["pieces"]["telephone"]
            self.assertNotIn((room, "telephone"), made["unbound"], room)
            if room == "SilphCo_2F":      # each floor's own room holds its phone: the run's own thing (20ef57bcbc)
                self.assertTrue(phone["found"].startswith("own room"), phone["found"])
                self.assertTrue(phone["source"].startswith("t011r04/t011r040"), phone["source"])
            else:
                self.assertTrue(phone["found"].startswith("own building, fitted"), phone["found"])
                self.assertTrue(phone["source"].startswith("t011r04/t011r0409_00:"), phone["source"])
            if room == "SilphCo_2F":      # its cuts are a hand's size: a stand of its own on each cell, no run cut
                self.assertTrue(phone.get("repeat") and "fitted" not in phone, phone)
                self.assertTrue(os.path.exists(os.path.join(tmp, "out", phone["path"][len("letsgo/"):])), phone["path"])
                continue
            self.assertEqual({tuple(v["want"]) for v in phone["fitted"]}, runs, room)
            for v in phone["fitted"]:
                self.assertTrue(os.path.exists(os.path.join(tmp, "out", v["path"][len("letsgo/"):])), v["path"])
                self.assertLessEqual(max(abs(v["size"][0] - v["want"][0]), abs(v["size"][2] - v["want"][1])), 0.05, v)
        # BUG-66a5e4aa: the warehouse's cupboard repeats (RC-19 i) as a shelf does: whole pieces along its runs of up to eight cells, none left out
        self.assertNotIn(("FiveIsland_RocketWarehouse", "cupboard"), made["unbound"])
        self.assertIn("cupboard", made["rooms"]["FiveIsland_RocketWarehouse"]["pieces"])

    def test_the_cupboard_kind_repeats_as_the_shelf_it_wears_does(self):
        # BUG-66a5e4aa: a cupboard run of eight cells has no cut of a 2.95 long piece that covers half of it, so the kind is laid as N whole pieces
        kinds = json.load(open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8"))["kinds"]
        self.assertTrue(kinds["cupboard"].get("repeat"), "cupboard repeats")
        self.assertEqual(kinds["cupboard"]["letsgo"], kinds["shelf"]["letsgo"])
        self.assertTrue(kinds["shelf"].get("repeat"))
        self.assertIn("cupboard", __import__("importlib").import_module("make_room_kinds").REPEAT)


if __name__ == "__main__":
    unittest.main()
