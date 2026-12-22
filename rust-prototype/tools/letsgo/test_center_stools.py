"""center-grey-slab (BUG-af6fc074): the Pokemon Centers' stools are seats in their own colour on legs, not a flat grey slab under RED. A made-up room with a
yellow and a blue stool, to the end of the rooms step."""
import os

import import_letsgo_rooms as R
import room_cover
from test_counter_bodies import NAME, made_room


def test_a_stool_is_the_colour_its_kind_names_and_stands_on_legs(tmp_path, monkeypatch):
    plan = [{"kind": k, "cells": [[x, 2]], "size": [0.84, 0.84], "side": "south"} for x, k in ((2, "walked yellow stool"), (4, "walked blue stool"))]
    entry = made_room(tmp_path, monkeypatch, plan, walked=True)
    for kind, colour in (("walked yellow stool", R.STOOL_COLOURS["yellow"]), ("walked blue stool", R.STOOL_COLOURS["blue"])):
        path = str(tmp_path / "out" / "rooms" / os.path.basename(entry["pieces"][kind]["path"]))
        j, _, prims = room_cover._glb_prims(path)
        got = {p[1]: j["materials"][p[0]["material"]]["pbrMetallicRoughness"]["baseColorFactor"] for p in prims}
        assert all(abs(a - b) < 0.01 for a, b in zip(got["pad"], colour)), (kind, got)
        legs = [v for p in prims if p[1] == "legs" for t in p[4] for v in t]
        assert legs and max(v[1] for v in legs) >= 0.15
