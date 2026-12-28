"""BUG-893e1a13, Silph 7F: ours hung right above the room's own telephone. Where the room's own hangs, it answers and ours is not hung; a
FireRed telephone elsewhere in the room still has ours, at a hand's height and clear of what the wall wears. All places made up."""
import acts
from test_acts import FLOOR, GRID, room
from world import made_furniture

TAKEN = {"warp:3,4": (3, 4)}
FACES = [{"z": 1.0, "from": 0.0, "to": 7.0, "top": 3.0, "taken": []}]
OWN = [{"name": "made_obj/bm_extension01_grp/extension01_09", "cells": [[5, 0]]}]


def lay(marks, furniture, faces=FACES):
    return acts.lay(room(marks), GRID, [], {}, TAKEN, FLOOR, (3, 4), (3, 4), None, furniture, faces)


def test_the_room_s_own_telephone_beside_it_answers_and_ours_is_not_hung():
    got, _ = lay({(5, 0): 0x96}, OWN)
    assert got and "hang" not in got[0], got
    zone = {"spots": [], "furniture": OWN}
    assert made_furniture.lacking([{"cell": got[0]["cell"], "behavior": 0x96}], zone) == []


def test_a_telephone_far_from_the_room_s_own_is_ours_at_a_hand_s_height():
    got, _ = lay({(1, 0): 0x96}, OWN)
    assert got and "hang" in got[0] and got[0]["hang"][2] >= 0.75, got
    zone = {"spots": [], "furniture": OWN}
    assert made_furniture.lacking([{"cell": [1, 0], "behavior": 0x96}], zone) == [((1, 0), 0x96)]


def test_ours_hangs_clear_of_what_the_wall_wears():
    faces = [dict(FACES[0], taken=[[0.0, 1.45, 0.8, 1.2, "plate01_1"]])]
    got, _ = lay({(1, 0): 0x96}, [], faces)
    x0, x1 = got[0]["hang"][:2]
    assert x0 >= 1.45 + acts.PHONE_GAP - 1e-6 and got[0]["hang"][2] >= 0.75 and got[0]["hang"][3] <= 1.3, got
