"""gangway-awning: FireRed's striped awnings on the way to the S.S. ANNE stand, and one walks under them."""
import json
import os

import pytest

import harbour_rules
import import_letsgo_field as field
import terrain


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
    """As the importer calls it: the map as the importer reads it, its own ground, one scene an awning at its cell."""
    fm = field.world()["vermilion"]
    res, grid = field.sevii_cave_ground(fm, log=lambda *_: None)
    scenes = field.awning_scenes(str(tmp_path), "vermilion", fm, lambda x, z: terrain.sample(res, grid, x, z))
    assert [s["path"] for s in scenes] == ["letsgo/vermilion_awning_0.glb", "letsgo/vermilion_awning_1.glb"]
    for n, (x, z) in enumerate(harbour_rules.awnings(fm)):
        pts = [v for _, t, _ in harbour_rules.triangles_uv(str(tmp_path / ("vermilion_awning_%d.glb" % n))) for v in t]
        xs, ys, zs = ([v[i] for v in pts] for i in (0, 1, 2))
        ground = terrain.sample(res, grid, x + 1, z + 1)
        assert x - 0.52 <= min(xs) and max(xs) <= x + 2.52, (min(xs), max(xs))
        assert abs(min(ys) - ground) < 0.01 and max(ys) - ground > 2.0, (min(ys), max(ys), ground)
        low = [v for v in pts if ground + 0.05 < v[1] < ground + 1.7]
        assert not low, "nothing but the posts stands between the foot and a walker's head: %s" % low[:3]
