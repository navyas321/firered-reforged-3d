import boulders

ROOM = {(x, y) for x in range(6) for y in range(5)}


def test_a_boulder_is_pushed_where_the_player_gets_behind_it():
    assert (4, 2) in boulders.pushes(ROOM, (2, 2), [(0, 2)])
    corridor = {(x, 0) for x in range(6)}
    assert boulders.pushes(corridor, (2, 0), [(0, 0)]) == {(2, 0), (3, 0), (4, 0), (5, 0)}
    assert (0, 0) not in boulders.pushes(corridor, (2, 0), [(0, 0)])


def test_a_switch_opens_the_way_to_the_next():
    ground = {(x, 0) for x in range(5)} | {(x, 2) for x in range(5)} | {(0, 1)}
    goals = {"a": (4, 0), "b": (4, 2)}
    assert set(boulders.solve(ground - {(0, 1)}, [(2, 0), (2, 2)], goals, [(0, 0)])) == {"a"}
    assert set(boulders.solve(ground - {(0, 1)}, [(2, 0), (2, 2)], goals, [(0, 0)], {"a": [(0, 1)]})) == {"a", "b"}


def test_a_hole_no_boulder_reaches_is_set_where_one_does():
    ground = {(x, 0) for x in range(6)} | {(2, 1)}
    cells, bad = boulders.place_goals(ground, [(2, 0)], {"hole": (0, 0)}, {"hole"}, {"hole": (1, 0)}, [(1, 0)])
    assert cells == {"hole": (3, 0)} and not bad
    assert boulders.place_goals(ground, [(5, 0)], {"hole": None}, {"hole"}, {"hole": (1, 0)}, [(1, 0)]) == ({}, ["hole"])


def test_a_place_s_hole_is_made_on_the_plan_as_an_act():
    """Seafoam: the plan had no hole at all, so no boulder could fall."""
    fr = {"tiles": [[0] * 6, [0] * 6], "cells": [0] * 6 + [0x400] * 6, "behaviors": [0, 0, 0, 0, 0, boulders.HOLE] + [0] * 6,
          "npcs": [{"local_id": 1, "at": [2, 0], "graphics": "OBJ_EVENT_GFX_PUSHABLE_BOULDER"}], "warps": [{"at": [0, 0]}], "coords": []}
    cells = {"npc:1": [2, 0], "warp:0,0": [0, 0]}
    goals, got, bad, acts = boulders.lay(fr, {(x, 0) for x in range(6)}, cells, [], None)
    assert not bad and acts == [{"cell": list(got["hole:5,0"]), "behavior": boulders.HOLE}]


def test_a_boulder_no_push_moves_stands_on_the_nearest_cell_where_one_does():
    """Victory Road: the floor beside it is shut in Let's Go's room, so the boulder FireRed lets one push cannot be."""
    room = {(x, y) for x in range(1, 6) for y in range(1, 5)} | {(1, 5), (1, 6)}
    assert boulders.pushes(room, (1, 6), [(3, 3)]) == {(1, 6)}
    up = {(0, -1)}
    got = boulders.unstick(room, [(1, 6)], [up], [(3, 3)])[0]
    assert up <= boulders.ways(room, got, [(3, 3)]) and abs(got[0] - 1) + abs(got[1] - 6) == 3, "the nearest cell FireRed's push works from"
    assert boulders.unstick(room, [(3, 2)], [up], [(3, 3)]) == {}, "one that can be pushed stays"


def test_the_fewest_shut_cells_are_opened_for_a_push_way():
    """Victory Road 1F: one shut cell between two walked ones kept every boulder off the switch."""
    floor = {(x, 0) for x in range(6)} - {(3, 0)}
    assert boulders.opening(floor, {(3, 0), (2, 1)}, (1, 0), (4, 0), [(0, 0)]) == [(3, 0)]
    assert boulders.opening(floor, {(2, 1)}, (1, 0), (4, 0), [(0, 0)]) is None
    assert boulders.opening(floor | {(3, 0)}, set(), (1, 0), (4, 0), [(0, 0)]) == []
    corner = {(0, 1), (1, 1), (2, 1)}  # pushed north: the pusher's own cell under the boulder is shut
    assert boulders.opening(corner, {(1, 2), (2, 2), (2, 0)}, (2, 1), (2, 0), [(0, 1)]) == [(1, 2), (2, 0), (2, 2)]


def test_one_who_stands_on_the_floor_is_no_floor_and_the_way_round_him_is_opened():
    """The path check passed Victory Road with its trainers walked through."""
    fr = {"tiles": [[0] * 6] * 3, "cells": [0] * 18, "behaviors": [0, 0, 0, 0, 0, boulders.HOLE] + [0] * 12,
          "npcs": [{"local_id": 1, "at": [3, 0], "graphics": "OBJ_EVENT_GFX_PUSHABLE_BOULDER"},
                   {"local_id": 2, "at": [1, 2], "graphics": "OBJ_EVENT_GFX_COOLTRAINER_M", "flag": "0"}], "warps": [{"at": [0, 0]}], "coords": []}
    ground = {(x, 0) for x in range(6)}
    cells = {"npc:1": [3, 0], "npc:2": [1, 0], "warp:0,0": [0, 0]}
    opened = []
    goals, got, bad, acts = boulders.lay(fr, ground, cells, [], None, {(x, 1) for x in range(6)}, opened)
    assert not bad and opened and set(opened) <= {(x, 1) for x in range(6)} and got["hole:5,0"] == (5, 0)


def test_where_walls_alone_do_not_do_it_the_blank_beside_the_floor_is_walked_too():
    """Victory Road 2F: the cells beside the switch are no part of Let's Go's room."""
    fr = {"tiles": [[0] * 6] * 2, "cells": [0] * 12, "behaviors": [0, 0, 0, 0, 0, boulders.HOLE] + [0] * 6,
          "npcs": [{"local_id": 1, "at": [2, 0], "graphics": "OBJ_EVENT_GFX_PUSHABLE_BOULDER"}], "warps": [{"at": [0, 0]}], "coords": []}
    opened = []
    goals, got, bad, acts = boulders.lay(fr, {(0, 0), (1, 0), (2, 0), (3, 0), (5, 0)}, {"npc:1": [2, 0], "warp:0,0": [0, 0]}, [], None, set(), opened, {(4, 0)})
    assert not bad and opened == [(4, 0)] and got["hole:5,0"] == (5, 0)


def test_a_hole_only_a_boulder_with_no_flag_reaches_is_a_fault():
    """D-1727 step 8: Seafoam B3F's boulder 5 stands above a hole and drops nothing for the story."""
    fr = {"tiles": [[0] * 6, [0] * 6], "cells": [0] * 6 + [0x400] * 6, "behaviors": [0, 0, 0, 0, 0, boulders.HOLE] + [0] * 6,
          "npcs": [{"local_id": 1, "at": [2, 0], "graphics": "OBJ_EVENT_GFX_PUSHABLE_BOULDER", "flag": "FLAG_A"}], "warps": [{"at": [0, 0]}], "coords": []}
    two = dict(fr, npcs=fr["npcs"] + [{"local_id": 2, "at": [4, 1], "graphics": "OBJ_EVENT_GFX_PUSHABLE_BOULDER", "flag": "0"}])
    # the flagged one has no cell on the plan; the one with no flag stands by the hole
    ground = {(x, 0) for x in range(6)} | {(0, 1), (4, 1)}
    cells = {"npc:2": [3, 0], "warp:0,0": [0, 0]}
    _, got, bad, _ = boulders.lay(two, ground, cells, [], None)
    assert any(n.startswith("hole") for n in bad), (got, bad)


def test_a_hole_its_own_boulder_reaches_opens_no_wall():
    """Seafoam B1F: both holes were reached on Let's Go's floor, and four cells of its ledge were cut so that the other boulder could too."""
    ground = {(x, 0) for x in (0, 1, 2, 3, 6, 7, 8, 9)}
    opened = []
    cells, bad = boulders.place_goals(ground, [(1, 0), (8, 0)], {"a": None, "b": None}, {"a", "b"}, {"a": (2, 0), "b": (7, 0)}, [(0, 0), (9, 0)],
                                      opened=opened, blank={(4, 0), (5, 0)})
    assert (cells, bad, opened) == ({"a": (2, 0), "b": (7, 0)}, [], [])


def test_the_plan_s_switch_goes_onto_let_s_go_s_plate_one_cell_off():
    """Victory Road 2F: our switch lay a cell north of the steel plate, and the boulder on the plate opened nothing."""
    ground = {(x, y) for x in range(7) for y in range(5)}
    stones, starts = [(2, 2)], [(0, 2)]
    assert boulders.onto_plates(ground, stones, {"trigger:1,1": (4, 1)}, {(4, 2)}, starts) == {"trigger:1,1": (4, 2)}
    assert boulders.onto_plates(ground, stones, {"trigger:1,1": (4, 0)}, {(4, 2)}, starts) == {"trigger:1,1": (4, 0)}      # two cells off
    assert boulders.onto_plates(ground, stones, {"hole:1,1": (4, 1)}, {(4, 2)}, starts) == {"hole:1,1": (4, 1)}
    corridor = {(x, 1) for x in range(7)} | {(4, 0)}
    assert boulders.onto_plates(corridor, [(2, 1)], {"trigger:1,1": (5, 1)}, {(4, 0)}, [(0, 1)]) == {"trigger:1,1": (5, 1)}      # no push reaches it
