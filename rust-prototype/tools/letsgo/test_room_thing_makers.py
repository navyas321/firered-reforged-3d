"""room-thing-makers: the kinds that fell back to a plain block in the rooms have a shape of their own, in their cells."""
import json
import os

import pytest

import game_data
import import_letsgo_rooms as rooms

PROTO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
THINGS = ("plant", "shutter", "binoculars", "rubble", "food", "sign")


def load(name):
    with open(os.path.join(PROTO, name), encoding="utf-8") as f:
        return json.load(f)


def world():
    path = game_data.data_file("world.json", PROTO)
    if not os.path.isfile(path):
        pytest.skip("no made game data (FR3D_GAME_DATA)")
    with open(path, encoding="utf-8") as f:
        return {m["source"]: m for m in json.load(f)["maps"]}


def test_each_kind_has_a_maker_that_is_not_the_block():
    for kind in THINGS:
        how = rooms.made_how_for(kind)
        assert how == kind and how in rooms.COLOURED and rooms.MAKERS[how] is not rooms.block_piece, (kind, how)


def test_every_piece_the_plans_lay_of_these_kinds_is_made_in_its_cells(tmp_path):
    """As the importer calls a maker: the plan's own size, and the tile colour of the piece's cells on the room's own map."""
    maps, made = world(), {}
    for room, plan in load("room-plans.json")["rooms"].items():
        for p in plan:
            if p["kind"] in THINGS:
                made.setdefault((p["kind"], tuple(p["size"])), (room, p["cells"]))
    assert {k for k, _ in made} == set(THINGS)
    for (kind, (w, d)), (room, cells) in sorted(made.items()):
        tint = rooms.cell_tone(PROTO, maps.get(room), cells)
        size, ys = rooms.MAKERS[kind](str(tmp_path / "p.glb"), w, d, colour=tint)
        assert size[0] <= max(w, 1) + 0.08 and size[2] <= max(d, 1) + 0.08, (kind, room, w, d, size)
        assert abs(ys[0]) < 1e-6 and 0.3 <= ys[1] <= 2.01, (kind, room, ys)


def test_the_importer_makes_every_kind_as_the_kind_table_says():
    """F1, F2 of the joined head's review: the kind's own `made` comes before the maker its name gives (the orb lamps, glass screens and vases
    were blocks that lifted RED; a gym's crest or a window no part names was a block on the wall). Every kind of the table."""
    table = load("room-kinds.json")["kinds"]
    wrong = {k: rooms.maker_for(v, k) for k, v in table.items() if v.get("made") and rooms.maker_for(v, k) != v["made"]}
    assert not wrong, wrong
    assert rooms.maker_for({}, "plant") == "plant"
    for kind in ("orb lamp", "glass screen", "flower vase"):
        assert not table[kind].get("stand"), f"{kind}: stood behind, never on"
