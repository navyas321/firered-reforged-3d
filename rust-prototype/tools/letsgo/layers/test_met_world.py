"""The made world's own files hold no trainer or item ball that the rule of met.py cannot put where he is met (so a later change to the layers
cannot wall one in unseen). Read in memory, nothing is written; skipped where no made world stands (CI)."""
import json
import os

import pytest

import audience
import met
import pads
import standing_world

# FIRERED_MADE_WORLD names the made `world` folder, as for every other test of a made world (read as a run's root, all of these skipped)
WORLD = os.environ.get("FIRERED_MADE_WORLD") or os.path.join(*[os.path.dirname(os.path.abspath(__file__))] + [".."] * 5 + ["runs", "fixer2-w8", "assets", "letsgo", "world"])
DATA = os.path.join(WORLD, "..", "..", "..", "data")


@pytest.mark.skipif(not os.path.isdir(os.path.join(WORLD, "layers")), reason="no made world here")
def test_every_trainer_and_item_ball_of_the_made_world_can_be_met_once_the_layers_have_run():
    with standing_world.reading(WORLD):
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
def test_the_gyms_stands_of_the_made_world_seat_97_and_none_on_a_walked_cell():
    with standing_world.reading(WORLD):
        with open(os.path.join(DATA, "world.json"), encoding="utf-8") as f:
            maps = {m["id"]: m for m in json.load(f)["maps"]}
        zones, arrivals = met._zones(WORLD)
        if not any(s.get("sits") for z, zone in zones.items() if "gym" in z for s in zone.get("spots", []) if s.get("pose", "").startswith("chairwait")):
            pytest.skip("this world was read before the seats named who sits on them")
        seated, on_a_path = 0, []
        for name in sorted(os.listdir(os.path.join(WORLD, "layers"))):
            if "gym" not in name or not name.endswith(".json"):
                continue
            with open(os.path.join(WORLD, "layers", name), encoding="utf-8") as f:
                data = json.load(f)
            for layer in [data] + data.get("also", []):
                if layer["firered"] not in maps or layer["zone"] not in zones:
                    continue
                found = audience.seats(zones[layer["zone"]], layer)
                walked = met._walked(layer, zones[layer["zone"]], arrivals, maps[layer["firered"]])[1]
                seated += len(found)
                on_a_path += [(layer["zone"], s["spot"]) for s in found if tuple(s["cell"]) in walked]
        assert (seated, on_a_path) == (97, [])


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
