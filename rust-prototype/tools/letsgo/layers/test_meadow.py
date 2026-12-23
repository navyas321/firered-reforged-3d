"""The Safari's first field (D-1507): GO Park's meadow, opened by its layer, where no step is counted."""
import json

import meadow
import plan
from world import read


def test_the_parks_free_cells_nobody_comes_to_are_listed_shut_for_the_layer_to_open():
    ground = {"free": [[False, True], [True, False]]}
    assert read.shut("gogo_park01", ground, set()) == [[1, 0], [0, 1]]
    assert read.shut("made001", ground, set()) == []


def test_the_meadow_is_opened_given_its_two_ways_and_counts_no_step():
    zone = {"zone": "gogo_park01", "shut": [[x, z] for z in range(2, 6) for x in range(3, 8)]}
    got = meadow.lay(zone)
    assert got["firered"] == "safari_meadow" and got["steps"] is False and got["open"] == zone["shut"]
    assert got["doors_made"] == [{"cell": [5, 5], "to": "safari_zone_entrance", "event": "warp:4,1"},
                                 {"cell": [5, 2], "to": "safari_zone_center", "event": "warp:26,30"}]


def test_the_plan_s_writer_writes_the_meadow_s_layer_beside_the_others(tmp_path):
    (tmp_path / "zones").mkdir()
    (tmp_path / "zones" / "gogo_park01.json").write_text(json.dumps({"zone": "gogo_park01", "shut": [[1, 1], [1, 2]]}), encoding="utf-8")
    plan.write(plan.Plan({}, [], 0, [], []), str(tmp_path))
    assert json.loads((tmp_path / "layers" / "gogo_park01.json").read_text(encoding="utf-8"))["firered"] == "safari_meadow"
