"""FireRed's ways that have no Let's Go door (R4: each by its kind's rule, none by hand)."""
import anchors
import doors

ROOM = {(x, y) for x in range(12) for y in range(2, 12)}


def place(*warps):
    return {"warps": [{"at": list(at), "map": to} for at, to in warps]}


def plan(cells, unplaced):
    return anchors.Anchored(dict(cells), {}, list(unplaced))


def test_a_second_door_to_one_place_close_by_shares_lets_gos_one():
    p = plan({"warp:1,11": (1, 11)}, ["warp:2,9"])
    made = doors.lay(place(((1, 11), "made_out"), ((2, 9), "made_out")), {"walked": ROOM}, p, {"warp:2,9": []}, {})
    assert made == [] and p.cells["warp:2,9"] == (1, 11) and p.unplaced == []


def test_where_lets_go_has_the_way_from_the_other_side_only_the_door_is_made_where_that_one_puts_one_down():
    p = plan({}, ["warp:5,12"])
    made = doors.lay(place(((5, 12), "made_before")), {"walked": ROOM}, p, {"warp:5,12": [(6, 4)]}, {})
    assert p.cells["warp:5,12"] == (6, 4) and made == [{"cell": (6, 4), "to": "made_before", "event": "warp:5,12"}]


def test_any_other_door_is_made_in_the_wall_where_firereds_stood_from_what_is_anchored():
    """An added place (a lift, a house Let's Go lacks): a made door in the north wall."""
    p = plan({"npc:1": (6, 6)}, ["warp:8,1"])
    fr = place(((8, 1), "made_lift"))
    fr["npcs"] = [{"local_id": 1, "at": [6, 4]}]
    made = doors.lay(fr, {"walked": ROOM}, p, {"warp:8,1": []}, {"npc:1": (6, 4)})
    assert p.cells["warp:8,1"] == (8, 2) and made[0]["cell"] == (8, 2) and p.unplaced == []


def test_the_two_ends_of_a_way_take_let_s_go_s_door_together():
    """Route 16's gate: the road's lower door kept Let's Go's door and the house's upper one did, so the upper way put one out below
    and the Fly house was never reached."""
    def warps(*pairs):
        return {"warps": [{"at": list(a), "map": m, "to": list(b)} for a, m, b in pairs]}

    fr = {"road": dict(warps(((0, 0), "gate", (1, 0)), ((0, 9), "gate", (1, 9))), connections=[{"map": "x"}]),
          "gate": warps(((1, 0), "road", (0, 0)), ((1, 9), "road", (0, 9)))}
    road = ("road", {"warp:0,9": (5, 5), "warp:0,0": (5, 1)}, [{"cell": (5, 1), "to": "gate", "event": "warp:0,0"}])
    gate = ("gate", {"warp:1,0": (2, 2), "warp:1,9": (3, 3)}, [{"cell": (3, 3), "to": "road", "event": "warp:1,9"}])
    doors.agree([road, gate], fr)
    assert gate[1] == {"warp:1,9": (2, 2), "warp:1,0": (3, 3)} and gate[2] == [{"cell": (3, 3), "to": "road", "event": "warp:1,0"}]
    assert road[1] == {"warp:0,9": (5, 5), "warp:0,0": (5, 1)} and road[2][0]["event"] == "warp:0,0"
    was = [dict(gate[1]), list(road[2])]
    doors.agree([road, gate], fr)
    assert [dict(gate[1]), list(road[2])] == was, "ways that agree are left"


def test_a_way_anchored_on_a_shut_cell_with_no_door_there_gets_a_made_door_before_it():
    """Five Isle's Rocket Warehouse: its warp lay on a shut cell and nothing led in."""
    place = {"warps": [{"at": [2, 1], "map": "warehouse"}, {"at": [5, 1], "map": "house"}, {"at": [6, 6], "map": "back"}]}
    walked = {(x, y) for x in range(8) for y in range(2, 8)}
    zone = {"walked": walked, "spots": [{"kind": "warp", "cell": (5, 1), "to": "zh"}]}
    cells = {"warp:2,1": (2, 1), "warp:5,1": (5, 1), "warp:6,6": (6, 6)}
    made = []
    got = doors.unled(place, zone, cells, made, {"house": ["zh"], "warehouse": ["zw"], "back": ["zb"]}, {"warp:6,6"})
    assert got == [{"cell": (2, 2), "to": "warehouse", "event": "warp:2,1"}] and made == got and cells["warp:2,1"] == (2, 2)


def test_only_a_door_of_fire_red_s_gets_a_leaf():
    """Silph Co.: single green doors stood before walls where FireRed has stairs and warp pads."""
    place = {"tiles": [[0] * 3], "behaviors": [0x69, 0x6B, 0x67]}
    made = [{"cell": (0, 0), "event": "warp:0,0"}, {"cell": (1, 0), "event": "warp:1,0"}, {"cell": (2, 0), "event": "warp:2,0"}]
    doors.marked(place, made)
    assert [d.get("mark", True) for d in made] == [True, False, False]


def test_no_leaf_is_made_beside_let_s_go_s_own_lift_door():
    """The lifts (rooms-wave1-loose, BUG-20759543): a green door stood free before Let's Go's own lift doors. Within a cell of a door
    Let's Go's room holds, FireRed's leaf is not laid; farther off it is, so no way is left with no door at all."""
    place = {"tiles": [[0] * 9], "behaviors": [0x69] * 9}
    made = [{"cell": (x, 0), "event": "warp:%d,0" % x} for x in (1, 4, 7)]
    room = {"spots": [{"kind": "object", "cell": [2, 0], "model": "t007r08_door02.gfbmdl"}, {"kind": "object", "cell": [7, 0], "model": "bm_plant01.gfbmdl"}],
            "furniture": [{"name": "room/bm_elevator01_4/elevator01_04", "cells": [[4, 1]]}, {"name": "room/bm_elevator01_4/elevator_floor_04", "cells": [[7, 1]]}]}
    doors.marked(place, made, room)
    assert [d.get("mark", True) for d in made] == [False, False, True]
