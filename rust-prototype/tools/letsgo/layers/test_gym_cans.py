"""Vermilion Gym: FireRed's fifteen cans are Let's Go's fifteen bins, a sign each. The gym statue's sign, which took the last bin in the
spot order (a person stood on its own statue's spot), goes to its statue; the bin it leaves goes to the can that had none."""
import json
import os

import pytest

import anchors
import things


def test_the_bin_a_statue_s_sign_leaves_goes_to_the_can_that_had_none():
    place = {"tiles": [[0] * 14] * 24, "cells": [0x400 if (x, y) in {(7, 17), (9, 10)} else 0 for y in range(24) for x in range(14)],
             "signs": [{"at": [7, 17], "script": "X_EventScript_GymStatue"}, {"at": [9, 10], "script": "X_EventScript_TrashCan5"}]}
    spots = [{"id": "z:a:13", "kind": "sign", "cell": [10, 18]}]
    cells, spot_of = {"sign:7,17": (10, 18), "sign:9,10": (8, 13)}, {"sign:7,17": "z:a:13"}
    anchors.statues(place, cells, spot_of, spots, [{"name": "x/statue_set", "cells": [[12, 22]]}])
    assert cells == {"sign:7,17": (12, 22), "sign:9,10": (10, 18)} and spot_of == {"sign:9,10": "z:a:13"}


@pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
def test_the_made_gym_holds_fifteen_cans_on_fifteen_bins():
    world = os.environ["FIRERED_MADE_WORLD"]
    _, maps, zones, layers = things.read(world, os.path.join(world, "..", "..", "..", "data"))
    layer = next(x for x in layers if x["firered"] == "vermilion_gym")
    cans = [tuple(layer["cells"]["sign:%d,%d" % tuple(s["at"])]) for s in maps["vermilion_gym"]["signs"] if "TrashCan" in s["script"]]
    zone = zones[layer["zone"]]
    assert len(cans) == len(set(cans)) == 15
    assert not [c for c in cans if zone["cells"][c[1]][c[0]] == "."], "a can lies on its bin, never on open floor"
