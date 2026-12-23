"""A cell whose picture is a seat gets its piece whether one walks on it or not (1.3.2: the Celadon Hotel's armchairs and sofa, the S.S. Anne's deck chairs).
usage: python -m pytest test_walked_seats.py"""
import json
import pytest
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.abspath(os.path.join(HERE, "..", ".."))
FR = os.path.join(PROTO, "reference", "pokefirered")
sys.path.insert(0, HERE)
import game_data  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402

SEATS = ("chair", "stool", "sofa", "deck chair", "armchair")
WALK_ON = ("armchair", "stool", "floor console", "floor bicycle")      # walk-on kinds under their own names (work/seat-kinds)
# FireRed's own pictures that no kind named: (tileset folder, metatile) -> the seat it is.
PICTURES = {("secondary/restaurant_hotel", 0x29F): "armchair", ("secondary/restaurant_hotel", 0x2B0): "sofa", ("secondary/restaurant_hotel", 0x2B8): "sofa",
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


def tops():
    """(tileset folder, metatile) of the upper half of a thing two cells high."""
    return {(t["tileset"], int(i, 16)) for t in load("room-kinds.json")["things"] if len(t["ids"]) == 2 and t["kind"] == "chair" for i in t["ids"][0]}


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
                cell = (i % lay["width"], i // lay["width"])
                # The top of a chair two cells high ("things", the Fan Clubs') belongs to the piece under it: the piece is held to the cell below.
                if key in tops():
                    cell = (cell[0], cell[1] + 1)
                out.append((room, cell))
    return out


def test_every_walked_seat_of_every_room_has_a_piece_in_the_plan():
    plans = load("room-plans.json")["rooms"]
    kinds = load("room-kinds.json")["kinds"]
    seats = walked_seats()
    assert any(r == "CeladonCity_Hotel" for r, _ in seats) and any(r == "SSAnne_Deck" for r, _ in seats)
    missing = [(r, c) for r, c in seats if not any(list(c) in p["cells"] and p["kind"] in ["walked " + s for s in SEATS + ("blue stool", "yellow stool")] + list(WALK_ON) and kinds.get(p["kind"]) for p in plans[r])
               # (changed: a walked cell right under a blocked seat is its foot, drawn by the piece behind it: a two-row sofa is one sofa)
               and not any([c[0], c[1] - 1] in p["cells"] and p["kind"] in SEATS for p in plans[r])]
    assert not missing, (len(missing), missing[:24])


def test_the_account_names_every_piece_of_the_plan_with_no_art():
    plan = load("room-plans.json")["rooms"]["CeladonCity_Hotel"]
    kinds = {p["kind"] for p in plan}
    gone = unaccounted = rooms.unaccounted(plan, {"pieces": {k: {"path": "x.glb"} for k in kinds - {"walked sofa"}}})
    assert gone and {k for k, _ in unaccounted} == {"walked sofa"}
    assert rooms.unaccounted(plan, {"pieces": {k: {"path": "x.glb"} for k in kinds}}) == []


def test_a_seat_made_by_rule_is_low_in_its_cells(tmp_path):
    for kind, w, d in (("walked chair", 1, 1), ("walked stool", 1, 1), ("walked sofa", 1, 3), ("walked deck chair", 1, 2)):
        how = rooms.made_how_for(kind)
        size, ys = rooms.MAKERS[how](str(tmp_path / (how + ".glb")), w, d)
        assert size[0] <= w and size[2] <= d and ys[1] <= 0.6, (kind, size)      # in its cells, never over RED's head


def test_a_walked_piece_of_another_kind_of_building_is_made_by_rule_even_in_a_released_room():
    assert rooms.made_instead_of_anywhere("walked chair", "anywhere, x", "cushion", False, True)
    assert not rooms.made_instead_of_anywhere("walked chair", "own room", "cushion", False, False)


def test_the_hotel_s_till_is_a_register_not_one_more_cell_of_counter():
    plan = load("room-plans.json")["rooms"]["CeladonCity_Hotel"]
    assert [p["kind"] for p in plan if [8, 5] in p["cells"]] == ["register"]
    assert rooms.made_how_for("register") == "register" and "register" in rooms.MAKERS


def test_the_row_names_every_room_that_gained_a_walked_piece_a_till_or_a_way_up():
    """The rows' lists are by the rule, never by hand. The first row shipped and is never written again; the rooms the rule has found since are a row
    of their own (FR3D_WRITE_ROW=1 writes it from the plans)."""
    plans = load("room-plans.json")["rooms"]
    want = sorted({r for r, ps in plans.items() if any(p["kind"].startswith("walked ") or p["kind"] in WALK_ON + ("register",) for p in ps)}
                  | {r for r, kinds in rooms.STAIRS_CUT.items() if "stairs up" in kinds})
    path = lambda name: os.path.join(PROTO, "..", "installer", "recipes", "letsgo_rooms", name + ".json")
    with open(path("furniture-on-walked-cells"), encoding="utf-8") as f:
        shipped = json.load(f)["areas"]
    with open(path("chairs-with-backs-and-the-copycats-computer"), encoding="utf-8") as f:
        backed = json.load(f)["areas"]      # (rooms-read-c: these rooms' stools were given their backs, and are named by their own row)
    later = [r for r in want if r not in shipped and r not in backed]
    if os.environ.get("FR3D_WRITE_ROW"):
        row = {"id": "furniture-on-walked-cells-since", "areas": later, "at": "1.4.0",
               "changes": "Benches and stools FireRed draws where one walks, in rooms the first furniture row did not name, stand there",
               "gains": "the Department Store's benches and stools"}
        with open(path(row["id"]), "w", encoding="utf-8", newline="\n") as f:
            f.write(json.dumps(row, indent=2) + "\n")
    with open(path("furniture-on-walked-cells-since"), encoding="utf-8") as f:
        assert json.load(f)["areas"] == later and set(shipped) <= set(want), sorted(set(shipped) - set(want))


def test_no_seat_cuts_through_red(tmp_path):
    """RED stands on the seat (the piece's `stand`: its highest point over its middle), and the camera looks from the south: a seat facing north has its back before him."""
    plans = load("room-plans.json")["rooms"]
    north, other = plans["SSAnne_2F_Room1"], plans["CeladonCity_Hotel"]
    assert any(p["kind"] == "walked chair" and p["side"] == "north" for p in north)
    assert rooms.cuts_red("walked chair", 1.2, north) and not rooms.cuts_red("walked chair", 0.8, north)
    assert not rooms.cuts_red("walked chair", 1.2, other)
    for how in ("armchair", "settee", "lounger"):      # the made ones: their backs stay under his waist, whichever way they face
        _, ys = rooms.MAKERS[how](str(tmp_path / 'seat.glb'), 1, 1)
        assert ys[1] - 0.12 <= rooms.RED_WAIST, (how, ys)


def test_a_sofa_whose_back_faces_the_camera_and_reaches_over_red_s_waist_is_the_low_one():
    """At the height the import read for Let's Go's sofa (bm_sofa03_1: 1.137). (Changed: the plans' north-facing walked sofas were the feet of the sofas behind
    them and are gone, so the plan here is made up.)"""
    plan = [{"kind": "walked sofa", "cells": [[1, 7], [2, 7]], "side": "north"}]
    assert rooms.cuts_red("walked sofa", 1.137, plan) and not rooms.cuts_red("walked sofa", 1.137, [dict(plan[0], side="south")])
    assert rooms.made_how_for("walked sofa") == "settee"


def test_every_maker_for_a_walked_cell_stays_in_its_cells_and_under_red_s_waist(tmp_path):
    """The kinds no Let's Go model holds (reports/walkable-furniture.md's "no" lines) and the low seats: in the cells, nothing over the waist of one who walks there."""
    for kind, w, d, top in (("walked yellow stool", 1, 1, 0.3), ("walked blue stool", 1, 1, 0.3), ("walked telephone", 1, 1, 0.45), ("walked bed", 1, 2, 0.35),
                            ("walked chair", 1, 1, 0.55), ("walked sofa", 1, 3, 0.55), ("walked deck chair", 1, 2, 0.55)):
        how = rooms.made_how_for(kind)
        size, ys = rooms.MAKERS[how](str(tmp_path / (how + ".glb")), w, d)
        assert size[0] <= w and size[2] <= d and ys[0] >= 0 and ys[1] <= top <= 0.55, (kind, how, size, ys)


def test_the_centers_stools_are_named_one_kind_a_colour():
    rows = {i: r["kind"] for r in load("room-kinds.json")["rows"] if r["tileset"] == "secondary/pokemon_center" for i in r["ids"]}
    assert (rows.get("2f5"), rows.get("2fd")) == ("walked yellow stool", "walked blue stool")


def test_a_released_room_chooses_what_it_did_not_ship_with_and_keeps_the_rest_pinned():
    """The property over every released room: each kind of its plan is pinned (shipped) or one the walked furniture added, so no room stops on "no piece for its kind"."""
    released = load("room-plans-released.json")["rooms"]
    plans = load("room-plans.json")["rooms"]
    # indoor-wall-details added three wall kinds after release; a released room chooses a kind it did not ship with (the importer thaws it), so none stops.
    added = ("seat",) + WALK_ON + ("register", "gym crest", "framed panel", "window end", "office desk", "stair panel", "round window", "rubble", "rug",
             "window")      # (Pewter Gym's four, in an open row no one reaches)
    bad = sorted({(r, p["kind"]) for r, pin in released.items() for p in plans.get(r, []) if not rooms.shipped_with(pin, p["kind"])
                  and not (p["kind"].startswith("walked ") or p["kind"] in added)})
    assert not bad, bad


def test_the_importer_makes_every_kind_the_plan_lays():
    """The plan and the importer read FireRed's cells each for itself: a piece in the plan the importer did not make stood nowhere (the Hotel's sofa, a cabin door of the S.S. Anne)."""
    path = game_data.data_file("world.json", PROTO)
    if not os.path.isfile(path):
        pytest.skip("no world.json: set FR3D_GAME_DATA to the made game data")
    with open(path, encoding="utf-8") as f:
        world = {m["source"]: m for m in json.load(f)["maps"]}
    plans, table = load("room-plans.json")["rooms"], load("room-kinds.json")
    fixes = load("rooms.json")["corrections"]
    bad = []
    for room in load("rooms.json")["rooms"]:
        name = room["map"]
        if room.get("scene") or room.get("status") or name not in plans or name not in world:
            continue
        kinds, _ = rooms.room_kinds(world[name], table, fixes)
        rooms.stairs_kinds_from_plan(kinds, rooms.room_kinds.groups, rooms.room_kinds.with_tops, plans[name])
        rooms.kinds_from_plan(kinds, rooms.room_kinds.groups, rooms.room_kinds.with_tops, plans[name])
        bad += [(name, k) for k in sorted({p["kind"] for p in plans[name]}) if k not in kinds]
    assert not bad, (len(bad), bad[:30])


def test_a_walked_kind_leaves_no_plain_twin_with_no_piece_to_make():
    """The plan and the importer read FireRed's cells each for itself: a piece in the plan the importer did not make stood nowhere (the Hotel's sofa, a cabin door of the S.S. Anne)."""
    path = game_data.data_file("world.json", PROTO)
    if not os.path.isfile(path):
        pytest.skip("no world.json: set FR3D_GAME_DATA to the made game data")
    with open(path, encoding="utf-8") as f:
        world = {m["source"]: m for m in json.load(f)["maps"]}
    plans, table = load("room-plans.json")["rooms"], load("room-kinds.json")
    fixes = load("rooms.json")["corrections"]
    bad = []
    for room in load("rooms.json")["rooms"]:
        name = room["map"]
        if room.get("scene") or room.get("status") or name not in plans or name not in world:
            continue
        kinds, _ = rooms.room_kinds(world[name], table, fixes)
        rooms.stairs_kinds_from_plan(kinds, rooms.room_kinds.groups, rooms.room_kinds.with_tops, plans[name])
        rooms.kinds_from_plan(kinds, rooms.room_kinds.groups, rooms.room_kinds.with_tops, plans[name])
        laid = {p["kind"] for p in plans[name]}
        bad += [(name, k) for k in kinds if k not in laid and rooms.WALKED + k in laid]
    assert not bad, (len(bad), bad[:30])
