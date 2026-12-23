"""A thing of a room's own model is all that holds it too: a bookcase's books are a cluster of their own part, its case another part beside it."""
import json
import os
import struct

import pytest

import import_letsgo_rooms as R

PROTO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))

U = R.UNIT


def box(x0, x1, z0, z1):
    return (x0 * U, x1 * U, z0 * U, z1 * U)


def tri(name):
    return (0, (0, 1, 2), name)


def model():
    bones = [{"name": "shelfes", "parent": -1}, {"name": "books1", "parent": 0}, {"name": "woodshelf1", "parent": 0}]
    books = [(box(0.1, 1.4, 0.1, 0.4), [tri("book a")]), (box(3.1, 4.4, 0.1, 0.4), [tri("book b")])]
    boards = [(box(0.0, 1.5, 0.0, 0.5), [tri("case a")]), (box(3.0, 4.5, 0.0, 0.5), [tri("case b")]), (box(1.45, 3.05, 0.0, 0.5), [tri("a rail along the whole wall")])]
    parts = {1: books, 2: boards}
    m = R.Model.__new__(R.Model)
    m.m, m.children, m.near_cache, m.splits, m.grouped = {"bones": bones}, {0: [1, 2]}, {}, {}, {}
    m.objects = {3: (1, [tri("book a")], 0)}      # (read again: another tuple, the same triangle)
    m.lumps = lambda b: parts[b]
    m.lump_ys = lambda b: [(0.0, 1.0 * U)] * len(parts[b])
    return m


def test_a_book_cluster_is_held_by_its_case_and_by_nothing_that_reaches_past_it():
    m = model()
    held = m.held_by(3)
    assert m.objects[held][1] == [tri("case a")]
    assert m.held_by(3) == held, "asked again, the same object"


def test_a_thing_nothing_holds_has_no_case():
    m = model()
    m.children = {0: [1]}
    assert m.held_by(3) is None


def test_the_labs_bookcases_are_made_with_their_cases(tmp_path):
    """The room step to its end on the real Lab: each bookcase run is written with more of the case than the two boards inside the books."""
    romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
    if not romfs:
        pytest.skip("Let's Go's files are not here")
    out = str(tmp_path / "o")
    os.makedirs(os.path.join(out, "rooms"))
    run = R.RoomRun(romfs, out, PROTO, str(tmp_path / "w"))
    row = next(r for r in run.rooms_data["rooms"] if r["map"] == "PalletTown_ProfessorOaksLab")
    R.make_rooms(run, [row], log=lambda *_: None)
    made = [f for f in os.listdir(os.path.join(out, "rooms")) if "bookshelf_run" in f]
    assert made
    for f in made:
        data = open(os.path.join(out, "rooms", f), "rb").read()
        j = json.loads(data[20:20 + struct.unpack("<I", data[12:16])[0]])
        case = sum(j["accessors"][p["indices"]]["count"] // 3 for mesh in j["meshes"] for p in mesh["primitives"]
                   if j["materials"][p["material"]].get("name", "").startswith("shelf01"))
        assert case > 100, (f, case)


def test_a_made_computer_is_no_bar_no_run_is_cut_from_it(tmp_path):
    """The Lab's computers: a bar cut from the made computer was it turned a quarter, its screen to the side wall. Whole copies are laid instead."""
    size, ys = R.pc_piece(str(tmp_path / "lab_computer.glb"), 1.0, 1.0)
    entry = {"pieces": {"computer": {"path": "letsgo/rooms/lab_computer.glb", "source": "made:pc", "size": list(size), "y": list(ys)}}}
    R.counter_bars("Lab", [{"kind": "computer", "cells": [(0, 1), (1, 1), (2, 1), (3, 1)]}], entry, {"computer"}, str(tmp_path), False)
    assert "run" not in entry["pieces"]["computer"]
    assert not (tmp_path / "lab_computer_run.glb").exists()


def test_every_center_is_offered_its_own_seats_and_table_released_or_not():
    plan = [{"kind": "walked blue stool", "cells": [(3, 5)]}, {"kind": "table", "cells": [(1, 6)]}, {"kind": "plant", "cells": [(0, 1)]}]
    pieces = {"walked blue stool": {"source": "made:stool"}, "table": {"source": "t004r03/t004r0301_00:bm_table02"}, "plant": {"source": "t002pc01/x:plant"}}
    for frozen in (False, True):
        got = R.seats_offered(plan, pieces, "t002pc01/x", frozen, "center")
        assert set(got) == {"walked blue stool", "table"}, (frozen, got)
    assert set(R.seats_offered(plan, pieces, "t002pc01/x", True, "other")) == {"walked blue stool"}, "a released house keeps its table"


def test_a_table_with_a_cloth_hanging_under_its_top_is_one_thing_on_every_route():
    """Rule 2 (ROOMS-WHOLE): the thing with what holds it, covers it and lies on it, whatever its height; the same object when nothing does."""
    m = model()
    whole = m.whole_of(3)
    assert whole != 3 and m.objects[whole][1] == [tri("book a"), tri("case a")]
    assert m.whole_of(3) == whole
    m.children, m.splits, m.near_cache = {0: [1]}, {}, {}
    assert m.whole_of(3) == 3, "nothing holds it: the thing itself"


def test_the_pin_and_the_own_pick_take_the_whole_thing():
    src = open(R.__file__, encoding="utf-8").read()
    assert 'if t["bone"] in mdl.objects else None' not in src, "a part that is no cluster has its case too"
    assert "bone = mdl.whole_of(bone)" in src


def test_the_rooms_own_thing_wins_over_another_buildings_pin_and_no_staircase_stands_for_an_escalator():
    own = "t006r02/t006r0201_00"
    assert R.pin_yields("t001r01/x:icebox01", own, "fridge", True, False)
    assert R.pin_yields(own + ":icebox01", own, "fridge", True, False) is None
    assert R.pin_yields("t001r01/x:icebox01", own, "fridge", False, False) is None, "nothing of its own: the pin stays"
    assert R.pin_yields("t011r01/t011r0102_00:stairs_t011r0102", own, "escalator up", False, False)
    assert R.pin_yields("t011r01/t011r0102_00:stairs_t011r0102", own, "stairs up", False, False) is None
    assert R.pin_yields("r025r01/r025r0101_00:pc01_1+bm_desk02_1", own, "PC", True, True) is None, "a hand row stays"


def test_a_centers_counter_ends_take_the_lamp_and_no_copy_of_the_bar():
    fill = [{"at": [4, 3], "kind": "counter", "h": 0.7}, {"at": [10, 3], "kind": "counter", "h": 0.7}, {"at": [1, 1], "kind": "bookshelf", "h": 0.9}]
    left, ends = R.counter_ends(fill, [{"at": [4.5, 3.4]}])
    assert [f["kind"] for f in left] == ["bookshelf"]
    assert ends == [(10, 3)], "the own lamp stands on (4, 3) already"
