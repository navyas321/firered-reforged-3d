import parted


def town():
    """A route whose two cave doors FireRed parts with a wall; the made zone has open water there."""
    rows = ["~~~.###.~~~"] * 3
    place = {"id": "r", "map_type": "MAP_TYPE_ROUTE", "tiles": ["a" * 11] * 3, "cells": [0x0C00 if c == "#" else 0 for r in rows for c in r],
             "behaviors": [0] * 33, "terrains": [2 if c == "~" else 0 for r in rows for c in r], "connections": [], "npcs": [], "signs": [], "hidden_items": [], "coords": [],
             "warps": [{"at": [3, 1], "map": "cave_1f"}, {"at": [7, 1], "map": "cave_1f"}]}
    maps = {"r": place, "cave_1f": {"map_type": "MAP_TYPE_UNDERGROUND"}}
    zones = {"z": {"cells": ["~~~.~~~.~~~"] * 3}}
    layer = {"zone": "z", "firered": "r", "cells": {"warp:3,1": [3, 1], "warp:7,1": [7, 1]}}
    return maps, zones, [layer]


def test_a_cave_firered_makes_the_only_way_stays_it():
    maps, zones, layers = town()
    got = parted.keep(maps, zones, layers)
    assert [(p, a, b) for p, a, b, n in got if n] == [("r", "warp:3,1", "warp:7,1")]
    shut = {tuple(b["cell"]) for b in layers[0]["blocked"]}
    assert all((5, z) in shut for z in range(3)), shut


def test_two_doors_into_a_house_are_left_alone():
    maps, zones, layers = town()
    maps["cave_1f"]["map_type"] = "MAP_TYPE_INDOOR"
    assert parted.keep(maps, zones, layers) == [] and "blocked" not in layers[0]


def test_the_edge_into_the_next_map_is_guarded_though_the_run_lays_no_layer_of_it():
    """Route 20's east edge leads to Route 19, which a run of Cinnabar alone does not lay: the rock left that edge to both sides."""
    place = {"connections": [{"direction": "right", "map": "next"}]}
    zones = {"z": {"cells": ["~~~"], "joins": [{"to": "y", "side": "east", "offset": [3, 0]}]}, "y": {"cells": ["~~"]}}
    assert parted.side_cells(place, "east", {"z": {(2, 0)}}, {"z": (0, 0)}, zones, []) == {(2, 0)}


def reached(zones, layers, start, goal):
    """world-ways' question over the joined zones: the made cells walked or surfed from `start`, the layer's rocks shut."""
    shut = {tuple(b["cell"]) for b in layers[0].get("blocked", [])}
    cells = {(x, y) for y, row in enumerate(zones["z"]["cells"]) for x, c in enumerate(row) if c in ".~"} - shut
    ox, oy = zones["z"]["joins"][0]["offset"]
    cells |= {(x + ox, y + oy) for y, row in enumerate(zones["y"]["cells"]) for x, c in enumerate(row) if c in ".~"}
    seen, todo = {start}, [start]
    for x, y in todo:
        for dx, dy in parted.STEPS:
            c = (x + dx, y + dy)
            if c in cells and c not in seen:
                seen.add(c)
                todo.append(c)
    return goal in seen


def test_the_next_map_along_the_top_is_no_way_round_the_cave():
    """Route 20 surfed round Seafoam (BUG-5e1a7b77): Route 19's zone is joined to the east and also lies along the top, where cells step
    into it upwards; only the cells that stepped over the east side were counted."""
    maps, zones, layers = town()
    maps["r"]["connections"] = [{"direction": "right", "map": "next"}]
    zones["z"]["cells"] = ["~~~~~~~~~~~", "~~~~~~~~~~~", "~~~.~~~.~~~"]      # open water above the doors, as round Seafoam
    for cell in layers[0]["cells"].values():
        cell[1] = 2
    zones["z"]["joins"] = [{"to": "y", "side": "east", "offset": [0, -1]}]
    zones["y"] = {"cells": ["~~~~~~~~~~~~~~", "           ~~~", "           ~~~", "           ~~~"]}
    parted.keep(maps, zones, layers)
    assert not reached(zones, layers, (3, 2), (7, 2)), layers[0].get("blocked")
    assert reached(zones, layers, (7, 2), (12, 1)), "the east door keeps its way to the next map"
