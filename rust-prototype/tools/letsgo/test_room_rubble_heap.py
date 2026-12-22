"""card mansion-rubble (BUG-05ef721b): a run of rubble is a heap of stones over all its cells, never rows of one tall slab.
The runs are the plan's real ones; the source piece is a box of the Mansion's rubble rock's own size (t004r0101_00:rock_all_t004r0101)."""
import json
import os
import tempfile
import unittest

import room_cover
import test_rooms
import import_letsgo_rooms as rooms

PLANS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "room-plans.json")
ROCK = (1.334, 1.805, 0.514)


def rubble_runs(room):
    """(width, depth) of each rubble piece of the room, in its side's frame: what the game asks a fitted file for."""
    with open(PLANS, encoding="utf-8") as f:
        rooms = json.load(f)["rooms"]
    plan = rooms[room]
    out = []
    for p in (plan["pieces"] if isinstance(plan, dict) else plan):
        if p["kind"] == "rubble":
            x0, z0, x1, z1 = room_cover.piece_rect(p["cells"])
            w, d = x1 - x0, z1 - z0
            out.append((w, d) if p["side"] in ("south", "north") else (d, w))
    return out


class RubbleHeap(unittest.TestCase):
    def test_every_run_of_the_three_floors_is_a_heap_over_all_its_cells(self):
        for room in ("PokemonMansion_1F", "PokemonMansion_2F", "PokemonMansion_3F"):
            runs = rubble_runs(room)
            self.assertTrue(runs, room)
            with tempfile.TemporaryDirectory() as folder:
                test_rooms.CounterCorner.box_glb(folder, "r.glb", *ROCK)
                item = {"path": "letsgo/rooms/r.glb", "size": list(ROCK), "repeat": True, "tops": {}, "base_back": 0.1}
                room_cover.heap_runs(item, os.path.join(folder, "r.glb"), folder, "r", runs)
                self.assertNotIn("repeat", item)      # the game would lay it as N whole pieces again
                self.assertNotIn("tops", item)
                self.assertEqual({tuple(f["want"]) for f in item["fitted"]}, {(round(w, 3), round(d, 3)) for w, d in runs})
                self.assertEqual(item["path"], item["fitted"][0]["path"])
                for f in item["fitted"]:
                    (w, d), (sw, sh, sd) = f["want"], f["size"]
                    self.assertLessEqual(sw, w + 0.001, (room, f))
                    self.assertLessEqual(sd, d + 0.001, (room, f))
                    self.assertLess(sh, 1.0, "a heap, not a wall of slabs")
                    tris = room_cover.read_glb(os.path.join(folder, os.path.basename(f["path"])))
                    tops = [(sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3, max(v[1] for v in t)) for t in tris]
                    # stone over every one of the run's cells, at least 80% of each (a rock's corner leaves floor)
                    nx, nz = max(1, round(w + 0.08)), max(1, round(d + 0.08))
                    for i in range(nx):
                        for k in range(nz):
                            points = [(-w / 2 + (i + (a + 0.5) / 4) * w / nx, -d / 2 + (k + (b + 0.5) / 4) * d / nz) for a in range(4) for b in range(4)]
                            covered = sum(any(room_cover_hit(t, px, pz) for t in tris) for px, pz in points)
                            self.assertGreaterEqual(covered / 16, 0.8, (room, f["want"], i, k))
                    self.assertGreater(len({round(y, 2) for _, _, y in tops}), 6, "stones of several heights, not one repeated row")


ROMFS = os.environ.get("FIRERED_LETSGO_ROMFS")


@unittest.skipUnless(ROMFS and os.path.isdir(ROMFS), "FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
class TheImporterStep(unittest.TestCase):
    def test_the_mansions_room_is_made_with_a_heap_for_each_of_its_runs(self):
        proto = os.path.join(os.path.dirname(PLANS))
        with open(os.path.join(proto, "rooms.json"), encoding="utf-8") as f:
            row = next(r for r in json.load(f)["rooms"] if r["map"] == "PokemonMansion_1F")
        with tempfile.TemporaryDirectory() as folder:
            run = rooms.RoomRun(ROMFS, os.path.join(folder, "out"), proto, os.path.join(folder, "work"))
            made = rooms.make_rooms(run, [row], log=lambda *a: None)["rooms"]["PokemonMansion_1F"]
            item = made["pieces"]["rubble"]
            self.assertNotIn("repeat", item)
            self.assertEqual({tuple(f["want"]) for f in item["fitted"]},
                             {(round(w, 3), round(d, 3)) for w, d in rubble_runs("PokemonMansion_1F")})
            for f in item["fitted"]:
                self.assertTrue(os.path.isfile(os.path.join(run.dest, os.path.basename(f["path"]))), f)


def room_cover_hit(t, x, z):
    """Whether (x, z) lies under the triangle, looked at from above."""
    (ax, _, az), (bx, _, bz), (cx, _, cz) = t
    s = [(bx - ax) * (z - az) - (bz - az) * (x - ax), (cx - bx) * (z - bz) - (cz - bz) * (x - bx), (ax - cx) * (z - cz) - (az - cz) * (x - cx)]
    return (min(s) >= -1e-9 or max(s) <= 1e-9) and any(abs(v) > 1e-9 for v in s)


if __name__ == "__main__":
    unittest.main()
