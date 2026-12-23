"""indoor-wall-details (BUG-6804e1f8): the small things FireRed draws on a room's wall have their kind and a piece in the plan, and one no model holds is made flat on the wall.
usage: python -m pytest test_wall_details.py"""
import json
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.abspath(os.path.join(HERE, "..", ".."))
FR = os.path.join(PROTO, "reference", "pokefirered")
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

# (tileset folder, metatile) -> what FireRed draws there on the wall
DRAWN = {
    **{("secondary/island_harbor", i): "window" for i in (0x292, 0x29A)},
    **{("secondary/fuchsia_gym", i): "window" for i in (0x298, 0x299, 0x2A0, 0x2A1)},
    ("secondary/celadon_gym", 0x284): "window",
    **{("secondary/school", i): "window end" for i in (0x28D, 0x28F)},      # a kind of its own: the released school keeps the window it shipped
    **{("secondary/pewter_gym", i): "round window" for i in (0x2C6, 0x2CE)},      # the Fighting Dojo's round windows (were "statue")
    **{("secondary/museum", i): "framed panel" for i in (0x2BD, 0x2C5)},
    **{("secondary/silph_co", i): "button panel" for i in (0x2F3, 0x2FB)},
    **{("secondary/silph_co", i): "lamp rail" for i in (0x2F0, 0x2F8)},
    ("secondary/pewter_gym", 0x295): "gym crest", ("secondary/vermilion_gym", 0x2CA): "gym crest", ("secondary/viridian_gym", 0x2D3): "gym crest",
}


def load(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def folder(name):
    s = re.sub(r"(?<!^)(?=[A-Z])|(?<=[a-z])(?=[0-9])", "_", name.replace("gTileset_", "")).lower().replace("s_s_", "ss_")
    return next(p + "/" + s for p in ("primary", "secondary") if os.path.isdir(os.path.join(FR, "data", "tilesets", p, s)))


def drawn_cells():
    """(room, cell, what) for every cell of a plan room that holds one of the pictures."""
    layouts = {x["id"]: x for x in load(os.path.join(FR, "data", "layouts", "layouts.json"))["layouts"] if x}
    out = []
    for room in load(os.path.join(PROTO, "room-plans.json"))["rooms"]:
        path = os.path.join(FR, "data", "maps", room, "map.json")
        if not os.path.exists(path):
            continue
        lay = layouts[load(path)["layout"]]
        tiles = folder(lay["secondary_tileset"])
        with open(os.path.join(FR, lay["blockdata_filepath"]), "rb") as f:
            raw = f.read()
        for i, v in enumerate(struct.unpack("<%dH" % (len(raw) // 2), raw)):
            if (tiles, v & 1023) in DRAWN:
                out.append((room, [i % lay["width"], i // lay["width"]], DRAWN[(tiles, v & 1023)]))
    return out


def test_every_thing_drawn_on_a_wall_has_a_piece_of_its_kind_in_the_plan():
    plans = load(os.path.join(PROTO, "room-plans.json"))["rooms"]
    cells = drawn_cells()
    assert {"OneIsland_Harbor", "SaffronCity_Dojo", "SilphCo_Elevator", "PewterCity_Museum_2F"} <= {r for r, _, _ in cells}
    missing = [(r, c, k) for r, c, k in cells if not any(c in p["cells"] and p["kind"] in ((k, "window") if k == "window end" else (k,)) for p in plans[r])]      # a window's ends are one window with it
    assert not missing, (len(missing), missing[:20])


def test_each_kind_hangs_on_the_wall_and_is_made_where_no_model_has_it():
    kinds = load(os.path.join(PROTO, "room-kinds.json"))["kinds"]
    for kind in sorted(set(DRAWN.values())):
        assert kinds[kind]["class"] == "wall" and kinds[kind].get("made") in rooms.FLAT_WALL, (kind, kinds.get(kind))
        assert rooms.made_when_unfound(kinds[kind], kind, False)
    assert not rooms.made_when_unfound(kinds["picture"], "picture", False) and rooms.made_when_unfound(kinds["table"], "table", False)


def test_the_made_wall_things_are_flat_on_their_cells(tmp_path):
    for how, w, d in (("panel", 1, 2), ("lamp_rail", 3, 2)):
        size, ys = rooms.MAKERS[how](str(tmp_path / (how + ".glb")), w, d)
        assert size[0] <= w and size[2] <= d and 0.5 <= ys[0] and ys[1] <= 2.2, (how, size, ys)


def test_the_row_names_the_rooms_that_draw_them():
    row = load(os.path.join(PROTO, "..", "installer", "recipes", "letsgo_rooms", "small-things-on-the-walls.json"))
    assert row["areas"] == sorted({r for r, _, _ in drawn_cells()})


def test_a_wall_thing_is_made_by_its_tables_maker_not_the_block_its_name_falls_back_to():
    """The crest, the lift's panel and its lamp rail were made as `block` (a 0.3 deep box): a kind found nowhere took the maker its NAME gives, over the table's."""
    kinds = load(os.path.join(PROTO, "room-kinds.json"))["kinds"]
    for kind, maker in (("gym crest", "crest"), ("button panel", "panel"), ("lamp rail", "lamp_rail")):
        assert rooms.piece_how({}, "Room", kind, {kind: rooms.made_how_for(kind)}, kinds[kind]) == maker, kind
    assert rooms.piece_how({}, "Room", "barrel", {"barrel": "barrel"}, kinds["gym crest"] | {"made": "block"}) == "barrel"
    with open(os.path.join(HERE, "import_letsgo_rooms.py"), encoding="utf-8") as f:
        assert 'how = piece_how(rooms_data, name, kind, made_by_how, scoped(table["kinds"][kind], name))' in f.read()


def test_the_fighting_dojos_windows_are_round_made_on_firereds_cells(tmp_path):
    """Let's Go has no round window; a square one of another house stood in for FireRed's (R15: nothing swapped for another shape)."""
    table = load(os.path.join(PROTO, "rooms.json"))
    assert rooms.made_how(table, "SaffronCity_Dojo", "window") == "round_window"
    size, ys = rooms.MAKERS["round_window"](str(tmp_path / "w.glb"), 1.0, 2.0)
    assert size[0] <= 1.0 and abs(size[0] - (ys[1] - ys[0])) < 0.01 and ys[0] > 0.8, (size, ys)
    import harbour_rules, world_fit
    face = [v for _, m, t in world_fit.glb_triangles(str(tmp_path / "w.glb"), materials=True) for v in t]
    cy, r = (ys[0] + ys[1]) / 2, size[0] / 2
    assert face and max((v[0] ** 2 + (v[1] - cy) ** 2) ** 0.5 for v in face) <= r + 1e-3, "no corner outside the circle"
