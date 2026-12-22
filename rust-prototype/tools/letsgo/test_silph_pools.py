"""card silph-fountains (BUG-2969836b): the Silph lobby's two fountains were rows of white seats (one part of Let's Go's repeated). Each run of the pool is made."""
import json
import os

import import_letsgo_rooms as rooms

HERE = os.path.dirname(os.path.abspath(__file__))


def test_every_run_of_the_silph_pools_gets_a_file_of_its_own_size(tmp_path):
    with open(os.path.join(HERE, "..", "..", "room-plans.json"), encoding="utf-8") as f:
        plan = json.load(f)["rooms"]["SilphCo_1F"]
    rooms.pool_piece(str(tmp_path / "f.glb"), 3.0, 8.0)
    entry = {"path": "letsgo/rooms/f.glb"}
    rooms.made_runs_of(entry, plan, "fountain", rooms.MAKERS["pool"], str(tmp_path), "f")
    want = {(round(p["size"][0], 3), round(p["size"][1], 3)) for p in plan if p["kind"] == "fountain"}
    assert {tuple(f["want"]) for f in entry["fitted"]} == want and len(want) > 3
    for f in entry["fitted"]:
        assert os.path.isfile(tmp_path / os.path.basename(f["path"]))
        w, h, d = f["size"]
        assert abs(w - f["want"][0]) < 0.01 and abs(d - f["want"][1]) < 0.01 and h < 0.4, f
    assert "pool" in rooms.MADE_KINDS and not (tmp_path / "f.glb").exists() and entry["path"] == entry["fitted"][0]["path"]
