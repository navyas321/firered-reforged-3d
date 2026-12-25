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


def test_a_town_beside_a_named_place_keeps_the_water_its_model_draws(tmp_path):
    """A town's sea drawn by its model is laid only where the town is made: re-read for a place next to it, it came back dry."""
    made, world = tmp_path / "made", tmp_path / "world"
    wet = {"zone": "town", "kind": "town", "cells": ["..", "~~"], "width": 2, "height": 2, "floor_kinds": {"a": "sea"}, "heights": ["aa", "aa"], "floor": ["  ", "aa"]}
    put(made / "zones" / "route.json", {"zone": "route", "joins": [{"to": "town"}], "doors": []})
    put(made / "zones" / "town.json", {"zone": "town", "kind": "town", "cells": ["..", "##"], "width": 2, "height": 2, "doors": [], "spots": [1]})
    put(world / "zones" / "town.json", wet)
    named_write.lay(str(made), str(world), {"route"})
    town = json.loads((world / "zones" / "town.json").read_text(encoding="utf-8"))
    assert {k: town[k] for k in ("cells", "width", "height", "floor_kinds", "heights", "floor")} == {k: wet[k] for k in ("cells", "width", "height", "floor_kinds", "heights", "floor")}
    assert town["spots"] == [1]      # the rest is as just read


def test_the_layers_of_a_place_are_written_whole_whoever_re_reads_it(tmp_path):
    """Route 20 lies on two zones and its wall of rock is laid over both at once: a run of the town beside one of them wrote that half anew and
    left the other half as it was, and the route was surfed round Seafoam again."""
    made, world = tmp_path / "made", tmp_path / "world"
    put(made / "zones" / "town.json", {"zone": "town", "joins": [{"to": "east"}], "doors": []})
    put(made / "zones" / "east.json", {"zone": "east", "joins": [], "doors": []})
    put(made / "zones" / "west.json", {"zone": "west", "joins": [], "doors": [], "fresh": True})
    put(world / "zones" / "west.json", {"zone": "west", "joins": [], "doors": []})
    for zone, place in (("town", "cinnabar"), ("east", "route20"), ("west", "route20")):
        put(world / "layers" / (zone + ".json"), {"zone": zone, "firered": place, "blocked": ["old"]})
        put(made / "layers" / (zone + ".json"), {"zone": zone, "firered": place, "blocked": ["new"]})
    put(made / "layers" / "far.json", {"zone": "far", "firered": "route9", "blocked": ["new"]})
    put(world / "layers" / "far.json", {"zone": "far", "firered": "route9", "blocked": ["old"]})
    named_write.lay(str(made), str(world), {"town"})
    blocked = lambda zone: json.loads((world / "layers" / (zone + ".json")).read_text(encoding="utf-8"))["blocked"]
    assert blocked("east") == blocked("west") == ["new"]
    assert blocked("far") == ["old"]                                                 # another place is not written
    assert "fresh" not in json.loads((world / "zones" / "west.json").read_text(encoding="utf-8"))      # nor the far half's zone file
