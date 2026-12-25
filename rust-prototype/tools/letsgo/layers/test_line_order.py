"""A trigger's line lies past everyone FireRed's player passes before it (lines.ahead): the Nugget Rocket's line once lay across the
foot of the bridge, ahead of the five he comes after."""
import json
import os

import pytest

import lines
import zone_form

MADE = os.environ.get("FIRERED_MADE_WORLD")

# a made-up bridge: one way north from the south end, five on it, the line at the far end
BRIDGE = {(x, z) for x in range(2) for z in range(12)}
WAY = [([(0, 11)], [(0, 11)])]
FIVE = [("npc:%d" % i, (1, z), (1, z)) for i, z in enumerate((9, 8, 7, 6, 5), 2)]
FAR_END = [(0, 2), (1, 2)]


def test_a_line_at_the_far_end_is_in_fire_red_s_order():
    assert lines.ahead(BRIDGE, None, BRIDGE, None, WAY, [("rocket", FAR_END, FAR_END)], FIVE) == []


def test_a_line_laid_across_the_foot_of_the_bridge_is_ahead_of_all_five():
    got = lines.ahead(BRIDGE, None, BRIDGE, None, WAY, [("rocket", FAR_END, [(0, 10), (1, 10)])], FIVE)
    assert got == [("rocket", name) for name, _, _ in FIVE]


def test_from_the_far_side_the_same_line_is_judged_from_there():
    north = [([(0, 0)], [(0, 0)])]      # FireRed has the five behind the line from here, and so does the made bridge
    assert lines.ahead(BRIDGE, None, BRIDGE, None, north, [("rocket", FAR_END, FAR_END)], FIVE) == []


def test_a_line_fire_red_walks_round_orders_nothing():
    wide = BRIDGE | {(2, z) for z in range(12)}
    assert lines.ahead(wide, None, BRIDGE, None, WAY, [("shoes", [(0, 2)], [(0, 10), (1, 10)])], FIVE) == []


def test_the_made_world_is_read_by_the_whole_made_line(tmp_path):
    """The layer's run of a line, not only the cells its events stand on: across the foot of the bridge it is ahead of all five."""
    place = {"id": "bridge", "tiles": [[0, 0, 0]] * 12, "cells": [0] * 36, "behaviors": [0] * 36, "warps": [{"at": [0, 11], "to": [0, 0], "map": "town"}],
             "npcs": [{"local_id": i, "at": [1, z], "trainer_type": "TRAINER_TYPE_NORMAL", "graphics": "BOY", "script": "s"} for i, z in enumerate((9, 8, 7), 2)]
             + [{"local_id": 9, "at": [2, 2], "graphics": "MAN", "script": "s"}],      # one beside the two cells closes the bridge of three
             "coords": [{"at": [x, 2], "script": "Rocket", "var": "V", "var_value": 0} for x in range(2)]}
    (tmp_path / "zones").mkdir()
    (tmp_path / "layers").mkdir()
    zone = {"zone": "z", "width": 4, "cells": ["...#"] * 12, "spots": [], "doors": [], "joins": []}
    cells = {"npc:%d" % i: [1, z] for i, z in enumerate((9, 8, 7), 2)}
    cells.update({"npc:9": [2, 1], "warp:0,11": [0, 11], "trigger:0,2": [0, 10], "trigger:1,2": [0, 10]})
    layer = {"zone": "z", "firered": "bridge", "cells": cells, "triggers": [{"events": ["trigger:0,2", "trigger:1,2"], "cells": [[0, 10], [1, 10], [2, 10]]}]}
    (tmp_path / "zones" / "z.json").write_text(json.dumps(zone))
    (tmp_path / "layers" / "z.json").write_text(json.dumps(layer))
    assert lines.ahead_world(str(tmp_path), {"bridge": place})[:1] == ["bridge: the line of trigger:1,2 lies ahead of npc:2"]


@pytest.mark.skipif(not MADE, reason="FIRERED_MADE_WORLD names no made world")
def test_no_made_line_lies_ahead_of_those_it_comes_after():
    data = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "data")
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        places = {m["id"]: m for m in json.load(f)["maps"]}
    assert lines.ahead_world(MADE, places) == []
