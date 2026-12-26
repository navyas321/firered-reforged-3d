"""No hand row walls a cell beside a doorway a gate shuts (the Mansion's (20,11) outlived the wide barrier it lay under)."""
import json
import os

import pytest

import gates
import things

HERE = os.path.dirname(os.path.abspath(__file__))


@pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
def test_no_hand_wall_stands_beside_a_shut_doorway():
    world = os.environ["FIRERED_MADE_WORLD"]
    _, _, zones, layers = things.read(world, os.path.join(world, "..", "..", "..", "data"))
    said = []
    for layer in layers:
        path = os.path.join(HERE, "rows", layer["zone"] + ".json")
        if not os.path.isfile(path):
            continue
        with open(path, encoding="utf-8") as f:
            rowed = {tuple(c) for r in json.load(f)["rows"] if r.get("what") == "wall" for c in r.get("block", ())}
        beside = {c for kind, c in gates.seen_and_shut(layer, zones[layer["zone"]]) if kind == "wall"}
        said += [(layer["zone"], c) for c in sorted(rowed & beside)]
    assert said == []
