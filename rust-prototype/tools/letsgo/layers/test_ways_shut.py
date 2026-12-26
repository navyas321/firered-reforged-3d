"""A way onward that FireRed shuts until a script opens it lies on its gate, never on open floor in front of it (BUG-5e1a7bbe)."""
import json
import os

import pytest

import gates
import things
import walks
import zone_form

WORLD = os.environ.get("FIRERED_MADE_WORLD")


def test_a_shut_way_onward_lies_on_its_gate():
    place = {"tiles": ["XXXXXXXXX"] * 4, "cells": [0x400] * 36, "behaviors": [0] * 36, "warps": [{"at": [6, 2]}, {"at": [3, 3]}]}
    layer = {"cells": {"warp:6,2": [1, 2], "warp:3,3": [3, 3]}, "named": [[6, 1, 1, 0]], "gates": [{"cells": [[1, 0]], "opens": [{"flag": 7, "set": True}]}]}
    zone = {"cells": ["....."] * 4, "doors": [{"cells": [[1, 0], [1, 1], [1, 2]]}]}      # the door the gate's cell lies in, as a real doorway does
    added = gates.ways_shut(layer, place, zone, {(6, 1): {1}, (6, 2): {0}})
    assert added == [(1, 1), (1, 2)] and layer["gates"][0]["cells"] == [[1, 0]], "the shutter keeps its doorway; an open warp stays as it is"
    assert layer["gates"][1:] == [{"cells": [[1, 1], [1, 2]], "model": None, "opens": [{"flag": 7, "set": True}], "shut": True}], "every door cell"
    assert gates.ways_shut(layer, place, zone, {(6, 2): {0}}) == [], "once"


def test_a_warp_laid_one_cell_short_of_its_door_shuts_the_whole_way():
    """LANCE's room: Let's Go's door is the gate's cell and the one before it, FireRed's warp is laid a cell short of both."""
    place = {"tiles": ["XXXXXXXXX"] * 4, "cells": [0x400] * 36, "behaviors": [0] * 36, "warps": [{"at": [6, 2]}]}
    layer = {"cells": {"warp:6,2": [1, 2]}, "named": [[6, 1, 1, 0]], "gates": [{"cells": [[1, 0]], "opens": [{"flag": 7, "set": True}]}]}
    zone = {"cells": ["....."] * 4, "doors": [{"cells": [[1, 0], [1, 1]]}]}
    assert gates.ways_shut(layer, place, zone, {(6, 1): {1}, (6, 2): {0}}) == [(1, 1), (1, 2)]


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_made_room_has_a_way_on_open_floor_that_fire_red_shuts():
    data = os.path.join(WORLD, "..", "..", "..", "data")
    _, maps, zones, layers = things.read(WORLD, data)
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    said = []
    for layer in layers:
        for part in [layer] + layer.get("also", []):
            name = part.get("firered")
            if name not in maps or not part.get("gates"):
                continue
            place, zone = maps[name], zones[part["zone"]]
            ground, bits = zone_form.fr_grid(place)[0], walks.read(place, field).tiles
            gate = {tuple(c) for g in part["gates"] for c in g["cells"]}
            for warp in place.get("warps", []):
                at = tuple(warp["at"])
                cell = part.get("cells", {}).get("warp:%d,%d" % at)
                if at in ground or 0 not in bits.get(at, ()) or not cell:
                    continue
                near = {(n[2], n[3]) for n in part.get("named", []) if abs(n[0] - at[0]) + abs(n[1] - at[1]) <= 1}
                shutter = next((g["cells"] for g in part["gates"] if near & {tuple(c) for c in g["cells"]}), [])
                way = [c for d in zone.get("doors", []) if any(x in d["cells"] for x in shutter) for c in d["cells"]] + [cell]
                said += [(name, part["zone"], (x, y)) for x, y in way if (x, y) not in gate and zone["cells"][y][x] == "."]
    assert not said, "walked past its gate: %s" % said
