import os

import pytest

import rooms
import things
import zone_form

WORLD = os.environ.get("FIRERED_MADE_WORLD")


def place(rows, warps, npcs):
    width = len(rows[0])
    return {"tiles": [[0] * width] * len(rows), "cells": [0x400 if c == "#" else 0 for r in rows for c in r],
            "warps": [{"at": list(a), "map": "m"} for a in warps], "npcs": [{"local_id": i, "at": list(a)} for i, a in npcs]}


def test_who_stands_in_another_room_goes_to_the_room_his_own_way_leads_to():
    """Silph 11F: the pad's room empty, GIOVANNI in the stairs' room."""
    fr = place(["..#..", "..#..", "..#.."], [(0, 0), (4, 0)], [(3, (1, 2)), (4, (3, 2))])
    walked = {(x, y) for x in (0, 1, 2, 5, 6, 7) for y in range(3)}
    cells = {"warp:0,0": (0, 0), "warp:4,0": (7, 0), "npc:3": (6, 1), "npc:4": (5, 2)}
    assert rooms.own(fr, cells, walked) == ["npc:3"]
    assert cells["npc:3"] == (1, 2) and cells["npc:4"] == (5, 2)
    assert rooms.own(fr, cells, walked) == []


def test_two_rooms_of_firered_s_run_together_are_named():
    fr = place(["..#..", "..#.."], [(0, 0), (4, 0)], [])
    cells = {"warp:0,0": (0, 0), "warp:4,0": (4, 0)}
    assert rooms.run_together(fr, cells, {(x, 0) for x in range(5)}) == [[[(0, 0)], [(4, 0)]]]
    assert rooms.run_together(fr, cells, {(0, 0), (1, 0), (3, 0), (4, 0)}) == []


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_on_every_pad_and_arrow_floor_each_one_lies_in_the_room_firered_s_way_leads_to():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    out = []
    for layer in layers:
        place = maps[layer["firered"]]
        if not layer["firered"].startswith(("silph_co_", "rocket_hideout_", "saffron_gym")):
            continue
        z = zone_form.zone(zones[layer["zone"]])
        ground = z["walked"] | z["water"] | {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
        ground -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        moved = rooms.own(place, {k: tuple(c) for k, c in layer["cells"].items()}, ground, [dict(t) for t in layer.get("triggers", [])])
        if moved:
            out.append((layer["firered"], moved))
    assert not out, out
