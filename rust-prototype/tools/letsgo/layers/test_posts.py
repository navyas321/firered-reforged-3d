"""A beam's posts stand in the wall past the gate's end, never on the floor (gates.posts)."""
import gates

ZONE = {"cells": ["       ", "#.....#", "#.....#", "       "], "spots": []}


def test_a_post_beside_a_gate_goes_into_the_way_s_wall():
    tiles = {(1, 1): {1}, (2, 1): {0, 1}, (3, 1): {0, 1}, (4, 1): {1}}
    named = [[1, 1, 2, 2], [2, 1, 2, 1], [3, 1, 3, 1], [4, 1, 4, 2]]
    gate = gates.lay(tiles, named, ZONE, {(0, 0)}, watched=())
    made = {(n[0], n[1]): (n[2], n[3]) for n in named}
    ground = {(x, z) for z, row in enumerate(ZONE["cells"]) for x, c in enumerate(row) if c == "."}
    assert made[(1, 1)] not in ground and made[(4, 1)] not in ground, made
    assert len(gate) == 1 and all(tuple(c) in ground for c in gate[0]["cells"])
