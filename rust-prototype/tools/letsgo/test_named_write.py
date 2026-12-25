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


def test_every_zone_the_run_re_reads_is_named_for_making(tmp_path):
    """A zone read again is as the reader reads it: a town's drawn water, shut banks and rocks are laid only where it is made. Route 20 and
    Route 23 came open again, and Fuchsia's ponds dry, each time one was written beside a named place and not made."""
    made, world = tmp_path / "made", tmp_path / "world"
    put(made / "zones" / "route.json", {"zone": "route", "joins": [{"to": "town"}], "doors": []})
    put(made / "zones" / "town.json", {"zone": "town", "joins": [], "doors": []})
    put(made / "zones" / "apart.json", {"zone": "apart", "joins": [], "doors": []})
    put(world / "zones" / "town.json", {"zone": "town", "joins": [], "doors": [], "cells": ["~~"]})
    written = named_write.lay(str(made), str(world), {"route"})
    assert written == {"route", "town"}
    assert "cells" not in json.loads((world / "zones" / "town.json").read_text(encoding="utf-8"))      # as read: the maker lays the rest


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
    written = named_write.lay(str(made), str(world), {"town"})
    blocked = lambda zone: json.loads((world / "layers" / (zone + ".json")).read_text(encoding="utf-8"))["blocked"]
    assert blocked("east") == blocked("west") == ["new"]
    assert blocked("far") == ["old"]                                                 # another place is not written
    # the far half's cut is new with them: its zone is read in and named for making too
    assert written == {"town", "east", "west"}
    assert json.loads((world / "zones" / "west.json").read_text(encoding="utf-8"))["fresh"]
