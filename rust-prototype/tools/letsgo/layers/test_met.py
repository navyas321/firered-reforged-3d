"""Every trainer and item ball of FireRed's can be met in the made world (met.py)."""
import json
import os

import met
import zone_form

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


def fr(rows, **more):
    """A FireRed place from rows: '.' walked, '#' wall."""
    cells = [0 if c == "." else 1 << 10 for row in rows for c in row]
    return dict({"tiles": [[0] * len(rows[0]) for _ in rows], "cells": cells, "behaviors": [0] * len(cells), "npcs": [], "signs": [], "warps": [],
                 "hidden_items": []}, **more)


def test_a_door_cut_off_from_the_other_way_is_named_where_fire_red_joins_them():
    zone = {"zone": "z", "cells": ["...#...", "...#...", "...#..."], "spots": [], "doors": []}
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "warp:6,0": [6, 0]}}
    joined = fr([".......", "......."], warps=[{"at": [0, 0]}, {"at": [6, 0]}])
    assert [i for i, _ in met.unmet_ways(joined, zone, layer, {})] == ["warp:0,0", "warp:6,0"]
    apart = fr(["...#...", "...#..."], warps=[{"at": [0, 0]}, {"at": [6, 0]}])
    assert met.unmet_ways(apart, zone, layer, {}) == []


def test_a_sign_with_no_walked_cell_beside_it_is_named_and_the_side_fire_red_reads_it_from_is_not_asked():
    zone = {"zone": "z", "cells": [".....", ".###.", ".###.", ".###."], "spots": [], "doors": []}
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "sign:1,1": [1, 1], "sign:2,2": [2, 2], "sign:3,1": [3, 1]}}
    place_ = fr([".....", ".....", ".....", "....."],
                signs=[{"at": [1, 1]}, {"at": [2, 2]}, {"at": [3, 1], "facing": "north"}])
    assert [i for i, _ in met.unmet_read(place_, zone, layer, {})] == ["sign:2,2"], "the game reads a sign from any side (lib.rs interact)"


def test_a_sign_nobody_can_read_goes_to_the_nearest_cell_where_it_is_read_from_its_side():
    """Cinnabar's quiz machines and the Mansion's switches: laid where no walked cell lies on the side FireRed reads them from."""
    zone = {"zone": "z", "cells": [".....", ".###.", ".###.", ".###."], "spots": [], "doors": []}
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "sign:2,2": [2, 2], "sign:3,1": [3, 1], "sign:1,1": [1, 1]}}
    place_ = fr([".....", ".....", ".....", "....."], signs=[{"at": [2, 2]}, {"at": [3, 1], "facing": "north"}, {"at": [1, 1]}])
    assert met.mend_read(place_, zone, layer, {}) == 1
    assert met.unmet_read(place_, zone, layer, {}) == [] and layer["cells"]["sign:1,1"] == [1, 1]
    assert len({tuple(v) for v in layer["cells"].values()}) == 4, "no two on one cell"


def test_a_way_behind_a_ledge_is_walked_by_the_jump():
    """Icefall Cave and Dotted Hole: the zone has a ledge where FireRed has one, jumped its one way."""
    zone = {"zone": "z", "cells": ["...>...", "###>###", "###>###"], "spots": [], "doors": []}
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "warp:6,0": [6, 0]}}
    theirs = fr([".......", "#######"], warps=[{"at": [0, 0]}, {"at": [6, 0]}])
    theirs["behaviors"][3] = next(k for k, v in zone_form.FR_LEDGES.items() if v == zone_form.SIDES["east"] or v == "east")
    assert met.unmet_ways(theirs, zone, layer, {}) == []


def test_one_of_ours_with_nobody_able_to_reach_him_or_not_laid_at_all_is_named():
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "npc:301": [2, 1], "npc:302": [7, 1]}}
    ours = [{"id": "A", "local_id": 301, "at": [2, 1]}, {"id": "B", "local_id": 302, "at": [7, 1]}]
    assert met.unmet_own(ours, place(), ZONE, layer, {}) == [("B", "no walked cell beside it")]
    # not named by the layer (a place made from FireRed's own cells): the game lays him from his nearest known neighbour (world_layer.rs plan_cell)
    near = {"zone": "z", "cells": {"warp:0,0": [0, 0]}}
    assert met.unmet_own([{"id": "C", "local_id": 303, "at": [2, 1]}], place(), ZONE, near, {}) == []


def test_a_machine_read_from_one_side_is_laid_where_that_side_is_walked():
    """Cinnabar's quiz machines face the player from the north: one whose cell below is shut made him read it from the side, where a trainer steps."""
    place = {"npcs": [], "signs": [{"at": [1, 1], "facing": "north"}, {"at": [3, 1]}]}
    zone = {"zone": "z", "cells": ["###", ".#.", ".#.", "..."], "spots": [], "doors": []}
    place["signs"][0]["at"] = [1, 1]
    layer = {"zone": "z", "cells": {"warp:0,3": [0, 3], "sign:1,1": [1, 1]}, "walks": [{"label": "Made_Movement_ZacApproachLeft"}]}
    place = dict(place, tiles=["aaaaa"] * 4, cells=[0x3000] * 20, behaviors=[0] * 20, id="p")
    assert dict(met.unmet_read(place, zone, layer, {})) == {"sign:1,1": "the cell it is read from is not walked"}
    assert met.mend_read(place, zone, layer, {}) == 1
    x, y = layer["cells"]["sign:1,1"]
    assert zone["cells"][y + 1][x] == ".", "read from below"


def test_a_person_who_walls_every_way_of_a_scripted_walk_of_the_player_is_named():
    zone = {"cells": ["....", "#.##", "#..."]}
    walk = {"actor": 255, "movement": 7, "kind": "turn", "ends": [{"from": [0, 0], "to": [3, 2]}]}
    layer = {"cells": {"npc:1": [1, 1], "npc:2": [2, 0]}, "walks": [walk]}
    assert met.walled(zone, layer) == [(7, (0, 0), (3, 2))], "one stands in the only way"
    assert met.walled(zone, dict(layer, walks=[walk, {"actor": 1, "movement": 8, "kind": "turn", "ends": []}])) == [], "one who walks in the scene is no wall"
    assert met.walled(zone, dict(layer, cells={"npc:2": [2, 0]})) == []


def test_the_layers_step_reads_no_zone_an_earlier_run_added(tmp_path):
    """A made place's zone of the last run stands in zones/ while this run's layers are laid; its doors are not this run's. index.json, which
    the reader has just written, names what is."""
    def world(name, *left):
        os.makedirs(tmp_path / name / "zones")
        (tmp_path / name / "index.json").write_text(json.dumps({"zones": ["a"]}))
        for zone, doors in (("a", []),) + left:
            (tmp_path / name / "zones" / (zone + ".json")).write_text(json.dumps({"zone": zone, "doors": doors}))
        return met._zones(str(tmp_path / name))

    assert world("new") == world("updated", ("left_house", [{"to": "a", "arrive": [1, 1]}]))
