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


def test_a_trainer_looks_the_way_the_game_turns_him():
    """world_layer.rs `turn`: a standing trainer takes his spot's facing, the layer's `faces` over it."""
    zone = dict(ZONE, spots=[{"id": "p", "cell": [6, 1], "facing": "east"}])
    layer = {"zone": "z", "cells": {"warp:0,0": [7, 1], "npc:1": [6, 1]}, "spots": {"npc:1": "p"}}
    wall = {"zone": "z", "cells": ["....#...", "....##..", "....#..."]}
    assert met.unmet(place(TRAINER), dict(wall, spots=zone["spots"], doors=[]), layer, {}) == []
    assert met.unmet(place(TRAINER), dict(wall, spots=zone["spots"], doors=[]), dict(layer, faces={"npc:1": "west"}), {})


def test_an_item_ball_needs_no_floor_under_it_only_beside_it():
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "npc:1": [4, 1]}}
    assert met.unmet(place(BALL), ZONE, layer, {}) == []


def test_one_who_cannot_be_met_goes_to_the_nearest_cell_where_he_can():
    """A trainer laid in a wall, and an item ball closed in: each takes the nearest free floor where it is met, and nobody else moves."""
    zone = {"zone": "z", "cells": ["......##", "...##.##", "......##"], "spots": [], "doors": []}
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "npc:1": [3, 1], "npc:2": [7, 2], "npc:3": [2, 2]}}
    who = place(TRAINER, BALL, BALL)
    assert [i for i, _ in met.unmet(who, zone, layer, {})] == ["npc:1", "npc:2"]
    assert met.mend(who, zone, layer, {}) == 2
    assert met.unmet(who, zone, layer, {}) == [] and layer["cells"]["npc:3"] == [2, 2]
    cells = [tuple(v) for k, v in layer["cells"].items()]
    assert len(set(cells)) == len(cells), "nobody on another"
