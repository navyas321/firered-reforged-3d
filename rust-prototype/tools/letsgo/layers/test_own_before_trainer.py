"""None of this game's own people stands before a trainer: he then looks at a back instead of floor (Route 9, Route 10, the Saffron Dojo)."""
import own_people


def test_one_of_ours_stands_out_of_a_trainer_s_line():
    place = {"npcs": [{"local_id": 1, "at": [0, 0], "movement": "MOVEMENT_TYPE_FACE_RIGHT", "trainer_sight": "3", "flag": "5"}]}
    layer = {"zone": "z", "cells": {"npc:1": [1, 1]}}
    room = {"zone": "z", "cells": ["#######", "#.....#", "#.....#", "#######"], "doors": []}
    ours = [{"id": "X", "local_id": 200, "at": [1, 0], "map": "a", "kind": "OBJ_EVENT_GFX_BOY", "script": "x"}]
    assert own_people.lay_place(ours, place, layer, room, {"z": {(5, 2)}}) == {}
    assert tuple(layer["cells"]["npc:200"]) not in {(2, 1), (3, 1), (4, 1)}


def test_with_no_other_floor_it_stands_in_the_line_and_is_still_placed():
    place = {"npcs": [{"local_id": 1, "at": [0, 0], "movement": "MOVEMENT_TYPE_FACE_RIGHT", "trainer_sight": "5", "flag": "5"}]}
    layer = {"zone": "z", "cells": {"npc:1": [1, 1]}}
    room = {"zone": "z", "cells": ["#####", "#...#", "#####"], "doors": []}
    ours = [{"id": "X", "local_id": 200, "at": [2, 0], "map": "a", "kind": "OBJ_EVENT_GFX_BOY", "script": "x"}]
    assert own_people.lay_place(ours, place, layer, room, {}) == {}
    assert tuple(layer["cells"]["npc:200"]) == (3, 1)
