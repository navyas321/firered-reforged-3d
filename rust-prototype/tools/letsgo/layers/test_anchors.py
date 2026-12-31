import things
"""The anchors on made-up places: a FireRed place in world.json's shape and a zone of spots. No game data."""
import json
import os
import sys

import pytest

import anchors
import walks

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import game_data  # noqa: E402


def npc(local_id, at, trainer=False, graphics="OBJ_EVENT_GFX_BOY"):
    return {"local_id": local_id, "at": list(at), "graphics": graphics, "trainer_type": "TRAINER_TYPE_NORMAL" if trainer else "TRAINER_TYPE_NONE", "script": "S%d" % local_id}


def place(**more):
    base = {"id": "made_route", "npcs": [], "signs": [], "hidden_items": [], "coords": [], "warps": []}
    base.update(more)
    return base


def room(width=8, height=8):
    return {(x, y) for x in range(width) for y in range(height)}


def zone(spots, walked=None, **more):
    base = {"id": "made001", "walked": walked if walked is not None else room(), "spots": spots}
    base.update(more)
    return base


def spot(sid, kind, at, **more):
    base = {"id": sid, "kind": kind, "cell": list(at)}
    base.update(more)
    return base


def test_the_events_of_a_place_by_kind():
    fr = place(
        npcs=[npc(1, (1, 1)), npc(2, (2, 1), trainer=True), npc(3, (3, 1), graphics="OBJ_EVENT_GFX_ITEM_BALL"), npc(4, (4, 1), graphics="OBJ_EVENT_GFX_CUT_TREE"),
              npc(5, (5, 1), graphics="OBJ_EVENT_GFX_PUSHABLE_BOULDER")],
        signs=[{"at": [1, 2]}], hidden_items=[{"at": [2, 2]}], coords=[{"at": [3, 2], "type": "trigger"}, {"at": [3, 2], "type": "trigger"}], warps=[{"at": [4, 2], "map": "made_house"}])
    got = [(e["id"], e["kind"]) for e in anchors.events(fr)]
    assert got == [("npc:1", "person"), ("npc:2", "trainer"), ("npc:3", "item"), ("npc:4", "cut_tree"), ("npc:5", "boulder"), ("sign:1,2", "sign"), ("hidden:2,2", "item"),
                   ("trigger:3,2", "trigger"), ("warp:4,2", "warp")]


def test_trainers_take_the_trainer_spots_in_the_order_met_walking_from_the_entrance():
    # The entrance is at the south (the bottom row): the FireRed trainer met first is the southern one, whatever its number.
    fr = place(npcs=[npc(1, (3, 1), trainer=True), npc(2, (3, 6), trainer=True)])
    z = zone([spot("15:0", "trainer", (2, 0)), spot("15:1", "trainer", (2, 5))])
    made = anchors.anchor(fr, z, fr_entrance=(3, 7), zone_entrance=(2, 7), fr_walked=room())
    assert made.cells == {"npc:2": (2, 5), "npc:1": (2, 0)}
    assert made.spot_of == {"npc:2": "15:1", "npc:1": "15:0"}
    assert made.unplaced == []


def test_a_door_takes_the_door_to_the_same_place_and_a_wide_mat_is_one_door():
    fr = place(warps=[{"at": [3, 7], "map": "made_town"}, {"at": [4, 7], "map": "made_town"}, {"at": [6, 0], "map": "made_upstairs"}])
    z = zone([spot("4:0", "warp", (1, 0), to="made002"), spot("4:1", "warp", (5, 7), to="made003")])
    made = anchors.anchor(fr, z, fr_entrance=(3, 7), zone_entrance=(5, 7), fr_walked=room(), alias={"made_town": "made003", "made_upstairs": "made002"})
    assert made.cells == {"warp:3,7": (5, 7), "warp:4,7": (5, 7), "warp:6,0": (1, 0)}


def test_what_has_no_spot_of_its_kind_stands_by_the_same_landmark():
    fr = place(npcs=[npc(1, (2, 2)), npc(2, (3, 2))])
    z = zone([spot("1:0", "person", (5, 5))])
    made = anchors.anchor(fr, z, fr_entrance=(2, 7), zone_entrance=(5, 7), fr_walked=room())
    assert made.cells["npc:1"] == (5, 5)
    assert made.cells["npc:2"] == (6, 5), "one east of the person it stood one east of"
    assert "npc:2" not in made.spot_of and made.unplaced == []


def test_a_hand_row_goes_before_the_rule_and_its_spot_is_taken():
    fr = place(npcs=[npc(1, (2, 6)), npc(2, (2, 1))])
    z = zone([spot("1:0", "person", (5, 6)), spot("1:1", "person", (5, 1))])
    made = anchors.anchor(fr, z, fr_entrance=(2, 7), zone_entrance=(5, 7), fr_walked=room(), rows=[{"event": "npc:1", "spot": "1:1"}])
    assert made.cells == {"npc:1": (5, 1), "npc:2": (5, 6)}
    made = anchors.anchor(fr, z, fr_entrance=(2, 7), zone_entrance=(5, 7), fr_walked=room(), rows=[{"event": "npc:1", "cell": [0, 0]}])
    assert made.cells == {"npc:1": (0, 0), "npc:2": (5, 6)}


def test_with_no_landmark_an_event_is_left_for_a_hand_row():
    fr = place(npcs=[npc(1, (2, 2))])
    made = anchors.anchor(fr, zone([]), fr_entrance=(2, 7), zone_entrance=(5, 7), fr_walked=room())
    assert made.cells == {} and made.unplaced == ["npc:1"]


def test_a_ledge_is_walked_one_way():
    walked = {(0, 0), (0, 2), (0, 3)}
    ledges = {(0, 1): (0, 1)}
    assert anchors.distances(walked, (0, 0), ledges)[(0, 3)] == 2
    assert (0, 0) not in anchors.distances(walked, (0, 3), ledges)


def test_a_row_may_lay_an_event_beside_another_wherever_that_one_stands():
    """A thing on a table (the lab's three balls): no spot, not walked; a row says how it stands to the person beside it."""
    fr = place(npcs=[npc(1, (3, 3)), npc(2, (5, 1), graphics="OBJ_EVENT_GFX_ITEM_BALL"), npc(3, (6, 1), graphics="OBJ_EVENT_GFX_ITEM_BALL")])
    z = zone([spot("1:0", "person", (2, 5))])
    rows = [{"event": "npc:2", "by": "npc:1", "offset": [2, -2]}, {"event": "npc:3", "by": "npc:1", "offset": [3, -2]}, {"walk": "Made_Movement", "actor": 1, "start": [1, 1]}]
    made = anchors.anchor(fr, z, fr_entrance=(3, 7), zone_entrance=(2, 7), fr_walked=room(), rows=rows)
    assert made.cells == {"npc:1": (2, 5), "npc:2": (4, 3), "npc:3": (5, 3)}


def test_a_mat_cell_cornering_the_mat_is_of_the_same_door():
    """Wave 0's real home: the mat's third cell touches it only at a corner, and was left with no cell."""
    fr = place(warps=[{"at": [4, 6], "map": "made_town"}, {"at": [5, 6], "map": "made_town"}, {"at": [3, 7], "map": "made_town"}])
    z = zone([spot("d", "warp", (2, 7), to="made002")])
    made = anchors.anchor(fr, z, fr_entrance=(4, 6), zone_entrance=(2, 7), fr_walked=room(), alias={"made_town": "made002"})
    assert made.cells == {"warp:4,6": (2, 7), "warp:5,6": (2, 7), "warp:3,7": (2, 7)} and made.unplaced == []


def test_two_spots_on_one_cell_take_one_thing():
    """Wave 2's real towns: two of Let's Go's people stand on one cell (two times of the game)."""
    fr = place(npcs=[npc(1, (1, 1)), npc(2, (3, 3))])
    z = zone([spot("a", "person", (2, 2)), spot("b", "person", (2, 2))])
    got = anchors.anchor(fr, z, (0, 7), (0, 7), room())
    assert len({got.cells["npc:1"], got.cells["npc:2"]}) == 2


def test_several_doors_to_one_neighbour_are_paired_by_where_they_stand():
    """Wave 2's real Mt. Moon B2F: three ladders to the floor above; walking order swapped two of them."""
    ups = [{"at": [2, 1], "map": "made_up"}, {"at": [9, 1], "map": "made_up"}, {"at": [5, 9], "map": "made_up"}]
    fr = place(warps=ups)
    spots = [spot(n, "warp", (u["at"][0] + 5, u["at"][1] + 8), to="up") for n, u in zip("abc", ups)]
    walked = {(x + 5, y + 8) for x, y in room(12, 12)}
    for order in (spots, spots[::-1]):
        got = anchors.anchor(fr, zone(order, walked=walked), (11, 9), (13, 18), room(12, 12), alias={"made_up": "up"})
        assert got.spot_of == {"warp:2,1": "a", "warp:9,1": "b", "warp:5,9": "c"}


def test_a_way_firered_shuts_on_one_side_of_a_cell_is_not_walked_through():
    """Behaviours 48-55: a one-way wall on a cell's edge (Mt. Moon B2F's floor is three pieces by them)."""
    ledges = anchors.Ledges()
    ledges.walls = {((x, 3), (0, -1)) for x in range(8)}
    far = anchors.distances(room(), (2, 7), ledges)
    assert (2, 3) in far and (2, 2) not in far, "north of row 3 is shut"
    assert (7, 3) in anchors.distances(room(), (7, 7), ledges) and (7, 2) not in anchors.distances(room(), (7, 7), ledges)
    assert (2, 3) not in anchors.distances(room(), (2, 0), ledges), "and shut from the other side"


def test_one_comes_in_by_the_door_that_stands_where_firereds_did():
    """Mt. Moon B2F again: the entrance was taken as the first door to the floor above, not the one come in by."""
    ups = [{"at": [2, 1], "map": "made_up"}, {"at": [9, 1], "map": "made_up"}]
    z = zone([spot("a", "warp", (14, 9), to="up"), spot("b", "warp", (7, 9), to="up")])
    fr = place(warps=ups)
    assert anchors.door_of(fr, z, (2, 1), "made_up", {"made_up": ["up"]}) == (7, 9)
    assert anchors.door_of(fr, z, (9, 1), "made_up", {"made_up": ["up"]}) == (14, 9)
    assert anchors.door_of(fr, z, (5, 5), "made_up", {"made_up": ["up"]}) is None


def test_a_spot_nobody_can_stand_beside_is_never_taken():
    """Wave 3's real Cerulean Cave: Let's Go keeps rows off the floor; FireRed's people were laid there and unreachable."""
    fr = place(npcs=[npc(1, (1, 1))])
    z = zone([spot("off", "person", (20, 20))])
    got = anchors.anchor(fr, z, (0, 7), (0, 7), room())
    assert got.spot_of == {} and got.cells.get("npc:1") != (20, 20)


def test_upstairs_of_a_center_is_no_way_and_a_warp_on_a_plain_tile_is_only_arrived_at():
    """The owner left the 19 upper floors out; FireRed takes a player only from a warp tile (lib.rs warp_tile)."""
    tiles, behaviors = ["a" * 8] * 8, [0] * 64
    behaviors[8 * 1 + 1] = 0x62
    fr = place(tiles=tiles, behaviors=behaviors, warps=[{"at": [1, 1], "map": "made_up"}, {"at": [1, 2], "map": "made_up"},
                                                        {"at": [6, 6], "map": "made_up"}, {"at": [3, 3], "map": "made_center_2f"}])
    got = {e["id"]: e.get("arrival", False) for e in anchors.events(fr)}
    assert got == {"warp:1,1": False, "warp:1,2": False, "warp:6,6": True}, "the mat's second cell is the door's; the far plain one is arrived at"
    laid = anchors.anchor(dict(fr, npcs=[npc(1, (5, 6))]), zone([spot("p", "person", (5, 6))]), (0, 7), (0, 7), room())
    assert laid.cells["warp:6,6"] != laid.cells["npc:1"] and "warp:6,6" not in laid.unplaced


def _moved(walked, movers):
    ledges = anchors.Ledges()
    ledges.movers = movers
    return anchors.distances(walked, (0, 0), ledges)


def test_an_arrow_tile_carries_one_to_the_stop_tile_over_plain_floor():
    corridor = {(x, 0) for x in range(6)} | {(2, 1)}
    movers = {(1, 0): ((1, 0), "arrow"), (3, 0): ((1, 0), "arrow"), (4, 0): (None, "arrow")}
    far = _moved(corridor, movers)
    assert far[(4, 0)] == 1 and (5, 0) in far, "one step on the arrow carries to the stop tile, and one walks on from it"
    assert (2, 1) not in far, "a cell slid over is not stood on; from the far side the next arrow carries one back"
    assert (2, 1) in _moved(corridor, {}), "with no arrow it is walked"


def test_an_arrow_run_ends_at_a_wall_and_a_second_arrow_turns_it():
    floor = {(x, y) for x in range(4) for y in range(4)}
    movers = {(1, 0): ((1, 0), "arrow"), (3, 0): ((0, 1), "arrow")}
    far = _moved(floor - {(0, 1), (0, 2), (0, 3)}, movers)
    assert far[(3, 3)] == 1, "east to the second arrow, then south to the wall, in one step"


def test_a_current_carries_along_its_own_cells_and_lets_go_after_them():
    sea = {(x, 0) for x in range(6)} | {(4, 1)}
    movers = {(x, 0): ((1, 0), "current") for x in (1, 2, 3)}
    far = _moved(sea, movers)
    assert (4, 0) in far and (4, 1) in far and (5, 0) in far, "let go on the first cell past the current"
    assert (2, 0) not in far
    back = anchors.distances(sea, (5, 0), _ledges(movers))
    assert (0, 0) not in back, "one does not go back against a current"


def _ledges(movers):
    out = anchors.Ledges()
    out.movers = movers
    return out


def test_a_thing_placed_by_its_offset_stays_on_the_side_firered_reaches_it_from():
    """Rocket Hideout B1F: two parts of one floor, each with its own stairs; the elevator's side is not the other stairs' side."""
    two = {c for c in room(10, 4) if c[0] != 5}
    fr = place(npcs=[npc(1, (6, 1))], warps=[{"at": [9, 0], "map": "made_up"}, {"at": [0, 0], "map": "made_down"}])
    z = zone([spot("d0", "warp", (6, 3), to="up"), spot("d1", "warp", (4, 3), to="down")], walked=two)
    made = anchors.anchor(fr, z, (9, 0), (6, 3), {c for c in room(10, 4) if c[0] != 5}, alias={"made_up": "up", "made_down": "down"})
    assert made.cells["npc:1"][0] > 5, made.cells


def test_a_hidden_item_s_spot_is_no_landmark_for_what_stands_beside_it():
    """Route 12: the hidden item at FireRed's foot of the route took a spot far up it, and the Cut tree beside it went there with it."""
    fr = place(npcs=[npc(1, (2, 1)), npc(2, (5, 6), graphics="OBJ_EVENT_GFX_CUT_TREE")], hidden_items=[{"at": [5, 7]}])
    z = zone([spot("1:0", "person", (2, 1)), spot("1:1", "item", (6, 0))])
    made = anchors.anchor(fr, z, fr_entrance=(2, 7), zone_entrance=(2, 7), fr_walked=room())
    assert made.cells["hidden:5,7"] == (6, 0)
    assert made.cells["npc:2"] == (5, 6), "three east and five south of the person, not one above the hidden item's spot"


def test_ice_carries_one_the_way_one_stepped_and_puts_one_down_past_it():
    pond = {(x, y) for x in range(6) for y in range(2)}
    movers = {(x, 0): (None, "ice") for x in (1, 2, 3)}
    far = _moved(pond - {(x, 1) for x in (1, 2, 3, 5)} | {(2, 1)}, movers)
    assert far[(4, 0)] == 1 and (2, 0) not in far, "one step on the ice slides to the floor past it, not stopping half way"
    far = anchors.distances({(x, 0) for x in range(3)}, (0, 0), _ledges(movers))
    assert (2, 0) in far and far[(2, 0)] == 1, "a wall ends the slide"


def test_a_thing_firered_has_on_a_table_goes_on_the_rooms_table():
    """The town map in the rival's home: FireRed has it on the table, Let's Go's spot for it is a floor cell beside one."""
    cells = ["#########", "#.......#", "#.......#", "#...##..#", "#...##..#", "#.......#", "#########"]
    here = place(npcs=[npc(1, (3, 3), graphics="OBJ_EVENT_GFX_TOWN_MAP"), npc(2, (2, 2)), npc(3, (5, 2), graphics="OBJ_EVENT_GFX_ITEM_BALL")])
    at = {"npc:1": (2, 3), "npc:2": (6, 2), "npc:3": (6, 5)}
    fr_walked = room(9, 7) - {(3, 3), (4, 3), (3, 4), (4, 4)}  # npc 1 on its table, the ball on the floor
    assert anchors.on_furniture(here, at, fr_walked, cells, kept=()) == {"npc:1": (4, 3)}
    assert anchors.on_furniture(here, at, fr_walked, cells, kept=("npc:1",)) == {}, "a row's cell stands"
    walls_only = ["#########", "#.......#", "#.......#", "#.......#", "#.......#", "#.......#", "#########"]
    assert anchors.on_furniture(here, at, fr_walked, walls_only, kept=()) == {}, "no table, no move: a wall is no table"


def test_one_firered_puts_behind_a_counter_stands_behind_lets_gos_counter():
    """Fifteen marts' clerks stood on the open floor in front of their own counters."""
    behaviors = [0] * 64
    behaviors[3 * 8 + 3] = anchors.COUNTER
    fr = place(npcs=[npc(1, (2, 3), graphics="OBJ_EVENT_GFX_CLERK")], tiles=[[0] * 8] * 8, behaviors=behaviors)
    grid = ["########", "#......#", "#......#", "#.#....#", "#......#", "#......#", "#......#", "########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    furniture = [{"name": "made/counter_set/counter_01", "cells": [[2, 3]]}]
    cells = {"npc:1": (6, 6)}
    assert anchors.across_counters(fr, cells, [{"id": "p", "kind": "person", "cell": (1, 3)}], walked, grid, furniture) == {"npc:1": "east"}
    assert cells["npc:1"] == (1, 3), "Let's Go's own person spot behind it, facing over it"
    cells = {"npc:1": (6, 6)}
    assert anchors.across_counters(fr, cells, [], walked, grid, furniture) == {"npc:1": "east"} and cells["npc:1"] == (1, 3)
    cells = {"npc:1": (6, 6)}
    assert anchors.across_counters(fr, cells, [], walked, grid, []) == {} and cells["npc:1"] == (6, 6), "no counter: left for the check to name"


def test_lets_gos_person_spot_in_a_counter_two_deep_serves():
    """Celadon's Department Store: the counter is a block and Let's Go's clerk stands inside it."""
    behaviors = [0] * 64
    behaviors[3 * 8 + 3] = anchors.COUNTER
    fr = place(npcs=[npc(1, (2, 3), graphics="OBJ_EVENT_GFX_CLERK")], tiles=[[0] * 8] * 8, behaviors=behaviors)
    grid = ["########", "#......#", "#......#", "#.##...#", "#......#", "#......#", "#......#", "########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    cells = {"npc:1": (6, 6)}
    got = anchors.across_counters(fr, cells, [{"id": "p", "kind": "person", "cell": (3, 3)}], walked, grid,
                                  [{"name": "made/r0504_counter", "cells": [[2, 3], [3, 3]]}])
    assert got == {"npc:1": "west"} and cells["npc:1"] == (3, 3)


def test_things_firered_sets_in_a_row_go_onto_one_piece_s_own_points():
    """Oak's three balls: Let's Go's table has three pedestals side by side, two cells wide; the third ball hung beside it."""
    ball = "OBJ_EVENT_GFX_ITEM_BALL"
    fr = place(npcs=[npc(1, (3, 1), graphics=ball), npc(2, (4, 1), graphics=ball), npc(3, (5, 1), graphics=ball), npc(4, (8, 8), graphics=ball)])
    cells = {"npc:1": (15, 11), "npc:2": (16, 11), "npc:3": (17, 11), "npc:4": (2, 2)}
    part = lambda name, x, c: {"name": "made/" + name, "cells": c, "at": [x, 0.49, 11.5]}
    furniture = [part("ball7_DUP1", 15.84, [[15, 11], [16, 11]]), part("ball7_DUP", 15.2, [[15, 11]]), part("ball7_DUP2", 16.52, [[16, 11]]),
                 {"name": "made/table", "cells": [[14, 11], [15, 11], [16, 11], [17, 11]], "at": [15.8, 0.5, 11.5]}]
    assert anchors.on_points(fr, cells, furniture) == {"npc:1": [15.2, 0.49, 11.5], "npc:2": [15.84, 0.49, 11.5], "npc:3": [16.52, 0.49, 11.5]}
    assert anchors.on_points(fr, cells, furniture[:2]) == {"npc:1": [15.2, 0.49, 11.5], "npc:2": [15.84, 0.49, 11.5]}, "as many as it has"
    assert anchors.on_points(fr, cells, furniture[3:]) == {}


def test_a_piece_s_points_are_apart_and_low_enough_to_lie_on():
    """The lab's desk: two parts of one name stacked high on one spot took both POKeDEXes."""
    fr = place(npcs=[npc(i, (i, 1), graphics="OBJ_EVENT_GFX_POKEDEX") for i in (1, 2)])
    cells = {"npc:1": (1, 1), "npc:2": (2, 1)}
    stacked = [{"name": "made/book_1", "cells": [[2, 1]], "at": [2.6, 0.5, 1.5]}, {"name": "made/book_2", "cells": [[2, 1]], "at": [2.6, 0.6, 1.5]}]
    high = [{"name": "made/book_1", "cells": [[1, 1]], "at": [1.5, 1.46, 1.5]}, {"name": "made/book_2", "cells": [[2, 1]], "at": [2.5, 1.46, 1.5]}]
    assert anchors.on_points(fr, cells, stacked) == {} and anchors.on_points(fr, cells, high) == {}


def test_a_showcase_two_deep_with_no_spot_behind_it_takes_him_inside_it():
    """Celadon's fifth floor: the case is two cells deep and Let's Go's clerk stands a cell too far to be reached."""
    behaviors = [0] * 64
    behaviors[3 * 8 + 3] = anchors.COUNTER
    fr = place(npcs=[npc(1, (2, 3), graphics="OBJ_EVENT_GFX_CLERK")], tiles=[[0] * 8] * 8, behaviors=behaviors)
    grid = ["########", "#......#", "#......#", "#.##...#", "#......#", "#......#", "#......#", "########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    cells = {"npc:1": (6, 6)}
    got = anchors.across_counters(fr, cells, [{"id": "p", "kind": "person", "cell": (4, 3)}], walked, grid, [{"name": "made/acecase01_1", "cells": [[2, 3], [3, 3]]}])
    dx, dy = anchors.SIDE_STEPS[got["npc:1"]]
    x, y = cells["npc:1"]
    assert (x + dx, y + dy) in {(2, 3), (3, 3)} and (x + 2 * dx, y + 2 * dy) in walked, "across the case, one cell"


def lab(cells_of):
    """Balls in a row on the lab's table, its three pedestals the holder's points."""
    fr = place(npcs=[npc(i, c, graphics="OBJ_EVENT_GFX_ITEM_BALL") for i, c in enumerate(cells_of, 1)])
    points = [[15.19, 0.52, 11.51], [15.84, 0.52, 11.51], [16.52, 0.52, 11.51]]
    table = {"name": "made/balltable7", "cells": [[14, 11], [15, 11], [16, 11], [17, 11]], "at": [15.86, 0.5, 11.53], "points": points}
    return fr, {"npc:%d" % i: c for i, c in enumerate(cells_of, 1)}, [table], points


def test_a_row_takes_its_holder_s_points_unchanged():
    fr, cells, furniture, points = lab([(15, 11), (16, 11), (17, 11)])
    faults = []
    assert anchors.on_points(fr, cells, furniture, faults) == {"npc:1": points[0], "npc:2": points[1], "npc:3": points[2]} and faults == []


def test_a_row_on_points_closer_than_a_cell_is_chosen_from_the_cells_nearest_each():
    """Oak's table: its stands are two thirds of a cell apart. Set so that a row of cells can each be nearest its own, the choosing
    cells go there and the balls stay on their stands."""
    fr, cells, furniture, _ = lab([(15, 11), (16, 11), (17, 11)])
    stands = [[14.85, 0.52, 11.51], [15.5, 0.52, 11.51], [16.18, 0.52, 11.51]]
    furniture[0]["points"] = stands
    out = anchors.on_points(fr, cells, furniture, [])
    assert out == {"npc:1": stands[0], "npc:2": stands[1], "npc:3": stands[2]}
    assert [cells["npc:%d" % n] for n in (1, 2, 3)] == [(14, 11), (15, 11), (16, 11)]
    for n in (1, 2, 3):
        middle = cells["npc:%d" % n][0] + 0.5
        assert min(out, key=lambda i: abs(out[i][0] - middle)) == "npc:%d" % n


def test_a_row_no_neighbour_cells_put_right_stays():
    """The table where Let's Go sets it: the middle ball's span holds no cell's middle."""
    fr, cells, furniture, _ = lab([(15, 11), (16, 11), (17, 11)])
    anchors.on_points(fr, cells, furniture, [])
    assert [cells["npc:%d" % n] for n in (1, 2, 3)] == [(15, 11), (16, 11), (17, 11)]


def test_fewer_things_take_the_nearest_points_and_more_things_are_named():
    fr, cells, furniture, points = lab([(15, 11), (16, 11)])
    assert anchors.on_points(fr, cells, furniture, []) == {"npc:1": points[0], "npc:2": points[2]}
    fr, cells, furniture, points = lab([(14, 11), (15, 11), (16, 11), (17, 11)])
    faults = []
    got = anchors.on_points(fr, cells, furniture, faults)
    assert [got.get("npc:%d" % i) for i in (1, 2, 3, 4)].count(None) == 1 and sorted(got.values()) == points
    assert len(faults) == 1 and "balltable7" in faults[0] and "4 things, 3 points" in faults[0]


def test_a_floor_s_own_stands_are_not_where_things_lie():
    """The lab: the room's floor has stands of its own all over and covers more of the row than the ball table."""
    fr, cells, furniture, points = lab([(15, 11), (16, 11), (17, 11)])
    floor = {"name": "made/floor01", "cells": [[x, y] for x in range(10, 20) for y in range(9, 14)], "at": [15.0, 0.1, 11.0],
             "points": [[15.5, 0.12, 11.5], [16.5, 0.12, 11.5], [17.5, 0.12, 11.5]]}
    faults = []
    assert anchors.on_points(fr, cells, [floor] + furniture, faults) == {"npc:1": points[0], "npc:2": points[1], "npc:3": points[2]} and faults == []
    assert anchors.on_points(fr, cells, [floor], faults) == {} and faults == []


def test_a_person_never_stands_in_let_s_go_s_furniture():
    """BUG-8b3af8da: an old man stood in a table and a girl in a bed. The nearest free walked cell, on the side FireRed has them."""
    grid = ["########", "#......#", "#......#", "#..#...#", "#......#", "########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    furniture = [{"name": "made_obj/bm_table01", "cells": [[3, 3], [4, 3]]}, {"name": "made_room/carpet01", "cells": [[2, 2], [5, 3]]}]
    fr = place(npcs=[npc(1, (7, 3)), npc(2, (0, 0))], tiles=[[0] * 8] * 6)
    cells = {"npc:1": (4, 3), "npc:2": (2, 2)}
    moved = anchors.off_furniture(fr, cells, walked, grid, furniture, (2, 4))
    assert moved == ["npc:1"] and cells == {"npc:1": (5, 3), "npc:2": (2, 2)}, "east of the table, as FireRed has him; a carpet is floor"
    cells = {"npc:1": (3, 3), "npc:2": (2, 3)}
    anchors.off_furniture(place(npcs=[npc(1, (0, 3))], tiles=[[0] * 8] * 6), cells, walked, grid, furniture, (2, 4))
    assert cells["npc:1"] not in ((2, 3), (3, 3), (4, 3)), "a cell another holds is not taken"


def test_nobody_stands_in_a_pillar_of_a_wall_that_is_opened():
    """The Cinnabar Gym's scientist stood in the front wall left of the door: a pillar cell the zone opens, walked, and no floor."""
    grid = ["########", "#......#", "#......#", "#..#...#", "########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."} | {(3, 3)}
    furniture = [{"name": "room_base/pillar/concrete/concrete5", "cells": [[3, 3]]}]
    cells = {"npc:1": (3, 3)}
    assert anchors.off_furniture(place(npcs=[npc(1, (3, 3))], tiles=[[0] * 8] * 5), cells, walked, grid, furniture, (1, 1)) == ["npc:1"]
    assert cells["npc:1"] in walked - {(3, 3)}


def test_nobody_stands_in_a_wall_piece_of_a_cell_that_is_opened():
    """The Cinnabar Gym's stage wall and seats wall: cells the zone opens for FireRed's way, where the wall's own piece still stands."""
    grid = ["########", "#......#", "#......#", "#..#...#", "########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."} | {(3, 3)}
    furniture = [{"name": "room_base/wall/stage_wall/stage_wall_1", "cells": [[3, 3]]}]
    cells = {"npc:1": (3, 3)}
    assert anchors.off_furniture(place(npcs=[npc(1, (3, 3))], tiles=[[0] * 8] * 5), cells, walked, grid, furniture, (1, 1)) == ["npc:1"]
    assert cells["npc:1"] in walked - {(3, 3)}


def test_a_guard_firered_puts_behind_a_counter_stands_behind_let_s_go_s():
    behaviors = [0] * 64
    behaviors[3 * 8 + 3] = anchors.COUNTER
    fr = place(npcs=[npc(1, (2, 3), graphics="OBJ_EVENT_GFX_POLICEMAN")], tiles=[[0] * 8] * 8, behaviors=behaviors)
    grid = ["########", "#......#", "#......#", "#.#....#", "#......#", "#......#", "#......#", "########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    furniture = [{"name": "made/counter02", "cells": [[2, 3]]}]
    reached = {(x, 3) for x in range(3, 8)}
    cells = {"npc:1": (6, 6)}
    assert anchors.across_counters(fr, cells, [], walked, grid, furniture, reached) == {"npc:1": "east"} and cells["npc:1"] == (1, 3)
    cells = {"npc:1": (6, 6)}
    assert anchors.across_counters(fr, cells, [], walked, grid, furniture, reached | {(2, 3)}) == {}, "one the player walks up to is no one behind it"


def test_a_gym_leader_stands_on_let_s_go_s_leader_spot_and_no_one_stands_in_a_seat():
    """Brock stood on a spectator's stool among shut cells. Let's Go's leader spot: a standing one that faces south, the northmost."""
    spots = [{"id": "z:person:5", "kind": "person", "cell": [4, 1], "facing": "south"}, {"id": "z:person:6", "kind": "person", "cell": [2, 4], "facing": "south"},
             {"id": "z:person:7", "kind": "person", "cell": [1, 3], "facing": "east", "pose": "chairwait01"}]
    floor = {(x, y) for x in range(1, 7) for y in range(1, 5)}
    fr = place(npcs=[npc(1, (3, 1), graphics="OBJ_EVENT_GFX_BROCK")], tiles=[[0] * 8] * 6)
    cells = {"npc:1": (1, 3)}
    assert anchors.leaders(fr, cells, spots, floor - {(4, 1)}) == {"npc:1": "z:person:5"} and cells["npc:1"] == (4, 1), "on his own shut cell, pressed from in front"
    grid = ["########", "#......#", "#......#", "#......#", "#......#", "########"]
    fr = place(npcs=[npc(2, (0, 3))], tiles=[[0] * 8] * 6)
    cells = {"npc:2": (1, 3)}
    assert anchors.off_furniture(fr, cells, floor, grid, [], (3, 4), spots=spots) == ["npc:2"] and cells["npc:2"] != (1, 3)


def test_a_new_game_starts_beside_let_s_go_s_console_as_fire_red_s_starts_beside_its_own():
    """BUG-1e540b76: the words speak of the console and the player stood by the desk. FireRed: one cell south of the console."""
    furniture = [{"name": "made_obj/switch_mesh_01", "cells": [[5, 2], [5, 3]]}]
    walked = {(x, y) for x in range(1, 8) for y in range(1, 6)} - {(5, 2), (5, 3)}
    cells = {"sign:6,5": (3, 1), "sign:1,1": (5, 3)}
    assert anchors.console(cells, furniture, walked, (6, 6), (6, 5)) == [6, 6, 5, 4]
    assert cells == {"sign:6,5": (5, 3), "sign:1,1": (3, 1)}, "the console's sign on the console; who held it takes its old place"
    assert anchors.console({"sign:6,5": (3, 1)}, [], walked, (6, 6), (6, 5)) is None


def test_fire_red_s_fossils_go_onto_let_s_go_s_fossil_pieces_and_miguel_beside_them_as_fire_red_has_him():
    """Mt. Moon: Miguel stood on the helix fossil piece and FireRed's two fossils lay across the cave."""
    fr = place(npcs=[npc(1, (3, 1), graphics="OBJ_EVENT_GFX_FOSSIL"), npc(2, (4, 1), graphics="OBJ_EVENT_GFX_FOSSIL"), npc(3, (3, 5), graphics="OBJ_EVENT_GFX_SCIENTIST")])
    spots = [{"kind": "object", "model": "obj_fossil02.gfbmdl", "cell": [7, 2]}, {"kind": "object", "model": "obj_fossil01.gfbmdl", "cell": [6, 2]}]
    walked = {(x, y) for x in range(10) for y in range(10)}
    cells = {"npc:1": (0, 8), "npc:2": (0, 7), "npc:3": (7, 2)}
    assert anchors.fossils(fr, cells, spots, walked) == ["npc:1", "npc:2", "npc:3"]
    assert cells == {"npc:1": (6, 2), "npc:2": (7, 2), "npc:3": (6, 6)}
    assert anchors.fossils(fr, dict(cells), [], walked) == []


def test_fire_red_s_old_amber_goes_onto_let_s_go_s_amber_piece():
    """Pewter's museum: the thing to take lay across the room and Let's Go's amber stood in its case for good, as no FireRed object stood for it."""
    fr = place(npcs=[npc(3, (3, 5), graphics="OBJ_EVENT_GFX_SCIENTIST"), npc(4, (4, 5), graphics="OBJ_EVENT_GFX_OLD_AMBER")])
    spots = [{"kind": "object", "model": "obj_amber01.gfbmdl", "cell": [7, 2]}]
    walked = {(x, y) for x in range(10) for y in range(10)}
    cells = {"npc:3": (7, 3), "npc:4": (0, 7)}
    assert anchors.fossils(fr, cells, spots, walked) == ["npc:4"]
    assert cells == {"npc:3": (7, 3), "npc:4": (7, 2)}


def test_one_firered_has_on_walked_ground_never_stands_on_a_shut_cell():
    """Eight people stood in Let's Go's parts no word names (a calendar, a glass table, a row of glasses)."""
    grid = ["########", "#......#", "#......#", "#..#...#", "#......#", "########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    fr = dict(place(npcs=[npc(1, (7, 3)), npc(2, (1, 0))], tiles=[[0] * 8] * 6), cells=[0] * 48)
    fr["cells"][1] = 0x400  # FireRed has him on a shut cell too (a clerk in his counter): he stays
    cells = {"npc:1": (3, 3), "npc:2": (0, 1)}
    assert anchors.off_furniture(fr, cells, walked, grid, [], (2, 4)) == ["npc:1"]
    assert cells["npc:1"] in walked and cells["npc:2"] == (0, 1)


def test_a_boulder_stands_where_it_can_be_pushed_as_fire_red_s_can_and_a_tree_on_ground():
    """D-1579: Victory Road's boulders stood on Let's Go's floor's edge (no push north or south); Celadon Gym's trees in its walls."""
    grid = ["########", "#......#", "#......#", "#......#", "#......#", "########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    boulder = dict(npc(1, (3, 3)), graphics="OBJ_EVENT_GFX_PUSHABLE_BOULDER")
    tree = dict(npc(2, (5, 3)), graphics="OBJ_EVENT_GFX_CUT_TREE")
    fr = dict(place(npcs=[boulder, tree], tiles=[[0] * 8] * 6), cells=[0] * 48)
    cells = {"npc:1": (3, 4), "npc:2": (0, 0)}
    anchors.workable(fr, cells, walked, (1, 4), (), ())
    x, y = cells["npc:1"]
    assert {(x, y), (x, y - 1), (x, y + 1), (x - 1, y), (x + 1, y)} <= walked, "every way FireRed's is pushed"
    assert cells["npc:2"] in walked and cells["npc:2"] != cells["npc:1"]


def test_a_boulder_that_parts_a_thing_off_goes_on_parting_it_where_it_can_be_pushed():
    """The Safari Warden's boulder went where it could be pushed and the Rare Candy behind it was there for the taking."""
    grid = ["#######", "##.####", "##.####", "#.....#", "#.....#", "#######"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    boulder = dict(npc(1, (3, 3)), graphics="OBJ_EVENT_GFX_PUSHABLE_BOULDER")  # FireRed's is pushed east and west: the passage's cells are not
    item = dict(npc(2, (1, 1)), graphics="OBJ_EVENT_GFX_ITEM_BALL")
    fr = dict(place(npcs=[boulder, item], tiles=[[0] * 8] * 6), cells=[0] * 48)
    cells = {"npc:1": (2, 2), "npc:2": (2, 1)}
    anchors.workable(fr, cells, walked, (1, 4), (), ())
    assert cells["npc:1"] == (2, 3), "pushed east and west at the passage's mouth, and the item still behind it"


def test_one_whose_scene_a_step_box_starts_stands_by_that_box():
    """Pewter's gym guide stood 50 cells from his step boxes on one of Let's Go's person spots: the voice spoke and nobody was there."""
    grid = ["############"] + ["#..........#"] * 4 + ["############"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    fr = place(npcs=[npc(5, (4, 2)), npc(6, (20, 2))], tiles=[[0] * 30] * 6)
    fr["coords"] = [{"at": [4, 3]}, {"at": [4, 4]}]
    cells = {"npc:5": (1, 1), "npc:6": (1, 2), "trigger:4,3": (9, 3), "trigger:4,4": (9, 4)}
    moved = anchors.by_boxes(fr, cells, walked, grid, [], (1, 4), ())
    assert moved == ["npc:5"] and cells["npc:5"] == (9, 2), "one cell north of the box, as FireRed has him"
    assert cells["npc:6"] == (1, 2), "one with no box within four cells stays on Let's Go's spot"
    cells["npc:5"] = (8, 2)
    assert anchors.by_boxes(fr, cells, walked, grid, [], (1, 4), ()) == [] and cells["npc:5"] == (8, 2), "one already near is left"


def test_the_step_of_a_line_across_a_way_is_the_one_the_person_by_it_fits():
    """Viridian's road block: the step's cell was the line's west end, so the woman two west of it took the cell the scene puts the player on."""
    grid = ["#########"] + ["#.......#"] * 3 + ["#########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    fr = place(npcs=[npc(5, (2, 4))], tiles=[[0] * 30] * 8)
    fr["coords"] = [{"at": [4, 3]}]
    cells = {"npc:5": (7, 3), "trigger:4,3": (1, 1)}
    run = [{"events": ["trigger:4,3"], "cells": [(x, 1) for x in range(1, 6)]}]
    assert anchors.by_boxes(fr, cells, walked, grid, [], (3, 3), (), scenes={(4, 3): {5}}, lines=run) == ["npc:5"]
    assert cells["trigger:4,3"] == (3, 1) and cells["npc:5"] == (1, 2), "two west and one south of the step, as FireRed has her"


def test_one_a_box_s_script_walks_stands_by_it_however_far_fire_red_has_him():
    """Cerulean's rival: six cells from his boxes in FireRed, sixteen in the made world."""
    grid = ["################"] + ["#..............#"] * 4 + ["################"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    fr = place(npcs=[npc(8, (10, 3))], tiles=[[0] * 30] * 6)
    fr["coords"] = [{"at": [4, 3]}]
    cells = {"npc:8": (14, 4), "trigger:4,3": (2, 1)}
    assert anchors.by_boxes(fr, dict(cells), walked, grid, [], (1, 4), ()) == []
    assert anchors.by_boxes(fr, cells, walked, grid, [], (1, 4), (), scenes={(4, 3): {8}}) == ["npc:8"] and cells["npc:8"] == (8, 1)


def test_one_a_box_walks_never_stands_in_a_pocket_no_way_reaches():
    """Cerulean's rival: the cell FireRed's offset wants lies in a shut yard; he never gets to the player from there."""
    grid = ["################", "#..#...........#", "####.###########", "#..............#", "################"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    fr = place(npcs=[npc(8, (1, 1))], tiles=[[0] * 30] * 6)
    fr["coords"] = [{"at": [1, 3]}]
    cells = {"npc:8": (14, 3), "trigger:1,3": (1, 3)}
    anchors.by_boxes(fr, cells, walked, grid, [], (6, 3), (), scenes={(1, 3): {8}})
    assert cells["npc:8"] not in {(1, 1), (2, 1)}, "the yard at the left of the top row has no way out"


def test_a_keeper_behind_a_counter_stands_where_let_s_go_s_own_keeper_does():
    """Pewter's Center: Let's Go's nurse stands on the line between two cells, under the emblem; her cell's middle is half a cell right of it."""
    place = {"npcs": [{"local_id": 1, "graphics": "OBJ_EVENT_GFX_NURSE"}, {"local_id": 2, "graphics": "OBJ_EVENT_GFX_CLERK"},
                      {"local_id": 3, "graphics": "OBJ_EVENT_GFX_BOY"}, {"local_id": 4, "graphics": "OBJ_EVENT_GFX_CLERK"}]}
    spots = [{"id": "n", "cell": [9, 5], "at": [9.0, 0.0, 5.5]}, {"id": "c", "cell": [3, 3], "at": [3.5, 0.0, 3.5]},
             {"id": "b", "cell": [1, 1], "at": [1.0, 0.0, 1.5]}, {"id": "m", "cell": [6, 6], "at": [6.0, 0.0, 6.5]}]
    cells = {"npc:1": (9, 5), "npc:2": (3, 3), "npc:3": (1, 1), "npc:4": (7, 6)}  # the last was moved off his spot
    assert anchors.keepers_off(place, cells, {"npc:1": "n", "npc:2": "c", "npc:3": "b", "npc:4": "m"}, spots) == {"npc:1": [-0.5, 0.0]}


def test_a_clerk_behind_a_counter_stands_on_no_shop_stand_where_a_free_cell_serves():
    """Celadon's 5th floor: the cell the clerk was anchored on serves over the counter but a figure stands on it; the next one is free."""
    behaviors = [0] * 64
    behaviors[3 * 8 + 3] = anchors.COUNTER
    fr = place(npcs=[npc(1, (2, 3), graphics="OBJ_EVENT_GFX_CLERK")], tiles=[[0] * 8] * 8, behaviors=behaviors)
    grid = ["########", "#......#", "#.#....#", "#.#....#", "#......#", "#......#", "#......#", "########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    furniture = [{"name": "floor_1", "cells": [[x, y] for x in range(8) for y in range(8)]}, {"name": "made/counter02", "cells": [[2, 2], [2, 3]]},
                 {"name": "bodySkin3", "cells": [[1, 3]]}]
    cells = {"npc:1": (1, 3)}
    assert anchors.across_counters(fr, cells, [], walked, grid, furniture) == {"npc:1": "east"} and cells["npc:1"] == (1, 2)


def test_a_clerk_on_let_s_go_s_own_spot_stays_there_where_only_a_shop_stand_would_serve():
    """Celadon's 5th floor: the display tables are too deep to sell across from a free cell; Let's Go's own seller beside them is walked up to."""
    behaviors = [0] * 64
    behaviors[3 * 8 + 3] = anchors.COUNTER
    fr = place(npcs=[npc(1, (2, 3), graphics="OBJ_EVENT_GFX_CLERK")], tiles=[[0] * 8] * 8, behaviors=behaviors)
    grid = ["########", "#......#", "#..#...#", "#.##...#", "#..#...#", "#......#", "#......#", "########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    furniture = [{"name": "made/counter02", "cells": [[3, 3]]}, {"name": "bodySkin3", "cells": [[2, 3]]}]
    cells = {"npc:1": (6, 6)}
    got = anchors.across_counters(fr, cells, [{"id": "p", "kind": "person", "cell": (6, 6)}], walked, grid, furniture)
    assert got == {} and cells["npc:1"] == (6, 6)


def test_one_a_script_walks_stands_where_the_player_talking_to_him_is_seen_past_the_bookshelf():
    """Oak's lab, the Pokedex scene: the player before him stood behind a bookshelf, only the cap seen; one place to the left is open."""
    grid = [".....", ".....", ".....", "..###", "....."]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    furniture = [{"name": "floor_1", "cells": [[x, y] for x in range(5) for y in range(5)]}, {"name": "obj/woodshelf1", "cells": [[2, 3], [3, 3], [4, 3]]}]
    fr = place(npcs=[npc(4, (2, 1)), npc(5, (0, 1))])
    cells = {"npc:4": (2, 1), "npc:5": (4, 1)}
    assert anchors.unhidden(fr, cells, walked, furniture, {4}) == ["npc:4"]
    assert cells == {"npc:4": (1, 1), "npc:5": (4, 1)}, "the nearest place left of him; one no script walks stays"


def test_a_gym_leader_on_a_spot_by_the_door_goes_to_the_one_at_the_back():
    """Celadon: the gym's two south-facing person spots are at the back and by the entrance; Erika was left standing by the entrance."""
    spots = [{"id": "z:person:0", "kind": "person", "cell": [4, 1], "facing": "south"}, {"id": "z:person:1", "kind": "person", "cell": [4, 8], "facing": "south"}]
    floor = {(x, y) for x in range(1, 7) for y in range(1, 10)}
    fr = place(npcs=[npc(1, (3, 1), graphics="OBJ_EVENT_GFX_ERIKA")], tiles=[[0] * 8] * 11)
    cells = {"npc:1": (4, 8)}
    assert anchors.leaders(fr, cells, spots, floor) == {"npc:1": "z:person:0"} and cells["npc:1"] == (4, 1)


def test_a_clipboard_that_is_a_letter_on_the_table_lies_on_let_s_go_s_paper():
    """BUG-893e1a13, Saffron's house: FireRed's letter is a clipboard object on a sign's cell; ours stood as a lit tablet on the bare floor."""
    fr = place(npcs=[dict(npc(4, (5, 4), graphics="OBJ_EVENT_GFX_CLIPBOARD"), script="0x0")], signs=[{"at": [5, 4]}], tiles=[[0] * 8] * 6)
    spots = [{"id": "z:object:0", "kind": "object", "cell": [7, 5], "at": [7.32, 0.65, 5.2], "model": "obj_paper01.gfbmdl"}]
    cells = {"npc:4": (4, 5)}
    assert anchors.papers(fr, cells, spots) == {"npc:4": [7.32, 0.65, 5.2]} and cells["npc:4"] == (7, 5)
    cells = {"npc:4": (4, 5)}
    assert anchors.papers(fr, cells, []) == {} and cells["npc:4"] == (4, 5), "a room with no paper keeps it where it was"


def test_nobody_is_laid_on_a_step_trigger_s_cell():
    """Route 24's Rocket stood on a cell of the trigger FireRed has beside him: that cell could not be stepped on (BUG-e85fd384)."""
    place = {"npcs": [{"local_id": 1, "at": [3, 1]}, {"local_id": 2, "at": [1, 1]}], "coords": [{"at": [2, 1]}, {"at": [1, 1]}]}
    cells = {"npc:1": (2, 1), "npc:2": (1, 1)}
    grid = ["#####", "#...#", "#...#", "#####"]
    walked = {(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    moved = anchors.off_lines(place, cells, walked, grid, [{"cells": [(2, 1), (1, 1)]}], (1, 2))
    assert moved == ["npc:1"] and cells["npc:2"] == (1, 1), "who FireRed has on the trigger stays"
    assert cells["npc:1"] == (3, 1), "the nearest floor off the line"


def test_nobody_is_laid_behind_a_made_tree():
    """Vermilion's sailor stood one cell north of a fir, only his cap seen (BUG-a0bc4907); a cut tree laid as a person stays."""
    place = {"npcs": [{"local_id": 1, "at": [1, 1], "graphics": "OBJ_EVENT_GFX_SAILOR"}, {"local_id": 2, "at": [2, 1], "graphics": "OBJ_EVENT_GFX_CUT_TREE"}]}
    cells = {"npc:1": (2, 1), "npc:2": (3, 1)}
    grid = ["#####", "#...#", "#...#", "#####"]
    walked = {(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    moved = anchors.off_lines(place, cells, walked, grid, [], (1, 2), trees=[(2, 2), (3, 2)])
    assert moved == ["npc:1"] and cells["npc:1"] == (1, 1) and cells["npc:2"] == (3, 1)


def test_a_piece_whose_points_all_lie_far_off_holds_nothing_and_is_no_fault():
    """The Power Plant's wall has stand points for its shelves and its cells reach over a ball on the floor: the log named it each run."""
    ball = "OBJ_EVENT_GFX_ITEM_BALL"
    fr = place(npcs=[npc(1, (40, 22), graphics=ball)])
    wall = {"name": "base/base_wall", "cells": [[40, 22], [41, 22]], "at": [20.0, 0.5, 20.0], "points": [[5.86, 1.16, 4.36], [30.3, 0.4, 10.55]]}
    faults = []
    assert anchors.on_points(fr, {"npc:1": (40, 22)}, [wall], faults) == {} and faults == []


def test_one_past_another_step_line_still_stands_by_his_own():
    """Pewter: the aide's cell lies past the gym guide's line, and a step's cell counted as a wall left him on the near side of it."""
    grid = ["#########"] + ["#.......#"] * 2 + ["#########"]
    walked = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    fr = place(npcs=[npc(7, (6, 1))], tiles=[[0] * 30] * 6)
    fr["coords"] = [{"at": [6, 2]}, {"at": [3, 1]}]
    cells = {"npc:7": (1, 2), "trigger:6,2": (6, 2), "trigger:3,1": (3, 1)}
    run = [{"events": ["trigger:3,1"], "cells": [(3, 1), (3, 2)]}, {"events": ["trigger:6,2"], "cells": [(6, 2)]}]
    anchors.by_boxes(fr, cells, walked, grid, [], (1, 1), (), scenes={(6, 2): {7}}, lines=run)
    assert cells["npc:7"] == (6, 1), "one north of his step, past the other line"


def _looking(ahead_shut_in_firered=False, **more):
    """A 7 by 6 room; a trainer at (3, 1) looking down, sight 3; our grid has a wall right ahead of him."""
    cells = [(1 << 10) if (ahead_shut_in_firered and (x, y) == (3, 2)) else 0 for y in range(6) for x in range(7)]
    fr = dict(place(), tiles=[[0] * 7] * 6, cells=cells,
              npcs=[dict({"local_id": 1, "at": [3, 1], "graphics": "OBJ_EVENT_GFX_BOY", "movement": "MOVEMENT_TYPE_FACE_DOWN", "trainer_sight": "3"}, **more)])
    grid = ["......." for _ in range(6)]
    grid[2] = "...#..."
    walked = {(x, y) for y in range(6) for x in range(7) if grid[y][x] == "."}
    return fr, {"npc:1": (3, 1)}, walked, grid


def test_a_trainer_who_looks_into_a_wall_of_ours_goes_to_the_nearest_cell_that_sees_as_far():
    fr, cells, walked, grid = _looking()
    assert anchors.seeing(fr, cells, walked, grid, (0, 5)) == ["npc:1"]
    x, y = cells["npc:1"]
    assert abs(x - 3) + abs(y - 1) == 1 and all((x, y + i) in walked for i in (1, 2, 3))


def test_a_shut_gate_ahead_of_him_is_a_wall_too():
    fr, cells, walked, grid = _looking()
    grid[2] = "......."
    walked.add((3, 2))
    assert anchors.seeing(fr, cells, walked, grid, (0, 5), held=[(3, 2)]) == ["npc:1"]


def test_where_firered_looks_into_a_wall_or_he_sees_floor_he_stays():
    fr, cells, walked, grid = _looking(True)
    assert anchors.seeing(fr, cells, walked, grid, (0, 5)) == [] and cells["npc:1"] == (3, 1)
    fr, cells, walked, grid = _looking()
    cells["npc:1"] = (1, 1)
    assert anchors.seeing(fr, cells, walked, grid, (0, 5)) == []


def test_a_swimmer_who_sees_water_stays_in_it_and_one_who_looks_at_a_rock_moves_over_the_water():
    fr, cells, walked, grid = _looking()
    sea = ["~~~~~~~" for _ in range(6)]
    assert anchors.seeing(fr, cells, set(), sea, (0, 5)) == [] and cells["npc:1"] == (3, 1)
    sea[2] = "~~~#~~~"
    assert anchors.seeing(fr, cells, set(), sea, (0, 5)) == ["npc:1"]
    x, y = cells["npc:1"]
    assert sea[y][x] == "~" and sea[y + 1][x] == "~"


def test_the_ways_a_trainer_looks_are_read_from_his_movement():
    assert anchors.ways("MOVEMENT_TYPE_FACE_DOWN_AND_LEFT") == [(0, 1), (-1, 0)]
    assert anchors.ways("MOVEMENT_TYPE_WALK_SEQUENCE_DOWN_RIGHT_LEFT_UP") == [(0, -1), (0, 1), (-1, 0), (1, 0)]
    assert len(anchors.ways("MOVEMENT_TYPE_LOOK_AROUND")) == 4 and anchors.ways("MOVEMENT_TYPE_NONE") == []


def test_one_who_looks_two_ways_stays_where_either_way_has_floor():
    fr, cells, walked, grid = _looking(movement="MOVEMENT_TYPE_FACE_DOWN_AND_LEFT")
    assert anchors.seeing(fr, cells, walked, grid, (0, 5)) == []      # the wall is below him, the floor to his left
    grid[1] = "..#...."
    walked.discard((2, 1))
    assert anchors.seeing(fr, cells, walked, grid, (0, 5)) == ["npc:1"]


def test_every_person_of_the_world_who_is_on_water_in_firered_stays_on_water():
    """Over world.json's own maps: a rock is put before each water trainer's every way, and nobody on water may end on land."""
    here = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
    path = game_data.data_file("world.json", here)
    if not os.path.exists(path):
        pytest.skip("no game data")
    with open(path, encoding="utf-8") as f:
        maps = json.load(f)["maps"]
    seen = 0
    for m in maps:
        terrains, rows = m.get("terrains") or [], m.get("tiles") or []
        if not terrains or not rows:
            continue
        width = len(rows[0])
        wet = {"npc:%d" % n["local_id"]: tuple(n["at"]) for n in m.get("npcs", []) if 0 <= n["at"][1] * width + n["at"][0] < len(terrains) and terrains[n["at"][1] * width + n["at"][0]] == 2}
        if not wet:
            continue
        grid = [["~" if terrains[y * width + x] == 2 else "." if not (m["cells"][y * width + x] >> 10) & 3 else "#" for x in range(width)] for y in range(len(rows))]
        rocks = set()
        for n in m["npcs"]:
            if "npc:%d" % n["local_id"] in wet:
                rocks |= {(n["at"][0] + dx, n["at"][1] + dy) for dx, dy in anchors.ways(n.get("movement"))}
        for x, y in rocks - set(wet.values()):
            if 0 <= y < len(grid) and 0 <= x < width:
                grid[y][x] = "#"
        water = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "~"}
        land = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
        cells = {"npc:%d" % n["local_id"]: tuple(n["at"]) for n in m["npcs"]}
        anchors.seeing(m, cells, land, ["".join(r) for r in grid], (0, 0))
        assert all(cells[i] in water for i in wet), m["id"]
        seen += len(wet)
    assert seen > 40


def test_a_trainer_moved_to_see_is_never_put_into_furniture():
    """The S.S. Anne's cabins (12-25): a bed's cell saw furthest and took the sailor."""
    fr, cells, walked, grid = _looking()
    free = dict(cells)
    anchors.seeing(fr, free, walked, grid, (0, 5))
    bed = free["npc:1"]
    assert anchors.seeing(fr, cells, walked, grid, (0, 5), under={bed}) == ["npc:1"] and cells["npc:1"] != bed


def test_two_swimmers_moved_into_the_water_take_two_cells():
    """Route 21 (12-25): both swimmers were put on the one cell."""
    place = {"tiles": [[0] * 5] * 3, "terrains": [2] * 15,
             "npcs": [{"local_id": i, "at": [i, 0], "trainer_sight": 2, "movement": "MOVEMENT_TYPE_FACE_DOWN"} for i in (1, 2)]}
    grid = ["....", "~~~~", "~~~~", "~~~~"]
    walked = {(x, 0) for x in range(4)}
    got = anchors.swimmers(place, {"npc:1": (1, 0), "npc:2": (1, 0)}, walked, grid, {})
    assert len(got) == 2 and got[0][1] != got[1][1]


def test_a_swimmer_of_a_place_that_is_part_of_a_zone_stays_in_its_part():
    """Route 21 (12-25): two swimmers of the north half were put into the south half's water."""
    place = {"tiles": [[0] * 4] * 2, "terrains": [2] * 8, "npcs": [{"local_id": 1, "at": [0, 0], "trainer_sight": 2, "movement": "MOVEMENT_TYPE_FACE_DOWN"}]}
    grid = ["....", "~~~~", "~~~~", "....", "~~~~", "~~~~"]
    walked = {(x, z) for z in (0, 3) for x in range(4)}
    (_, cell, _), = anchors.swimmers(place, {"npc:1": (1, 3)}, walked, grid, {}, part=[0, 0, 4, 3])
    assert cell[1] < 3


def test_what_is_hidden_underfoot_lies_on_floor():
    """Viridian Gym (12-25): the MACHO BRACE lay inside a wall, where nobody stands to find it."""
    place = {"hidden_items": [{"at": [1, 1], "underfoot": True}, {"at": [2, 1]}]}
    cells = {"hidden:1,1": (0, 0), "hidden:2,1": (0, 0), "npc:1": (1, 0)}
    assert anchors.underfoot_found(place, cells, {(1, 0), (2, 0), (3, 0)}) == ["hidden:1,1"]
    assert cells["hidden:1,1"] == (2, 0) and cells["hidden:2,1"] == (0, 0), "the one beside it is faced, not stood on"


def test_a_sign_beside_one_door_takes_no_spot_at_another():
    """Cinnabar (12-25): the lab's sign stood on the Gym's door."""
    fr = place(warps=[{"at": [1, 0], "map": "made_lab"}, {"at": [6, 6], "map": "made_gym"}], signs=[{"at": [2, 0]}])
    z = zone([spot("lab", "warp", (1, 0), to="m1"), spot("gym", "warp", (6, 6), to="m2"), spot("read", "sign", (6, 5))])
    made = anchors.anchor(fr, z, fr_entrance=(3, 7), zone_entrance=(5, 7), fr_walked=room(), alias={"made_lab": "m1", "made_gym": "m2"})
    assert made.cells["sign:2,0"] == (2, 0) and "sign:2,0" not in made.spot_of, "it stands by its own door"


def test_one_who_stands_in_an_arrow_s_lane_leaves_it():
    """Viridian Gym (12-25): trainers on the spin lanes and the Leader could not be reached."""
    walked = {(x, 0) for x in range(8)} | {(2, 1), (3, 1), (4, 1)}
    movers = {(1, 0): ((1, 0), "arrow"), (6, 0): (None, "arrow")}
    place = {"npcs": [{"local_id": 1}]}
    cells = {"npc:1": (4, 0)}      # stops the ride at (3, 0); the way on is through him
    assert anchors.off_lanes(place, cells, walked, movers, [(0, 0)]) == ["npc:1"]
    assert cells["npc:1"] not in movers and (7, 0) in anchors.distances(walked - {cells["npc:1"]}, (0, 0), _with(movers))
    assert anchors.off_lanes(place, {"npc:1": (4, 1)}, walked, movers, [(0, 0)]) == []


def _with(movers):
    ledges = anchors.Ledges()
    ledges.movers = movers
    return ledges


def test_nobody_stands_on_an_arrow_s_own_cell():
    movers = {(1, 1): ((1, 0), "arrow")}
    cells = {"npc:1": (1, 1)}
    walked = {(x, y) for x in range(4) for y in range(3)}
    assert anchors.off_lanes({"npcs": [{"local_id": 1}]}, cells, walked, movers, [(0, 0)]) == ["npc:1"]
    assert cells["npc:1"] != (1, 1)


def test_an_obstacle_closes_no_way_firered_leaves_open():
    """The Safari Warden's house: FireRed's boulder stands in a corner; ours plugged the only way from the door, and STRENGTH is his gift."""
    width = 5
    place = {"tiles": [[0] * width] * 4, "cells": [0] * 20, "warps": [{"at": [2, 3], "map": "town"}],
             "npcs": [{"local_id": 1, "at": [0, 0], "graphics": "OBJ_EVENT_GFX_OLD_MAN_2"},
                      {"local_id": 2, "at": [4, 0], "graphics": "OBJ_EVENT_GFX_PUSHABLE_BOULDER"}]}
    fr_walked = {(x, y) for x in range(width) for y in range(4)}
    walked = {(2, 3), (2, 2), (0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (0, 0)}
    cells = {"npc:1": (0, 0), "npc:2": (2, 2), "warp:2,3": (2, 3)}
    assert anchors.open_ways(place, cells, walked, (2, 3), fr_walked, (2, 3)) == ["npc:2"]
    far = set(anchors.distances(walked - {cells["npc:2"]}, (2, 3)))
    assert (0, 1) in far and cells["npc:2"] in walked - {(2, 3), (0, 0)}
    assert anchors.open_ways(place, cells, walked, (2, 3), fr_walked, (2, 3)) == [], "once open it stays where it is"


def test_what_firered_s_boulder_seals_stays_sealed_in_a_nook_of_the_made_room():
    """The Warden's Rare Candy lies behind his boulder: the made pair goes to a one-way nook, the boulder at its mouth."""
    width = 5
    solid = [0] * 20
    solid[0 * width + 3] = solid[1 * width + 3] = 0x400   # walls left of the nook of the column x 4
    place = {"tiles": [[0] * width] * 4, "cells": solid, "warps": [{"at": [0, 3], "map": "town"}],
             "npcs": [{"local_id": 2, "at": [4, 1], "graphics": "OBJ_EVENT_GFX_PUSHABLE_BOULDER"},
                      {"local_id": 3, "at": [4, 0], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"}]}
    fr_walked = {(x, y) for x in range(width) for y in range(4)} - {(3, 0), (3, 1)}
    walked = {(x, y) for x in range(5) for y in (2, 3)} | {(1, 1)}
    cells = {"npc:2": (2, 2), "npc:3": (2, 3), "warp:0,3": (0, 3)}
    assert anchors.sealed_things(place, cells, walked, (0, 3), fr_walked, (0, 3)) == ["npc:3", "npc:2"]
    assert cells["npc:3"] == (1, 1) and cells["npc:2"] == (1, 2)


def test_one_whom_a_script_posts_keeps_his_own_cell_apart_from_his_post():
    """Saffron's door guard: posted before Silph's door only till Mr. Fuji is rescued; made, both were the cell before the door."""
    place = {"npcs": [{"local_id": 6, "at": [3, 1], "graphics": "OBJ_EVENT_GFX_ROCKET_M"}], "warps": [{"at": [2, 0], "map": "silph"}]}
    walked = {(x, y) for x in range(5) for y in (1, 2)}
    cells = {"npc:6": (2, 1), "warp:2,0": (2, 0)}
    assert anchors.aside(place, cells, {6: (2, 1)}, [[2, 1, 2, 1]], walked) == ["npc:6"]
    assert cells["npc:6"] == (3, 1)
    assert anchors.aside(place, cells, {6: (2, 1)}, [[2, 1, 2, 1]], walked) == []


def test_an_obstacle_moved_opens_nothing_firered_keeps_shut():
    """Both ways: the way FireRed leaves open is opened, and what its boulder shuts until STRENGTH stays shut."""
    place = {"tiles": [[0] * 5] * 3, "cells": [0x400 if (x, y) in {(1, 0), (3, 0), (1, 1), (3, 1)} else 0 for y in range(3) for x in range(5)],
             "warps": [{"at": [0, 0], "map": "town"}],
             "npcs": [{"local_id": 1, "at": [4, 0], "graphics": "OBJ_EVENT_GFX_BOY"},
                      {"local_id": 2, "at": [2, 1], "graphics": "OBJ_EVENT_GFX_PUSHABLE_BOULDER"},
                      {"local_id": 3, "at": [2, 0], "graphics": "OBJ_EVENT_GFX_OLD_MAN_2"}]}
    fr_walked = {(x, y) for x in range(5) for y in range(3)} - {(1, 0), (3, 0), (1, 1), (3, 1)}
    walked = {(x, 0) for x in range(5)} | {(1, 1), (2, 1), (2, 2), (2, 3)}
    cells = {"npc:1": (4, 0), "npc:2": (1, 0), "npc:3": (2, 3), "warp:0,0": (0, 0)}
    assert anchors.open_ways(place, cells, walked, (0, 0), fr_walked, (0, 0)) == ["npc:2"]
    far = set(anchors.distances(walked - {cells["npc:2"]}, (0, 0)))
    assert (4, 0) in far and (2, 3) not in far, cells["npc:2"]


def test_a_swimmer_beside_a_sea_rock_takes_clear_water():
    cells = {"npc:1": (3, 1), "npc:2": (8, 1)}
    water = {(x, z) for x in range(10) for z in range(3)}
    assert anchors.off_rocks(cells, water, [[2, 1]]) == ["npc:1"]
    assert cells["npc:1"] == (4, 1) and cells["npc:2"] == (8, 1)


def test_a_statue_one_presses_is_read_on_the_statue_the_zone_draws():
    """FireRed reads the switch on the statue's own cell, which is shut; read on the floor before it, the player walked through the statue,
    stood under it and pressed nothing (the Mansion's five)."""
    signs = [{"at": [2, 16], "script": "Mansion_EventScript_Statue"}, {"at": [6, 31], "script": "Mansion_EventScript_Diary"}]
    cells, spot_of = {"sign:2,16": (29, 3), "sign:6,31": (5, 17)}, {"sign:2,16": "a:0", "sign:6,31": "a:2"}
    spots = [{"kind": "object", "cell": [5, 17], "model": "t009r02_statue01.gfbmdl"}, {"kind": "object", "cell": [9, 9], "model": "t009r02_door01.gfbmdl"}]
    shut = []
    assert anchors.statues(place(signs=signs), cells, spot_of, spots, shut=shut) == ["sign:2,16"]
    assert cells == {"sign:2,16": (5, 17), "sign:6,31": (29, 3)} and spot_of == {}, "what held the cell takes the old one"
    assert shut == [(5, 17)]
    # the layer as made: the sign was already under the statue
    cells = {"sign:2,16": (5, 18)}
    anchors.statues(place(signs=signs), cells, {}, spots, shut=(shut := []))
    assert cells == {"sign:2,16": (5, 17)} and shut == [(5, 17)]
    assert anchors.statues(place(signs=signs), cells, spot_of, [], shut=(shut := [])) == [] and shut == []


def test_a_trainer_keeps_floor_in_the_cell_he_faces():
    """A made strip: a tree row laid where FireRed's camper looks, floor only along his own row. FireRed's way first where it has floor,
    else the side with the longest run; one who already sees floor keeps his way."""
    trainer = {"local_id": 7, "movement": "MOVEMENT_TYPE_FACE_DOWN", "trainer_sight": "3"}
    place = {"npcs": [trainer]}
    strip = {(x, 0) for x in range(5)}
    assert list(anchors.turns(place, {"npc:7": (1, 0)}, strip, {})) == [("npc:7", "east")]             # nothing below him: the longer run
    assert list(anchors.turns(place, {"npc:7": (3, 0)}, strip | {(3, 1)}, {})) == []                   # he sees floor below: stays
    assert list(anchors.turns(place, {"npc:7": (3, 0)}, strip, {})) == [("npc:7", "west")]             # three cells west, one east
    shut = {"tiles": [".....", "XXXXX"], "npcs": [dict(trainer, at=[1, 0])]}
    assert list(anchors.turns(shut, {"npc:7": (3, 0)}, strip, {})) == []                               # FireRed's faces a wall too


def test_a_gym_s_statue_sign_is_read_at_the_statue_the_zone_draws_as_a_piece_of_the_room():
    """Cerulean's gym: the statues are furniture, one two parts in the same cells; one sign stood a row off its statue. Saffron's are two
    cells wide, both signs two rows off."""
    signs = [{"at": [x, 17], "script": "Gym_EventScript_GymStatue"} for x in (6, 10)]
    furniture = [{"name": "alp/statue_A", "cells": [[12, 19]]}, {"name": "alp/statue_B", "cells": [[12, 19]]}, {"name": "alp/statue_C", "cells": [[16, 19]]}]
    cells = {"sign:6,17": (12, 20), "sign:10,17": (15, 21)}
    anchors.statues(place(signs=signs), cells, {}, [], furniture, shut=(shut := []))
    assert cells == {"sign:6,17": (12, 19), "sign:10,17": (16, 19)} and sorted(shut) == [(12, 19), (16, 19)]
    wide = [{"name": "statue_set", "cells": [[29, 57], [30, 57], [33, 57], [34, 57]]}]
    cells = {"sign:6,17": (31, 55), "sign:10,17": (34, 55)}
    anchors.statues(place(signs=signs), cells, {}, [], wide)
    assert cells == {"sign:6,17": (30, 57), "sign:10,17": (34, 57)}


def test_a_computer_read_at_bare_floor_is_read_at_the_zone_s_own_computer():
    """Celadon mansion 3F: the zone draws its computers at the desks; one sign lay two cells off with nothing there. One already at a piece
    stays, and so does a room that draws none."""
    signs = [{"at": [x, 12], "script": "Condo_EventScript_Computer%d" % x} for x in (0, 1)]
    furniture = [{"name": "obj/bm_pc0", "cells": [[8, 21], [8, 22]]}, {"name": "obj/bm_desk02", "cells": [[3, 16]]}]
    cells = {"sign:0,12": (8, 19), "sign:1,12": (3, 17)}
    assert anchors.computers(place(signs=signs), cells, {}, furniture) == ["sign:0,12"]
    assert cells == {"sign:0,12": (8, 23), "sign:1,12": (3, 17)}
    assert anchors.computers(place(signs=signs), {"sign:0,12": (8, 19)}, {}, []) == []


def test_no_later_pass_leaves_a_swimmer_of_fire_red_s_or_of_ours_beside_a_sea_rock(tmp_path):
    """The plan cleared the rocks and the widening put trainers back beside them; our own people never were asked."""
    (tmp_path / "zones").mkdir()
    (tmp_path / "layers").mkdir()
    zone = {"zone": "z", "width": 12, "cells": ["~" * 12] * 3, "rocks": [[2, 1]], "spots": [], "doors": [], "joins": []}
    layer = {"zone": "z", "firered": "sea", "cells": {"npc:1": [3, 1], "npc:416": [1, 0], "npc:2": [9, 1], "sign:0,0": [3, 0]}, "spots": {"npc:1": "s:1"}}
    (tmp_path / "zones" / "z.json").write_text(json.dumps(zone))
    (tmp_path / "layers" / "z.json").write_text(json.dumps(layer))
    assert anchors.off_rocks_world(str(tmp_path)) == ["z: 2 swimmers moved clear of the sea's rocks"]
    got = json.loads((tmp_path / "layers" / "z.json").read_text())
    assert got["cells"]["npc:2"] == [9, 1] and got["cells"]["sign:0,0"] == [3, 0] and "npc:1" not in got["spots"]
    for who in ("npc:1", "npc:416"):
        x, z = got["cells"][who]
        assert abs(x - 2) > 1 or abs(z - 1) > 1
    assert got["cells"]["npc:1"] != got["cells"]["npc:416"]


def test_an_outdoor_pens_pokemon_is_no_place_for_a_person():
    zoo = dict(npc(2, (7, 7), graphics="OBJ_EVENT_GFX_SLOWPOKE"), script="0x0")
    at = place(npcs=[npc(1, (2, 3)), zoo], signs=[{"at": [2, 2]}])
    pen = zone([spot("pen", "person", (3, 2), pokemon="pm0079_00"), spot("board", "sign", (2, 1))])
    made = anchors.anchor(at, pen, (0, 0), (0, 0), pen["walked"])
    assert made.spot_of == {"sign:2,2": "board"} and made.cells["npc:1"] in pen["walked"] and made.cells["npc:1"] != (3, 2)
    for same in (place(npcs=[npc(1, (2, 3)), zoo], indoor=True), place(npcs=[npc(1, (2, 3))])):      # indoors, or no zoo of that kind
        assert anchors.anchor(same, pen, (0, 0), (0, 0), pen["walked"]).spot_of["npc:1"] == "pen"


@pytest.mark.parametrize("stood", [False, True])
def test_a_scenery_pokemon_stands_in_lets_gos_pen_of_its_kind(tmp_path, stood):
    zoo = ["SLOWPOKE", "VOLTORB", "CHANSEY", "KANGASKHAN", "LAPRAS"]
    at = place(npcs=[dict(npc(i + 1, (i, 1), graphics="OBJ_EVENT_GFX_" + g), script="0x0") for i, g in enumerate(zoo)]
               + [dict(npc(6, (6, 1), graphics="OBJ_EVENT_GFX_LAPRAS"), script="PetLapras")])
    spots = []
    for i, n in enumerate((79, 100, 113, 115, 131)):
        s = {"id": "z:person:%d" % i, "kind": "person", "cell": [i + 1, 4], "at": [i + 1.5, 0, 4.5], "pokemon": "pm%04d_00" % n}
        if stood:
            s = {"id": "z:helper:%d" % i, "kind": "helper", "cell": [i + 1, 4], "at": s["at"], "model": s["pokemon"]}
        spots.append(s)
    cells = {"npc:%d" % (i + 1): [i, 6] for i in range(6)}
    os.makedirs(tmp_path / "zones"), os.makedirs(tmp_path / "layers")
    (tmp_path / "zones" / "z.json").write_text(json.dumps({"zone": "z", "cells": ["........"] * 8, "spots": spots}))
    (tmp_path / "layers" / "z.json").write_text(json.dumps({"zone": "z", "firered": "p", "cells": cells, "spots": {"npc:1": "z:person:9"}}))
    assert anchors.penned_world(str(tmp_path), {"p": at})
    layer = json.loads((tmp_path / "layers" / "z.json").read_text())
    left = json.loads((tmp_path / "zones" / "z.json").read_text())["spots"]
    assert [layer["cells"]["npc:%d" % (i + 1)] for i in range(6)] == [[1, 4], [2, 4], [3, 4], [4, 4], [5, 4], [5, 6]]
    if stood:      # the maker had drawn Let's Go's own there: it is not drawn twice
        assert left == [] and layer["spots"] == {}
    else:
        assert layer["spots"] == {"npc:%d" % (i + 1): "z:person:%d" % i for i in range(5)}


def test_a_layer_names_the_creatures_firered_has_in_its_place(tmp_path):
    at = place(npcs=[npc(1, (0, 5), graphics="OBJ_EVENT_GFX_PIDGEY"), npc(2, (4, 4), graphics="OBJ_EVENT_GFX_LASS"),
                     npc(3, (1, 1), graphics="OBJ_EVENT_GFX_PIDGEY")])
    os.makedirs(tmp_path / "layers")
    (tmp_path / "layers" / "z.json").write_text(json.dumps({"zone": "z", "firered": "p", "cells": {}, "also": [{"zone": "z", "firered": "q", "cells": {}}]}))
    anchors.creatures_world(str(tmp_path), {"p": at, "q": place(npcs=[npc(1, (0, 0), graphics="OBJ_EVENT_GFX_MEOWTH")])})
    layer = json.loads((tmp_path / "layers" / "z.json").read_text())
    assert layer["creatures"] == [16] and layer["also"][0]["creatures"] == [52]


def test_a_person_stands_in_no_wall_part_named_with_its_zone():
    grid = ["....#", "....#", "....#"]
    place = {"tiles": [[0] * 5] * 3, "npcs": [{"local_id": 1, "at": [4, 1], "graphics": "OBJ_EVENT_GFX_WORKER_F"}]}
    cells = {"npc:1": (4, 1)}
    walked = {(x, y) for y in range(3) for x in range(4)}
    wall = [{"name": "t001_room/wall_t001", "cells": [[4, 1]]}]
    assert anchors.off_furniture(place, cells, walked, grid, wall, (0, 0)) == ["npc:1"]
    assert cells["npc:1"] == (3, 1)


def test_who_stands_at_the_player_s_side_in_a_scene_stands_there_on_the_made_floor():
    """Oak's lab: FireRed has BLUE at RED's left hand under OAK; ours had him behind a shelf at (9,14) (BUG-5e1a7b80)."""
    place = {"npcs": [{"local_id": 4, "at": [6, 3]}, {"local_id": 8, "at": [5, 4]}]}
    found = type("Found", (), {"walks": [{"actor": 255, "steps": ["up"] * 8, "ends": [((6, 12), (6, 4))]}]})()
    cells = {"npc:4": (13, 13), "npc:8": (9, 14)}
    walked = {(x, y) for x in range(8, 16) for y in range(10, 19)}
    assert anchors.at_the_players_side(place, cells, walked, found) == ["npc:8"] and cells["npc:8"] == (12, 14)
    assert anchors.at_the_players_side(place, cells, walked, found) == []


def test_one_firered_stands_beside_a_trigger_stands_beside_the_made_one():
    """The Fighting Dojo's master: between the two cells that start his battle in FireRed, a row north of both on the made floor, where
    Let's Go's own person stands."""
    fr = place(npcs=[npc(1, (6, 5))], coords=[{"at": [5, 5]}, {"at": [7, 5]}])
    cells = {"npc:1": (7, 4), "trigger:5,5": (6, 5), "trigger:7,5": (8, 5)}
    found = walks.Found([{"actor": 1, "steps": [], "ends": []}], [])
    assert anchors.where_firered_has_them(fr, cells, room(10, 10), found) == ["npc:1"] and cells["npc:1"] == (7, 5)
    assert anchors.where_firered_has_them(fr, cells, room(10, 10), walks.Found([], [])) == [], "nobody turns him: Let's Go's spot"
    walks_too = walks.Found([{"actor": 1, "steps": [], "ends": []}, {"actor": 1, "steps": ["left"], "ends": []}], [])
    assert anchors.where_firered_has_them(fr, cells, room(10, 10), walks_too) == [], "one who walks to the player is not moved"
    cells = {"npc:1": (7, 4), "trigger:5,5": (6, 5), "trigger:7,5": (8, 5)}
    across = [{"events": ["trigger:5,5", "trigger:7,5"], "cells": [[x, 5] for x in range(3, 10)]}]
    assert anchors.where_firered_has_them(fr, cells, room(10, 10), found, laid=across) == [], "a line laid across the floor: nobody stands on it"


def test_the_two_cells_that_flank_a_person_in_firered_flank_him_on_the_made_floor():
    """The Fighting Dojo's made floor: its plan lays the master's two cells one above the other, both at his left, so on the right one's
    scene he turns away from the player. The cells come to him."""
    fr = place(npcs=[npc(1, (6, 5))], coords=[{"at": [5, 5]}, {"at": [7, 5]}])
    found = walks.Found([{"actor": 1, "steps": [], "ends": []}], [])
    cells = {"npc:1": (7, 4), "trigger:5,5": (6, 5), "trigger:7,5": (6, 4)}
    laid = [{"events": ["trigger:5,5"], "cells": [[6, 5]]}, {"events": ["trigger:7,5"], "cells": [[6, 4]]}]
    assert anchors.where_firered_has_them(fr, cells, room(10, 10), found, laid=laid) == ["trigger:5,5", "trigger:7,5"]
    assert (cells["npc:1"], cells["trigger:5,5"], cells["trigger:7,5"]) == ((7, 4), (6, 4), (8, 4))
    assert [t["cells"] for t in laid] == [[[6, 4]], [[8, 4]]], "the line the game reads goes with its cell"
    cells = {"npc:1": (7, 4), "trigger:5,5": (6, 5), "trigger:7,5": (6, 4)}
    assert anchors.where_firered_has_them(fr, cells, room(8, 10), found) == [] and cells["trigger:7,5"] == (6, 4), "no floor at his right: they stay"
    long_ = [{"events": ["trigger:5,5"], "cells": [[5, 5], [6, 5]]}, {"events": ["trigger:7,5"], "cells": [[6, 4]]}]
    assert anchors.where_firered_has_them(fr, cells, room(10, 10), found, laid=long_) == [], "a line across the floor shuts a way: not moved"


def test_a_trigger_a_row_places_is_not_laid_over_by_the_flank():
    """Cerulean's grunt (12-26): rows lay the two steps beside him, the flank drew them back and one fell under his feet."""
    place = {"npcs": [{"local_id": 1, "at": [5, 5]}], "coords": [{"at": [5, 4]}, {"at": [5, 6]}]}
    cells = {"npc:1": (5, 5), "trigger:5,4": (4, 5), "trigger:5,6": (5, 6)}
    walked = {(x, y) for x in range(10) for y in range(10)}
    assert anchors._flanked(place, dict(cells), walked, "npc:1", set(), [], {"trigger:5,4"}) == []
    assert anchors._flanked(place, dict(cells), walked, "npc:1", set(), []) == ["trigger:5,4"]


def test_the_flanked_cells_are_laid_again_after_every_pass_that_moves_a_person(tmp_path):
    """The Dojo again: the plan had him flanked, a later pass moved him a cell north and its line with him, and both cells lay at one side."""
    world = tmp_path
    (world / "layers").mkdir()
    (world / "zones").mkdir()
    (world / "zones" / "z.json").write_text(json.dumps({"cells": ["." * 10] * 10}))
    layer = {"zone": "z", "firered": "dojo", "cells": {"npc:1": [7, 4], "trigger:5,5": [6, 5], "trigger:7,5": [6, 4]}, "stands": [], "trees": [],
             "walks": [{"actor": 1, "steps": []}],
             "triggers": [{"events": ["trigger:5,5"], "cells": [[6, 5]]}, {"events": ["trigger:7,5"], "cells": [[6, 4]]}]}
    (world / "layers" / "z.json").write_text(json.dumps(layer))
    maps = {"dojo": place(npcs=[npc(1, (6, 5))], coords=[{"at": [5, 5]}, {"at": [7, 5]}])}
    assert anchors.flanked_world(str(world), maps) == ["dojo: trigger:5,5, trigger:7,5 laid at the two sides of npc:1"]
    got = json.loads((world / "layers" / "z.json").read_text())
    assert got["cells"] == {"npc:1": [7, 4], "trigger:5,5": [6, 4], "trigger:7,5": [8, 4]}
    assert [t["cells"] for t in got["triggers"]] == [[[6, 4]], [[8, 4]]]
    assert anchors.flanked_world(str(world), maps) == [], "laid once"


def test_a_thing_firered_has_on_something_goes_on_a_part_that_holds_it():
    """A lab's Pokedex set on a chair, a museum's amber on the bare floor."""
    cells = [".....", ".#.#.", "....."]
    place = {"npcs": [{"local_id": 1, "at": [9, 9], "graphics": "OBJ_EVENT_GFX_POKEDEX"},
                      {"local_id": 2, "at": [8, 9], "graphics": "OBJ_EVENT_GFX_OLD_AMBER"}]}
    got = anchors.on_furniture(place, {"npc:1": (1, 1), "npc:2": (2, 2)}, set(), cells, holders={(3, 1)})
    assert got == {"npc:1": (3, 1)}, "off the chair onto the table; one thing to a cell"
    got = anchors.on_furniture(place, {"npc:2": (2, 2)}, set(), cells, holders={(3, 1)})
    assert got == {"npc:2": (3, 1)}, "off the floor onto the table ahead of the nearer chair"
    place["npcs"] = [{"local_id": 3, "at": [9, 9], "graphics": "OBJ_EVENT_GFX_CLIPBOARD"}, {"local_id": 4, "at": [8, 9], "graphics": "OBJ_EVENT_GFX_SS_ANNE"}]
    got = anchors.on_furniture(place, {"npc:3": (2, 2), "npc:4": (0, 2)}, set(), cells, holders={(3, 1)})
    assert got == {"npc:3": (3, 1)}, "a paper lies as a ball does; a ship is no thing to lay down"


def test_the_cells_under_a_body_are_shut_but_for_what_firered_needs():
    floor = {(x, z) for x in range(4) for z in range(3)}
    assert anchors.under_body(floor, [(1, 1), (2, 1)], set()) == [(1, 1), (2, 1)]
    assert anchors.under_body(floor, [(1, 1), (2, 1)], {(2, 1)}) == [(1, 1)], "somebody stands there"
    row = {(x, 0) for x in range(4)}
    assert anchors.under_body(row, [(1, 0)], set()) == [], "the floor would part"
    nook = {(0, 0), (1, 0), (2, 0), (2, 1)}
    assert anchors.under_body(nook, [(2, 0)], {(2, 1)}) == [], "what lies beyond stays reached"


def test_a_person_two_cells_off_is_talked_to_only_across_a_counter():
    """Three Island's biker stands past the CUT tree, as in FireRed; two cells off with no counter between is not talked to, so the tree
    closes no way when he stands a cell farther here."""
    place = {"tiles": ["......."], "cells": [0] * 7, "behaviors": [0] * 7,
             "npcs": [{"local_id": 9, "at": [3, 0], "graphics": "OBJ_EVENT_GFX_CUT_TREE"}, {"local_id": 10, "at": [4, 0], "graphics": "OBJ_EVENT_GFX_BIKER"}]}
    walked = {(x, 0) for x in range(7)}
    cells = {"npc:9": (3, 0), "npc:10": (5, 0)}
    assert anchors.open_ways(place, cells, walked, (0, 0), walked, (0, 0)) == []
    assert cells["npc:9"] == (3, 0)


# A hidden item is no body: a trainer whose own way is shut turns to the floor where one lies (Route 12's Camper, a tree before him).
HIDDEN_PLACE = {'tiles': ['...', '...'], 'npcs': [{'local_id': 7, 'at': [1, 0], 'movement': 'MOVEMENT_TYPE_FACE_DOWN', 'trainer_sight': '1'}]}


def test_a_trainer_before_a_tree_turns_to_the_floor_a_hidden_item_lies_under():
    cells = {'npc:7': (1, 0), 'hidden:0,0': (0, 0)}
    floor = {(0, 0), (1, 0)}        # (1, 1) below him holds a tree
    assert list(anchors.turns(HIDDEN_PLACE, cells, floor, {})) == [('npc:7', 'west')]


def trodden(place, layer):
    """[(person, trigger, cell)] of the layer's step triggers laid on a cell a person of FireRed's stands on, where FireRed has them apart:
    no one can step there and the scene never starts (Cerulean's grunt, 12-26)."""
    at = {"npc:%d" % n["local_id"]: tuple(n["at"]) for n in place.get("npcs", []) if "at" in n}
    cells = layer.get("cells", {})
    stand = {tuple(cells[i]): i for i in at if i in cells}
    out = []
    for name in sorted({e for t in layer.get("triggers", []) for e in t["events"]} | {k for k in cells if k.startswith("trigger:")}):
        fr = tuple(map(int, name.split(":")[1].split(",")))
        rows = [t["cells"] for t in layer.get("triggers", []) if name in t["events"]]
        made = [tuple(c) for row in rows for c in row] or [tuple(cells[name])]
        if all(stand.get(c) and at[stand[c]] != fr for c in made):      # a line with a free cell is still stepped
            out.append((stand[made[0]], name, made[0]))
    return out


def test_a_trigger_laid_on_a_person_is_named():
    place = {"npcs": [{"local_id": 2, "at": [33, 6]}]}
    layer = {"cells": {"npc:2": [41, 10], "trigger:33,5": [41, 10]}, "triggers": []}
    assert trodden(place, layer) == [("npc:2", "trigger:33,5", (41, 10))]
    assert trodden(place, dict(layer, cells=dict(layer["cells"], **{"trigger:33,5": [41, 9]}))) == []


@pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
def test_no_step_trigger_of_a_made_place_lies_under_a_person():
    world = os.environ["FIRERED_MADE_WORLD"]
    _, maps, _, layers = things.read(world, os.path.join(world, "..", "..", "..", "data"))
    bad = ["%s: %s %s under %s %s" % (x["firered"], x["zone"], n, who, c) for x in layers for who, n, c in trodden(maps[x["firered"]], x)]
    assert not bad, "%d: %s" % (len(bad), bad)


def test_a_sign_fire_red_puts_on_a_shut_cell_lies_on_the_piece_north_of_it():
    """A computer, a bookshelf, a floor's sign: FireRed reads it on the thing's own cell. Laid on the floor before the piece, the player
    stood on it and, pressing at the piece, read nothing."""
    width = 6
    cells = [0] * width * 3
    for x in range(5):
        cells[1 * width + x] = 1 << 10      # FireRed's row 1 is shut
    signs = [{"at": [0, 1]}, {"at": [1, 1]}, {"at": [2, 1], "facing": "east"}, {"at": [3, 1]}, {"at": [4, 1]}, {"at": [5, 1]}]
    there = dict(place(signs=signs), indoor=True, tiles=["......"] * 3, cells=cells, behaviors=[0] * width + [0, 0, 0, 0, anchors.COUNTER, 0] + [0] * width)
    laid = {"sign:%d,1" % x: (x, 5) for x in range(6)} | {"npc:1": (3, 4)}
    walled = {(0, 4), (2, 4), (3, 4), (4, 4), (5, 4)}
    walked = {(x, 5) for x in range(6)} | {(1, 4)}
    assert anchors.on_pieces(there, laid, walked, walled) == ["sign:0,1"]
    assert laid["sign:0,1"] == (0, 4)
    assert [laid["sign:%d,1" % x] for x in range(1, 6)] == [(x, 5) for x in range(1, 6)], \
        "floor north; read from the side; the piece is taken; a counter; FireRed walks the cell"
    laid = {"sign:0,1": (0, 5)}
    assert anchors.on_pieces(there, laid, walked, walled, kept={"sign:0,1"}) == [], "a hand row's stays"
    there = dict(there, signs=[{"at": [0, 1]}], indoor=False)
    assert anchors.on_pieces(there, {"sign:0,1": (0, 5)}, walked, walled) == [], "out of doors"
    there["indoor"] = True
    assert anchors.on_pieces(there, laid := {"sign:0,1": (1, 4)}, walked, {(1, 5)}) == ["sign:0,1"], "the one shut cell beside it"
    assert laid["sign:0,1"] == (1, 5)
    assert anchors.on_pieces(there, {"sign:0,1": (1, 4)}, walked, {(1, 5), (0, 4)}) == [], "two, neither north: not told which"


def test_an_outdoor_sign_on_let_s_go_s_own_sign_cell_is_shut_with_floor_to_read_it_from():
    """Let's Go draws a board and marks its talk point; FireRed shuts the sign's cell, so ours is shut too."""
    width = 9
    cells = [0] * width * 3
    for x in range(width):
        cells[width + x] = 1 << 10
    signs = [{"at": [x, 1]} for x in range(8)]
    signs[3]["facing"] = "north"
    there = dict(place(signs=signs), indoor=False, tiles=["........."] * 3, cells=cells, behaviors=[0] * width * 3)
    at = {0: (1, 1), 1: (4, 1), 2: (6, 1), 3: (8, 1), 4: (10, 1), 5: (12, 1), 6: (14, 1), 7: (16, 5)}
    laid = {"sign:%d,1" % x: c for x, c in at.items()}
    walked = {(x, z) for x in range(20) for z in (1, 2)}
    walked -= {(8, 2), (9, 1)}                            # 3 reads from the south only; 
    walked |= {(16, 4), (16, 5), (16, 6)}                 # 7 stands in a passage one wide
    talk = set(at.values())
    talk.discard(at[2])                                   # nothing of Let's Go's stands there
    got = anchors.posts_shut(there, laid, walked, talk, {at[4]})
    assert got == [at[0], at[1], at[5], at[6]], "no talk point; a door or gate; a cell that would cut a passage"


def test_an_item_fire_red_keeps_behind_water_lies_on_water_where_let_s_go_s_ground_joins_it_to_a_door():
    """The S.S. Anne's LAVA COOKIE: FireRed reaches it by SURF alone; on Let's Go's dock it was picked up on foot."""
    w, h = 9, 5
    tiles = ["........."] * h
    cells = [1 << 10] * (w * h)
    for x, y in ((1, 2), (2, 2), (3, 2), (6, 2), (7, 2)):
        cells[y * w + x] = 0
    terrains = [0] * (w * h)
    for x in (4, 5):
        terrains[2 * w + x] = 2
        cells[2 * w + x] = 0
    there = dict(place(), tiles=tiles, cells=cells, terrains=terrains, warps=[{"at": [1, 2]}],
                 hidden_items=[{"at": [7, 2]}, {"at": [3, 2]}])
    laid = {"warp:1,2": (1, 1), "hidden:7,2": (5, 1), "hidden:3,2": (3, 1)}
    walked, water = {(x, 1) for x in range(1, 6)}, {(6, 0), (6, 1), (6, 2)}
    assert anchors.behind_water(there, laid, walked, water) == ["hidden:7,2"]
    assert laid == {"warp:1,2": (1, 1), "hidden:7,2": (6, 1), "hidden:3,2": (3, 1)}, "the item on FireRed's dry side stays"
    assert anchors.behind_water(there, {"warp:1,2": (1, 1), "hidden:7,2": (5, 1)}, walked, set()) == [], "no water here: as it is"


def test_a_thing_on_a_desk_lies_on_the_desk_not_inside_what_stands_there():
    """Oak's two POKeDEXes: one was put on a picture frame's own points, inside it, and one, on the desk's shelf, not drawn at all
    (BUG-5e1a7bde)."""
    dex = "OBJ_EVENT_GFX_POKEDEX"
    # FireRed has them side by side, a cell each: a row of two, which the frame's two points took
    fr = place(npcs=[npc(9, (1, 1), graphics=dex), npc(10, (2, 1), graphics=dex)], tiles=[[0] * 8] * 8, cells=[1 << 10] * 64)
    cells = {"npc:9": (11, 9), "npc:10": (13, 9)}
    furniture = [{"name": "room/desk/desk_01", "cells": [[10, 9], [11, 9]], "at": [11.03, 0.78, 9.44]},
                 {"name": "room/desk/flame02", "cells": [[11, 9]], "at": [11.52, 1.14, 9.47], "points": [[11.41, 0.97, 9.45], [11.63, 0.97, 9.45]]},
                 {"name": "room/desk/shelf_01", "cells": [[12, 9], [13, 9]], "at": [12.99, 0.78, 9.42]},
                 {"name": "room/desk/stationery", "cells": [[10, 9], [11, 9]], "at": [10.95, 1.12, 9.22]},
                 {"name": "room/desk/teaset1", "cells": [[13, 9]], "at": [13.24, 1.04, 9.32]},
                 {"name": "room/desk/bm_book01", "cells": [[13, 9]], "at": [13.67, 1.57, 9.52]}]
    shown = anchors.on_points(fr, cells, furniture)
    assert shown == {}
    # each to the free part of its cell's top: before the frame, and before the cup, clear of the tall books
    # (13.25 lay under the tea cup's saucer, which is wider than the part's middle says: a tenth of a cell further, BUG-5e1a7bde)
    assert anchors.on_tables(fr, cells, furniture, shown) == {"npc:9": [11.15, 0.78, 9.7], "npc:10": [13.15, 0.78, 9.7]}


def test_a_thing_on_a_table_lies_on_the_part_drawn_not_past_its_edge():
    """S.S. Anne's cabin 5: the desk's faces end at x 3.14, its cell list still holds (3, 3): the ball at the cell's middle hung in the air."""
    here = {"tiles": [[0] * 8] * 8, "cells": [1 << 10] * 64, "npcs": [npc(1, (3, 3), graphics="OBJ_EVENT_GFX_ITEM_BALL")]}
    desk = {"name": "made/bm_desk01", "cells": [[2, 3], [3, 3]], "at": [2.65, 0.65, 3.3], "box": [2.16, 2.13, 3.14, 4.47]}
    got = anchors.on_tables(here, {"npc:1": (3, 3)}, [desk], {})
    assert desk["box"][0] <= got["npc:1"][0] <= desk["box"][2], got
