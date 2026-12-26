"""The plan checks on made-up places and zones: each finds its own fault and a sound plan has none."""
import anchors
import checks
import zone_form
from test_anchors import npc, place, room, spot, zone


def made(cells, unplaced=(), spot_of=()):
    return anchors.Anchored(dict(cells), dict(spot_of), list(unplaced))


def run(fr, z, plan, fr_walked=None, entrance=(0, 7)):
    return checks.check(fr, z, plan, fr_walked if fr_walked is not None else room(), entrance, entrance)


def wall(gap):
    """A room cut by a wall along row 3, open at column `gap` only."""
    return {c for c in room() if c[1] != 3 or c[0] == gap}


def test_a_sound_plan_has_no_fault():
    fr = place(npcs=[npc(1, (2, 2))])
    assert run(fr, zone([]), made({"npc:1": (5, 5)})) == []


def test_an_event_with_no_cell_or_a_cell_nobody_can_stand_beside_is_told():
    fr = place(npcs=[npc(1, (2, 2)), npc(2, (3, 2))])
    faults = run(fr, zone([]), made({"npc:2": (20, 20)}, unplaced=["npc:1"]))
    assert faults == ["npc:1 has no cell", "npc:2 at (20, 20) cannot be reached from the entrance"]


def test_a_tree_s_way_round_is_not_the_plan_s_to_report_its_walls_are_not_built_yet():
    fr = place(npcs=[npc(1, (6, 1)), npc(2, (3, 3), graphics="OBJ_EVENT_GFX_CUT_TREE")])
    z = zone([], walked=wall(3))
    assert run(fr, z, made({"npc:1": (6, 1), "npc:2": (3, 3)}), fr_walked=wall(3)) == []
    assert run(fr, z, made({"npc:1": (6, 1), "npc:2": (5, 5)}), fr_walked=wall(3)) == [], "close.walked_round judges it on the finished layer"


def test_whether_a_way_is_shut_is_not_the_plan_s_to_report():
    import plan
    assert plan.as_planned(["npc:2 does not shut the way to npc:1", "npc:3 cannot be reached"]) == ["npc:3 cannot be reached"]


def test_a_trigger_line_stands_across_the_way_it_stood_across():
    fr = place(npcs=[npc(1, (6, 1))], coords=[{"at": [3, 3], "type": "trigger"}])
    z = zone([spot("14:0", "trigger", (3, 3), cells=[(3, 3), (4, 3)])], walked={c for c in room() if c[1] != 3 or c[0] in (3, 4)})
    plan = made({"npc:1": (6, 1), "trigger:3,3": (3, 3)}, spot_of={"trigger:3,3": "14:0"})
    assert run(fr, z, plan, fr_walked=wall(3)) == [], "the step box is two cells wide and fills the gap"
    z["spots"][0]["cells"] = [(3, 3)]
    assert run(fr, z, plan, fr_walked=wall(3)) == ["trigger:3,3 does not shut the way to npc:1"]


def test_a_trainer_with_a_blocked_cell_before_him_sees_nobody():
    fr = place(npcs=[dict(npc(1, (2, 2), trainer=True), movement="MOVEMENT_TYPE_FACE_UP", trainer_sight="3")])
    assert run(fr, zone([]), made({"npc:1": (2, 5)})) == []
    assert run(fr, zone([], walked=room() - {(2, 4)}), made({"npc:1": (2, 5)})) == [], "turned to a walked side"
    shut = room() - {(2, 4), (2, 6), (1, 5), (3, 5)}
    assert "npc:1 sees no walked cell" in run(fr, zone([], walked=shut), made({"npc:1": (2, 5)})), "no side at all: named"


def test_a_laid_lines_cells_are_what_shuts_the_way():
    fr = place(npcs=[npc(1, (6, 1))], coords=[{"at": [3, 3], "type": "trigger"}])
    z = zone([], walked={c for c in room() if c[1] != 3 or c[0] in (3, 4)})
    plan = made({"npc:1": (6, 1), "trigger:3,3": (3, 3)})
    laid = [{"events": ["trigger:3,3"], "cells": [(3, 3), (4, 3)]}]
    assert checks.check(fr, z, plan, wall(3), (0, 7), (0, 7), triggers=laid) == []


def test_two_things_firered_keeps_apart_do_not_share_a_cell():
    """Wave 0's real lab: a ball laid onto the Let's Go table stood where a POKeDEX had taken the table's people spot."""
    fr = place(npcs=[npc(1, (2, 2)), npc(2, (4, 2)), npc(3, (6, 6)), npc(4, (6, 6))])
    faults = run(fr, zone([]), made({"npc:1": (5, 5), "npc:2": (5, 5), "npc:3": (1, 1), "npc:4": (1, 1)}))
    assert faults == ["npc:1 and npc:2 stand on one cell (5, 5)"], "two that FireRed keeps on one cell (one at a time) may share one"


def test_one_behind_a_counter_in_firered_is_met_across_it_on_the_zone():
    """Wave 2's real marts: the clerk stands behind the counter, on both sides; no walked cell touches his."""
    fr = place(npcs=[npc(1, (1, 3))])
    shop = {c for c in room() if c[0] > 2}  # his own cell and the counter's are not walked
    z = zone([], walked=shop)
    assert run(fr, z, made({"npc:1": (1, 3)}), fr_walked=shop, entrance=(7, 7)) == []
    assert run(fr, z, made({"npc:1": (0, 3)}), fr_walked=shop, entrance=(7, 7)) == ["npc:1 at (0, 3) cannot be reached from the entrance"]
    assert run(fr, z, made({"npc:1": (1, 3)}), fr_walked=room(), entrance=(7, 7)) == ["npc:1 at (1, 3) cannot be reached from the entrance"], "FireRed walks up to him"


def test_a_part_of_a_floor_reached_by_its_own_ladder_is_no_fault():
    """Mt. Moon's lower floors: sections joined only through other floors; FireRed cannot walk there from the one entrance either."""
    fr = place(npcs=[npc(1, (6, 1))], warps=[{"at": [7, 1], "map": "made_above"}])
    two = {c for c in room() if c[0] != 3}
    plan = made({"npc:1": (6, 1), "warp:7,1": (7, 1)})
    assert run(fr, zone([], walked=two), plan, fr_walked=two) == []
    plan = made({"npc:1": (6, 1), "warp:7,1": (1, 1)})
    assert run(fr, zone([], walked=two), plan, fr_walked=two) == ["npc:1 at (6, 1) cannot be reached from the entrance"], "its ladder's side is the one it must be on"


def test_a_trainer_who_looks_about_or_faces_a_wall_in_firered_too_is_no_fault():
    z = zone([], walked=room() - {(2, 4)})
    fr = place(npcs=[dict(npc(1, (2, 3), trainer=True), movement="MOVEMENT_TYPE_FACE_DOWN", trainer_sight="3")])
    assert run(fr, z, made({"npc:1": (2, 3)}), fr_walked=room() - {(2, 4)}) == []
    fr["npcs"][0]["movement"] = "MOVEMENT_TYPE_LOOK_AROUND"
    z = zone([spot("s", "trainer", (2, 3), facing=(0, 1))], walked=room() - {(2, 4)})
    assert run(fr, z, made({"npc:1": (2, 3)}, spot_of={"npc:1": "s"})) == []


def test_a_trainer_lets_gos_facing_turns_to_a_wall_faces_as_in_firered():
    z = zone([spot("s", "trainer", (2, 3), facing=(0, 1))], walked=room() - {(2, 4)})
    fr = place(npcs=[dict(npc(1, (2, 3), trainer=True), movement="MOVEMENT_TYPE_FACE_UP", trainer_sight="3")])
    plan = made({"npc:1": (2, 3)}, spot_of={"npc:1": "s"})
    assert checks.faces(fr, z, plan, room()) == {"npc:1": "north"}
    assert run(fr, z, plan) == []
    z["spots"][0]["facing"] = (1, 0)
    assert checks.faces(fr, z, plan, room()) == {}, "Let's Go's own facing sees something: kept"


def test_a_trainer_does_not_face_a_cut_tree_laid_beside_the_one_firered_has():
    """Route 12's camper faced the trees laid to shut a way FireRed shuts with one."""
    z = zone([])
    fr = place(npcs=[dict(npc(1, (2, 3), trainer=True), movement="MOVEMENT_TYPE_FACE_DOWN", trainer_sight="1")])
    plan = made({"npc:1": (2, 3)})
    assert checks.faces(fr, z, plan, room()) == {}
    plan.trees.append((2, 4))
    assert checks.faces(fr, z, plan, room())["npc:1"] != "south"


def test_where_one_only_lands_need_not_be_walked_to():
    fr = place(warps=[{"at": [6, 1], "map": "made_above"}], tiles=["a" * 8] * 8, behaviors=[0] * 64)
    two = {c for c in room() if c[0] != 3}
    assert run(fr, zone([], walked=two), made({"warp:6,1": (6, 1)}), fr_walked=two) == []


def test_a_part_reached_by_the_zones_own_pad_is_reached():
    """Saffron gym: Let's Go's pads are doors of the zone to itself."""
    fr = place(npcs=[npc(1, (6, 1))])
    two = {c for c in room() if c[0] != 3}
    pad = spot("z:door:0", "warp", (1, 1), cells=[(1, 1)], to="made001", arrive=(5, 5))
    assert run(fr, zone([pad], walked=two), made({"npc:1": (6, 1)})) == []
    assert run(fr, zone([], walked=two), made({"npc:1": (6, 1)})) == ["npc:1 at (6, 1) cannot be reached from the entrance"]


def test_an_arrow_run_is_ridden_and_a_cell_it_slides_past_is_not_reached():
    corridor = {(x, 0) for x in range(8)}
    z = zone([spot("26:0", "mover", (1, 0), way=3, type=0), spot("26:1", "mover", (5, 0), way=3, type=0)], walked=corridor)
    z["ledges"] = zone_form.movers(z["spots"])
    fr = place(npcs=[npc(1, (7, 0))])
    fr_walked = corridor
    assert checks.check(fr, z, made({"npc:1": (7, 0)}), fr_walked, (0, 0), (0, 0)) == []
    assert checks.check(fr, z, made({"npc:1": (3, 0)}), fr_walked, (0, 0), (0, 0)) == ["npc:1 at (3, 0) cannot be reached from the entrance"]


def test_a_current_is_ridden_over_water():
    z = zone([spot("26:0", "mover", (1, 0), way=3, type=1), spot("26:1", "mover", (2, 0), way=3, type=1)], walked={(0, 0), (4, 0)}, water={(1, 0), (2, 0), (3, 0)})
    z["ledges"] = zone_form.movers(z["spots"])
    fr = place(npcs=[npc(1, (4, 0))])
    assert checks.check(fr, z, made({"npc:1": (4, 0)}), {(x, 0) for x in range(5)}, (0, 0), (0, 0)) == []


def test_a_part_walked_to_only_through_another_floor_is_reached():
    """Seafoam B2F: Let's Go splits what FireRed keeps whole; up one ladder and down another is how one gets there."""
    two = {c for c in room() if c[0] != 3}
    fr = place(npcs=[npc(1, (6, 1))])
    assert run(fr, zone([], walked=two), made({"npc:1": (6, 1)}), fr_walked=room()) != []
    assert checks.check(fr, zone([], walked=two), made({"npc:1": (6, 1)}), room(), (0, 7), (0, 7), beyond={c for c in two if c[0] > 3}) == []


def test_an_arrow_floors_five_numbers():
    """D-1536, seen in Let's Go's own picture of Viridian's gym: 0 north, 1 south, 2 west, 3 east, 4 stop."""
    spots = [{"kind": "mover", "cell": [way, 0], "way": way, "type": 0} for way in range(5)]
    assert {c[0]: m[0] for c, m in zone_form.movers(spots).movers.items()} == {0: (0, -1), 1: (0, 1), 2: (-1, 0), 3: (1, 0), 4: None}


def test_a_currents_numbers_are_read_as_the_arrows_not_confirmed_by_that_picture():
    spots = [{"kind": "mover", "cell": [way, 0], "way": way, "type": 1} for way in range(5)]
    assert {c[0]: m[0] for c, m in zone_form.movers(spots).movers.items()} == {0: (0, -1), 1: (0, 1), 2: (-1, 0), 3: (1, 0), 4: None}


def test_a_way_in_from_any_side_reaches_what_a_ledge_cuts_off_from_the_first():
    """Route 15: one ledge runs the whole width; the ground above is come to by the other end's join, then one jumps down."""
    walked = {(x, y) for x in range(8) for y in range(8) if y != 3}
    ledges = {(x, 3): (0, 1) for x in range(8)}  # jumped southwards only
    fr = place(npcs=[npc(1, (6, 1))])
    z = dict(zone([], walked=walked), ledges=ledges, width=8, height=8, joins=[])
    assert checks.check(fr, z, made({"npc:1": (6, 1)}), room(), (0, 7), (0, 7)) == ["npc:1 at (6, 1) cannot be reached from the entrance"]
    z["joins"] = [{"to": "made_next", "side": "east", "offset": [8, 0]}]
    assert checks.check(fr, z, made({"npc:1": (6, 1)}), room(), (0, 7), (0, 7)) == []


def test_a_way_in_by_a_door_of_the_zone_reaches_its_part_too():
    two = {c for c in room() if c[0] != 3}
    fr = place(npcs=[npc(1, (6, 1))])
    door = spot("z:door:0", "warp", (6, 7), cells=[(6, 7)], to="made_house", arrive=(1, 1))
    assert checks.check(fr, zone([door], walked=two), made({"npc:1": (6, 1)}), room(), (0, 7), (0, 7)) == []


def test_an_actor_nobody_talks_to_needs_no_way_up():
    """Trainer Tower's attendant, Ho-Oh on the summit: no script of its own, moved only by the place's scenes."""
    two = {c for c in room() if c[0] != 3}
    fr = place(npcs=[dict(npc(1, (6, 1)), script="0x0")])
    assert run(fr, zone([], walked=two), made({"npc:1": (6, 1)}), fr_walked=two) == []


def test_a_line_that_shut_a_way_to_the_next_map_must_shut_the_join():
    fr = place(coords=[{"at": [3, 3], "type": "trigger"}], connections=[{"direction": "right", "offset": 0, "map": "made_next"}])
    fr_walked = {c for c in room() if c[0] != 3 or c[1] == 3}
    z = zone([], walked=fr_walked, width=8, height=8, joins=[{"to": "made002", "side": "east", "offset": [8, 0]}])
    assert checks.check(fr, z, made({"trigger:3,3": (0, 0)}), fr_walked, (0, 7), (0, 7)) == ["trigger:3,3 does not shut the way to the east join"]
    assert checks.check(fr, z, made({"trigger:3,3": (3, 3)}), fr_walked, (0, 7), (0, 7)) == []


def test_a_person_standing_at_a_lines_end_closes_it():
    """Pewter's guide stands in the fourth cell of the way east; the trigger cells are the other three."""
    fr = place(npcs=[npc(1, (6, 1)), npc(2, (3, 0))], coords=[{"at": [3, y], "type": "trigger"} for y in (1, 2)])
    fr_walked = {c for c in room() if c[0] != 3 or c[1] in (0, 1, 2)}
    z = zone([], walked=fr_walked)
    plan = made({"npc:1": (6, 1), "npc:2": (0, 0), "trigger:3,1": (0, 1), "trigger:3,2": (0, 2)})
    assert checks.check(fr, z, plan, fr_walked, (0, 7), (0, 7)) == ["trigger:3,1 does not shut the way to npc:1"]


def test_a_line_must_shut_from_every_way_in_on_the_near_side():
    """Pewter again: parting the entrance from the east join is nothing if the south join still walks there."""
    fr_walked = {c for c in room() if c[0] != 5 or c[1] == 1}
    fr = place(coords=[{"at": [5, 1], "type": "trigger"}], connections=[{"direction": "right", "offset": 0, "map": "made_next"}, {"direction": "down", "offset": 0, "map": "made_south"}])
    z = zone([], walked=room() - {(7, 0), (7, 1)}, width=8, height=8, joins=[{"to": "a", "side": "east", "offset": [8, 0]}, {"to": "b", "side": "south", "offset": [0, 8]}])
    box = [(x, 2) for x in range(8)]  # parts the north from the south, so it parts (0, 0) from the south join's part only
    laid = [{"events": ["trigger:5,1"], "cells": box}]
    got = checks.check(fr, z, made({"trigger:5,1": (0, 2)}), fr_walked, (0, 0), (0, 0), triggers=laid)
    assert got == ["trigger:5,1 does not shut the way to the east join"]


def test_a_person_who_stands_at_the_zones_line_too_closes_it_there():
    """The Rocket Warehouse: the ADMIN beside the switch's line stands there on the zone as well."""
    fr = place(npcs=[npc(1, (6, 1)), npc(2, (3, 0))], coords=[{"at": [3, y], "type": "trigger"} for y in (1, 2)])
    fr_walked = {c for c in room() if c[0] != 3 or c[1] in (0, 1, 2)}
    plan = made({"npc:1": (6, 1), "npc:2": (3, 0), "trigger:3,1": (3, 1), "trigger:3,2": (3, 2)})
    assert checks.check(fr, zone([], walked=fr_walked), plan, fr_walked, (0, 7), (0, 7)) == []


def test_a_way_firered_walks_to_may_not_lie_on_water_and_one_it_surfs_to_may():
    width = 8
    dry, wet = [0] * (width * width), [0] * (width * width)
    wet[2 * width + 2] = 2
    plan = made({"warp:2,2": (5, 5)})
    water = dict(zone([]), water={(5, 5)})
    water["walked"] = water["walked"] - {(5, 5)}
    warps = [{"at": [2, 2], "map": "made_x"}]
    fault = "warp:2,2 is walked to in FireRed and its way here is on water"
    assert run(dict(place(), warps=warps, terrains=dry, tiles=["a" * width] * width), water, plan) == [fault]
    assert run(dict(place(), warps=warps, terrains=wet, tiles=["a" * width] * width), water, plan) == []


def test_a_trainer_sees_as_many_walked_cells_as_in_firered_or_is_turned_to_a_run():
    """Silph's and Mt. Moon's trainers looked one cell into a wall and never challenged."""
    walked = room() - {(2, 5)}  # south: one cell, then a wall
    z = zone([spot("s", "trainer", (2, 3), facing=(0, 1))], walked=walked)
    fr = place(npcs=[dict(npc(1, (2, 3), trainer=True), movement="MOVEMENT_TYPE_FACE_DOWN", trainer_sight="3")])
    got = checks.faces(fr, z, made({"npc:1": (2, 3)}, spot_of={"npc:1": "s"}), room())
    assert got and got["npc:1"] != "south", "FireRed's sees three cells: one is not enough"


def test_a_trainer_whose_every_side_is_a_wall_in_firered_still_faces_a_walked_cell():
    walked = room() - {(2, 4)}
    z = zone([], walked=walked)
    fr = place(npcs=[dict(npc(1, (2, 3), trainer=True), movement="MOVEMENT_TYPE_FACE_DOWN", trainer_sight="3")])
    assert checks.faces(fr, z, made({"npc:1": (2, 3)}), room() - {(2, 4)})["npc:1"] != "south"


def test_a_way_that_leaned_on_a_ledge_of_firered_s_is_told():
    walked = {c for c in room() if c[1] != 3}
    faults = checks.check(place(npcs=[npc(1, (5, 6))]), zone([], walked=walked), made({"npc:1": (5, 6)}), walked, (0, 0), (0, 0),
                          {(4, 3): (0, 1)})
    assert faults == ["npc:1 at (5, 6) cannot be reached from the entrance"]


def test_a_drop_that_leads_to_no_way_out_is_told():
    door = spot("w1", "warp", (0, 0))
    shut = zone([door], walked={c for c in room() if c[1] != 3}, ledges={(4, 3): (0, 1)})
    assert checks.stranded(shut, shut["walked"]) == ["the drop at (4, 3) leads to no way out"]
    round_it = zone([door], walked=wall(7), ledges={(4, 3): (0, 1)})
    assert checks.stranded(round_it, round_it["walked"]) == []
    below = zone([door, spot("w2", "warp", (0, 7))], walked=shut["walked"], ledges={(4, 3): (0, 1)})
    assert checks.stranded(below, below["walked"]) == []
