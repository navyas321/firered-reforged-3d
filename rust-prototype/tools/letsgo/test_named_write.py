"""A run of named places over a whole world (named_write.py): what of the places it did not name it has to write."""
import json

import named_write


def put(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data), encoding="utf-8")


def door(to, arrive, ident):
    return {"id": ident, "cells": [[1, 1]], "to": to, "arrive": arrive}


def test_another_place_s_door_into_a_named_one_takes_the_new_arrival(tmp_path):
    """A named room made again may move the cell its way in comes out on; the town that was not named kept the old cell."""
    made, world = tmp_path / "made", tmp_path / "world"
    put(made / "zones" / "room.json", {"zone": "room", "doors": [door("town", [3, 3], "room:door:0")]})
    put(made / "zones" / "town.json", {"zone": "town", "grass": [], "doors": [door("room", [5, 2], "town:door:0"), door("far", [9, 9], "town:door:1")]})
    put(world / "zones" / "room.json", {"zone": "room", "doors": [door("town", [3, 3], "room:door:0")]})
    put(world / "zones" / "town.json", {"zone": "town", "grass": [[0, 0]], "doors": [door("room", [2, 2], "town:door:0"), door("far", [1, 1], "town:door:1")]})
    named_write.lay(str(made), str(world), {"room"})
    town = json.loads((world / "zones" / "town.json").read_text(encoding="utf-8"))
    assert [d["arrive"] for d in town["doors"]] == [[5, 2], [1, 1]]      # the way into the named room only
    assert town["grass"] == [[0, 0]]                                     # and nothing else of the other place
