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


def test_the_cut_lies_on_the_rocks_the_model_draws_where_it_can(monkeypatch):
    maps, zones, layers = town()
    zones["z"]["cells"] = ["~~~.~~~.~~~", "~~~.~~~.~~~", "~~~.~~~.~~~"]
    monkeypatch.setattr(parted, "drawn", lambda world, zone: {(5, 0), (5, 1), (5, 2)})
    parted.keep(maps, zones, layers, "w")
    assert {tuple(b["cell"]) for b in layers[0]["blocked"]} == {(5, 0), (5, 1), (5, 2)}


def test_the_edge_into_the_next_map_is_guarded_though_the_run_lays_no_layer_of_it():
    """Route 20's east edge leads to Route 19, which a run of Cinnabar alone does not lay: the rock left that edge to both sides."""
    place = {"connections": [{"direction": "right", "map": "next"}]}
    zones = {"z": {"cells": ["~~~"], "joins": [{"to": "y", "side": "east", "offset": [3, 0]}]}, "y": {"cells": ["~~"]}}
    assert parted.side_cells(place, "east", {"z": {(2, 0)}}, {"z": (0, 0)}, zones, []) == {(2, 0)}
