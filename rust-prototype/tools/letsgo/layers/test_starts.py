"""The cells a scene may start on in a made place (starts.py)."""
import starts

ZONE = {"zone": "z", "cells": ["......", "......", "####.#", "......"], "spots": [], "doors": [{"cells": [[0, 3]]}]}
PLACE = {"npcs": [
    {"local_id": 1, "at": [0, 0], "graphics": "OBJ_EVENT_GFX_CAMPER", "movement": "MOVEMENT_TYPE_FACE_LEFT", "trainer_type": "TRAINER_TYPE_NORMAL", "trainer_sight": "2"},
    {"local_id": 2, "at": [0, 0], "graphics": "OBJ_EVENT_GFX_MAN", "movement": "MOVEMENT_TYPE_FACE_DOWN", "trainer_type": "TRAINER_TYPE_NONE", "trainer_sight": "0"}]}


def test_a_start_is_walked_and_is_nobody_s_no_trigger_no_door_and_in_no_trainer_s_sight():
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "npc:1": [4, 0], "npc:2": [5, 1]}, "triggers": [{"cells": [[1, 1]]}]}
    got = starts.starts(PLACE, ZONE, layer, {})
    assert (4, 0) not in got and (5, 1) not in got, "a person's cell"
    assert (1, 1) not in got, "a trigger line"
    assert (3, 0) not in got and (2, 0) not in got and (1, 0) in got, "in the trainer's sight, two cells to the left"
    assert (0, 0) not in got and (0, 3) not in got, "a warp or a door"
    assert (0, 1) in got and (4, 3) in got
    assert (0, 2) not in got, "a wall"
