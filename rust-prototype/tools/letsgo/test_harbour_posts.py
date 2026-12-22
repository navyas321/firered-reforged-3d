"""harbour-posts (BUG-cc58659f): Vermilion's two harbour posts stand on FireRed's bases, out of every cell a surfer passes."""
import json
import os
import tempfile

import pytest

import harbour_rules
import import_letsgo_field as field


def world():
    base = os.environ.get("FR3D_GAME_DATA", "")
    path = next((p for p in (os.path.join(base, "data", "world.json"), os.path.join(base, "world.json")) if os.path.isfile(p)), None)
    if path is None:
        pytest.skip("FR3D_GAME_DATA is not set")
    with open(path, encoding="utf-8") as f:
        return {m["id"]: m for m in json.load(f)["maps"]}


def test_the_two_bases_are_found_and_nothing_passes_them():
    maps = world()
    assert {k: harbour_rules.harbour_posts(m) for k, m in maps.items() if harbour_rules.harbour_posts(m)} == {"vermilion": [(20, 33), (25, 33)]}
    fm = maps["vermilion"]
    for x, z in harbour_rules.harbour_posts(fm):
        assert all((fm["cells"][(z + j) * 48 + x + i] >> 10) & 3 for i in (0, 1) for j in (0, 1))


def test_lets_go_s_own_post_fills_its_two_by_two_and_stands_from_the_bed():
    romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
    if not os.path.isdir(romfs):
        pytest.skip("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
    fm = field.world()["vermilion"]      # the map as the importer reads it
    with tempfile.TemporaryDirectory() as work:
        out = os.path.join(work, "out")
        os.makedirs(out)
        scenes = field.harbour_post_scenes(out, "vermilion", fm, field.Models(romfs, work))
        assert [os.path.basename(s["path"]) for s in scenes] == ["vermilion_post_0.glb", "vermilion_post_1.glb"]
        for n, (x, z) in enumerate([(20, 33), (25, 33)]):
            pts = [v for _, t, _ in harbour_rules.triangles_uv(os.path.join(out, "vermilion_post_%d.glb" % n)) for v in t]
            xs, ys, zs = ([v[i] for v in pts] for i in (0, 1, 2))
            assert x - 0.52 <= min(xs) and max(xs) <= x + 1.52 and z - 0.52 <= min(zs) and max(zs) <= z + 1.52, (min(xs), max(xs), min(zs), max(zs))
            assert max(xs) - min(xs) >= 1.8 and min(ys) < -0.5 and max(ys) > 2.0, (min(ys), max(ys))
