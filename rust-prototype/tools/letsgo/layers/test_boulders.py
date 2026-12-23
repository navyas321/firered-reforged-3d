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
