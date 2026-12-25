import os

import pytest

import anchors
import zone_form

import things

WORLD = os.environ.get("FIRERED_MADE_WORLD")


def place(name, rows, **more):
    width = len(rows[0])
    flat = "".join(rows)
    base = {"id": name, "tiles": [[0] * width for _ in rows], "cells": [0x400 if c == "#" else 0 for c in flat], "behaviors": [0] * len(flat),
            "terrains": [0] * len(flat), "npcs": [], "warps": [], "coords": [], "signs": [], "hidden_items": [], "connections": []}
    return dict(base, **more)


def zone(rows):
    return {"zone": "z", "width": len(rows[0]), "cells": rows, "spots": [], "doors": [{"id": "z:door:0", "cells": [[0, 0]], "to": "y"}], "joins": []}


def test_a_thing_is_counted_where_one_walks_to_it_and_named_where_one_does_not():
    ball = {"local_id": 1, "at": [3, 0], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"}
    brace = {"at": [2, 0], "underfoot": True}
    maps = {"a": place("a", ["....."], npcs=[ball], hidden_items=[brace], warps=[{"at": [0, 0], "map": "b"}], signs=[{"at": [4, 0]}])}
    layer = {"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [4, 1], "hidden:2,0": [2, 1]}}
    rows = {r[2]: (r[0], r[3]) for r in things.census(maps, {"z": zone([".....", "..#.#", "....."])}, [layer])}
    assert rows == {"warp:0,0": ("warp", "carried"), "npc:1": ("item ball", "carried"), "hidden:2,0": ("hidden item", "not reached"),
                    "sign:4,0": ("sign", "missing")}


def test_a_sign_beside_a_door_two_cells_wide_is_measured_from_its_nearer_cell():
    town = place("town", ["....."], warps=[{"at": [1, 0], "map": "lab"}], indoor=False)
    layer = {"zone": "z", "cells": {"warp:1,0": [1, 0]}}
    zones = {"z": {"doors": [{"cells": [[1, 0], [2, 0]]}]}}
    assert not things.off_door(town, [3, 0], [(layer, (5, 0))], zones)
    assert things.off_door(town, [3, 0], [(layer, (6, 0))], zones)


def test_a_way_is_a_warp_one_steps_on_and_a_made_door_carries_it():
    a = place("a", ["..."], warps=[{"at": [0, 0], "map": "b"}, {"at": [1, 0], "map": "c"}, {"at": [2, 0], "map": "d"}], behaviors=[0x61, 0x69, 0])
    maps = {"a": a, "b": place("b", ["."]), "c": place("c", ["."]), "d": place("d", ["."])}
    zones = {"z": zone(["..."]), "y": zone(["."])}
    layers = [{"zone": "z", "firered": "a", "doors_made": [{"cell": [1, 0], "to": "c", "event": "warp:1,0"}]}, {"zone": "y", "firered": "b"}]
    got = {r[2]: r[3] for r in things.ways(maps, zones, layers)}
    assert got == {"a>b": "carried", "a>c": "carried"}, "the third is only landed on"


def test_a_lift_s_made_door_is_a_way_in_to_what_only_the_lift_reaches():
    ball = {"local_id": 1, "at": [4, 0], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"}
    maps = {"a": place("a", ["....."], npcs=[ball], warps=[{"at": [2, 0], "map": "a_elevator"}]), "a_elevator": place("a_elevator", ["."])}
    layer = {"zone": "z", "firered": "a", "cells": {"warp:2,0": [2, 0], "npc:1": [4, 0]}, "blocked": [{"cell": [1, 0]}],
             "doors_made": [{"cell": [2, 0], "to": "a_elevator", "event": "warp:2,0"}]}
    rows = {r[2]: r[3] for r in things.census(maps, {"z": zone(["....."])}, [layer])}
    assert rows["npc:1"] == "carried" and rows["warp:2,0"] == "carried"


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_nothing_of_firered_s_is_dropped_from_the_made_world():
    lost = [r for r in things.all_of(WORLD, os.path.join(WORLD, "..", "..", "..", "data")) if r[3] != things.CARRIED]
    assert not lost, "%d of FireRed's things: %s" % (len(lost), lost[:20])


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_nobody_on_the_made_world_cuts_an_arrow_floor():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    cut = []
    for layer in layers:
        data = zones[layer["zone"]]
        movers = zone_form.movers([s for s in data.get("spots", []) if s.get("kind") == "mover"]).movers
        walk = {(x, z) for z, row in enumerate(data["cells"]) for x, c in enumerate(row) if c in ".~"} | {tuple(c) for c in layer.get("open", [])}
        walk -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        ways = [(c[0] + x, c[1] + z) for d in data.get("doors", []) for c in d["cells"] for x, z in anchors.STEPS]
        cells = {k: tuple(v) for k, v in layer["cells"].items()}
        stood = {tuple(s["cell"]) for s in data.get("spots", []) if s.get("kind") == "mover"}      # arrows and ice alike
        stood |= {cells["warp:%d,%d" % tuple(w["at"])] for w in maps[layer["firered"]].get("warps", []) if "warp:%d,%d" % tuple(w["at"]) in cells}
        own = {"npc:%d" % n["local_id"] for n in maps[layer["firered"]].get("npcs", []) if any(n["at"] == w["at"] for w in maps[layer["firered"]].get("warps", []))}      # FireRed has him on a way himself
        cut += [(layer["firered"], k) for k, c in cells.items() if k.startswith("npc:") and c in stood and k not in own]
        cut += [(layer["firered"], who) for who in anchors.off_lanes(maps[layer["firered"]], cells, walk, movers, [c for c in ways if c in walk])]
    assert not cut, "on an arrow's lane: %s" % cut
