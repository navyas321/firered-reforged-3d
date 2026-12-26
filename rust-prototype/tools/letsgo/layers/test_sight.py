"""Everyone shows from play's camera: the judge's shapes, written here."""
import json
import math
import os

import numpy as np
import pytest

import sight
import small_world

OPEN = (math.radians(32), 10.5)
BOX = (math.atan2(9.12 - 1.0, 7.24), math.hypot(9.12 - 1.0, 7.24))


def box(x0, x1, z0, z1, top):
    p = lambda x, y, z: (x, y, z)
    faces = []
    for a, b, c, d in ((p(x0, 0, z0), p(x1, 0, z0), p(x1, top, z0), p(x0, top, z0)), (p(x0, 0, z1), p(x1, 0, z1), p(x1, top, z1), p(x0, top, z1)),
                       (p(x0, top, z0), p(x1, top, z0), p(x1, top, z1), p(x0, top, z1)), (p(x0, 0, z0), p(x0, 0, z1), p(x0, top, z1), p(x0, top, z0)),
                       (p(x1, 0, z0), p(x1, 0, z1), p(x1, top, z1), p(x1, top, z0))):
        faces += [(a, b, c), (a, c, d)]
    return faces


def zone_of(width, height, shut=()):
    rows = ["".join("#" if (x, z) in shut else "." for x in range(width)) for z in range(height)]
    return {"kind": "town", "cells": rows, "width": width, "height": height, "doors": [], "joins": []}


def place_of(width, height, npcs):
    return {"tiles": ["." * width] * height, "cells": [0] * (width * height), "behaviors": [0] * (width * height), "npcs": npcs, "coords": []}


def judged(zone, place, layer, faces, view=OPEN):
    room = sight.hidden_feet.Room(zone, np.array(faces, float), 1.15)
    return room, sight.found(layer, place, zone, lambda c, ball: sight.shows(room, c, view, ball))


def npc(i, at, graphics="SAILOR", movement="MOVEMENT_TYPE_FACE_DOWN", sight_=0):
    return {"local_id": i, "at": list(at), "graphics": "OBJ_EVENT_GFX_" + graphics, "movement": movement, "trainer_sight": str(sight_)}


def test_the_sailor_steps_out_from_behind_the_fir():
    zone, fir = zone_of(48, 34), box(38.78, 40.25, 27.75, 29.25, 2.46)
    walk = {"actor": 5, "kind": "short", "ends": [{"from": [39, 27], "to": [40, 27]}]}
    layer = {"cells": {"npc:5": [39, 27], "npc:7": [38, 27]}, "walks": [walk], "blocked": [{"cell": [39, 28], "what": "tree"}], "trees": [[38, 27]]}
    room = sight.hidden_feet.Room(zone, np.array(fir, float), 1.15)
    assert sight.grade(room, (39, 27), OPEN) == sight.GONE
    _, (moved, left) = judged(zone, place_of(48, 34, [npc(5, (39, 27), movement="MOVEMENT_TYPE_WANDER_LEFT_AND_RIGHT"), npc(7, (38, 27), "CUT_TREE")]), layer, fir)
    assert (moved, left) == (["npc:5"], [])
    assert layer["cells"]["npc:5"] == [40, 27]
    assert walk["ends"][0] == {"from": [40, 27], "to": [41, 27]}


def test_a_wall_of_let_s_go_s_model_moves_a_person_too():
    zone, wall = zone_of(30, 30), box(11.0, 14.0, 15.0, 15.3, 1.8)
    layer = {"cells": {"npc:1": [12, 14]}}
    room, (moved, left) = judged(zone, place_of(30, 30, [npc(1, (12, 14), "WORKER_M")]), layer, wall, BOX)
    assert (moved, left) == (["npc:1"], []) and layer["cells"]["npc:1"][1] < 14
    assert sight.shows(room, tuple(layer["cells"]["npc:1"]), BOX)


def test_one_met_across_a_counter_stays_and_is_named():
    zone = zone_of(20, 20)
    layer = {"cells": {"npc:1": [5, 5]}}
    _, (moved, left) = judged(zone, place_of(20, 20, [npc(1, (5, 5), "CLERK")]), layer, box(4, 7, 5.75, 6.5, 2.5))
    assert (moved, left) == ([], [("npc:1", sight.COUNTER_REASON)]) and layer["cells"]["npc:1"] == [5, 5]


def test_a_trainer_keeps_his_line():
    zone = zone_of(30, 20)
    layer = {"cells": {"npc:1": [5, 5]}}
    place = place_of(30, 20, [npc(1, (5, 5), "YOUNGSTER", "MOVEMENT_TYPE_FACE_RIGHT", 3)])
    wall = box(4.4, 5.9, 5.75, 6.5, 2.5) + box(8.0, 9.0, 4.0, 5.2, 1.0)
    _, (moved, left) = judged(zone, place, layer, wall)
    at = tuple(layer["cells"]["npc:1"])
    assert moved == ["npc:1"] and all(zone["cells"][at[1]][at[0] + d] == "." for d in (1, 2, 3))


def test_a_ball_moves_from_behind_a_plant():
    zone = zone_of(20, 20)
    layer = {"cells": {"npc:1": [5, 5]}}
    _, (moved, left) = judged(zone, place_of(20, 20, [npc(1, (5, 5), "ITEM_BALL")]), layer, box(4.8, 6.2, 5.6, 6.2, 1.2))
    assert (moved, left) == (["npc:1"], [])


def test_nobody_is_moved_past_a_thing_that_shuts_the_way():
    """Cerulean Cave 2F: three balls hidden behind a wall were set down past a smashable rock, taken without smashing it."""
    shut = {(x, z) for x in range(20) for z in range(20) if z != 5}
    for thing in ("ROCK_SMASH_ROCK", "CUT_TREE", "PUSHABLE_BOULDER", "SNORLAX"):
        layer = {"cells": {"npc:1": [5, 5], "npc:2": [4, 5], "npc:3": [6, 5]}}
        people = [npc(1, (5, 5), "ITEM_BALL"), npc(2, (4, 5), thing), npc(3, (6, 5), thing)]
        _, (moved, left) = judged(zone_of(20, 20, shut), place_of(20, 20, people), layer, box(4.8, 6.2, 5.6, 6.2, 1.2))
        assert "npc:1" not in moved and ("npc:1", sight.NO_CELL) in left, (thing, moved, left)


def test_a_ball_is_not_moved_into_a_way_s_one_cell():
    """Three Island: a ball moved into a one-cell way shut it until picked up, and the tree beside it was read as closing the way."""
    rows = {(x, 5) for x in range(2, 10)}
    shut = {(x, z) for x in range(20) for z in range(20)} - rows
    layer = {"cells": {"npc:1": [5, 5], "warp:2,5": [2, 5], "warp:9,5": [9, 5]}}
    _, (moved, _) = judged(zone_of(20, 20, shut), place_of(20, 20, [npc(1, (5, 5), "ITEM_BALL")]), layer, box(4.8, 6.2, 5.6, 6.2, 1.2))
    assert moved == [] and layer["cells"]["npc:1"] == [5, 5]


def test_a_hidden_cut_cell_is_shut_again_unless_something_needs_it():
    """Cinnabar Gym: cuts under Let's Go's black surround covered RED. A sign's cell below it and a walk's cells stay."""
    zone = zone_of(12, 8, {(x, z) for x in range(12) for z in range(8) if z != 5})
    layer = {"cells": {"sign:8,3": [8, 3]}, "open": [[5, 4], [5, 3], [8, 4], [2, 4]],
             "walks": [{"actor": 1, "steps": ["up"], "ends": [{"from": [2, 5], "to": [2, 4]}]}]}
    assert sight.shut_cut(layer, zone, lambda c, ball: False) == [(5, 3), (5, 4)]
    assert layer["open"] == [[8, 4], [2, 4]] and [b["cell"] for b in layer["blocked"]] == [[5, 3], [5, 4]]
    assert sight.shut_cut({"cells": {}, "open": [[5, 4]]}, zone, lambda c, ball: True) == []


def test_the_lab_s_three_starter_balls_stay_on_their_table(monkeypatch):
    """Oak's lab, the first room: balls 5, 6 and 7 moved off the table and BLUE stopped beside none."""
    zone, place = zone_of(20, 20), place_of(20, 20, [npc(5, (8, 4), "ITEM_BALL"), npc(6, (9, 4), "ITEM_BALL"), npc(7, (10, 4), "ITEM_BALL")])
    for x in (8, 9, 10):
        place["cells"][4 * 20 + x] = 0x400      # FireRed's table
    layer = {"cells": {"npc:5": [8, 4], "npc:6": [9, 4], "npc:7": [10, 4]}}
    _, (moved, left) = judged(zone, place, layer, box(7.8, 11.2, 4.6, 5.2, 1.2))
    assert moved == [] and left == [("npc:%d" % i, sight.TABLE_REASON) for i in (5, 6, 7)]


def test_whom_a_walk_of_firered_s_ends_beside_stays(monkeypatch):
    place = place_of(20, 20, [npc(1, (5, 5), "ITEM_BALL")])
    ends = [{"actor": 9, "kind": "short", "ends": [((2, 6), (5, 6))]}]
    monkeypatch.setattr(sight.walks, "read", lambda p, f: sight.walks.Found(ends, []))
    layer = {"cells": {"npc:1": [5, 5]}}
    room = sight.hidden_feet.Room(zone_of(20, 20), np.array(box(4.8, 6.2, 5.6, 6.2, 1.2), float), 1.15)
    moved, left = sight.found(layer, place, zone_of(20, 20), lambda c, ball: sight.shows(room, c, OPEN, ball), {"bytes": [], "labels": {}})
    assert moved == [] and left == [("npc:1", sight.TABLE_REASON)]


def test_the_cell_under_an_item_firered_blocks_is_shut_unless_the_floor_parts():
    """Indigo Center's journal, Hideout B4F's CALCIUM: FireRed blocks the cell, ours let the player walk over it."""
    zone, place = zone_of(10, 10), place_of(10, 10, [npc(1, (4, 4), "ITEM_BALL"), npc(2, (7, 7), "ITEM_BALL")])
    place["cells"][4 * 10 + 4] = 0x400
    layer = {"cells": {"npc:1": [4, 4], "npc:2": [7, 7]}}
    assert sight.shut_under(layer, place, zone) == [(4, 4)] and layer["blocked"] == [{"cell": [4, 4], "what": "under"}]
    narrow = {"kind": "town", "cells": ["#" * 10] * 4 + ["." * 10] + ["#" * 10] * 5}
    assert sight.shut_under({"cells": {"npc:1": [4, 4]}}, place, narrow) == []


def test_judging_a_layer_again_strands_no_item_beside_one_already_shut():
    """Vermilion Center: two journals side by side at a floor's end. The world run judges every layer again; the second judging shut the
    cell of the journal beside the one already shut, the only side it could be read from."""
    zone = {"kind": "room", "cells": ["#####", ".....", "#####"]}
    place = place_of(5, 3, [dict(npc(1, (4, 0)), graphics="0"), dict(npc(2, (3, 0)), graphics="0")])
    place["cells"][4] = place["cells"][3] = 0x400
    layer = {"cells": {"npc:1": [4, 1], "npc:2": [3, 1]}}
    assert sight.shut_under(layer, place, zone) == [(4, 1)]
    assert sight.shut_under(layer, place, zone) == []


def test_shutting_under_an_item_leaves_what_is_read_with_a_its_side():
    """S.S. Anne B1F room 5: the cup on its table was read from the one cell that the item beside it took."""
    zone = {"kind": "room", "cells": ["###", "#..", "###"]}
    place = place_of(3, 3, [dict(npc(1, (1, 1)), graphics="OBJ_EVENT_GFX_ITEM_BALL")])
    place["cells"][1 * 3 + 1] = 0x400
    layer = {"cells": {"npc:1": [1, 1]}, "acts": [{"cell": [0, 1], "behavior": 155}]}
    assert sight.shut_under(layer, place, zone) == []


def test_two_signs_side_by_side_in_firered_lie_side_by_side():
    """Cinnabar's quiz machine: its two halves lay two cells apart on the made wall."""
    zone = {"kind": "town", "cells": ["#" * 10, "#" * 10] + ["." * 10] * 3}
    place = {"signs": [{"at": [2, 1]}, {"at": [3, 1]}]}
    layer = {"cells": {"sign:2,1": [4, 1], "sign:3,1": [7, 1]}, "spots": {"sign:3,1": "s"}}
    assert sight.pair_signs(layer, place, zone) == ["sign:3,1"] and layer["cells"]["sign:3,1"] == [5, 1] and layer["spots"] == {}
    assert sight.pair_signs(layer, place, zone) == []


def test_who_walks_up_to_a_sign_s_reader_stands_by_the_made_sign_as_by_firered_s():
    """Cinnabar's Ramon stood across the gym from his quiz machine."""
    zone = {"kind": "town", "cells": ["#" * 10, "#" * 10] + ["." * 10] * 3}
    place = {"npcs": [{"local_id": 4, "at": [5, 2]}]}
    layer = {"cells": {"sign:2,1": [4, 1], "npc:4": [9, 4]}, "spots": {"npc:4": "s"}}
    assert sight.at_their_machines(layer, place, zone, [(4, (3, 2))]) == ["npc:4"] and layer["cells"]["npc:4"] == [7, 2] and layer["spots"] == {}
    assert sight.at_their_machines(layer, place, zone, [(4, (3, 2))]) == []


def test_a_machine_s_trainer_never_stands_behind_the_wall_in_a_cell_we_opened():
    """Cinnabar Gym: the sign at (21,15), FireRed has Ramon three east of it, (24,16), a cut cell the studio's wall covers."""
    zone = {"cells": ["#" * 30 if y != 16 else "#" * 30 for y in range(20)]}
    place = {"npcs": [{"local_id": 4, "at": [16, 11]}]}
    cells = {"sign:13,10": [21, 15], "npc:4": [8, 9]}
    layer = {"cells": dict(cells), "open": [[x, 16] for x in range(21, 26)] + [[8, 9]]}
    seen = lambda c, ball: c not in {(23, 16), (24, 16), (25, 16)}
    assert sight.at_their_machines(layer, place, zone, [(4, (14, 11))], seen) == ["npc:4"] and layer["cells"]["npc:4"] == [22, 16]


def test_no_free_cell_leaves_him_named():
    shut = {(x, z) for x in range(10) for z in range(10)} - {(4, 4), (5, 4)}
    zone = zone_of(10, 10, shut)
    layer = {"cells": {"npc:1": [4, 4]}}
    _, (moved, left) = judged(zone, place_of(10, 10, [npc(1, (4, 4))]), layer, box(3, 7, 4.75, 5.5, 2.5))
    assert (moved, left) == ([], [("npc:1", sight.NO_CELL)])


def test_those_left_are_named_with_a_reason_and_no_other():
    zone = zone_of(30, 20)
    layer = {"cells": {"npc:1": [5, 5], "npc:2": [15, 5], "npc:3": [20, 15]}}
    place = place_of(30, 20, [npc(1, (5, 5), "CLERK"), npc(2, (15, 5), "NURSE"), npc(3, (20, 15))])
    faces = box(4, 7, 5.75, 6.5, 2.5) + box(14, 17, 5.75, 6.5, 2.5) + box(19, 22, 15.75, 16.5, 2.5)
    _, (moved, left) = judged(zone, place, layer, faces)
    assert moved == ["npc:3"] and left == [("npc:1", sight.COUNTER_REASON), ("npc:2", sight.COUNTER_REASON)]


def test_nobody_is_moved_into_a_way_s_one_cell():
    floor = {(x, 0) for x in range(5)} | {(x, 2) for x in range(5)} | {(2, 1)}
    ways = [{(0, 0)}, {(0, 2)}]
    assert sight.parts(floor, (2, 1), ways) and not sight.parts(floor, (0, 1), ways) and not sight.parts(floor, (3, 0), ways)


def test_the_list_of_those_left_gives_each_one_of_the_four_reasons():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "stays_hidden.json"), encoding="utf-8") as f:
        rows = json.load(f)
    reasons = {sight.COUNTER_REASON, sight.NO_CELL, sight.SIGHT_REASON, sight.WALK_REASON, sight.TABLE_REASON}
    assert rows and all(set(r) == {"place", "event", "cell", "reason"} and r["reason"] in reasons for r in rows)
    assert len({(r["place"], r["event"]) for r in rows}) == len(rows)


def test_one_who_is_moved_carries_no_sign_item_or_script_cell_with_him():
    zone = zone_of(20, 20)
    place = place_of(20, 20, [npc(1, (5, 5), "ITEM_BALL")])
    place["signs"], place["hidden_items"], place["coords"] = [{"at": [5, 4]}], [{"at": [6, 5]}], [{"at": [5, 6]}]
    layer = {"cells": {"npc:1": [5, 5], "warp:15,15": [15, 15]}}
    before = {c: sight.resolved(layer, place, c) for c in ((5, 4), (6, 5), (5, 6))}
    _, (moved, _) = judged(zone, place, layer, box(4.8, 6.2, 5.6, 6.2, 1.2))
    assert moved == ["npc:1"] and layer["cells"]["npc:1"] != [5, 5]
    assert {c: sight.resolved(layer, place, c) for c in before} == before


def test_the_tower_s_owner_is_not_judged_on_a_floor_that_hides_him():
    zone = zone_of(20, 20)
    owner = dict(npc(1, (9, 7), "TRAINER_TOWER_DUDE"), flag="FLAG_TEMP_6")
    layer = {"cells": {"npc:1": [9, 7]}}
    _, (moved, left) = judged(zone, place_of(20, 20, [owner]), layer, box(8, 11, 7.6, 8.5, 2.5))
    assert (moved, left) == ([], [])


def test_one_who_stands_beside_his_pokemon_stays_beside_it():
    zone = zone_of(20, 20)
    place = place_of(20, 20, [npc(1, (5, 5), "LITTLE_BOY"), npc(2, (5, 6), "PSYDUCK")])
    layer = {"cells": {"npc:1": [5, 5], "npc:2": [6, 4]}}
    _, (moved, _) = judged(zone, place, layer, box(3.8, 5.9, 5.75, 6.5, 2.5))
    at, pet = layer["cells"]["npc:1"], layer["cells"]["npc:2"]
    assert moved == ["npc:1"] and max(abs(at[0] - pet[0]), abs(at[1] - pet[1])) <= 1


def rows_of(zone, *cells, **extra):
    zone.update(source={"pack": "x"}, spots=[{"id": "z:person:%d" % i, "kind": "person", "cell": list(c)} for i, c in enumerate(cells)], **extra)
    zone["doors"] = [{"cells": [[0, 19]], "dir": "south"}]
    return zone


def test_blaine_takes_let_s_go_s_stage_and_who_stood_there_steps_aside():
    # his own cell is a carved pocket behind Let's Go's wall; the stage's row is held by a trainer
    zone = rows_of(zone_of(30, 20, {(x, z) for x in range(30) for z in (8, 9, 10)} - {(23, 9), (19, 10)}), (23, 9), (19, 10))
    blaine = dict(npc(8, (23, 9), "BLAINE"), script="CinnabarIsland_Gym_EventScript_Blaine")
    layer = {"cells": {"npc:8": [23, 9], "npc:1": [19, 10]}}
    _, (moved, left) = judged(zone, place_of(30, 20, [blaine, npc(1, (19, 10), "SCIENTIST")]), layer, box(20.0, 27.0, 10.5, 10.8, 2.5))
    assert layer["cells"]["npc:8"] == [19, 10] and layer["cells"]["npc:1"] != [19, 10] and sorted(moved) == ["npc:1", "npc:8"] and left == []


def test_koichi_takes_let_s_go_s_place_for_the_master():
    zone = rows_of(zone_of(20, 20, {(x, z) for x in range(10) for z in (3, 5)} | {(4, 4), (6, 4)}), (7, 2))
    layer = {"cells": {"npc:5": [5, 4]}, "walks": [{"actor": 5, "kind": "short", "ends": []}]}
    _, (moved, left) = judged(zone, place_of(20, 20, [npc(5, (6, 5), "BLACK_BELT", sight_=2)]), layer, box(4, 7, 4.75, 5.5, 2.5))
    assert (moved, left) == (["npc:5"], []) and layer["cells"]["npc:5"] == [7, 2]


def test_route_23_s_guard_takes_let_s_go_s_place_past_the_line():
    zone = rows_of(zone_of(30, 20, {(x, z) for x in range(10, 21) for z in (4, 6)} | {(14, 5), (16, 5)}), (15, 2))
    layer = {"cells": {"npc:3": [15, 5]}, "triggers": [{"cells": [[x, 3] for x in range(30)], "events": []}],
             "walks": [{"actor": 3, "kind": "short", "ends": []}]}
    _, (moved, left) = judged(zone, place_of(30, 20, [npc(3, (15, 5), "POLICEMAN")]), layer, box(12, 18, 5.75, 6.5, 2.5))
    assert (moved, left) == (["npc:3"], []) and layer["cells"]["npc:3"] == [15, 2]


def test_one_a_script_walks_from_his_cell_stays_though_let_s_go_has_a_place():
    zone = rows_of(zone_of(20, 20, {(x, z) for x in range(10) for z in (3, 5)} | {(4, 4), (6, 4)}), (7, 2))
    layer = {"cells": {"npc:8": [5, 4]}, "walks": [{"actor": 8, "kind": "turn", "ends": [{"from": [5, 4], "to": [9, 4]}]}]}
    _, (moved, left) = judged(zone, place_of(20, 20, [npc(8, (5, 4), "BLUE")]), layer, box(4, 7, 4.75, 5.5, 2.5))
    assert moved == [] and [i for i, _ in left] == ["npc:8"]


def test_one_in_a_room_the_layers_cut_moves_within_it():
    zone = zone_of(20, 20, {(x, z) for x in range(2, 10) for z in range(3, 7)})
    layer = {"cells": {"npc:1": [5, 4]}, "open": [[x, z] for x in range(3, 9) for z in range(3, 6)]}
    _, (moved, left) = judged(zone, place_of(20, 20, [npc(1, (5, 4))]), layer, box(4.6, 6.4, 4.75, 5.5, 2.5))
    assert (moved, left) == (["npc:1"], []) and tuple(layer["cells"]["npc:1"]) in {tuple(c) for c in layer["open"]}


def test_one_the_plain_layout_walls_is_judged_in_the_layout_he_is_met_in():
    zone = zone_of(20, 20, {(5, 4), (6, 4)})
    zone["forms"] = {"dug_out": {"cells": zone_of(20, 20, {(6, 4)})["cells"]}}
    assert [sight.met_in(zone, c) for c in ((5, 4), (6, 4), (7, 4))] == ["dug_out", None, None]


def test_one_hidden_in_a_cut_room_takes_the_next_free_cell_of_let_s_go_s_floor():
    carved = [[x, 5] for x in range(3, 6)]
    zone = zone_of(20, 20, {(x, z) for x in range(20) for z in range(20)})
    zone["shut"] = [[x, 5] for x in range(2, 7)]
    layer = {"cells": {"npc:1": [5, 5]}, "open": list(carved)}
    _, (moved, left) = judged(zone, place_of(20, 20, [npc(1, (5, 5))]), layer, box(2.0, 6.0, 5.75, 6.5, 2.5))
    assert (moved, left, layer["cells"]["npc:1"], layer["open"][-1]) == (["npc:1"], [], [6, 5], [6, 5])
    # the same cell leading on to other floor would be a way round: it is not taken
    zone["cells"][5] = zone["cells"][5][:7] + "." + zone["cells"][5][8:]
    layer = {"cells": {"npc:1": [5, 5]}, "open": list(carved)}
    _, (moved, left) = judged(zone, place_of(20, 20, [npc(1, (5, 5))]), layer, box(2.0, 6.0, 5.75, 6.5, 2.5))
    assert moved == [] and layer["cells"]["npc:1"] == [5, 5] and layer["open"] == carved


def test_one_who_walks_up_to_the_player_still_ends_beside_him_from_further_off():
    zone = zone_of(20, 20, {(x, z) for x in range(20) for z in range(20)})
    zone["shut"] = [[x, 5] for x in range(2, 7)]
    walk = {"actor": 1, "movement": 9, "label": "Gym_Movement_DerekApproachLeft", "kind": "short", "steps": ["left", "left"],
            "ends": [{"from": [5, 5], "to": [3, 4]}]}
    layer = {"cells": {"npc:1": [5, 5]}, "open": [[x, 5] for x in range(3, 6)], "walks": [walk]}
    _, (moved, left) = judged(zone, place_of(20, 20, [npc(1, (5, 5))]), layer, box(2.0, 6.0, 5.75, 6.5, 2.5))
    assert (moved, left, walk["beside"], walk["ends"]) == (["npc:1"], [], [1, 0], [{"from": [6, 5], "to": [4, 5]}])


def test_a_made_places_left_over_model_is_not_judged(tmp_path, monkeypatch):
    (tmp_path / "zones").mkdir()
    (tmp_path / "models").mkdir()
    (tmp_path / "models" / "t.glb").write_bytes(b"")
    monkeypatch.setattr(sight.unseen, "parts", lambda path: [("floor", np.array(box(0, 1, 0, 1, 1), float))])
    (tmp_path / "zones" / "t.json").write_text(json.dumps({"source": None}), encoding="utf-8")
    assert sight.cover(str(tmp_path), "t", {}) == []
    (tmp_path / "zones" / "t.json").write_text(json.dumps({"source": "a_file_of_the_game"}), encoding="utf-8")
    assert len(sight.cover(str(tmp_path), "t", {})) == 1
    (tmp_path / "zones" / "t.json").write_text(json.dumps({"source": None}), encoding="utf-8")
    (tmp_path / "dressed").write_text("", encoding="utf-8")      # the second dress wrote it: it is the place's
    assert len(sight.cover(str(tmp_path), "t", {})) == 1


def test_the_layers_step_lays_the_same_world_over_an_earlier_run_s_files(tmp_path, monkeypatch):
    """An updated install's world holds the last run's models and pieces while this run's layers are laid: the camera is judged after the
    maker alone, on this run's own, never here."""
    small_world.make(str(tmp_path / "new"))
    old = tmp_path / "old"
    (old / "models").mkdir(parents=True)
    (old / "models" / "town001.json").write_text('{"pieces": []}')
    monkeypatch.setattr(sight, "judge", lambda world, data: pytest.fail("the layers' step judged against the models lying there"))
    small_world.make(str(old))
    files = lambda root: {p.name: p.read_text(encoding="utf-8") for p in sorted((root / "layers").iterdir())}
    assert files(tmp_path / "new") == files(old)


def test_a_piece_placed_many_times_is_read_once(tmp_path, monkeypatch):
    os.makedirs(tmp_path / "zones"), os.makedirs(tmp_path / "models")
    (tmp_path / "zones" / "t.json").write_text(json.dumps({"zone": "t"}))
    rows = [{"model": "pieces/tree.glb", "at": [x, 0, 0]} for x in range(5)]
    (tmp_path / "models" / "t.json").write_text(json.dumps({"pieces": rows}))
    read = []
    monkeypatch.setattr(sight.unseen, "parts", lambda path: read.append(path) or [("tree", np.zeros((1, 3, 3)))])
    monkeypatch.setattr(sight.unseen, "stood", lambda t, row: t)
    assert len(sight.cover(str(tmp_path), "t", {})) == 5 and len(read) == 1


def test_a_place_with_nobody_to_judge_loads_no_model(tmp_path, monkeypatch):
    for sub in ("layers", "zones", "data"):
        os.makedirs(tmp_path / sub)
    (tmp_path / "layers" / "t.json").write_text(json.dumps({"zone": "t", "firered": "p", "cells": {"sign:1,1": [1, 1]}}))
    (tmp_path / "zones" / "t.json").write_text(json.dumps({"zone": "t", "kind": "town", "cells": ["..."] * 3}))
    (tmp_path / "data" / "world.json").write_text(json.dumps({"maps": [{"id": "p", "npcs": []}]}))
    (tmp_path / "data" / "field.json").write_text("{}")
    monkeypatch.setattr(sight, "cover", lambda *a, **k: pytest.fail("a model was loaded for a place with nobody in it"))
    assert sight.judge(str(tmp_path), str(tmp_path / "data")) == []


def test_a_cave_under_the_open_sky_is_seen_at_the_open_airs_pitch():
    views = {'open': [32, 10.5], 'cave': [46, 11]}
    zone = {'kind': 'cave', 'sky': True, 'cells': ['.']}
    assert sight.viewer(zone, 'navel_rock_summit', None, views)((0, 0)) == (np.radians(32), 10.5)
    assert sight.viewer(dict(zone, sky=False), 'navel_rock_1f', None, views)((0, 0)) == (np.radians(46), 11)
