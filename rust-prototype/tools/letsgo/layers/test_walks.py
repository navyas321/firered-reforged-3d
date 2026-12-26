"""The walk ends on made-up script bytes and a made-up place."""
from types import SimpleNamespace
import json
import os

import anchors
import walks

NAMES = ["end", "return", "call", "goto", "goto_if", "call_if", "setvar", "compare_var_to_value", "applymovement", "setobjectxy", "setmetatile", "delay", "setobjectxyperm", "checkflag", "checktrainerflag", "addvar", "copyvar", "setmaplayoutindex"]
HANDLERS = ["ScrCmd_" + n for n in NAMES]
UP, DOWN, LEFT, RIGHT = 0x11, 0x10, 0x12, 0x13


def build(parts):
    """{label: [command or movement]} -> (bytes, labels). A command is (name, (size, value)...), a value may name a label."""
    labels, at = {}, 0
    for label, lines in parts.items():
        labels[label] = at
        for line in lines:
            at += 1 if isinstance(line, int) else 1 + sum(size for size, _ in line[1:])
    out = bytearray()
    for lines in parts.values():
        for line in lines:
            if isinstance(line, int):
                out.append(line)
            else:
                out.append(NAMES.index(line[0]))
                for size, value in line[1:]:
                    out += (labels[value] if isinstance(value, str) else value).to_bytes(size, "little")
    return {"bytes": list(out), "labels": labels, "handlers": HANDLERS}


def move(who, label):
    return ("applymovement", (2, who), (4, label))


def place(**more):
    base = {"id": "made_town", "source": "Made", "tiles": ["a" * 8] * 8, "cells": [0x3000] * 64, "behaviors": [0] * 64, "npcs": [], "signs": [], "coords": [], "warps": []}
    base.update(more)
    return base


FIELD = build({
    "Made_EventScript_Trigger": [("setvar", (2, 0x4001), (2, 1)), ("compare_var_to_value", (2, 0x4001), (2, 0)), ("call_if", (1, 1), (4, "Made_EventScript_Never")),
                                 move(0xFF, "Made_Movement_Turn"), move(1, "Made_Movement_Still"), ("setobjectxy", (2, 1), (2, 6), (2, 6)),
                                 move(1, "Made_Movement_Step"), ("setmetatile", (2, 5), (2, 0), (2, 0), (2, 0)), ("end",)],
    "Made_EventScript_Never": [move(0xFF, "Made_Movement_Step"), ("return",)],
    "Made_Movement_Turn": [UP, UP, UP, LEFT, 0xFE],
    "Made_Movement_Still": [0x01, 0x62, 0xFE],
    "Made_Movement_Step": [RIGHT, 0xFE],
})


def made_place():
    return place(npcs=[{"local_id": 1, "at": [1, 1], "script": "0x0"}], coords=[{"at": [4, 5], "script": "Made_EventScript_Trigger"}], warps=[{"at": [3, 1], "map": "made_lab"}])


def test_each_walk_list_is_classed_and_ends_where_its_steps_take_it_from_its_start():
    found = walks.read(made_place(), FIELD)
    got = {(w["actor"], w["kind"]): w["ends"] for w in found.walks}
    assert got == {(0xFF, "turn"): [((4, 5), (3, 2))], (1, "still"): [], (1, "short"): [((6, 6), (7, 6))]}, "the branch a known value rules out is not walked"
    assert found.named == [(5, 0), (6, 6)]


def test_an_end_is_tied_to_the_nearest_anchor_and_laid_from_its_zone_cell():
    fr = made_place()
    zone = {"walked": {(x, y) for x in range(12) for y in range(12)}, "spots": []}
    made = anchors.Anchored({"warp:3,1": (9, 2), "trigger:4,5": (10, 6), "npc:1": (2, 2)}, {}, [])
    laid = walks.lay(walks.read(fr, FIELD), fr, zone, made)
    turn = next(w for w in laid.walks if w["kind"] == "turn")
    assert turn["ends"] == [{"from": [10, 6], "to": [9, 3]}], "FireRed's end is one south of the door: so is the zone's"
    assert laid.faults == [] and laid.named == [[5, 0, 11, 1], [6, 6, 11, 7]]
    zone["walked"] -= {(x, 4) for x in range(12)}
    assert walks.lay(walks.read(fr, FIELD), fr, zone, made).faults == ["walk Made_Movement_Turn (255): (9, 3) cannot be reached from (10, 6)"]


def test_an_end_near_no_anchor_is_left_for_a_hand_row():
    fr = place(coords=[{"at": [7, 7], "script": "Made_EventScript_Trigger"}])
    fr["coords"][0]["at"] = [7, 7]
    zone = {"walked": {(x, y) for x in range(8) for y in range(8)}, "spots": []}
    laid = walks.lay(walks.read(fr, FIELD), fr, zone, anchors.Anchored({}, {}, []))
    assert "walk Made_Movement_Turn (255) ends near no anchor: a hand row" in laid.faults


def test_a_walk_off_the_places_own_grid_is_a_start_it_is_never_played_from():
    found = walks.read(place(coords=[{"at": [0, 1], "script": "Made_EventScript_Trigger"}]), FIELD)
    assert next(w for w in found.walks if w["actor"] == 0xFF and w["kind"] == "turn")["ends"] == []


def test_a_moving_walk_with_no_end_wants_a_row_and_a_row_gives_its_start():
    fr = place(coords=[{"at": [0, 1], "script": "Made_EventScript_Trigger"}], warps=[{"at": [2, 6], "map": "made_lab"}])
    fr["source"] = "Else"  # no script of its own: the trigger's walks only
    zone = {"walked": {(x, z) for x in range(8) for z in range(8)}, "spots": []}
    plan = anchors.Anchored({"warp:2,6": (2, 6), "trigger:0,1": (0, 1)}, {}, [])
    found = walks.read(fr, FIELD)
    wanted = "walk Made_Movement_Turn (255) has no start: a hand row"
    assert wanted in walks.lay(found, fr, zone, plan).faults
    laid = walks.lay(found, fr, zone, plan, rows=[{"walk": "Made_Movement_Turn", "actor": 255, "start": [2, 5]}])
    assert wanted not in laid.faults
    assert next(w for w in laid.walks if w["actor"] == 255 and w["kind"] == "turn")["ends"] == [{"from": [2, 5], "to": [1, 2]}]


def test_a_row_may_say_where_a_walk_ends_on_the_zone():
    """BILL's walk to the middle of the made cottage: Let's Go's room is laid out another way, so the zone's cell is named."""
    fr = place(warps=[{"at": [3, 3], "map": "a"}])
    plan = anchors.Anchored({"warp:3,3": (1, 1)}, {}, [])
    zone = {"walked": {(x, z) for x in range(12) for z in range(12)}, "spots": []}
    walk = {"actor": 1, "movement": 0, "label": "M", "kind": "turn", "steps": ["right"] * 3, "ends": [((3, 3), (6, 3))]}
    laid = walks.lay(walks.Found([walk], []), fr, zone, plan, rows=[{"walk": "M", "actor": 1, "to": [2, 2]}])
    assert laid.walks[0]["ends"] == [{"from": [1, 1], "to": [2, 2]}]


def test_a_walk_from_a_cell_a_row_names_starts_there():
    """Cinnabar's BILL: the script sets him on a cell a row lays, and his walk starts from it, not from the cell the nearest anchor gives."""
    fr = place(warps=[{"at": [3, 3], "map": "a"}])
    plan = anchors.Anchored({"warp:3,3": (1, 1)}, {}, [])
    zone = {"walked": {(x, z) for x in range(12) for z in range(12)}, "spots": []}
    walk = {"actor": 1, "movement": 0, "label": "M", "kind": "straight", "steps": ["right"] * 3, "ends": [((4, 4), (7, 4))]}
    laid = walks.lay(walks.Found([walk], [(4, 4)]), fr, zone, plan, rows=[{"named": [4, 4], "to": [2, 1]}, {"walk": "M", "actor": 1, "to": [8, 1]}])
    assert laid.walks[0]["ends"] == [{"from": [2, 1], "to": [8, 1]}]


def test_a_short_walk_keeps_its_steps_and_no_walk_ends_on_a_blocked_cell():
    """Wave 0's real lab, a room laid out another way: a two-step walk's two ends were tied to two anchors far apart, and ends lay on the table."""
    fr = place(warps=[{"at": [3, 3], "map": "a"}, {"at": [6, 3], "map": "b"}])
    plan = anchors.Anchored({"warp:3,3": (1, 1), "warp:6,3": (9, 9)}, {}, [])
    zone = {"walked": {(x, z) for x in range(12) for z in range(12)} - {(9, 9)}, "spots": []}
    walk = {"actor": 1, "movement": 0, "label": "M", "kind": "short", "steps": ["right", "right"], "ends": [((4, 3), (6, 3))]}
    laid = walks.lay(walks.Found([walk], []), fr, zone, plan)
    assert laid.walks[0]["ends"] == [{"from": [2, 1], "to": [4, 1]}]
    walk.update(kind="turn", steps=["right"] * 3, ends=[((3, 3), (6, 3))])
    assert laid.faults == [] and walks.lay(walks.Found([walk], []), fr, zone, plan).walks[0]["ends"][0]["to"] != [9, 9]


def test_the_cameras_walk_wants_no_start():
    """Wave 2's real Sea Cottage: actor 127 is the camera, which pans from where it is."""
    fr = place()
    found = walks.Found([{"label": "Made_Movement_Pan", "actor": 127, "steps": ["right"], "kind": "short", "ends": []}], [])
    assert walks.lay(found, fr, {"walked": {(0, 0)}, "spots": []}, anchors.Anchored({}, {}, [])).faults == []


def test_a_start_whose_steps_cross_firereds_walls_is_not_one_the_script_plays_from():
    """Wave 2's real Pewter: the guide's walks were laid from every trigger, also those they cannot be walked from."""
    fr = place(cells=[0x3400 if i == 8 * 2 + 3 else 0x3000 for i in range(64)])
    walk = {"label": "Made_Movement_Lead", "actor": 1, "steps": ["right", "right"], "kind": "straight",
            "ends": [((2, 2), (4, 2)), ((2, 5), (4, 5))]}
    z = {"walked": {(x, y) for x in range(8) for y in range(8)}, "spots": []}
    plan = anchors.Anchored({"npc:9": (2, 5)}, {}, [])
    fr["npcs"] = [{"local_id": 9, "at": [2, 5]}]
    got = walks.lay(walks.Found([walk], []), fr, z, plan)
    assert got.walks[0]["ends"] == [{"from": [2, 5], "to": [4, 5]}] and got.faults == []


def test_a_straight_walk_that_ends_away_from_everything_keeps_its_steps():
    """Wave 2's real Cerulean: the rival walks off down the street, past the last thing anchored."""
    fr = place(cells=[0x3000] * 64, npcs=[{"local_id": 9, "at": [0, 0]}])
    walk = {"label": "Made_Movement_Leave", "actor": 1, "steps": ["down"] * 7, "kind": "straight", "ends": [((0, 0), (0, 7))]}
    z = {"walked": {(x, y) for x in range(12) for y in range(12)}, "spots": []}
    got = walks.lay(walks.Found([walk], []), fr, z, anchors.Anchored({"npc:9": (3, 2)}, {}, []))
    assert got.walks[0]["ends"] == [{"from": [3, 2], "to": [3, 9]}] and got.faults == []


def test_a_guides_long_walk_ends_by_the_anchor_it_leads_to():
    """Pewter: the guide leads ten cells past the last thing near him."""
    fr = place(cells=[0x3000] * 400, behaviors=[0] * 400, tiles=["a" * 20] * 20, npcs=[{"local_id": 9, "at": [0, 0]}])
    walk = {"label": "Made_Movement_Lead", "actor": 1, "steps": ["right"] * 12, "kind": "turn", "ends": [((0, 0), (12, 0))]}
    z = {"walked": {(x, y) for x in range(20) for y in range(20)}, "spots": []}
    got = walks.lay(walks.Found([walk], []), fr, z, anchors.Anchored({"npc:9": (0, 2)}, {}, []))
    assert got.faults == [] and got.walks[0]["ends"] == [{"from": [0, 2], "to": [12, 2]}]


def test_a_ride_on_a_current_is_walked_over_the_water():
    behaviors = [0x53 if i % 8 == 3 and 1 <= i // 8 <= 4 else 0 for i in range(64)]
    fr = place(warps=[{"at": [3, 0], "map": "a"}], behaviors=behaviors)
    plan = anchors.Anchored({"warp:3,0": (3, 0)}, {}, [])
    zone = {"walked": {(x, z) for x in range(8) for z in (0, 6, 7)}, "water": {(3, z) for z in range(1, 6)}, "spots": []}
    walk = {"actor": 255, "movement": 0, "label": "M", "kind": "turn", "steps": ["down"] * 6, "ends": [((3, 0), (3, 6))]}
    laid = walks.lay(walks.Found([walk], []), fr, zone, plan)
    assert laid.faults == [] and laid.walks[0]["ends"] == [{"from": [3, 0], "to": [3, 6]}]


def wide(**more):
    """A made place 17 by 13, its script labels under `Made_`."""
    return place(tiles=["a" * 17] * 13, cells=[0x3000] * 221, behaviors=[0] * 221, **more)


def ends_of(place_, parts, who):
    return {w["label"]: w["ends"] for w in walks.read(place_, build(parts)).walks if w["actor"] == who}


def test_a_start_set_by_the_maps_transition_script_is_followed():
    """One Island's Center: OnTransition puts BILL where the frame script walks him from."""
    parts = {"Made_OnTransition": [("setobjectxyperm", (2, 1), (2, 6), (2, 6)), ("end",)],
             "Made_EventScript_Scene": [move(1, "Made_Movement_Step"), ("end",)], "Made_Movement_Step": [RIGHT, RIGHT, 0xFE]}
    here = wide(npcs=[{"local_id": 1, "at": [15, 6], "script": "0x0"}], warps=[{"at": [3, 1], "map": "made_town"}])
    assert ends_of(here, parts, 1) == {"Made_Movement_Step": [((6, 6), (8, 6))]}


def test_a_start_by_ferry_is_followed():
    """A Sevii harbor's first arrival: the ferry puts the player ashore on (8, 5), no warp tile of the map."""
    parts = {"Made_EventScript_Arrive": [move(0xFF, "Made_Movement_Ashore"), ("end",)], "Made_Movement_Ashore": [UP, UP, UP, LEFT, LEFT, LEFT, LEFT, LEFT, LEFT, 0xFE]}
    here = wide(id="one_island_harbor", warps=[{"at": [3, 1], "map": "one_island"}])
    assert ends_of(here, parts, 255) == {"Made_Movement_Ashore": [((8, 5), (2, 2))]}


def test_a_start_the_trainers_own_approach_left_him_at_is_followed():
    """The Rocket Warehouse's ADMIN: he sees the player from afar, walks up to him, and his script's walk starts where that left him."""
    parts = {"Made_EventScript_Beaten": [move(1, "Made_Movement_Two"), ("end",)], "Made_Movement_Two": [RIGHT, RIGHT, 0xFE]}
    admin = {"local_id": 1, "at": [15, 6], "script": "Made_EventScript_Beaten", "trainer_sight": "3", "movement": "MOVEMENT_TYPE_FACE_LEFT"}
    assert ends_of(wide(npcs=[admin]), parts, 1) == {"Made_Movement_Two": [((13, 6), (15, 6)), ((14, 6), (16, 6))]}, "seen two or three cells off, he stands one or two on"


def test_a_walk_that_ends_at_the_players_side_says_so_for_wherever_on_the_line_he_stands():
    """Oak: his approach ends next to the trigger cell. The line on the zone may be wider than FireRed's, so the layer says where he
    stands from the player, not only one cell."""
    parts = {"Made_EventScript_Trigger": [move(1, "Made_Movement_Come"), ("end",)], "Made_Movement_Come": [DOWN, DOWN, DOWN, 0xFE]}
    fr = wide(npcs=[{"local_id": 1, "at": [4, 2], "script": "0x0"}], coords=[{"at": [4, 6], "var": "OAK", "script": "Made_EventScript_Trigger"}, {"at": [5, 6], "var": "OAK", "script": "Made_EventScript_Trigger"},
                                                               {"at": [5, 5], "var": "LADY", "script": "0x0"}])
    made = anchors.Anchored({"npc:1": (4, 2), "trigger:4,6": (9, 9), "trigger:5,6": (10, 9), "trigger:5,5": (10, 8)}, {}, [])
    laid = walks.lay(walks.read(fr, build(parts)), fr, {"walked": {(x, y) for x in range(17) for y in range(13)}, "spots": []}, made)
    assert [(w["ends"], w.get("beside")) for w in laid.walks] == [([{"from": [4, 2], "to": [9, 8]}], [0, -1])]


def test_every_cracking_ice_cell_is_named():
    """Icefall's step callback cracks FireRed's cells: the game needs each one's zone cell."""
    behaviors = [0] * 221
    behaviors[2 * 17 + 3] = behaviors[4 * 17 + 5] = 0x26
    fr = dict(wide(warps=[{"at": [0, 0], "map": "made_town"}]), behaviors=behaviors)
    laid = walks.lay(walks.read(fr, build({})), fr, {"walked": {(x, y) for x in range(17) for y in range(13)}, "spots": []}, anchors.Anchored({"warp:0,0": (0, 0)}, {}, []))
    assert [c[:2] for c in laid.named] == [[3, 2], [5, 4]]


def test_an_actor_an_earlier_scene_leaves_somewhere_comes_to_the_player_from_there():
    """The lab: the rival stands where he took his ball when he walks up to challenge, not where the map set him, and leaves from before the player."""
    field = build({
        "Made_EventScript_Talk": [move(1, "Made_Movement_ToTable"), ("end",)],
        "Made_EventScript_Line": [move(1, "Made_Movement_Come"), move(1, "Made_Movement_Leave"), ("end",)],
        "Made_Movement_ToTable": [RIGHT, RIGHT, 0xFE],
        "Made_Movement_Come": [LEFT, LEFT, LEFT, LEFT, DOWN, DOWN, 0xFE],
        "Made_Movement_Leave": [RIGHT, DOWN, DOWN, DOWN, 0xFE],
    })
    town = place(npcs=[{"local_id": 1, "at": [5, 1], "script": "Made_EventScript_Talk"}], coords=[{"at": [3, 4], "script": "Made_EventScript_Line"}])
    ends = {w["label"]: w["ends"] for w in walks.read(town, field).walks}
    assert ends["Made_Movement_Come"] == [((7, 1), (3, 3))]
    assert ends["Made_Movement_Leave"] == [((3, 3), (4, 6))]


def test_a_switch_on_a_variable_the_script_set_takes_its_one_case():
    """The mansion's statue is one script for four floors: each floor's barriers were laid on every floor."""
    case = lambda k, label: [("compare_var_to_value", (2, 0x8000), (2, k)), ("call_if", (1, 1), (4, label))]
    field = build({
        "Made_EventScript_Statue": [("setvar", (2, 0x8004), (2, 1)), ("copyvar", (2, 0x8000), (2, 0x8004))] + case(0, "Made_Ground") + case(1, "Made_Upper") + [("end",)],
        "Made_Ground": [("setmetatile", (2, 1), (2, 1), (2, 0), (2, 1)), ("return",)],
        "Made_Upper": [("setmetatile", (2, 2), (2, 2), (2, 0), (2, 1)), ("return",)],
    })
    town = place(signs=[{"at": [4, 4], "script": "Made_EventScript_Statue"}])
    assert set(walks.read(town, field).tiles) <= {(2, 2)} and (1, 1) not in walks.read(town, field).named


def test_cells_that_lie_together_in_firered_move_together():
    """Rocket Hideout's barrier: the two cells under it were laid by another anchor, nine rows from the gate."""
    named = [[20, 19, 7, 20], [20, 20, 7, 21], [20, 21, 7, 12], [21, 19, 8, 20], [21, 20, 8, 21], [21, 21, 8, 13], [3, 3, 9, 9]]
    got = walks.together(named)
    assert [n for n in got if n[1] == 21] == [[20, 21, 7, 22], [21, 21, 8, 22]] and got[-1] == [3, 3, 9, 9] and got[:2] == named[:2]
    two = [[1, 1, 4, 4], [2, 1, 9, 9]]
    assert walks.together(two) == two, "with no offset the most of them share, each keeps its own"


def test_who_the_transition_script_posts_while_a_flag_is_unset():
    """Cerulean: the policeman is set on the robbed house's step until the S.S. ticket."""
    parts = {"Made_OnTransition": [("checkflag", (2, 0x234)), ("call_if", (1, 0), (4, "Made_EventScript_Block")), ("end",)],
             "Made_EventScript_Block": [("setobjectxyperm", (2, 7), (2, 30), (2, 12)), ("return",)]}
    assert walks.posted(build(parts), "Made_OnTransition") == {7: (30, 12)}
    assert walks.posted(build(parts), "Other_OnTransition") == {}


def test_a_walk_that_ends_where_it_starts_stays_on_his_shut_cell():
    """Four Island's day care: the man behind the counter steps up and down; his end was moved to the floor in front and could not be reached."""
    fr = place(npcs=[{"local_id": 1, "at": [4, 2], "script": "S"}])
    plan = anchors.Anchored({"npc:1": (2, 2)}, {}, [])
    zone = {"walked": {(x, z) for x in range(12) for z in range(12)} - {(2, 2), (2, 1), (2, 3), (1, 2), (3, 2)}, "spots": []}
    walk = {"actor": 1, "movement": 0, "label": "M", "kind": "straight", "steps": ["up", "down"], "ends": [((4, 2), (4, 2))]}
    laid = walks.lay(walks.Found([walk], []), fr, zone, plan)
    assert laid.faults == [] and laid.walks[0]["ends"] == [{"from": [2, 2], "to": [2, 2]}]


def test_a_walk_starts_too_where_the_maps_entering_script_stands_him():
    """One Island: the entering script stands BILL a cell lower for the scene he walks out in; the template's start alone ends him two cells from the player."""
    parts = {"Made_OnTransition": [("setobjectxyperm", (2, 1), (2, 5), (2, 2)), ("end",)],
             "Made_EventScript_Trigger": [move(1, "Made_Movement_Out"), ("end",)],
             "Made_Movement_Out": [LEFT, LEFT, DOWN, 0xFE]}
    town = wide(npcs=[{"local_id": 1, "at": [5, 1], "script": "0x0"}], coords=[{"at": [3, 4], "script": "Made_EventScript_Trigger"}])
    assert ends_of(town, parts, 1)["Made_Movement_Out"] == [((5, 1), (3, 2)), ((5, 2), (3, 3))]


def test_one_who_comes_to_the_player_ends_on_floor_beside_him_in_the_made_room():
    """Silph 11F: Giovanni ends north of the player in FireRed; the made room's line lies under its wall there."""
    parts = {"Made_EventScript_Trigger": [move(1, "Made_Movement_Come"), ("end",)], "Made_Movement_Come": [DOWN, DOWN, DOWN, 0xFE]}
    fr = wide(npcs=[{"local_id": 1, "at": [4, 2], "script": "0x0"}], coords=[{"at": [4, 6], "var": "OAK", "script": "Made_EventScript_Trigger"}])
    made = anchors.Anchored({"npc:1": (9, 9), "trigger:4,6": (9, 5)}, {}, [])
    walked = {(x, y) for x in range(17) for y in range(5, 13)}      # nothing north of the line's row
    laid = walks.lay(walks.read(fr, build(parts)), fr, {"walked": walked, "spots": []}, made)
    side = laid.walks[0]["beside"]
    assert (9 + side[0], 5 + side[1]) in walked and side == [0, 1], "the side he comes from"


def test_a_row_may_say_where_a_named_cell_lies_on_the_zone():
    """BILL steps out of a machine: a script names FireRed's door cell, and Let's Go's door lies elsewhere in the made cottage."""
    fr = place(warps=[{"at": [3, 3], "map": "a"}])
    plan = anchors.Anchored({"warp:3,3": (1, 1)}, {}, [])
    zone = {"walked": {(x, z) for x in range(12) for z in range(12)}, "spots": []}
    found = walks.Found([], [(3, 3), (5, 3)])
    assert walks.lay(found, fr, zone, plan).named == [[3, 3, 1, 1], [5, 3, 3, 1]]
    assert walks.lay(found, fr, zone, plan, rows=[{"named": [3, 3], "to": [6, 4]}]).named == [[3, 3, 6, 4], [5, 3, 3, 1]]


def test_a_boat_sails_its_own_steps_from_where_it_is_set():
    """Cinnabar's SEAGALLOP was given ends on the road: a boat is on the water, and the game plays its steps as written."""
    fr = place(npcs=[{"local_id": 1, "at": [3, 3], "graphics": "OBJ_EVENT_GFX_SEAGALLOP"}])
    plan = anchors.Anchored({"npc:1": (3, 3)}, {}, [])
    zone = {"walked": {(x, z) for x in range(12) for z in range(12)}, "spots": []}
    found = walks.Found([{"actor": 1, "movement": 1, "label": "Sail", "kind": "straight", "steps": ["left", "left"], "ends": [((7, 3), (5, 3))]}], [])
    assert walks.lay(found, fr, zone, plan).walks[0]["ends"] == []


def test_cinnabar_s_boat_lies_on_the_water_east_of_the_walk_that_boards_it():
    """The boat was set on land behind the Gym's sign and the two walked west along the road and vanished there. The sea east of the Gym
    is from x 29 (road020_2), the zone's last walked column x 28: the boat sails five cells left and both walk to the shore beside it."""
    with open(os.path.join(os.path.dirname(__file__), "rows", "town009.json"), encoding="utf-8") as f:
        rows = json.load(f)["rows"]
    set_at = {tuple(r["named"]): tuple(r["to"]) for r in rows if "named" in r and r["named"][0] == 30}  # the boat's cells (a row names BILL's too)
    assert set(set_at) == {(30, 8), (30, 12)}, "both places FireRed sets the boat"
    assert len(set(set_at.values())) == 2, "one cell for both: the pass that seats two apart moved one onto the road"
    moored = {(x - 5, z) for x, z in set_at.values()}
    # BUG-5e1a7b96: the ferry is 4 cells long and lay with its middle one cell off the walk, half its hull on the beach (which ends at x 29),
    # and at row 13 it was not seen at all. Its middle is 2 cells and a hand off the water's edge (x 30), on the rows south of the pier.
    assert all(x + 0.5 - 2 >= 30.2 and z in (14, 15) for x, z in moored), moored
    ends = {(r["walk"].split("Movement_")[1], r["actor"]): tuple(r["to"]) for r in rows if "walk" in r}
    boarding = [end for (label, actor), end in ends.items() if "BoardBoat" in label]
    assert len(boarding) == 4
    assert all(x == 28 and any(abs(bz - z) <= 1 for _, bz in moored) for x, z in boarding), boarding


def test_the_made_cottages_rows_lay_firereds_machines_on_lets_gos_doors():
    """Let's Go's doors have their middles at x 6 and x 10; BILL the Pokemon, two cells under the right one, walks straight into it."""
    with open(os.path.join(os.path.dirname(__file__), "rows", "r025r0101.json"), encoding="utf-8") as f:
        rows = json.load(f)["rows"]
    assert {tuple(r["named"]): r["to"] for r in rows if "named" in r} == {(3, 3): [6, 4], (10, 3): [10, 4]}
    assert [r["cell"] for r in rows if r.get("event") == "npc:2"] == [[10, 6]]


def test_a_walk_from_off_the_map_onto_it_is_followed():
    """Cinnabar's Seagallop: a script sets the boat past the map's edge and sails it in toward the shore."""
    parts = {"Made_OnTransition": [("setobjectxyperm", (2, 1), (2, 24), (2, 6)), ("end",)],
             "Made_EventScript_Scene": [move(1, "Made_Movement_Step"), ("end",)], "Made_Movement_Step": [LEFT, LEFT, LEFT, LEFT, LEFT, 0xFE]}
    here = wide(npcs=[{"local_id": 1, "at": [8, 6], "script": "0x0"}], warps=[{"at": [3, 1], "map": "made_town"}])
    assert ends_of(here, parts, 1) == {"Made_Movement_Step": [((8, 6), (3, 6)), ((24, 6), (19, 6))]}


def test_a_list_several_people_walk_is_no_coming_to_the_player():
    """Three Island's bikers step down together: beside him they would all stand on one cell, the one their leader comes to."""
    parts = {"Made_EventScript_Trigger": [move(1, "Made_Movement_Come"), move(2, "Made_Movement_Come"), ("end",)], "Made_Movement_Come": [DOWN, DOWN, DOWN, 0xFE]}
    fr = wide(npcs=[{"local_id": 1, "at": [4, 2], "script": "0x0"}, {"local_id": 2, "at": [5, 2], "script": "0x0"}],
              coords=[{"at": [4, 6], "var": "OAK", "script": "Made_EventScript_Trigger"}])
    made = anchors.Anchored({"npc:1": (4, 2), "npc:2": (5, 2), "trigger:4,6": (4, 6)}, {}, [])
    zone = {"walked": {(x, y) for x in range(17) for y in range(13)}, "spots": []}
    assert [w.get("beside") for w in walks.lay(walks.read(fr, build(parts)), fr, zone, made).walks] == [None, None]


def test_the_boats_start_far_past_the_edge_is_laid_and_sails_its_own_steps():
    """Cinnabar's (30, 12) lay past every anchor's reach: its start was dropped and the boat was routed from elsewhere."""
    parts = {"Made_OnTransition": [("setobjectxyperm", (2, 1), (2, 40), (2, 6)), ("end",)],
             "Made_EventScript_Scene": [move(1, "Made_Movement_Step"), ("end",)], "Made_Movement_Step": [LEFT, LEFT, LEFT, LEFT, LEFT, 0xFE]}
    here = wide(npcs=[{"local_id": 1, "at": [8, 6], "script": "0x0"}], warps=[{"at": [3, 1], "map": "made_town"}])
    zone = {"walked": {(x, y) for x in range(60) for y in range(13)}, "spots": []}
    made = anchors.Anchored({"warp:3,1": (3, 1)}, {}, [])
    laid = walks.lay(walks.read(here, build(parts)), here, zone, made)
    assert {"from": [40, 6], "to": [35, 6]} in laid.walks[0]["ends"], (laid.walks, laid.faults)


def test_a_walk_between_two_cells_of_a_line_is_no_coming_to_the_side_another_line_sees():
    """Three Island: PAXTON ends between two cells of the lower line; the upper line sees him on one side only, and beside the player
    that way he walked through him."""
    parts = {"Made_EventScript_Trigger": [move(1, "Made_Movement_Come"), ("end",)], "Made_Movement_Come": [DOWN, DOWN, RIGHT, RIGHT, 0xFE]}
    coords = [{"at": [x, 7], "var": "OAK", "var_value": "2", "script": "0x0"} for x in (4, 5, 6)]
    coords += [{"at": [x, 6], "var": "OAK", "var_value": "3", "script": "Made_EventScript_Trigger"} for x in (5, 6, 7)]
    fr = wide(npcs=[{"local_id": 1, "at": [4, 4], "script": "0x0"}], coords=coords)
    cells = dict({"npc:1": (4, 4)}, **{"trigger:%d,%d" % tuple(c["at"]): tuple(c["at"]) for c in coords})
    made = anchors.Anchored(cells, {}, [])
    zone = {"walked": {(x, y) for x in range(17) for y in range(13)}, "spots": []}
    assert [w.get("beside") for w in walks.lay(walks.read(fr, build(parts)), fr, zone, made).walks] == [None]


def test_a_script_s_cell_is_not_laid_by_a_hidden_item_s_spot():
    """The hidden item beside it took a spot far off; the person farther from it says where it lies."""
    events = [{"id": "hidden:5,5", "kind": "item", "at": (5, 5)}, {"id": "npc:1", "kind": "person", "at": (2, 5)}]
    plan = SimpleNamespace(cells={"hidden:5,5": (40, 0), "npc:1": (2, 5)})
    assert walks._laid((6, 5), events, plan, {(x, y) for x in range(50) for y in range(10)}) == (6, 5)


def test_a_second_walk_of_one_person_starts_where_her_first_ended():
    """BILL's cottage, FireRed's and the made room's cells alike: Clefairy walks from (10,6) to (10,4), then a step up into the machine.
    The step was laid from her first cell, so she turned back to (10,5) and vanished there. Into the machine there is no made end: the
    game plays the list's step from where she is."""
    fr = place(tiles=["a" * 12] * 8, behaviors=[0] * 96, npcs=[{"local_id": 2, "at": [10, 6], "script": "0x0"}],
               cells=[0x0400 if (i % 12, i // 12) == (10, 3) else 0x3000 for i in range(96)])      # the machine is solid
    plan = anchors.Anchored({"npc:2": (10, 6)}, {}, [])
    walk = lambda movement, steps, ends, **more: {"actor": 2, "movement": movement, "label": "M%d" % movement, "kind": "short", "steps": steps, "ends": ends, **more}
    found = walks.Found([walk(9, ["up"], [((10, 6), (10, 5)), ((10, 4), (10, 3))], after=[((10, 4), 5, (10, 6))]), walk(5, ["up", "up"], [((10, 6), (10, 4))])], [])
    floor = {(x, z) for x in range(12) for z in range(8)}
    ends = lambda walked: walks.lay(found, fr, {"walked": walked, "spots": []}, plan).walks[0]["ends"]
    assert ends(floor - {(10, 3)}) == []
    assert ends(floor) == [{"from": [10, 6], "to": [10, 5]}]                 # floor there on the made room: the step is laid as any


def test_the_walk_that_brought_one_where_the_next_starts_is_read_off_the_script():
    field = build({"Made_EventScript_Trigger": [move(1, "Made_Movement_Step"), move(1, "Made_Movement_On"), ("end",)],
                   "Made_Movement_Step": [RIGHT, 0xFE], "Made_Movement_On": [UP, 0xFE]})
    got = {w["steps"][0]: w.get("after") for w in walks.read(made_place(), field).walks}
    assert got == {"right": None, "up": [((2, 1), field["labels"]["Made_Movement_Step"], (1, 1))]}


def test_the_cottages_pokemon_takes_her_last_step_one_cell_inside_the_machine():
    """The made door's cell is the right machine's front row, not its opening (seen in the game 12-25): FireRed's two ups put her on it, in front
    of the shut machine, and the up after the door opens takes her through the lit doorway, one cell past it. Ending on the door's cell would
    have her vanish in front of the machine."""
    with open(os.path.join(os.path.dirname(__file__), "rows", "r025r0101.json"), encoding="utf-8") as f:
        rows = json.load(f)["rows"]
    door = next(r["to"] for r in rows if r.get("named") == [10, 3])
    wait = next(r["cell"] for r in rows if r.get("event") == "npc:2")
    assert [wait[0], wait[1] - 3] == [door[0], door[1] - 1]


def test_a_walk_of_the_players_that_ends_on_a_door_ends_on_the_made_door():
    """The Safari gate: two steps up into the way in. The made door lies a cell aside of where the two steps lead."""
    parts = {"Made_EventScript_Trigger": [move(0xFF, "Made_Movement_In"), ("end",)], "Made_Movement_In": [UP, UP, 0xFE]}
    fr = wide(coords=[{"at": [4, 5], "script": "Made_EventScript_Trigger"}], warps=[{"at": [4, 3], "map": "made_park"}])
    made = anchors.Anchored({"warp:4,3": (9, 4), "trigger:4,5": (10, 6)}, {}, [])
    walked = {(x, y) for x in range(17) for y in range(13)}
    laid = walks.lay(walks.read(fr, build(parts)), fr, {"walked": walked, "spots": []}, made)
    assert laid.walks[0]["ends"] == [{"from": [10, 6], "to": [9, 4]}]


def test_a_push_out_of_the_way_into_a_wall_ends_aside_of_the_comers_way():
    """The credits at the Plateau's door: the player steps left as two come out past him. The made door has wall on both sides: he ends on
    the nearest free cell off their way, the side FireRed names first."""
    parts = {"Made_EventScript_Trigger": [move(1, "Made_Movement_Out"), move(0xFF, "Made_Movement_Aside"), ("end",)],
             "Made_Movement_Out": [DOWN, 0xFE], "Made_Movement_Aside": [LEFT, 0xFE]}
    fr = wide(npcs=[{"local_id": 1, "at": [4, 3], "script": "0x0"}], coords=[{"at": [4, 3], "script": "Made_EventScript_Trigger"}])
    made = anchors.Anchored({"npc:1": (9, 4), "trigger:4,3": (9, 4)}, {}, [])
    walked = {(x, y) for x in range(17) for y in range(13)} - {(8, 4), (10, 4)}
    laid = walks.lay(walks.read(fr, build(parts)), fr, {"walked": walked, "spots": []}, made)
    assert [w["ends"] for w in laid.walks if w["actor"] == 0xFF] == [[{"from": [9, 4], "to": [8, 5]}]]


def test_the_middle_one_of_three_trigger_cells_keeps_his_side_of_the_player():
    """Route 22: BLUE ends north of the player on the line's last cell, which is beside its two neighbours too; only that cell plays it."""
    parts = {"Made_EventScript_Other": [("end",)],
             "Made_EventScript_Bottom": [("setobjectxyperm", (2, 1), (2, 0), (2, 5)), move(1, "Made_Movement_Come"), ("end",)],
             "Made_Movement_Come": [RIGHT, RIGHT, RIGHT, 0xFE]}
    line = [{"at": [3, y], "var": "A", "script": "Made_EventScript_%s" % ("Bottom" if y == 6 else "Other")} for y in (4, 5, 6)]
    fr = wide(npcs=[{"local_id": 1, "at": [0, 4], "script": "0x0"}], coords=line)
    made = anchors.Anchored({"npc:1": (2, 2), "trigger:3,4": (8, 7), "trigger:3,5": (8, 8), "trigger:3,6": (8, 9)}, {}, [])
    walked = {(x, y) for x in range(17) for y in range(13)}
    laid = walks.lay(walks.read(fr, build(parts)), fr, {"walked": walked, "spots": []}, made)
    assert laid.walks[0]["beside"] == [0, -1]


def test_one_a_script_sets_beside_the_player_and_turns_to_him_is_laid_beside_him():
    """Pallet's sign lady: a trigger nearer by name is as near her cell; the one whose script turns her is the one she stands beside."""
    parts = {"Made_OnTransition": [("setobjectxyperm", (2, 1), (2, 3), (2, 5)), ("end",)],
             "Made_EventScript_Sign": [move(1, "Made_Movement_Turn"), ("end",)],
             "Made_EventScript_Other": [("end",)],
             "Made_Movement_Turn": [0x01, 0x62, 0xFE]}
    fr = wide(npcs=[{"local_id": 1, "at": [8, 8], "script": "0x0"}],
              coords=[{"at": [3, 4], "script": "Made_EventScript_Other"}, {"at": [4, 5], "script": "Made_EventScript_Sign"}])
    made = anchors.Anchored({"npc:1": (14, 10), "trigger:3,4": (9, 0), "trigger:4,5": (11, 6)}, {}, [])
    walked = {(x, y) for x in range(17) for y in range(13)}
    laid = walks.lay(walks.read(fr, build(parts)), fr, {"walked": walked, "spots": []}, made)
    assert [3, 5, 10, 6] in laid.named
    assert not any("turned_beside" in w for w in laid.walks), "he is laid beside the one who turns him"


def test_one_turned_from_both_sides_of_him_says_that_firered_has_them_side_by_side():
    """Viridian's tutorial man: triggers on both sides of him, so no one cell is beside both."""
    parts = {"Made_OnTransition": [("setobjectxyperm", (2, 1), (2, 4), (2, 5)), ("end",)],
             "Made_EventScript_West": [move(1, "Made_Movement_Turn"), ("end",)],
             "Made_EventScript_East": [move(1, "Made_Movement_Turn"), ("end",)],
             "Made_Movement_Turn": [0x30, 0xFE]}
    fr = wide(npcs=[{"local_id": 1, "at": [8, 8], "script": "0x0"}],
              coords=[{"at": [3, 5], "script": "Made_EventScript_West"}, {"at": [5, 5], "script": "Made_EventScript_East"}])
    made = anchors.Anchored({"npc:1": (14, 10), "trigger:3,5": (8, 5), "trigger:5,5": (12, 5)}, {}, [])
    walked = {(x, y) for x in range(17) for y in range(13)}
    laid = walks.lay(walks.read(fr, build(parts)), fr, {"walked": walked, "spots": []}, made)
    assert [w.get("turned_beside") for w in laid.walks if w["actor"] == 1] == [True]
    # (a list that only waits, or puts a mark over his head, is never swapped for a step)
    for other in ([0x1A, 0xFE], [0x62, 0xFE]):
        parts["Made_Movement_Turn"] = other
        laid = walks.lay(walks.read(fr, build(parts)), fr, {"walked": walked, "spots": []}, made)
        assert not any("turned_beside" in w for w in laid.walks), other


def test_a_walk_the_script_plays_from_his_own_cell_starts_where_the_layer_has_left_him():
    """Six Island's rival, Silph 7F's, the S.S. Anne's (12-25): a later pass moved them and their rows still started on the old cell."""
    theirs = [{"actor": 2, "movement": 9, "ends": {((5, 5), (5, 6))}},       # from his own cell: one step
              {"actor": 3, "movement": 8, "ends": {((2, 2), (2, 5))}},       # from his own cell: he walks off to a door
              {"actor": 4, "movement": 7, "ends": {((7, 7), (7, 8))}},       # a script set him elsewhere first
              {"actor": 5, "movement": 6, "ends": {((9, 9), (9, 10))}}]      # he comes out of the door he stands on in FireRed
    laid = [{"actor": 2, "movement": 9, "kind": "short", "ends": [{"from": [5, 9], "to": [5, 10]}]},
            {"actor": 3, "movement": 8, "kind": "turn", "ends": [{"from": [12, 2], "to": [14, 9]}]},
            {"actor": 4, "movement": 7, "kind": "short", "ends": [{"from": [1, 1], "to": [1, 2]}]},
            {"actor": 5, "movement": 6, "kind": "short", "ends": [{"from": [12, 2], "to": [12, 3]}]}]
    walked = {(x, y) for x in range(20) for y in range(20)}
    walks.restand(laid, theirs, {"npc:2": [5, 10], "npc:3": [8, 4], "npc:4": [3, 3], "npc:5": [8, 4]}, {2: (5, 5), 3: (2, 2), 4: (6, 6), 5: (9, 9)}, walked, {(9, 9)})
    assert laid[0]["ends"] == [{"from": [5, 10], "to": [5, 11]}]
    assert laid[1]["ends"] == [{"from": [8, 4], "to": [14, 9]}]
    assert laid[2]["ends"] == [{"from": [1, 1], "to": [1, 2]}]
    assert laid[3]["ends"] == [{"from": [12, 2], "to": [12, 3]}]


def test_one_who_comes_to_the_player_from_a_ball_stands_on_firereds_side_of_him():
    """Oak's lab (12-26): the rival walks to RED, who stands before a ball; the made end fell on another side of him."""
    parts = {"Made_EventScript_Ball": [move(1, "Made_Movement_Come"), ("end",)], "Made_Movement_Come": [DOWN, DOWN, DOWN, 0xFE]}
    fr = wide(npcs=[{"local_id": 1, "at": [3, 4], "script": "0x0"}], signs=[{"at": [4, 6], "script": "Made_EventScript_Ball"}])
    for x, z in ((4, 5), (3, 6), (5, 6)):      # the table: RED stands south of the ball only
        fr["cells"][z * len(fr["tiles"][0]) + x] = 0x0400
    made = anchors.Anchored({"npc:1": (9, 2), "sign:4,6": (12, 8)}, {}, [])
    zone = {"walked": {(x, y) for x in range(17) for y in range(13)} - {(12, 8)}, "spots": []}
    assert [w.get("beside") for w in walks.lay(walks.read(fr, build(parts)), fr, zone, made).walks] == [[-1, 0]]


def test_a_boat_s_walk_is_no_walk_that_cannot_be_reached():
    """Nothing is walked under a boat: its ends were already dropped, and the fault was still said of it."""
    fr = place(npcs=[{"local_id": 1, "at": [3, 3], "graphics": "OBJ_EVENT_GFX_SEAGALLOP"}])
    plan = anchors.Anchored({"npc:1": (3, 3)}, {}, [])
    zone = {"walked": {(x, z) for x in range(5) for z in range(8)}, "spots": []}
    found = walks.Found([{"actor": 1, "movement": 1, "label": "Sail", "kind": "straight", "steps": ["left"] * 4, "ends": [((7, 3), (3, 3))]}], [])
    assert walks.lay(found, fr, zone, plan, [{"named": [7, 3], "to": [11, 3]}]).faults == [], "set out on the water by a row"


def test_a_step_from_water_onto_water_ends_on_the_water_one_step_on():
    """Seafoam's B4F pushes the surfing player one cell up a current: the end was laid on the shore, which no step reaches."""
    fr = place(warps=[{"at": [3, 6], "map": "a"}])
    plan = anchors.Anchored({"warp:3,6": (3, 6)}, {}, [])
    zone = {"walked": {(x, z) for x in range(8) for z in (6, 7)}, "water": {(x, z) for x in range(8) for z in range(0, 5)}, "spots": []}
    walk = {"actor": 255, "movement": 0, "label": "Push", "kind": "short", "steps": ["up"], "ends": [((3, 3), (3, 2))]}
    laid = walks.lay(walks.Found([walk], []), fr, zone, plan, [{"named": [3, 3], "to": [3, 3]}])
    assert laid.faults == [] and laid.walks[0]["ends"] == [{"from": [3, 3], "to": [3, 2]}]


def test_the_museum_s_aerodactyl_fossil_lies_on_let_s_go_s_case_in_the_west_room():
    """It was laid on the front door's side of the ticket line, read from the line itself. FireRed reads both fossils in the room one
    comes to from upstairs: Let's Go's hanging skeleton stands over (3, 5), examined from (3, 6), north of Kabutops' stand at (9, 8)."""
    with open(os.path.join(os.path.dirname(__file__), "rows", "t003r0101.json"), encoding="utf-8") as f:
        rows = json.load(f)["rows"]
    assert {r["event"]: r["cell"] for r in rows if str(r.get("event", "")).startswith("sign:4,")} == {"sign:4,4": [3, 5], "sign:4,7": [9, 8]}


def test_one_who_walks_from_beside_the_player_to_a_thing_keeps_his_own_end():
    """BILL's cottage: talked to from the cell north of him, he walks round it to his teleporter. His walk ends beside that cell too, and
    he was laid on FireRed's side of RED: into the wall. One who starts beside RED does not come to him."""
    parts = {"Made_EventScript_Bill": [move(1, "Made_Movement_Machine"), ("end",)], "Made_Movement_Machine": [LEFT, UP, UP, RIGHT, 0xFE]}
    fr = wide(npcs=[{"local_id": 1, "at": [3, 4], "script": "Made_EventScript_Bill"}])
    for x, z in ((4, 4), (3, 5)):      # RED talks to him from the north
        fr["cells"][z * len(fr["tiles"][0]) + x] = 0x0400
    made = anchors.Anchored({"npc:1": (9, 4)}, {}, [])
    zone = {"walked": {(x, y) for x in range(17) for y in range(13)}, "spots": []}
    assert [w.get("beside") for w in walks.lay(walks.read(fr, build(parts)), fr, zone, made).walks] == [None]


def test_one_called_up_by_a_sign_stands_where_the_script_turns_red():
    """Cinnabar's quiz: the machine is a sign, the script turns RED east and the trainer walks to her there. The sign can be read from
    two cells, so no side came of its cells and he ended cornerwise of her."""
    parts = {"Made_EventScript_Quiz": [move(0xFF, "Made_Movement_Turn"), move(1, "Made_Movement_Come"), ("end",)],
             "Made_Movement_Turn": [0x30, 0xFE], "Made_Movement_Come": [LEFT, LEFT, 0xFE]}
    fr = wide(npcs=[{"local_id": 1, "at": [6, 5], "script": "0x0"}], signs=[{"at": [3, 4], "script": "Made_EventScript_Quiz"}])
    made = anchors.Anchored({"npc:1": (9, 2), "sign:3,4": (12, 8)}, {}, [])
    zone = {"walked": {(x, y) for x in range(17) for y in range(13)} - {(12, 8)}, "spots": []}
    assert [w.get("beside") for w in walks.lay(walks.read(fr, build(parts)), fr, zone, made).walks if w["actor"] == 1] == [[1, 0]]
