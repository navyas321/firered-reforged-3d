"""Gates on made-up scripts and a made-up zone: FireRed's set-tile commands give the cells, the zone's object spots the piece."""
import gates
import walks
from test_walks import build, place


def tile(x, y, shut):
    return ("setmetatile", (2, x), (2, y), (2, 9), (2, shut))


def test_every_cell_a_map_script_sets_is_named_the_load_script_too():
    field = build({"Made_OnLoad": [tile(3, 2, 0), tile(4, 2, 0), ("end",)]})
    found = walks.read(place(), field)
    assert found.tiles == {(3, 2): {0}, (4, 2): {0}} and {(3, 2), (4, 2)} <= set(found.named)


def test_the_cells_that_open_or_shut_are_one_gate_tied_to_the_door_beside_it():
    walked = {(x, y) for x in range(8) for y in range(8)} - {(3, 2), (4, 2)}
    tiles = {(3, 2): {0}, (4, 2): {0}, (6, 6): {0}}  # (6, 6) stays walked: paint, no gate
    named = [[3, 2, 13, 12], [4, 2, 14, 12], [6, 6, 16, 16]]
    door = {"id": "z:object:0", "kind": "object", "model": "made_door01.gfbmdl", "cell": [13, 11], "at": [13.5, 0.0, 11.5], "turn": 90}
    tree = {"id": "z:object:1", "kind": "object", "model": "iaigiri_tree01.gfbmdl", "cell": [13, 12], "at": [13.5, 0.0, 12.5]}
    assert gates.lay(tiles, named, {"spots": [tree, door]}, walked) == [{"cells": [[13, 12], [14, 12]], "model": "made_door01.gfbmdl", "spot": "z:object:0", "at": [13.5, 0.0, 11.5], "turn": 90}]


def test_a_gate_with_no_piece_is_named_not_skipped():
    walked = {(x, y) for x in range(8) for y in range(8)}
    assert gates.lay({(1, 1): {1}}, [[1, 1, 5, 5]], {"spots": []}, walked) == [{"cells": [[5, 5]], "model": None, "make": "barrier"}]


def test_a_gate_the_zone_has_no_piece_for_says_what_is_made_there():
    """FireRed's beams, barriers and card doors where Let's Go has none: a thing to see, named by the place's own tiles."""
    walked = {(x, y) for x in range(8) for y in range(8)}
    got = gates.lay({(1, 1): {1}, (3, 3): {1}}, [[1, 1, 5, 5], [3, 3, 7, 7]], {"spots": []}, walked, ["primary/building", "secondary/vermilion_gym"])
    assert [g["make"] for g in got] == ["electric_beam", "electric_beam"]
    assert gates.lay({(1, 1): {1}}, [[1, 1, 5, 5]], {"spots": []}, walked)[0]["make"] == "barrier", "a tileset with no name of its own still shuts with something"


def test_what_shuts_outdoors_in_the_islands_is_rock():
    assert [gates.made(["secondary/sevii_islands_%s" % n]) for n in ("123", "67")] == ["rock_barrier"] * 2
