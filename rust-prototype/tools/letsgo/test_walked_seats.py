"""A cell whose picture is a seat gets its piece whether one walks on it or not (1.3.2: the Celadon Hotel's armchairs and sofa, the S.S. Anne's deck chairs).
usage: python -m pytest test_walked_seats.py"""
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

SEATS = ("chair", "stool", "sofa", "deck chair")
# FireRed's own pictures that no kind named: (tileset folder, metatile) -> the seat it is.
PICTURES = {("secondary/restaurant_hotel", 0x29F): "chair", ("secondary/restaurant_hotel", 0x2B0): "sofa", ("secondary/restaurant_hotel", 0x2B8): "sofa",
            ("secondary/restaurant_hotel", 0x2C0): "sofa", ("secondary/ss_anne", 0x384): "deck chair", ("secondary/ss_anne", 0x38C): "deck chair"}


def load(name):
    with open(os.path.join(PROTO, name), encoding="utf-8") as f:
        return json.load(f)


def folder(name):
    """gTileset_SSAnne -> secondary/ss_anne."""
    s = re.sub(r"(?<!^)(?=[A-Z])|(?<=[a-z])(?=[0-9])", "_", name.replace("gTileset_", "")).lower().replace("s_s_", "ss_")
    return next(p + "/" + s for p in ("primary", "secondary") if os.path.isdir(os.path.join(FR, "data", "tilesets", p, s)))


def seat_tiles():
    out = dict(PICTURES)
    for r in load("room-kinds.json")["rows"]:
        if r["kind"] in SEATS:
            out.update({(r["tileset"], int(i, 16)): r["kind"] for i in r["ids"]})
    return out


def walked_seats():
    """(room, cell) for every cell one walks on whose picture is a seat, over every room of the plan file."""
    tiles, plans = seat_tiles(), load("room-plans.json")["rooms"]
    with open(os.path.join(FR, "data", "layouts", "layouts.json"), encoding="utf-8") as f:
        layouts = {x["name"]: x for x in json.load(f)["layouts"] if x}
    out = []
    for room in plans:
        lay = layouts.get(room + "_Layout")
        if not lay:
            continue
        with open(os.path.join(FR, lay["blockdata_filepath"]), "rb") as f:
            raw = f.read()
        folders = [folder(lay[k]) for k in ("primary_tileset", "secondary_tileset")]
        for i, v in enumerate(struct.unpack("<%dH" % (len(raw) // 2), raw)):
            key = (folders[(v & 1023) >= 640], v & 1023)
            if key in tiles and not (v >> 10) & 3:
                out.append((room, (i % lay["width"], i // lay["width"])))
    return out


def test_every_walked_seat_of_every_room_has_a_piece_in_the_plan():
    plans = load("room-plans.json")["rooms"]
    kinds = load("room-kinds.json")["kinds"]
    seats = walked_seats()
    assert any(r == "CeladonCity_Hotel" for r, _ in seats) and any(r == "SSAnne_Deck" for r, _ in seats)
    missing = [(r, c) for r, c in seats if not any(list(c) in p["cells"] and p["kind"] in ["walked " + s for s in SEATS] and kinds.get(p["kind"]) for p in plans[r])]
    assert not missing, (len(missing), missing[:24])


def test_the_account_names_every_piece_of_the_plan_with_no_art():
    plan = [{"kind": "walked chair", "cells": [[1, 1]]}, {"kind": "table", "cells": [[2, 1]]}]
    assert rooms.unaccounted(plan, {"pieces": {"table": {"path": "t.glb"}}}) == [("walked chair", [[1, 1]])]
    assert rooms.unaccounted(plan, {"pieces": {k: {"path": "x.glb"} for k in ("walked chair", "table")}}) == []


def test_a_seat_made_by_rule_is_low_in_its_cells(tmp_path):
    for kind, w, d in (("walked chair", 1, 1), ("walked stool", 1, 1), ("walked sofa", 1, 3), ("walked deck chair", 1, 2)):
        how = rooms.made_how_for(kind)
        size, ys = rooms.MAKERS[how](str(tmp_path / (how + ".glb")), w, d)
        assert size[0] <= w and size[2] <= d and ys[1] <= 0.6, (kind, size)      # in its cells, never over RED's head


def test_a_walked_piece_of_another_kind_of_building_is_made_by_rule_even_in_a_released_room():
    assert rooms.made_instead_of_anywhere("walked chair", "anywhere, x", "cushion", False, True)
    assert not rooms.made_instead_of_anywhere("walked chair", "own room", "cushion", False, False)
