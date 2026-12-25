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
