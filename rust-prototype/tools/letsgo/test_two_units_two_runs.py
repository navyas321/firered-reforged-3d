"""kitchen-stove-tops (BUG-76f6efa9): two like units a row names, standing apart, are two things, one for each of FireRed's runs. A made-up model."""
import import_letsgo_rooms as R
from test_baked_light_table import Galley
from test_own_room_end import U, box

PARTS = [("floor01", "floor01", (0, 16, -0.01, 0, 0, 12)), ("kitchen02_01", "kitchen02_a", (3.0, 5.0, 0.0, 0.95, 7.0, 8.4)),
         ("kitchen02_02", "kitchen02_a", (11.0, 13.0, 0.0, 0.95, 7.0, 8.4))]


class Galleys(Galley):
    def __init__(self):
        super().__init__()
        self.m = {"bones": [{"name": n, "parent": -1} for n, _, _ in PARTS], "textures": [],
                  "materials": [{"name": m, "shader": "s", "maps": []} for _, m, _ in PARTS]}
        self.shapes = [box(*b) for _, _, b in PARTS]
        self.meshes = {0: 1, 1: 1, 2: 1}
        self.inner = ((0.0, 16 * U), (0.0, 12 * U))

    def mdl_under(self, b):
        return [b]


def test_two_like_units_apart_serve_two_runs():
    mdl = Galleys()
    plan = [{"kind": "sink", "cells": [[3, 7], [4, 7], [3, 8], [4, 8]], "size": [1.92, 1.92], "side": "south"},
            {"kind": "sink", "cells": [[11, 7], [12, 7], [11, 8], [12, 8]], "size": [1.92, 1.92], "side": "south"}]
    kinds = {"sink": {"class": "piece", "letsgo": ["kitchen"], "own_parts": ["kitchen02"]}}
    picks = R.own_picks(mdl, plan, kinds, ((0, 16), (0, 12)), "MadeUp_Galley")["sink"]
    assert len(picks) == 2, picks
    assert sorted(p["item"][2] for p in picks.values()) == [1, 2]
