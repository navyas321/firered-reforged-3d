"""How a cut tree stands on its cell: Let's Go's turn and place, else turned from a wall beside it (D-1743). Made-up zones."""
import poses
import zone_form


def data(rows, spots=()):
    return {"cells": rows, "spots": [dict({"kind": "object", "model": "iaigiri_tree01.gfbmdl", "scale": [1, 1, 1]}, **s) for s in spots]}


OPEN = ["....."] * 5


def test_a_tree_on_lets_go_s_cell_takes_its_turn_and_place():
    got = poses.of(data(OPEN, [{"id": "t", "cell": [2, 2], "at": [2.25, 1.0, 2.0], "turn": 90.0}]), [(2, 2), (2, 1)])
    assert got == [{"cell": [2, 2], "turn": 90.0, "off": [-0.25, -0.5]}, {"cell": [2, 1], "turn": 90.0, "off": [-0.25, 0.5]}]


def test_a_tree_beside_a_shut_cell_turns_and_moves_half_a_cell_off_it():
    rows = ["....."] * 2 + ["...#.", ".#...", ".#.#."]
    assert poses.of(data(rows), [(2, 2)]) == [{"cell": [2, 2], "turn": 90.0, "off": [-0.5, 0.0]}]
    assert poses.of(data(rows), [(2, 3)]) == [{"cell": [2, 3], "turn": 90.0, "off": [0.5, 0.0]}]
    assert poses.of(data(rows), [(2, 4)]) == [{"cell": [2, 4], "turn": 90.0, "off": [0.0, 0.0]}], "shut on both sides: turned, not moved"


def test_a_tree_in_the_open_stands_as_it_did():
    assert poses.of(data(["....."] * 2 + ["~...^", "..#..", "....."]), [(2, 2), (4, 4), (0, 0)]) == []


def test_the_layers_read_let_s_go_s_cut_trees_as_a_zone_file_names_them():
    made = data(OPEN, [{"id": "t", "cell": [2, 2], "at": [2.25, 1.0, 2.0], "turn": 90.0}])
    made.update(zone="z", width=5, doors=[], joins=[])
    assert zone_form.zone(made)["cut_trees"] == [{"id": "t", "cell": (2, 2), "at": [2.25, 1.0, 2.0], "turn": 90.0}]
