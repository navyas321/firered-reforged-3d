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


def test_a_made_bush_is_a_smooth_rounded_body_with_no_steps(tmp_path):
    """BUG-a03647f9 (seen wrong 12-22): four layers of crossed boxes read as a stack of dark cubes. No face of it is level or an upright riser beside a level one."""
    out = str(tmp_path / "bush.glb")
    size, ys = rooms.bush_piece(out, 1.0, 1.0)
    data = open(out, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    j, binary = json.loads(data[20:20 + n]), data[28 + n:]

    def read(i, fmt):
        a = j["accessors"][i]
        v = j["bufferViews"][a["bufferView"]]
        at, per = v.get("byteOffset", 0) + a.get("byteOffset", 0), struct.calcsize(fmt)
        return [struct.unpack_from(fmt, binary, at + k * per) for k in range(a["count"])]

    ups = []
    for mesh in j["meshes"]:
        for p in mesh["primitives"]:
            pos = read(p["attributes"]["POSITION"], "<3f")
            idx = [i for (i,) in read(p["indices"], "<I")]
            for t in range(0, len(idx), 3):
                a, b, c = (pos[i] for i in idx[t:t + 3])
                u, v = [b[k] - a[k] for k in range(3)], [c[k] - a[k] for k in range(3)]
                nn = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
                length = sum(x * x for x in nn) ** 0.5
                assert length > 1e-9
                ups.append(nn[1] / length)
                mid = [(a[k] + b[k] + c[k]) / 3 for k in range(3)]
                assert nn[0] * mid[0] + nn[1] * (mid[1] - ys[1] / 2) + nn[2] * mid[2] > 0, "wound outwards"
    assert max(ups) < 0.99, "no level face"
    assert len(ups) >= 100 and 0.86 <= size[0] <= 0.94 and 0.55 <= ys[1] <= 0.7 and ys[0] == 0.0, (len(ups), size, ys)


def test_every_bush_cell_is_stood_as_the_bush_and_no_block(tmp_path, monkeypatch):
    """V7: a bush cell of no line of bushes (the Safari Zone's) asks for the hedge's maker too: it takes the bush, not the block."""
    monkeypatch.setattr(rooms, "bush_piece", lambda *a, **k: "bush")
    monkeypatch.setattr(rooms, "hedge_piece", lambda *a, **k: "block")
    fm = dict(tiles=["XX"], cells=[792, 1], tilesets=["a", "b"], bush_metatiles=[792])
    assert rooms.made_fill("hedge", str(tmp_path / "a.glb"), fm, (0, 0)) == "bush"
    assert rooms.made_fill("hedge", str(tmp_path / "b.glb"), fm, (1, 0)) == "block"


def test_a_short_pillar_is_round_and_stands_inside_its_cell(tmp_path):
    """BUG-301412b0 (seen wrong 12-22): the pillar was two crossed blocks, grey faceted steps running into each other. It is one round white post a cell."""
    out = str(tmp_path / "post.glb")
    size, ys = rooms.post_piece(out, 1.0, 1.0)
    data = open(out, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(data[20:20 + n])
    assert max(size[0], size[2]) <= 0.7 and 0.5 <= ys[1] <= 0.65, (size, ys)
    for mesh in j["meshes"]:
        for p in mesh["primitives"]:
            assert j["accessors"][p["attributes"]["POSITION"]]["count"] > 40, "round, not boxes"
            r, g, b = j["materials"][p["material"]]["pbrMetallicRoughness"]["baseColorFactor"][:3]
            assert min(r, g, b) > 0.8, "white"
