"""room-thing-makers: the kinds that fell back to a plain block in the rooms have a shape of their own, in their cells."""
import json
import os

import pytest

import import_letsgo_rooms as rooms

PROTO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
THINGS = ("plant", "shutter", "binoculars", "rubble", "food", "sign")


def load(name):
    with open(os.path.join(PROTO, name), encoding="utf-8") as f:
        return json.load(f)


def world():
    base = os.environ.get("FR3D_GAME_DATA", "")
    path = next((p for p in (os.path.join(base, "data", "world.json"), os.path.join(base, "world.json")) if os.path.isfile(p)), None)
    if path is None:
        pytest.skip("FR3D_GAME_DATA is not set")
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
