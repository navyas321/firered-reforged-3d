"""Every statue one presses is pressed: its sign lies on the statue's own cell, and that cell is shut (the made world)."""
import os

import pytest

import things

WORLD = os.environ.get("FIRERED_MADE_WORLD")


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_statue_s_sign_lies_on_a_shut_cell_with_floor_before_it():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    bad = []
    for layer in layers:
        zone = zones[layer["zone"]]
        floor = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
        floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        for sign in maps[layer["firered"]].get("signs", []):
            cell = layer["cells"].get("sign:%d,%d" % tuple(sign["at"]))
            if cell is None or not str(sign.get("script", "")).endswith(("EventScript_Statue", "EventScript_GymStatue")):
                continue
            x, z = cell
            if (x, z) in floor or not floor & {(x + 1, z), (x - 1, z), (x, z + 1)}:
                bad.append((layer["firered"], sign["at"], tuple(cell)))
    assert not bad, "%d: %s" % (len(bad), bad)
