"""BUG-b8ba6bc4: the made hedge and the made round bush are flat dark green blocks (Route 24, Pewter, Fuchsia's pens, Green Path): their solids asked for no
picture. They carry a leaf picture."""
import io
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pytest  # noqa: E402

import import_letsgo_rooms as rooms  # noqa: E402


@pytest.mark.parametrize("piece", ["hedge_piece", "bush_piece"])
def test_a_made_hedge_is_drawn_with_a_leaf_picture(tmp_path, piece):
    out = str(tmp_path / "piece.glb")
    getattr(rooms, piece)(out, 1.0, 1.0)
    data = open(out, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(data[20:20 + n])
    assert j.get("images"), "no picture in the file"
    for mesh in j["meshes"]:
        for p in mesh["primitives"]:
            assert "baseColorTexture" in j["materials"][p["material"]]["pbrMetallicRoughness"]
            uv = j["accessors"][p["attributes"]["TEXCOORD_0"]]
            assert uv["count"] == j["accessors"][p["attributes"]["POSITION"]]["count"]


def test_the_leaf_picture_is_leaves_of_several_greens_that_tiles(tmp_path):
    from PIL import Image
    path = rooms.leaf_picture(str(tmp_path))
    im = Image.open(path).convert("RGB")
    px = list(im.getdata())
    assert len(set(px)) >= 3 and all(g > r and g > b for r, g, b in set(px))
    first = open(path, "rb").read()
    assert open(rooms.leaf_picture(str(tmp_path)), "rb").read() == first, "the same every run"
