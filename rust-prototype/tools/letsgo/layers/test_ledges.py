"""The cell a door is walked into from, and no FireRed ledge in a zone Let's Go has (D-1580: its own col_jump stay; the lay() rule that moved
FireRed's onto Let's Go's ground, and its tests, went with it)."""
import json
import pathlib

import ledges
import plan
from test_plan import firered, made_zone, put


def test_the_cell_a_door_is_walked_into_from_is_kept_free():
    """Route 15 (9,47): a fence lay on the cell west of the gate's door, so the door, walked into eastwards, never opened."""
    zone = {"doors": [{"cells": [[9, 13]], "dir": "east"}, {"cells": [[4, 1], [5, 1]], "dir": "north"}, {"cells": [[7, 7]], "dir": None}]}
    assert ledges.doorsteps(zone) == {(8, 13), (4, 2), (5, 2)}


def test_a_let_s_go_zone_s_layers_hold_no_ledge_of_firered_s(tmp_path):
    """D-1580: FireRed's ledges laid on Let's Go's flat ground stopped the player going north (Pewter up to 42 steps round). Its own col_jump stay."""
    cells = ["#########"] + ["#.......#"] * 7 + ["####.####"]
    for name, to in (("made001", "made002"), ("made002", "made001")):
        put(tmp_path / "lg" / "zones" / (name + ".json"), dict(made_zone(name, to, [4, 4]), cells=cells, width=9, height=9,
                                                             doors=[{"id": name + ":door:0", "cells": [[4, 8]], "dir": "south", "to": to, "arrive": [4, 7]}]))
    put(tmp_path / "rows" / "made001.json", {"zone": "made001", "firered": "made_town", "from": "made_house", "rows": []})
    put(tmp_path / "rows" / "made002.json", {"zone": "made002", "firered": "made_house", "from": "made_town", "rows": []})
    fr = [dict(firered(name, to), tiles=["a" * 9] * 9, cells=[0x3000] * 81, warps=[{"at": [4, 8], "map": to}],
               behaviors=[0x3B if i // 9 == 4 and 1 < i % 9 < 6 else 0x69 if i == 76 else 0 for i in range(81)],
               npcs=[{"local_id": 1, "at": [3, 3], "graphics": "OBJ_EVENT_GFX_BOY"}]) for name, to in (("made_town", "made_house"), ("made_house", "made_town"))]
    got = plan.run(str(tmp_path / "lg"), {m["id"]: m for m in fr}, str(tmp_path / "rows"))
    plan.write(got, str(tmp_path / "lg"))
    for name in ("made001", "made002"):
        out = json.loads((tmp_path / "lg" / "layers" / (name + ".json")).read_text(encoding="utf-8"))
        assert not [a for a in out.get("acts", []) if 0x38 <= a["behavior"] <= 0x3F] and not out.get("blocked"), name


def test_no_row_asks_a_ledge_of_firered_s_in_a_zone():
    """D-1580: a zone has its own col_jump and no other; a row that keeps a way one way blocks it instead."""
    asked = [(path.name, row["ledge"]) for path in sorted(pathlib.Path(ledges.__file__).with_name("rows").glob("*.json"))
             for row in json.loads(path.read_text(encoding="utf-8"))["rows"] if "ledge" in row]
    assert asked == []
