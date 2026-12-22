"""BUG-cba16f4a: a counter made by rule is one piece on each of FireRed's runs, over every room's plan."""
import json
import os

import import_letsgo_rooms as R

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")


def test_every_counter_run_of_every_room_is_one_piece_its_own_size(tmp_path):
    with open(os.path.join(PROTO, "room-plans.json"), encoding="utf-8") as f:
        rooms = json.load(f)["rooms"]
    sizes = [p["size"] for plan in rooms.values() for p in plan if p["kind"] == "counter"]
    assert sizes
    for run in R.counter_runs(str(tmp_path), "counter", sizes):
        (w, d), (sx, _, sz) = run["want"], run["size"]
        assert abs(sx - w) < 0.01, run
        if d > 1.5:
            assert abs(sz - d) < 0.01, ("a run two cells deep is one piece as deep", run)
        else:
            assert 0.7 < sz <= d + 0.01, run
