"""gangway-awning: FireRed's striped awnings on the way to the S.S. ANNE stand, and one walks under them."""
import json
import os

import pytest

import game_data
import harbour_rules
import import_letsgo_field as field
import terrain

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

def world():
    path = game_data.data_file("world.json", PROTO)
    if not os.path.isfile(path):
        pytest.skip("no made game data (FR3D_GAME_DATA)")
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


def test_the_awnings_roof_is_named_for_the_games_fade_and_its_top_faces_out(tmp_path):
    """vermilion-awning-hides-red (BUG-1dde2cdc): the made roof one walks under thins between the camera and RED (cutaway.rs made_roof reads the `roof` name), and
    its top is wound outwards: wound in, the double-sided face was lit from below and the white and pale blue stripes showed grey."""
    import json
    import struct
    import harbour_rules
    field.awning_piece(str(tmp_path / "a.glb"))
    data = open(tmp_path / "a.glb", "rb").read()
    names = [m["name"] for m in json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])["materials"]]
    assert sorted(n for n in names if n.startswith("roof_")) == ["roof_blue", "roof_front_blue", "roof_front_white", "roof_white"], names
    tops = 0
    for mat, t, _ in harbour_rules.triangles_uv(str(tmp_path / "a.glb")):
        if mat.startswith("roof_") and all(abs(v[1] - 2.2) < 1e-4 for v in t):
            (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
            assert (bz - az) * (cx - ax) - (bx - ax) * (cz - az) > 0, ("wound in", mat, t)
            tops += 1
    assert tops
