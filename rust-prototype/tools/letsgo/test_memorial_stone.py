"""BUG-11fe8806: the Memorial Pillar was a stack of bare grey blocks on lawn. FireRed draws one tall tapering stone on a patch of sand."""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import game_data  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))


def made(tmp_path):
    with open(game_data.data_file("world.json", PROTO), encoding="utf-8") as f:
        fm = {m["id"]: m for m in json.load(f)["maps"]}["memorial_pillar"]
    out = str(tmp_path / "stone.glb")
    rooms.made_fill("memorial", out, fm, [8, 42])
    data = open(out, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(data[20:20 + n])
    parts = {}
    for mesh in j["meshes"]:
        for p in mesh["primitives"]:
            a = j["accessors"][p["attributes"]["POSITION"]]
            v = j["bufferViews"][a["bufferView"]]
            raw = struct.unpack_from("<%df" % (a["count"] * 3), data, 28 + n + v.get("byteOffset", 0) + a.get("byteOffset", 0))
            m = j["materials"][p["material"]]
            parts[m["name"]] = ([raw[i:i + 3] for i in range(0, len(raw), 3)], "baseColorTexture" in m["pbrMetallicRoughness"])
    return parts


def test_the_stone_is_one_body_narrowing_from_foot_to_top_over_its_six_cells(tmp_path):
    parts = made(tmp_path)
    assert set(parts) == {"stone", "sand"}
    stone, pictured = parts["stone"]
    assert pictured, "in a stone picture"
    levels = sorted({round(v[1], 3) for v in stone})
    widths = [(max(v[0] for v in stone if round(v[1], 3) == y) - min(v[0] for v in stone if round(v[1], 3) == y),
               max(v[2] for v in stone if round(v[1], 3) == y) - min(v[2] for v in stone if round(v[1], 3) == y)) for y in levels]
    assert levels[0] == 0.0 and levels[-1] >= 2.9
    assert all(b[0] < a[0] and b[1] < a[1] for a, b in zip(widths, widths[1:])), "no step: every level up is narrower"
    assert widths[0][0] > 1.8 and widths[0][1] > 2.8, "its foot fills the two cells by three (x 8..9, z 41..43)"


def test_the_sand_lies_under_it_where_firered_draws_sand(tmp_path):
    sand, pictured = made(tmp_path)["sand"]
    assert pictured
    # x 7..10, z 41..44 of the map, from the middle left cell (8, 42), a finger inside the patch's edge
    assert [round(min(v[0] for v in sand), 2), round(max(v[0] for v in sand), 2)] == [-1.45, 2.45]
    assert [round(min(v[2] for v in sand), 2), round(max(v[2] for v in sand), 2)] == [-1.45, 2.45]
    assert max(v[1] for v in sand) <= 0.05
