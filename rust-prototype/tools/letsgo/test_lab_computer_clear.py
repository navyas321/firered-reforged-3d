"""Oak's Lab's computer run (cells 0..3 of row 1) lies where Let's Go's own ball machine stands, to 2.5 cells from the west wall (rooms-next): the made computer is on the one
cell clear of it. usage: python -m pytest test_lab_computer_clear.py"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.dirname(os.path.dirname(HERE))
LAB = "PalletTown_ProfessorOaksLab"
ROMFS = os.environ.get("FIRERED_LETSGO_ROMFS", "")
MACHINE_EAST = 2.51      # the east end of Let's Go's machine and its hoses in the made room, in cells from the west wall


def load(name):
    with open(os.path.join(PROTO, name), encoding="utf-8") as f:
        return json.load(f)


def test_no_made_computer_stands_in_the_labs_own_machine(tmp_path):
    table = load("rooms.json")
    run = [p for p in load("room-plans.json")["rooms"][LAB] if p["kind"] == "computer"]
    assert [p["cells"] for p in run] == [[[0, 1], [1, 1], [2, 1], [3, 1]]]
    made = {}
    whole = rooms._made_parts
    rooms._made_parts = lambda out, parts, *a, **k: made.update({p[0]: p[2] for p in parts}) or whole(out, parts, *a, **k)
    try:
        rooms.MAKERS["pc"](str(tmp_path / "pc.glb"), 4.0, 1.0, **rooms.made_extra(table, LAB, "computer"))
    finally:
        rooms._made_parts = whole
    assert len(made["stand"]) == 1
    centre = 2.0      # the run's middle, in cells from the west wall
    assert min(lo[0] for boxes in made.values() for lo, _ in boxes) + centre > MACHINE_EAST
    assert rooms.made_extra(table, "PokemonMansion_2F", "computer") == {}


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_the_lab_is_made_with_its_one_computer_and_no_other_on_the_machines_cells(tmp_path):
    row = next(r for r in load("rooms.json")["rooms"] if r["map"] == LAB)
    run = rooms.RoomRun(ROMFS, str(tmp_path / "out"), PROTO, str(tmp_path / "work"))
    room = rooms.make_rooms(run, [row], log=lambda *a: None)["rooms"][LAB]
    assert room["pieces"]["computer"]["source"] == "made:pc"
    assert not [f for f in room.get("fill", []) if f["kind"] == "computer" and f["at"][0] < 3], room.get("fill")
