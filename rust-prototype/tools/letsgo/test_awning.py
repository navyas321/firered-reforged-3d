"""gangway-awning: FireRed's striped awnings on the way to the S.S. ANNE stand, and one walks under them."""
import json
import os

import pytest

import harbour_rules
import import_letsgo_field as field
import import_letsgo_rooms as rooms


def world():
    base = os.environ.get("FR3D_GAME_DATA", "")
    path = next((p for p in (os.path.join(base, "data", "world.json"), os.path.join(base, "world.json")) if os.path.isfile(p)), None)
    if path is None:
        pytest.skip("FR3D_GAME_DATA is not set")
    with open(path, encoding="utf-8") as f:
        return {m["id"]: m for m in json.load(f)["maps"]}


def test_every_awning_firered_draws_is_found():
    found = {mid: harbour_rules.awnings(fm) for mid, fm in world().items()}
    assert {k: v for k, v in found.items() if v} == {"vermilion": [(35, 22), (22, 35)], "ssanne_exterior": [(31, 4)]}


def test_one_walks_under_an_awning_between_its_posts(tmp_path):
    fm = {"tiles": ["....."] * 4, "tilesets": ["primary/general", "secondary/vermilion_city"], "cells": [0] * 20}
    fm["cells"][6:9] = harbour_rules.AWNING
    scenes = field.awning_scenes(str(tmp_path), "m", fm, lambda x, z: 0.5)
    assert [s["path"] for s in scenes] == ["letsgo/m_awning_0.glb"]
    size, ys = field.awning_piece(str(tmp_path / "a.glb"))
    assert ys == (0.0, 2.2) or list(ys) == [0.0, 2.2]
    assert size[0] <= 3.01
    lo, _ = rooms.glb_box(str(tmp_path / "a.glb"))
    assert lo[1] == 0.0
