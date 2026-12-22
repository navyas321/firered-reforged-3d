"""The roof's drinks machines fill their cells: FireRed draws them three wide, so whole machines stand side by side, at their true size. usage: python -m pytest"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402


def test_a_drinks_machine_is_laid_as_whole_machines_along_its_cells():
    kind = json.load(open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8"))["kinds"]["vending machine"]
    assert kind.get("repeat"), "one machine is drawn for a run three cells wide"
    one = [(-0.55 * rooms.UNIT, 0.55 * rooms.UNIT), (0.0, 1.8 * rooms.UNIT), (-0.36 * rooms.UNIT, 0.36 * rooms.UNIT)]
    sx, sz, fits = rooms.repeat_squeeze(one, 0, (2.92, 1.92))[:3]
    assert fits and sx >= 0.99
