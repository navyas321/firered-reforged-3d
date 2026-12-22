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


def test_the_wooden_posts_and_the_white_pillar_keep_their_own_colours(monkeypatch, tmp_path):
    # BUG-023393bd: two thin posts cover little of their cell, so the tile's average is grass: they stood as grey-green blocks in the Safari Zone
    monkeypatch.setattr(tile_colour, "cell_rgb", lambda *a: (0.47, 0.64, 0.54, 1.0))      # fuchsia 0x230, the grass round the posts
    fm = dict(cells=[0], tiles=["X"])
    own = {"post": lambda p: rooms.posts_piece(p, 1.0, 1.0), "post column": lambda p: rooms.posts_piece(p, 1.0, 1.0, down=True),
           "pillar": lambda p: rooms.post_piece(p, 1.0, 1.0), "mailbox": lambda p: rooms.mailbox_piece(p, 1.0, 1.0)}
    for made, plain_piece in own.items():
        got, plain = str(tmp_path / (made.replace(" ", "_") + ".glb")), str(tmp_path / (made.replace(" ", "_") + "_plain.glb"))
        rooms.made_fill(made, got, fm, (0, 0))
        plain_piece(plain)
        assert colours(got) == colours(plain), made


def test_the_posts_row_names_every_map_with_a_post():
    """By the rule, never by hand (FR3D_WRITE_ROW=1 writes it)."""
    import json

    import area_rules
    import game_data
    with open(game_data.data_file("world.json", rooms.PROTO), encoding="utf-8") as f:
        maps = json.load(f)["maps"]
    want = sorted(m["id"] for m in maps if not m.get("indoor") and m.get("map_type") != "MAP_TYPE_UNDERGROUND" and len(m.get("tilesets") or []) > 1
                  and any(c == "X" and area_rules.line_kind(m, x, z) in ("post", "post column", "pillar", "mailbox") for z, row in enumerate(m["tiles"]) for x, c in enumerate(row)))
    path = os.path.join(rooms.PROTO, "..", "installer", "recipes", "letsgo_scenery", "the-wooden-posts-are-brown.json")
    if os.environ.get("FR3D_WRITE_ROW"):
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(json.dumps({"id": "the-wooden-posts-are-brown", "areas": want, "at": "1.3.3",
                                "changes": "The wooden posts stand brown, not as grey-green blocks, and the white posts white",
                                "gains": "brown wooden posts"}, indent=2) + "\n")
    with open(path, encoding="utf-8") as f:
        assert json.load(f)["areas"] == want
