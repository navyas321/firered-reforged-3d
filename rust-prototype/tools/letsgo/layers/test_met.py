"""Every trainer and item ball of FireRed's can be met in the made world (met.py)."""
import met

ZONE = {"zone": "z", "cells": ["....#...", "....#...", "....#..."], "spots": [], "doors": []}


def place(*npcs):
    return {"npcs": [dict({"local_id": i + 1, "at": [0, 0], "movement": "MOVEMENT_TYPE_FACE_LEFT", "trainer_sight": "3", "script": "S"}, **n)
                     for i, n in enumerate(npcs)]}


TRAINER = {"graphics": "OBJ_EVENT_GFX_CAMPER", "trainer_type": "TRAINER_TYPE_NORMAL"}
BALL = {"graphics": "OBJ_EVENT_GFX_ITEM_BALL", "trainer_type": "TRAINER_TYPE_NONE", "trainer_sight": "0"}


def test_one_behind_a_wall_and_one_looking_into_it_are_named_and_one_in_sight_is_not():
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "npc:1": [3, 1], "npc:2": [6, 1], "npc:3": [5, 0], "npc:4": [2, 2], "npc:5": [7, 2]}}
    got = dict(met.unmet(place(TRAINER, TRAINER, TRAINER, BALL, BALL), ZONE, layer, {}))
    assert sorted(got) == ["npc:2", "npc:3", "npc:5"]


def test_the_way_in_is_a_door_s_arrival_and_a_shut_gate_is_not_counted():
    layer = {"zone": "z", "cells": {"npc:1": [6, 1]}, "gates": [{"cells": [[4, 0]]}]}
    assert met.unmet(place(TRAINER), ZONE, layer, {"z": {(7, 1)}}) == []


def test_a_person_who_shuts_the_only_way_is_named_for_what_lies_behind_him():
    zone = dict(ZONE, cells=["......", "####.#", "......"])
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "npc:1": [4, 1], "npc:2": [2, 2]}}
    got = dict(met.unmet(place({"graphics": "OBJ_EVENT_GFX_MAN", "trainer_type": "TRAINER_TYPE_NONE", "trainer_sight": "0"}, BALL), zone, layer, {}))
    assert list(got) == ["npc:2"]
