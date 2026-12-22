"""kp-room-furniture (12-21, owner 16:15: nothing of FireRed's furniture is left out): the Trainer Tower lobby's statue was the Champion room's (pinned from the
release) and the Vermilion Gym's machine the Trainer Tower's (found 'anywhere'): a room whose own model has no part of a kind is not given a piece from another room.
The rooms table's `made_by_rule` rows have the piece made here, on FireRed's cells. Run: python -m pytest tools/letsgo/test_room_made_by_rule.py"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.dirname(os.path.dirname(HERE))


def table():
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        return json.load(f)


def test_the_table_has_the_lobbys_computer_and_the_gym_machine_made_by_rule_and_nothing_else_of_theirs():
    t = table()
    assert rooms.made_how(t, "TrainerTower_Lobby", "computer") == "pc"
    # (pieces-another-thing: the lobby's statue is Let's Go's own gym statue, over its pin, no longer made)
    assert rooms.made_how(t, "TrainerTower_Lobby", "statue") is None
    assert any(c["map"] == "TrainerTower_Lobby" and c.get("over_pin") and "statue" in c["piece"] for c in t["corrections"])
    assert rooms.made_how(t, "VermilionCity_Gym", "machine") == "machine"
    assert rooms.made_how(t, "TrainerTower_Lobby", "counter") is None, "only the kind the row names"
    assert rooms.made_how(t, "TrainerTower_Elevator", "computer") is None, "only the room the row names"
    assert rooms.made_how({}, "TrainerTower_Lobby", "computer") is None


def test_nothing_is_left_out_by_the_table():
    assert "leave_out" not in table(), "owner 16:15: no FireRed furniture is left out"


def _glb_box(path):
    lo, hi = rooms.glb_box(path)
    return [h - l for l, h in zip(lo, hi)]


def test_a_machine_and_a_statue_are_made_to_the_cells_they_are_given(tmp_path):
    for how, maker in (("machine", rooms.machine_piece), ("statue", rooms.statue_piece)):
        for w, d in ((1.0, 1.0), (2.0, 1.0), (1.0, 2.0)):
            out = str(tmp_path / f"{how}_{w}_{d}.glb")
            size, ys = maker(out, w, d)
            sx, sy, sz = _glb_box(out)
            assert sx <= w + 1e-6 and sz <= d + 1e-6, (how, w, d, sx, sz)
            assert sx >= w - 0.3 and sz >= d - 0.3, "it fills its cells, a hand's width short each side"
            assert abs(ys[0]) < 1e-6 and 0.9 < sy < 2.0, (how, ys)


def test_the_importer_asks_the_table_before_it_reads_the_release_pin():
    src = open(os.path.join(HERE, "import_letsgo_rooms.py"), encoding="utf-8").read()
    ask, pin = src.index("if made_how(rooms_data, name, kind):"), src.index('pin = pinned.get(name, {}).get("pieces", {}).get(kind)')
    assert ask < pin


def test_the_centers_first_aid_box_is_made_by_rule_not_left_undrawn(tmp_path):
    """D-1288 drew nothing for the Centers' first-aid box; the owner (16:15) reversed it: the kind is made on its cell, on the counter."""
    kinds = json.load(open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8"))["kinds"]
    info = rooms.scoped(kinds["first-aid box"], "ViridianCity_PokemonCenter_1F")
    assert info.get("made") == "firstaid" and not info.get("none")
    out = str(tmp_path / "aid.glb")
    size, ys = rooms.firstaid_piece(out, 1.0, 1.0)
    sx, sy, sz = _glb_box(out)
    assert 0.3 < sx <= 1.0 and 0.2 < sz <= 1.0, (sx, sz)
    assert 0.85 <= ys[0] and ys[1] < 1.5, "it stands on the counter, about 0.9 up"


def test_the_trainer_tower_lobbys_first_aid_box_is_made_too():
    kinds = json.load(open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8"))["kinds"]
    assert rooms.scoped(kinds["first-aid box"], "TrainerTower_Lobby").get("made") == "firstaid"


def test_a_furniture_kind_that_stays_unbound_is_made_by_rule_except_where_the_rule_keeps_it():
    """furn-made-by-rule slice 2: the piece the game drops (RC-19 unbound) is not left to show a block."""
    piece = {"class": "piece"}
    assert rooms.made_when_unbound(piece, "machine", False, False)
    assert not rooms.made_when_unbound(piece, "machine", False, True), "a released room keeps what it shipped with"
    assert not rooms.made_when_unbound(piece, "counter", False, False), "the counter's own straight bar draws it"
    assert not rooms.made_when_unbound(piece, "stairs up", True, False), "a way up is never made"
    assert not rooms.made_when_unbound({"class": "wall"}, "poster", False, False)


def test_the_unbound_branch_asks_the_rule_before_it_marks_the_kind_unbound():
    src = open(os.path.join(HERE, "import_letsgo_rooms.py"), encoding="utf-8").read()
    ask = src.index("elif made_when_unbound(info, kind, stairs, frozen(name))")
    mark = src.index("unbound[(name, kind)] = whole_s")
    assert ask < mark


def test_the_day_cares_computer_and_table_are_made_by_rule_not_cut_from_another_house():
    """rooms-wrong-furniture: the Day Care's PC was Cerulean's computer cut with that house's desk, its table Pewter's house table."""
    t = table()
    for room in ("Route5_PokemonDayCare", "FourIsland_PokemonDayCare"):
        assert rooms.made_how(t, room, "PC") == "pc", room
    assert rooms.made_how(t, "Route5_PokemonDayCare", "table") == "table"
    assert rooms.made_how(t, "FourIsland_PokemonDayCare", "machine") == "machine", "BUG-00b2c402: not Trainer Tower's machine"
    assert rooms.made_how(t, "PokemonCenter_1F", "PC") is None, "the Centers keep their own"
    assert rooms.made_how_for("PC") == "pc" and rooms.made_how_for("table") == "table"


def test_a_computer_and_a_table_are_made_to_the_cells_they_are_given(tmp_path):
    for how, maker in (("pc", rooms.pc_piece), ("table", rooms.table_piece)):
        assert how in rooms.COLOURED
        for w, d in ((1.0, 1.0), (2.0, 2.0)):
            size, _ = maker(str(tmp_path / f"{how}{w}{d}.glb"), w, d)
            x, y, z = _glb_box(str(tmp_path / f"{how}{w}{d}.glb"))
            assert x <= w + 1e-6 and z <= d + 1e-6, (how, w, d, x, z)
            assert 0.3 < y < 1.3, (how, y)
    pc = _glb_box(str(tmp_path / "pc1.01.0.glb"))
    assert pc[0] <= 1.0 and pc[2] <= 1.0, "the computer stands on its cell, with no desk to the sides"
