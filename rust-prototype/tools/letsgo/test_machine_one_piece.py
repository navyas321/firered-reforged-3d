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



def test_a_made_machine_is_no_plain_box_on_any_side(tmp_path, monkeypatch):
    """BUG-c0f42b3f (the Rocket Hideout B3F): the made machine had its one panel on the south face, so from any other side it read as a plain grey box."""
    said = {}
    monkeypatch.setattr(R, "_made_parts", lambda out, parts, tops_out=False: said.update({k: solids for k, _, solids in parts}) or (None, None))
    R.machine_piece(str(tmp_path / "m.glb"), 3.0, 2.0)
    (x0, y0, z0), (x1, y1, z1) = said["body"][0]
    things = [s for k, v in said.items() if k not in ("body", "plinth") for s in v if s[0] != "disc" and s[0] != "taper"]
    on = {"south": any(a[2] >= z1 - 1e-9 for a, b in things), "north": any(b[2] <= z0 + 1e-9 for a, b in things),
          "east": any(a[0] >= x1 - 1e-9 for a, b in things), "west": any(b[0] <= x0 + 1e-9 for a, b in things)}
    assert all(on.values()), on
