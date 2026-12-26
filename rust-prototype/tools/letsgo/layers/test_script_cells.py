"""A cell a switch or door script writes solid is laid on a cell of its own gate, on rock, or nowhere: never on open floor, where the game
would shut it with nothing drawn (BUG-5e1a7bbd)."""
import json
import os

import pytest

import gates
import things
import walks

WORLD = os.environ.get("FIRERED_MADE_WORLD")
# FireRed's (6,12) of the League's rooms is the landing of the stairs: the layer's own `warp:6,12` lays it there, which no `named` row
# takes back (the game reads the event's id first).
LANDINGS = {("league_lorelei", (6, 12)), ("league_bruno", (6, 12)), ("league_agatha", (6, 12))}


def test_a_solid_script_cell_is_never_laid_on_open_floor_off_its_gate():
    layer = {"gates": [{"cells": [[1, 1]]}], "named": [[10, 10, 1, 1], [10, 11, 2, 1], [10, 12, 3, 1], [10, 13, 4, 1]]}
    out = gates.unwritten(layer, [".....", "....#"], {(10, 10), (10, 11), (10, 13)})
    assert out == [[10, 11, 2, 1]] and layer["named"] == [[10, 10, 1, 1], [10, 12, 3, 1], [10, 13, 4, 1]], "on its gate, never written, on rock: kept"


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_made_room_lays_a_solid_script_cell_on_open_floor():
    data = os.path.join(WORLD, "..", "..", "..", "data")
    _, maps, zones, layers = things.read(WORLD, data)
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    said = []
    for layer in layers:
        for part in [layer] + layer.get("also", []):
            name = part.get("firered")
            if name not in maps:
                continue
            solid = {c for c, bits in walks.read(maps[name], field).tiles.items() if 1 in bits}
            if not solid:
                continue
            rows = zones[part["zone"]]["cells"]
            gate = {tuple(c) for g in part.get("gates", []) for c in g["cells"]}
            said += [(name, (n[0], n[1]), (n[2], n[3])) for n in part.get("named", [])
                     if (n[0], n[1]) in solid and (n[2], n[3]) not in gate and rows[n[3]][n[2]] != "#" and (name, (n[0], n[1])) not in LANDINGS]
    assert not said, "%d on open floor: %s" % (len(said), said)
