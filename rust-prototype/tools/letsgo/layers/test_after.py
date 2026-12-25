"""The rules asked again after the layers' last step (after.py)."""
import after

PLACE = {"id": "made", "npcs": [{"local_id": 1, "at": [0, 0], "graphics": "OBJ_EVENT_GFX_BOY"}, {"local_id": 2, "at": [1, 0], "graphics": "OBJ_EVENT_GFX_GIRL"},
                                {"local_id": 3, "at": [2, 0], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"}]}
ZONE = {"furniture": [{"name": "room/counter/c01", "cells": [[4, 4]]}], "spots": []}


def test_every_placed_thing_is_asked_its_rule_again():
    fine = {"cells": {"npc:1": [1, 1], "npc:2": [2, 2], "npc:3": [4, 4], "sign:3,3": [6, 6]}, "named": [[3, 3, 6, 6]], "gates": [{"cells": [[6, 6]]}]}
    assert after.broken(PLACE, ZONE, fine) == []
    bad = {"cells": {"npc:1": [4, 4], "npc:2": [4, 4], "sign:3,3": [5, 5]}, "named": [[3, 3, 6, 6]],
           "gates": [{"cells": [[6, 6], [4, 4]], "make": "shutter", "shut": True}]}
    assert [r[0] for r in after.broken(PLACE, ZONE, bad)] == ["in furniture", "in a shut door", "in furniture", "in a shut door", "two on one cell",
                                                              "a door's sign off its door"]


def test_a_story_line_that_shuts_a_way_firered_leaves_open_is_named(monkeypatch):
    """A corridor with a door at each end and a second corridor round its middle: the line's extra cell shuts the second one."""
    ways = {(x, 0) for x in range(7)} | {(x, 2) for x in range(7)} | {(0, 1), (6, 1)}
    monkeypatch.setattr(after.zone_form, "zone", lambda data: {"walked": set(ways), "ledges": {}})
    monkeypatch.setattr(after.zone_form, "fr_grid", lambda place: (set(ways), {}))
    monkeypatch.setattr(after.checks, "joins", lambda *a: {})
    monkeypatch.setattr(after.checks, "closers", lambda place, line: {(3, 0)})
    monkeypatch.setattr(after.checks, "_lines", lambda events: [[{"id": "trigger:3,0", "kind": "trigger", "at": (3, 0)}]])
    monkeypatch.setattr(after.anchors, "events", lambda place: [])
    place = {"coords": [1], "warps": [{"at": [0, 0]}, {"at": [6, 0]}], "npcs": []}
    cells = {"warp:0,0": [0, 0], "warp:6,0": [6, 0], "trigger:3,0": [3, 0]}
    line = lambda *laid: {"cells": cells, "triggers": [{"events": ["trigger:3,0"], "cells": [list(c) for c in laid]}]}
    assert after.shut_ways(place, {}, line((3, 0))) == []
    assert [r[0] for r in after.shut_ways(place, {}, line((3, 0), (3, 2)))] == ["a line shuts a way"] * 2


def test_a_story_line_s_far_land_cell_is_named_and_one_between_its_events_or_on_water_is_not():
    data = {"cells": ["." * 20, "~" * 20]}
    layer = {"cells": {"trigger:1,0": [0, 0], "trigger:2,0": [9, 0]},
             "triggers": [{"events": ["trigger:1,0", "trigger:2,0"], "cells": [[0, 0], [5, 0], [9, 0], [13, 0], [14, 0], [19, 1]]}]}
    assert after.far_cells(data, layer) == [("a line gains a far cell", "trigger:1,0", (14, 0))]
