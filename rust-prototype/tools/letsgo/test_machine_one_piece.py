"""BUG-c0f42b3f: a machine FireRed draws over several cells is one whole piece: a made one takes a file for each of the room's runs."""
import json
import os

import import_letsgo_rooms as R

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")


def test_every_made_machine_run_of_every_room_is_one_piece_its_own_size(tmp_path):
    assert R.made_by_run("machine") and R.made_by_run("pool") and not R.made_by_run("shelf") and not R.made_by_run("counter")
    with open(os.path.join(PROTO, "room-plans.json"), encoding="utf-8") as f:
        plan = json.load(f)["rooms"]["FiveIsland_RocketWarehouse"]
    one = tmp_path / "w_machine.glb"
    one.write_bytes(b"")
    entry = {"path": "letsgo/rooms/w_machine.glb"}
    R.made_runs_of(entry, plan, "machine", R.machine_piece, str(tmp_path), "w_machine", colour=None)
    runs = {(round(p["size"][0], 3), round(p["size"][1], 3)) for p in plan if p["kind"] == "machine"}
    assert {tuple(f["want"]) for f in entry["fitted"]} == runs and len(runs) == 4
    for f in entry["fitted"]:
        (w, d), (sx, _, sz) = f["want"], f["size"]
        assert abs(sx - (w - 0.2)) < 0.01 and abs(sz - (d - 0.2)) < 0.04, f

