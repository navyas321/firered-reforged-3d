"""No room of a player's Setup stops over a piece: a counter's open corner is closed by a bar made by rule, and a named piece is one every file set has. usage: python -m pytest test_no_setup_stop.py"""
import json
import os
import re
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402
import room_cover  # noqa: E402


def cornered(kind, tmp_path, monkeypatch, bare=True):
    """A room with one `kind` FireRed draws round a corner, whose piece yields no straight bar."""
    monkeypatch.setattr(room_cover, "straight_run", lambda *a, **k: None)
    laid = [{"kind": kind, "group": [3, 3], "cells": [[0, 0]]}]
    entry = {"pieces": {kind: {"path": f"letsgo/rooms/r_{kind}.glb"}}}
    rooms.counter_bars("Room", laid, entry, {kind} if bare else set(), str(tmp_path), False)
    return entry["pieces"][kind]


@pytest.mark.parametrize("kind", ["machine", "rubble", "lab machine", "tree"])
@pytest.mark.parametrize("bare", [True, False])
def test_another_kind_round_a_corner_with_no_bar_is_made_and_no_stop(kind, bare, tmp_path, monkeypatch):
    assert "run" not in cornered(kind, tmp_path, monkeypatch, bare)      # its cells take whole copies of the piece (furn-fill-true-size)


# (changed: it stopped the import until the Celadon Department Store 2F stopped the 1.3.2 import; no stop for a player)
def test_a_counter_s_open_corner_is_closed_by_a_bar_made_by_rule(tmp_path, monkeypatch):
    assert cornered("counter", tmp_path, monkeypatch)["run"]["size"][0] == 1.0
    assert (tmp_path / "r_counter_run.glb").exists()


def test_the_department_stores_flat_counter_gets_a_bar_at_its_own_height(tmp_path):
    """The room's counter as the plan lays it and the piece as the import read it (t007r05 r0502_counter#lumps6, 1.194 x 0.65 x 0.016: a sheet, no bar to cut)."""
    with open(os.path.join(PROTO, "room-plans.json"), encoding="utf-8") as f:
        laid = json.load(f)["rooms"]["CeladonCity_DepartmentStore_2F"]
    size, ys = rooms._made_parts(str(tmp_path / "sheet.glb"), [("m", (0.5, 0.5, 0.5, 1.0), [((-0.597, 0.0, -0.008), (0.597, 0.65, 0.008))])])
    entry = {"pieces": {"counter": {"path": "letsgo/rooms/sheet.glb", "size": size, "y": ys}}}
    rooms.counter_bars("CeladonCity_DepartmentStore_2F", laid, entry, set(), str(tmp_path), False, colour=(120, 90, 60))
    run = entry["pieces"]["counter"]["run"]
    assert run["size"][1] == 0.65 and min(run["size"]) > 0.5, run
    assert (tmp_path / os.path.basename(run["path"])).exists()


def test_no_kind_names_a_piece_cut_from_loose_lumps():
    """A '#lumps' or '#N' name is numbered by the cells it was cut for: a kind's named piece is looked up without them, so it is not found and the room stops
    (the Four Island Day Care's counter, "your Let's Go files do not hold that part")."""
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        kinds = json.load(f)["kinds"]
    named = [(k, e["piece"]) for k, i in kinds.items() for e in [i, *i.get("in", {}).values()] if e.get("piece")]
    assert not [n for n in named if re.search(r"#(lumps)?\d+", n[1])], named


def test_four_islands_day_care_counter_is_made_by_rule():
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        rows = json.load(f)["made_by_rule"]
    assert [c["how"] for c in rows if c["map"] == "FourIsland_PokemonDayCare" and c.get("kind") == "counter"] == ["counter"]
