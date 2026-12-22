"""The doorway up at the back of a gate (BUG-ad83c165 row 12): the way through in a doorway's frame gets the dark opening in the notch's back face."""
import os

import import_letsgo_rooms as R  # noqa: E402


def gate():
    """Five cells by three: the back wall, then the doorway's frame with its way through at (2, 1), then floor."""
    w = 5
    solid = lambda x, z: 1 << 10 if z == 0 or z == 1 and x != 2 else 0
    cells = [solid(x, z) | (0x11 if z == 1 and x in (1, 2, 3) else 0x01) for z in range(3) for x in range(w)]
    return {"source": "MadeUp_Gate", "tiles": ["." * w] * 3, "cells": cells, "behaviors": [0] * len(cells), "tilesets": ["primary/made", "secondary/made"],
            "warps": [{"at": [2, 1]}, {"at": [2, 2]}]}


TABLE = {"rows": [{"tileset": "primary/made", "ids": ["011"], "kind": "doorway"}]}


def test_the_way_through_a_doorway_gets_its_dark_opening(tmp_path):
    got = R.doorway_ways(gate(), TABLE, [], "MadeUp_Gate", str(tmp_path), "made_up")
    assert [(e["at"], e["turn"], e["scale"]) for e in got] == [([2.5, 1], 0, 1.0)], got      # on the notch's back face, not the door mat's warp
    assert os.path.getsize(os.path.join(str(tmp_path), os.path.basename(got[0]["path"]))) > 0
