"""A place that is a Let's Go room of its kind (an island's Center): a copy of that zone under FireRed's name (made-up rooms)."""
from added import copy

ROOM = {"format": 1, "zone": "made_pc", "area": "made_pc", "kind": "room", "width": 6, "height": 5,
        "cells": ["######", "#....#", "#....#", "#....#", "######"],
        "doors": [{"id": "made_pc:door:0", "cells": [[2, 3], [3, 3]], "dir": "south", "to": "made_town", "arrive": [9, 9], "face": "south"}],
        "joins": [], "spots": [{"id": "made_pc:heal:0", "kind": "heal", "cell": [3, 2], "at": [3.5, 0, 2.5], "facing": "north"},
                               {"id": "made_pc:person:0", "kind": "person", "cell": [2, 1], "at": [2.5, 0, 1.5]}]}
ISLAND = {"id": "one_island_center", "warps": [{"at": [9, 9], "map": "one_island", "to": [14, 5]}, {"at": [1, 5], "map": "one_island_center_2f", "to": [1, 6]}]}


def test_the_copy_is_the_room_under_firereds_name_with_its_door_to_firereds_town():
    z = copy.room(ROOM, ISLAND)
    assert (z["zone"], z["area"], z["cells"]) == ("one_island_center", "one_island_center", ROOM["cells"])
    assert z["doors"] == [{"id": "one_island_center:door:0", "cells": [[2, 3], [3, 3]], "dir": "south", "to": "one_island", "arrive": [14, 5], "face": "south"}]
    assert [s["id"] for s in z["spots"]] == ["one_island_center:heal:0", "one_island_center:person:0"]
    assert ROOM["zone"] == "made_pc" and ROOM["spots"][0]["id"] == "made_pc:heal:0", "the source is not touched"


def test_the_town_comes_in_on_the_rooms_door_facing_into_it():
    assert copy.inside(ROOM) == ([2, 3], "north")


def test_a_heal_place_wakes_on_the_copys_heal_spot():
    assert copy.wake(copy.room(ROOM, ISLAND)) == ("one_island_center", [3, 2], "north")


def test_the_copys_layer_is_laid_by_the_ordinary_anchors():
    mine = dict(ISLAND, tiles=["a" * 6] * 5, cells=[0x3400 if y in (0, 4) or x in (0, 5) else 0x3000 for y in range(5) for x in range(6)],
                behaviors=[0] * 30, connections=[], signs=[], hidden_items=[], coords=[],
                npcs=[{"local_id": 1, "at": [2, 1], "graphics": "OBJ_EVENT_GFX_NURSE"}],
                warps=[{"at": [2, 3], "map": "one_island", "to": [14, 5]}])
    town = {"zone": "one_island", "area": "one_island", "width": 20, "height": 8, "cells": ["." * 20] * 8, "joins": [], "spots": [],
            "doors": [{"id": "one_island:door:0", "cells": [[14, 5]], "dir": None, "to": "one_island_center", "arrive": [2, 3], "face": "north"}]}
    z, layer, faults = copy.lay(ROOM, mine, {"one_island": town}, {})
    assert layer["zone"] == "one_island_center" and layer["cells"]["npc:1"] == [2, 1] and layer["cells"]["warp:2,3"] == [2, 3]
    assert layer["spots"]["npc:1"] == "one_island_center:person:0" and faults == []
