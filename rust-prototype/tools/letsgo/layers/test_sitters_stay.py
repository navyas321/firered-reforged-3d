"""BUG-5e1a7c80, seen wrong again: the camera judge moved a sitter off his chair after the layer was written, and he stayed in `sits`: he sat
cross-legged on the air. The layer as the whole maker writes it is what is asked."""
import json
import os

import numpy as np

import import_letsgo_world as stage
import sight
from test_import_letsgo_world import fakes, game
from test_sight import BOX, box, judged, npc, place_of, zone_of


def test_the_judge_leaves_a_sitter_on_his_seat():
    zone, wall = zone_of(30, 30), box(11.0, 14.0, 15.0, 15.3, 1.8)
    zone["furniture"] = [dict(name="chair05_01", cells=[[12, 14]])]
    layer = {"cells": {"npc:1": [12, 14]}, "sits": ["npc:1"]}
    _, (moved, _) = judged(zone, place_of(30, 30, [npc(1, (12, 14), "WORKER_M")]), layer, wall, BOX)
    assert moved == [] and layer["cells"]["npc:1"] == [12, 14]


def test_after_every_step_whoever_has_no_seat_under_him_stands(tmp_path):
    read, lay, add, make, _ = fakes([])
    zone = {"zone": "c", "cells": ["......"] * 3, "furniture": [{"name": "bm_sofa03_1/sofa03_01", "cells": [[1, 1]]}],
            "spots": [{"id": "c:person:0", "cell": [3, 1], "pose": "chairwait01"}]}
    layer = {"zone": "c", "firered": "c", "cells": {"npc:1": [1, 1], "npc:2": [2, 2], "npc:3": [3, 1], "npc:4": [4, 2]}, "spots": {"npc:3": "c:person:0"},
             "sits": ["npc:1", "npc:2", "npc:3", "npc:4"], "seat_sitters": ["npc:1", "npc:2", "npc:3", "npc:4"],
             "also": [{"zone": "c", "firered": "c", "cells": {"npc:9": [5, 2]}, "sits": ["npc:9"]}]}

    def dress(second, world, say):
        for sub, data in (("zones", zone), ("layers", layer)):
            os.makedirs(os.path.join(world, sub), exist_ok=True)
            with open(os.path.join(world, sub, "c.json"), "w") as f:
                json.dump(data, f)
        return []
    out = game(tmp_path)
    stage.make("romfs", out, say=lambda line: None, steps=(read, lay, add, make, dress))
    with open(os.path.join(out, "world", "layers", "c.json")) as f:
        got = json.load(f)
    assert got["sits"] == ["npc:1", "npc:3"] and got["also"][0]["sits"] == [], got
    assert got["seat_sitters"] == ["npc:1", "npc:2", "npc:3", "npc:4"]
