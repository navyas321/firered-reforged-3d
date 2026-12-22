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

SEATS = ("seat", "chair", "sofa", "armchair", "settee", "lounger head", "lounger foot")
# FireRed's own pictures that no kind named: (tileset folder, metatile) -> the walk-on seat it is.
PICTURES = {("secondary/restaurant_hotel", 0x29F): "armchair", ("secondary/restaurant_hotel", 0x2B0): "settee", ("secondary/restaurant_hotel", 0x2B8): "settee",
            ("secondary/restaurant_hotel", 0x2C0): "settee", ("secondary/ss_anne", 0x384): "lounger head", ("secondary/ss_anne", 0x38C): "lounger foot"}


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
    missing = [(r, c) for r, c in seats if not any(list(c) in p["cells"] and p["kind"] in SEATS and kinds.get(p["kind"]) for p in plans[r])]
    assert not missing, (len(missing), missing[:24])


def test_the_account_names_every_piece_of_the_plan_with_no_art():
    plan = [{"kind": "armchair", "cells": [[1, 1]]}, {"kind": "table", "cells": [[2, 1]]}, {"kind": "window", "cells": [[0, 0]]}]
    assert rooms.unaccounted(plan, {"pieces": {"table": {"path": "t.glb"}, "window": {"path": "w.glb"}}}) == [("armchair", [[1, 1]])]
    assert rooms.unaccounted(plan, {"pieces": {k: {"path": "x.glb"} for k in ("armchair", "table", "window")}}) == []


def test_each_walk_on_seat_is_made_low_with_its_back_at_the_far_edge(tmp_path):
    for how in ("armchair", "settee", "lounger head", "lounger foot"):
        assert how in rooms.MADE_KINDS
        size, ys = rooms.MAKERS[how](str(tmp_path / (how.replace(" ", "_") + ".glb")), 1, 1)
        assert size[0] <= 1.0 and size[2] <= 1.0 and ys[1] <= 0.6      # in its cell, never over RED's head
