"""Every map of the game has a made place but the named ones, read from a made world: FIRERED_MADE_WORLD names its `world` folder, else the
read skips. (Here and not with the made places' tests under world/: the maps are FireRed's, which the layers alone read.)"""
import glob
import json
import os

import pytest

WORLD = os.environ.get("FIRERED_MADE_WORLD")
# by design: the Centres' upper floors (D-1543) and the ring of roads round Saffron, which no walk reaches
NO_PLACE = {"saffron_connection"} | {town + "_center_2f" for town in (
    "viridian", "pewter", "route4", "cerulean", "vermilion", "route10", "lavender", "celadon", "fuchsia", "saffron", "cinnabar", "indigo",
    "one_island", "two_island", "three_island", "four_island", "five_island", "six_island", "seven_island")}


def read(*path):
    with open(os.path.join(*path), encoding="utf-8") as f:
        return json.load(f)


def unplaced(ids, layers):
    """The maps of `ids` that no layer of `layers` is the made place of."""
    have = {part.get("firered") for layer in layers for part in (layer, *layer.get("also", ()))}
    return sorted(set(ids) - have)


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_map_has_a_made_place_but_the_named_ones():
    ids = [m["id"] for m in read(WORLD, "..", "..", "..", "data", "world.json")["maps"]]
    assert set(unplaced(ids, [read(p) for p in glob.glob(os.path.join(WORLD, "layers", "*.json"))])) == NO_PLACE


def test_a_map_with_no_made_place_is_caught():
    layers = [dict(firered="route21_north", also=[dict(firered="route21_south")]), dict(zone="forest001")]
    assert unplaced(["route21_north", "route21_south", "pallet"], layers) == ["pallet"]
