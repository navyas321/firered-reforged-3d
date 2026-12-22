"""BUG-747379c7: the goods beside Two Island's stall were bare grey boxes: a made thing took the average colour of FireRed's tile, which is mostly the grass round it.
A stall's things wear their kind's own colours."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as rooms  # noqa: E402
import room_cover  # noqa: E402
import tile_colour  # noqa: E402


def colours(path):
    j = room_cover._glb_prims(path)[0]
    return [tuple(round(c, 2) for c in m["pbrMetallicRoughness"]["baseColorFactor"]) for m in j["materials"]]


def test_the_stalls_things_keep_their_own_colours_whatever_the_tiles_average(monkeypatch, tmp_path):
    monkeypatch.setattr(tile_colour, "cell_rgb", lambda *a: (0.55, 0.6, 0.52, 1.0))      # the grass-green grey of the tile
    fm = dict(cells=[0], tiles=["X"])
    for made in ("crate", "pot", "basket", "awning", "pole"):
        got, plain = str(tmp_path / (made + ".glb")), str(tmp_path / (made + "_plain.glb"))
        rooms.made_fill(made, got, fm, (0, 0))
        {"crate": rooms.crate_piece, "pot": rooms.barrel_piece, "basket": rooms.basket_piece, "awning": rooms.awning_piece, "pole": rooms.pole_piece}[made](
            plain, *(2 * [0.8 if made in ("crate", "pot") else 1.0]))
        assert colours(got) == colours(plain), made
    kerb = str(tmp_path / "kerb.glb")
    rooms.made_fill("kerb", kerb, fm, (0, 0))
    plain = str(tmp_path / "kerb_plain.glb")
    rooms.kerb_piece(plain, 1.0, 1.0)
    assert colours(kerb) != colours(plain), "a stone thing keeps the colour of its own stone"
