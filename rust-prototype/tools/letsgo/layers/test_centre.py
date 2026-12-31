"""The Centers' one rule (owner: "Add PC only"): the nurse behind the counter at the heal spot, a made PC at the counter's east end."""
import json
import os

import pytest

import anchors
import centre

WORLD = os.environ.get("FIRERED_MADE_WORLD")

WALKED = {(x, z) for x in range(2, 14) for z in range(3, 11)} - {(x, z) for x in range(4, 9) for z in range(3, 7)}
NURSE = {"local_id": 1, "at": [7, 2], "graphics": "OBJ_EVENT_GFX_NURSE"}


def zone():
    return {"walked": set(WALKED), "spots": [{"id": "h", "kind": "heal", "cell": (7, 7)}, {"id": "n", "kind": "person", "cell": (7, 5)},
                                              {"id": "o", "kind": "person", "cell": (12, 5)}]}


def test_the_nurse_takes_the_spot_behind_the_counter_at_the_heal_spot_and_the_one_there_takes_hers():
    plan = anchors.Anchored({"npc:1": (12, 5), "npc:2": (7, 5)}, {"npc:1": "o", "npc:2": "n"}, [])
    pc = centre.lay({"npcs": [NURSE]}, zone(), plan)
    assert plan.cells == {"npc:1": (7, 5), "npc:2": (12, 5)} and plan.spot_of == {"npc:1": "n", "npc:2": "o"}
    assert pc == {"cell": (9, 4), "from": (9, 5)}, "the first floor cell east of the counter, used from the one below it"


def test_a_zone_with_no_heal_spot_is_no_center():
    z = zone()
    z["spots"] = z["spots"][1:]
    plan = anchors.Anchored({"npc:1": (12, 5)}, {"npc:1": "o"}, [])
    assert centre.lay({"npcs": [NURSE]}, z, plan) is None and plan.cells == {"npc:1": (12, 5)}


DESK = {(x, z) for x in range(10, 16) for z in range(3, 7)}
PC = {"cell": (12, 4), "from": (12, 5)}


def test_the_cell_the_desk_lies_over_is_shut_where_no_walk_needs_it():
    """The Centers' PC is two cells wide on one: the cell east of it is shut under it."""
    assert centre.under(PC, DESK - {(12, 4)}, (), [(13, 3)]) == (13, 4)


def test_a_cell_already_shut_or_needed_is_left_alone():
    walked = DESK - {(12, 4)}
    assert centre.under(PC, walked - {(13, 4)}, (), ()) is None, "FireRed shuts it already"
    assert centre.under(PC, walked, [(13, 4)], ()) is None, "somebody or something is there"
    assert centre.under(PC, {(12, 5), (13, 5), (13, 4), (13, 3)}, (), ()) is None, "the only way on"
    assert centre.under(PC, walked, (), [(13, 4)]) is None, "a thing one talks to"
    assert centre.under(PC, {(12, 5), (13, 5), (13, 4)}, (), [(14, 4)]) is None, "the only side a thing is faced from"


def test_a_nurse_with_no_machine_of_let_s_go_has_one_stood_at_the_two_cells_on_her_left():
    """One Island's Center and the Trainer Tower's lobby: FireRed's nurse turns left to the machine."""
    place, spots = {"npcs": [NURSE]}, zone()["spots"]
    assert centre.healer(place, spots, {"npc:1": (7, 2)}, {(x, 4) for x in range(3, 9)}) == [4, 2]
    assert 4 + 1 + 2.1 <= 7.2, "the machine's screen, 4.2 wide about the middle of its two cells, ends at her left side: she is not in it"
    assert centre.healer(place, spots + [{"kind": "object", "model": "pc_machine.gfbmdl", "cell": (6, 1)}], {"npc:1": (7, 2)}, set()) is None
    assert centre.healer({"npcs": []}, spots, {}, set()) is None
    assert centre.healer(place, spots, {"npc:1": (7, 2)}, {(5, 2)}) is None, "nothing stands on a cell one walks"
    assert centre.healer(place, spots, {"npc:1": (7, 2)}, {(4, 2)}) is None


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
@pytest.mark.parametrize("name", ["one_island_center", "trainer_tower_lobby"])
def test_a_made_room_s_nurse_is_talked_to_from_the_counter_s_front_and_the_machine_stands_clear_of_her(name):
    with open(os.path.join(WORLD, "layers", name + ".json"), encoding="utf-8") as f:
        layer = json.load(f)
    with open(os.path.join(WORLD, "zones", name + ".json"), encoding="utf-8") as f:
        zone = json.load(f)
    floor = {(x, y) for y, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."}
    floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
    x, z = layer["cells"]["npc:1"]
    front = (x, z + 2)
    assert (x, z + 1) not in floor and front in floor, "the counter, and the floor in front of it"
    seen = {tuple(c) for k, c in layer["cells"].items() if k.startswith("warp:")}
    todo = list(seen)
    while todo:
        a, b = todo.pop()
        for c in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)):
            if c in floor and c not in seen:
                seen.add(c)
                todo.append(c)
    assert front in seen, "reached from the door"
    assert layer["healer"][0] <= x - 3, "the machine's screen, 4.2 wide about its two cells' middle, ends at her left side"



def test_nobody_is_left_standing_where_the_pc_is_used(tmp_path):
    """BUG-5e1a7c7b: PEWTER's JIGGLYPUFF, SAFFRON's woman and FOUR ISLAND's gentleman stood on the one cell the PC answers from."""
    os.makedirs(tmp_path / "layers")
    os.makedirs(tmp_path / "zones")
    layer = {"zone": "z", "firered": "town_center", "pc": {"cell": [3, 0], "from": [3, 1]}, "cells": {"npc:1": [3, 1], "npc:2": [2, 1]},
             "spots": {"npc:1": "s1", "npc:2": "s2"}, "blocked": [{"cell": [4, 0], "what": "under the computer"}]}
    (tmp_path / "layers" / "z.json").write_text(json.dumps(layer), encoding="utf-8")
    (tmp_path / "zones" / "z.json").write_text(json.dumps({"cells": ["#....#", "......", "......"]}), encoding="utf-8")
    assert centre.front_world(str(tmp_path)) == ["z: npc:1 moved off the cell the PC is used from"]
    got = json.loads((tmp_path / "layers" / "z.json").read_text(encoding="utf-8"))
    assert got["cells"] == {"npc:1": [4, 1], "npc:2": [2, 1]}, "the nearest floor that is nobody's and shuts nothing"
    assert got["spots"] == {"npc:2": "s2"} and centre.front_world(str(tmp_path)) == []
