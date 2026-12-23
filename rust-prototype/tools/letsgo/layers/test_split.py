"""One FireRed place on two zones (Let's Go cuts some routes): each zone takes the part of the place its size is of the whole."""
import split

PLACE = {"tiles": [[0] * 10 for _ in range(40)], "cells": [0] * 400, "behaviors": [0] * 400,
         "npcs": [{"local_id": 1, "at": [2, 5]}, {"local_id": 2, "at": [2, 29]}], "signs": [], "hidden_items": [], "coords": [],
         "warps": [{"map": "made_hut", "at": [3, 29]}],
         "connections": [{"map": "made_north", "direction": "up"}, {"map": "made_south", "direction": "down"}]}


def zone(zone_id, height, join_to):
    return {"zone": zone_id, "width": 10, "cells": ["." * 10] * height, "joins": [{"to": join_to}] if join_to else []}


def test_two_zones_cut_the_place_in_proportion_the_side_read_from_their_joins():
    zones = {"low": zone("low", 10, "z_south"), "top": zone("top", 30, None)}
    got = split.parts(PLACE, ["low", "top"], zones, {"z_south": "made_south"})
    assert [n["local_id"] for n in got["top"]["npcs"]] == [1, 2], "30 of 40 rows are the north zone's"
    assert got["low"]["npcs"] == [] and got["low"]["warps"] == []
    assert [c["map"] for c in got["top"]["connections"]] == ["made_north"]
    assert [c["map"] for c in got["low"]["connections"]] == ["made_south"]
    assert got["top"]["walked_part"] == (0, 0, 10, 30) and got["low"]["walked_part"] == (0, 30, 10, 40)


def test_zones_with_no_join_to_a_neighbour_of_the_place_are_not_guessed():
    zones = {"low": zone("low", 10, None), "top": zone("top", 30, None)}
    assert split.parts(PLACE, ["low", "top"], zones, {}) is None


def test_a_join_across_the_places_length_says_nothing_of_the_cut():
    """The real route4: route3 lies under its west end, so that zone's join points down while the cut runs across."""
    place = dict(PLACE, connections=PLACE["connections"] + [{"map": "made_side", "direction": "left"}])
    zones = {"a": zone("a", 30, "z_side"), "b": zone("b", 10, "z_south")}
    got = split.parts(place, ["a", "b"], zones, {"z_side": "made_side", "z_south": "made_south"})
    assert got["a"]["walked_part"] == (0, 0, 10, 30) and "made_side" in [c["map"] for c in got["a"]["connections"]]


def test_two_places_on_one_zone_share_it_along_their_way():
    """Route 21: FireRed's north and south are Let's Go's one zone; the north one comes first, each as long as its own."""
    north = {"tiles": [[0] * 10] * 30, "connections": [{"map": "made_south", "direction": "down"}]}
    south = {"tiles": [[0] * 10] * 10, "connections": [{"map": "made_north", "direction": "up"}]}
    got = split.shared({"made_south": south, "made_north": north}, {"width": 12, "cells": ["." * 12] * 80})
    assert got == {"made_north": (0, 0, 12, 60), "made_south": (0, 60, 12, 80)}


def test_the_cut_never_splits_a_trigger_line():
    """Route 23's badge check: its line's cells lay in both halves and no half could part the way."""
    place = dict(PLACE, coords=[{"at": [1, y]} for y in (28, 29, 30, 31, 32)])
    zones = {"low": zone("low", 10, "z_south"), "top": zone("top", 30, None)}
    got = split.parts(place, ["low", "top"], zones, {"z_south": "made_south"})
    halves = [[tuple(c["at"]) for c in got[z]["coords"]] for z in ("top", "low")]
    assert halves == [[], [(1, 28), (1, 29), (1, 30), (1, 31), (1, 32)]], "the cut goes to the line's nearer end"
    assert got["top"]["walked_part"] == (0, 0, 10, 28) and got["low"]["walked_part"] == (0, 28, 10, 40)
