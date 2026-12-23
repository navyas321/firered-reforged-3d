"""FireRed's furniture that answers by its cell's behaviour, given a cell of Let's Go's room (D-1540). All places made up."""
import acts

W = 7


def room(marks):
    """A FireRed room: a wall along the north, and `marks` {cell: behaviour} on it."""
    cells = [0x3400 if i < W else 0x3000 for i in range(W * 5)]
    behaviors = [0] * (W * 5)
    for (x, y), b in marks.items():
        behaviors[y * W + x] = b
    return {"id": "made_room", "tiles": ["a" * W] * 5, "cells": cells, "behaviors": behaviors, "npcs": [], "signs": [], "coords": [], "warps": [{"at": [3, 4], "map": "made_town"}]}


GRID = ["#######", "#.....#", "#.....#", "#.....#", "###.###"]
FLOOR = {(x, y) for x in range(W) for y in range(1, 5)}


def lay(marks, spots=(), taken=None, grid=GRID):
    place = room(marks)
    return acts.lay(place, grid, list(spots), {}, taken or {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None)


def test_lets_go_s_own_answer_spot_takes_the_first_piece_met_and_a_long_piece_answers_along_its_length():
    got, left = lay({(1, 0): 0x81, (2, 0): 0x81}, [{"id": "z:a:0", "kind": "a", "cell": [4, 0]}])
    assert got == [{"cell": [4, 0], "behavior": 0x81, "from": [1, 0]}, {"cell": [3, 0], "behavior": 0x81, "from": [2, 0]}] and left == []


def test_with_no_answer_spot_a_piece_stands_on_the_wall_where_it_stood_in_firered():
    got, left = lay({(5, 0): 0x9a})
    assert got == [{"cell": [5, 0], "behavior": 0x9a, "from": [5, 0]}] and left == []


def test_a_cell_that_holds_something_is_not_taken_and_a_room_with_no_wall_names_what_it_could_not_place():
    got, _ = lay({(5, 0): 0x9a}, taken={"warp:3,4": (3, 4), "sign:5,0": (5, 0)})
    assert got[0]["cell"] != [5, 0]
    got, left = lay({(5, 0): 0x9a}, grid=["......." for _ in range(5)])
    assert got == [] and left == [{"behavior": 0x9a, "from": [5, 0]}]


def test_the_television_answers_one_who_faces_north_so_its_cell_has_floor_south_of_it():
    grid = ["#######", "#...#.#", "#...###", "#.....#", "###.###"]
    got, _ = lay({(5, 0): 0x86}, grid=grid)
    x, z = got[0]["cell"]
    assert grid[z + 1][x] == "."


def test_a_center_s_made_pc_is_not_named_twice():
    place = room({(5, 0): 0x83})
    assert acts.lay(place, GRID, [], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), {"cell": [5, 0]}) == ([], [])
