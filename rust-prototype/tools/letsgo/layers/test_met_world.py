"""The made world's own files hold no trainer or item ball that the rule of met.py cannot put where he is met (so a later change to the layers
cannot wall one in unseen). Read in memory, nothing is written; skipped where no made world stands (CI)."""
import json
import os

import pytest

import met
import pads

RUN = os.environ.get("FIRERED_MADE_WORLD") or os.path.join(*[os.path.dirname(os.path.abspath(__file__))] + [".."] * 5 + ["runs", "fixer2-w8"])
WORLD, DATA = os.path.join(RUN, "assets", "letsgo", "world"), os.path.join(RUN, "data")


@pytest.mark.skipif(not os.path.isdir(os.path.join(WORLD, "layers")), reason="no made world here")
def test_every_trainer_and_item_ball_of_the_made_world_can_be_met_once_the_layers_have_run():
    with open(os.path.join(DATA, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    zones, arrivals = met._zones(WORLD)
    left = []
    for name in sorted(os.listdir(os.path.join(WORLD, "layers"))):
        if name.endswith(".json"):
            with open(os.path.join(WORLD, "layers", name), encoding="utf-8") as f:
                data = json.load(f)
            for layer in [data] + data.get("also", []):
                if layer["firered"] not in maps or layer["zone"] not in zones:
                    continue
                place, zone = maps[layer["firered"]], zones[layer["zone"]]
                if met.unmet(place, zone, layer, arrivals):
                    pads.keep_rooms(place, zone, layer)
                    met.mend(place, zone, layer, arrivals)
                    left += [(layer["firered"], i, why) for i, why in met.unmet(place, zone, layer, arrivals)]
    assert left == []


@pytest.mark.skipif(not os.path.isdir(os.path.join(WORLD, "layers")), reason="no made world here")
def test_no_person_of_the_made_world_walls_a_scripted_walk_of_the_player():
    zones, _ = met._zones(WORLD)
    left = []
    for name in sorted(os.listdir(os.path.join(WORLD, "layers"))):
        if name.endswith(".json"):
            with open(os.path.join(WORLD, "layers", name), encoding="utf-8") as f:
                data = json.load(f)
            left += [(layer["firered"], *w) for layer in [data] + data.get("also", []) if layer["zone"] in zones for w in met.walled(zones[layer["zone"]], layer)]
    assert left == []

