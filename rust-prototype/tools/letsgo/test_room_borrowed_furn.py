"""borrowed-furn (12-21, BUG-00b2c402): the 1.3.1 import drew furniture BORROWED from another kind of building ('anywhere'): 21 counters, 18 PCs, 17 monitors, 15 tables, 5 computers
and 1 desk. The room's own building is looked in before another kind of building's (search_places), and where no building of the room has the part the piece is made by rule
(counter, monitor, table, pc: the rooms table's made_by_rule rows) on FireRed's cells; the Centers' upper floors take the ground floors' PC by a hand row.
Run: python -m pytest tools/letsgo/test_room_borrowed_furn.py"""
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


def _box(path):
    lo, hi = rooms.glb_box(path)
    return [h - l for l, h in zip(lo, hi)]


def test_the_own_building_is_looked_in_before_another_kind_of_building():
    room = {"map": "SilphCo_3F", "letsgo": "t011r04/t011r0403_00", "building": "house"}
    models = {"t011r04": ["t011r04/t011r0402_00", "t011r04/t011r0403_00"], "t004r03": ["t004r03/t004r0301_00"]}
    places = [p for p, _ in rooms.search_places(room, "t011r04", ["t011r04", "t004r03"], [], lambda f: models[f])]
    assert places.index("own building") < places.index("anywhere"), places


def test_the_borrowed_counters_monitors_tables_computers_and_desk_are_made_by_rule():
    t = table()
    rows = [r for r in t["made_by_rule"] if r["why"].split(" ")[0] == "borrowed-furn"]
    by_kind = {}
    for r in rows:
        by_kind.setdefault(r["kind"], []).append(r["map"])
    assert {k: len(v) for k, v in by_kind.items()} == {"counter": 21, "monitor": 17, "table": 15, "computer": 5, "desk": 1, "PC": 2}, {k: len(v) for k, v in by_kind.items()}
    assert rooms.made_how(t, "VermilionCity_PokemonCenter_2F", "counter") == "counter"
    assert rooms.made_how(t, "OneIsland_Harbor", "monitor") == "monitor"
    assert rooms.made_how(t, "SaffronCity_PokemonCenter_1F", "table") == "table"
    assert rooms.made_how(t, "PalletTown_ProfessorOaksLab", "computer") == "pc"
    assert rooms.made_how(t, "SSAnne_CaptainsOffice", "desk") == "table"
    assert rooms.made_how(t, "TrainerTower_Lobby", "PC") == "pc"
    assert rooms.made_how(t, "VermilionCity_PokemonCenter_1F", "counter") is None, "a room whose own counter fits keeps it"


def test_the_makers_a_row_names_are_all_known():
    t = table()
    assert {r["how"] for r in t["made_by_rule"]} <= set(rooms.MAKERS), {r["how"] for r in t["made_by_rule"]} - set(rooms.MAKERS)
    assert {"counter", "monitor"} <= set(rooms.COLOURED)


def test_a_counter_is_one_straight_cell_the_run_lays_side_by_side(tmp_path):
    out = str(tmp_path / "counter.glb")
    size, ys = rooms.counter_piece(out, 4.0, 1.0)
    sx, sy, sz = _box(out)
    assert abs(sx - 1.0) < 1e-6, "one cell wide whatever the run: the pieces meet when laid along it"
    assert 0.6 < sy < 0.8 and 0.7 < sz <= 1.0, (sx, sy, sz)
    assert abs(ys[0]) < 1e-6


def test_a_monitor_hangs_on_its_cell_above_the_floor(tmp_path):
    out = str(tmp_path / "monitor.glb")
    size, ys = rooms.monitor_piece(out, 1.0, 1.0)
    sx, sy, sz = _box(out)
    assert 0.5 < sx <= 1.0 and 0.4 < sy < 0.8 and sz < 0.2, (sx, sy, sz)
    assert ys[0] >= 0.9, "it is a screen on the wall, not on the floor"


def test_the_kind_names_give_these_makers():
    assert rooms.made_how_for("counter") == "counter" and rooms.made_how_for("monitor") == "monitor"
    assert rooms.made_how_for("computer") == "pc" and rooms.made_how_for("desk") == "table"


def test_the_centers_upper_floors_have_the_ground_floors_pc_by_a_hand_row():
    t = table()
    row = next(c for c in t["corrections"] if c.get("piece") == "r025r01/r025r0101_00:pc01_1" and c["at"] == [3, 2] and c["why"].startswith("borrowed-furn"))
    for m in ("VermilionCity_PokemonCenter_2F", "CeruleanCity_PokemonCenter_2F", "SevenIsland_PokemonCenter_2F", "Route10_PokemonCenter_2F"):
        assert rooms.row_in(row, m), m
    assert not rooms.row_in(row, "VermilionCity_PokemonCenter_1F")
