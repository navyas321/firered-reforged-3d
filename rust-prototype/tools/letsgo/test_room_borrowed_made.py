"""borrowed-furn-b (12-21, owner: nothing of FireRed's furniture is left out, and no room draws another room's): a room whose own model has no part of a kind (the Marts'
drinks fridge and poster, the Gyms' picture, the Trainer Tower's pillars, the Mansion's vents, the One Island Center's cable) is not given another room's piece: the rooms table's
`made_by_rule` rows have it made on FireRed's cells, in FireRed's tile colour. Run: python -m pytest tools/letsgo/test_room_borrowed_made.py"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.dirname(os.path.dirname(HERE))
MAKERS = {"fridge": "fridge_piece", "panel": "panel_piece", "pillar": "pillar_piece", "vent": "vent_piece", "cable": "cable_piece"}


def table():
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        return json.load(f)


def _box(path):
    lo, hi = rooms.glb_box(path)
    return lo, hi


def test_the_kinds_are_named_for_their_makers():
    assert rooms.made_how_for("drinks fridge") == "fridge"
    assert rooms.made_how_for("poster") == "panel" and rooms.made_how_for("picture") == "panel"
    assert rooms.made_how_for("pillar") == "pillar" and rooms.made_how_for("lamp post") == "pillar"
    assert rooms.made_how_for("vent") == "vent" and rooms.made_how_for("cable") == "cable"
    assert rooms.made_how_for("record machine") == "machine" and rooms.made_how_for("quiz machine") == "machine"
    for how in MAKERS:
        assert how in rooms.COLOURED, "each takes FireRed's tile colour (the owner's pick, 16:29)"


def test_a_floor_piece_stands_on_its_cells_and_a_wall_piece_hangs_on_the_back_of_them(tmp_path):
    for how, high in (("fridge", (1.4, 2.0)), ("pillar", (2.7, 2.9)), ("cable", (0.1, 0.4))):
        for w, d in ((1.0, 1.0), (2.0, 1.0), (1.0, 2.0)):
            out = str(tmp_path / f"{how}_{w}_{d}.glb")
            getattr(rooms, MAKERS[how])(out, w, d)
            lo, hi = _box(out)
            assert hi[0] - lo[0] <= w + 1e-6 and hi[2] - lo[2] <= d + 1e-6, (how, w, d)
            assert abs(lo[1]) < 1e-6 and high[0] < hi[1] < high[1], (how, hi[1])
    for how, (y0, y1) in (("panel", (0.9, 1.9)), ("vent", (1.8, 2.5))):
        for w, d in ((1.0, 1.0), (2.0, 1.0)):
            out = str(tmp_path / f"{how}_{w}_{d}.glb")
            getattr(rooms, MAKERS[how])(out, w, d)
            lo, hi = _box(out)
            assert hi[0] - lo[0] <= w + 1e-6 and y0 <= lo[1] and hi[1] <= y1, (how, lo, hi)
            assert hi[2] - lo[2] < 0.2, "a wall piece is flat against the wall"


def test_a_made_piece_wears_the_tile_colour_it_is_given(tmp_path):
    for how, name in MAKERS.items():
        a, b = str(tmp_path / (how + "_a.glb")), str(tmp_path / (how + "_b.glb"))
        getattr(rooms, name)(a, 1.0, 1.0)
        getattr(rooms, name)(b, 1.0, 1.0, colour=(0.2, 0.4, 0.1))
        assert open(a, "rb").read() != open(b, "rb").read(), how


def test_the_table_makes_the_pieces_the_models_have_no_part_for_and_only_those():
    t = table()
    for room in ("VermilionCity_Mart", "SixIsland_Mart"):
        assert rooms.made_how(t, room, "drinks fridge") == "fridge" and rooms.made_how(t, room, "poster") == "panel"
    assert rooms.made_how(t, "TrainerTower_5F", "pillar") == "pillar"
    assert rooms.made_how(t, "PokemonMansion_2F", "vent") == "vent"
    assert rooms.made_how(t, "FuchsiaCity_Gym", "picture") == "panel"
    assert rooms.made_how(t, "OneIsland_PokemonCenter_1F", "cable") == "cable", "FireRed draws the cable there: it is made, not left out"
    assert rooms.made_how(t, "PokemonMansion_2F", "drinks fridge") is None
    counts = {}
    for r in t["made_by_rule"]:
        counts[r["kind"]] = counts.get(r["kind"], 0) + 1
    assert counts["drinks fridge"] == 9 and counts["poster"] == 9 and counts["pillar"] == 8 and counts["vent"] == 5 and counts["picture"] == 3
