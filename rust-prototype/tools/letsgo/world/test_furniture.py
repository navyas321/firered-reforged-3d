"""A room's furniture by its model's own part names (FORM.md, `furniture`); every part here is made up."""
from world import furniture


def square(x, z, y=0.0, side=100.0):
    a, b, c, d = (x, y, z), (x + side, y, z), (x + side, y, z + side), (x, y, z + side)
    return [[a, b, c], [a, c, d]]


def test_each_part_stands_on_the_cells_its_faces_lie_over():
    got = furniture.of([("made/bm_tv01", square(300, 100)), ("made/bm_shelf01", square(500, 100, side=200.0)), ("made/bm_tv01", square(400, 100))],
                       (1, 0), 8, 6)
    assert got == [{"name": "made/bm_shelf01", "cells": [[4, 1], [5, 1], [4, 2], [5, 2]], "at": [5.0, 0.0, 2.0]},
                   {"name": "made/bm_tv01", "cells": [[2, 1], [3, 1]], "at": [3.0, 0.0, 1.5]}]


def test_what_hangs_high_and_what_has_no_name_is_no_piece():
    assert furniture.of([("made/bm_lamp", square(100, 100, y=300.0)), ("", square(100, 100))], (0, 0), 8, 6) == []


def test_a_hash_named_part_takes_its_parent_s_name():
    bones = [{"name": "made_room", "parent": -1}, {"name": "bm_kitchen01", "parent": 0}, {"name": "0123456789abcdef0123", "parent": 1}]
    assert furniture.name_of(bones, 2) == "made_room/bm_kitchen01"
