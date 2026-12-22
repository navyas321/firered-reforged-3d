"""Every Pokemon Center's 1F has its escalator, no block on its cells (rooms-four-stops): Viridian's shipped pick was a house's staircase, let go as no escalator, and nothing
took its place. usage: python -m pytest test_center_escalators.py"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.dirname(os.path.dirname(HERE))
ROMFS = os.environ.get("FIRERED_LETSGO_ROMFS", "")


def load(name):
    with open(os.path.join(PROTO, name), encoding="utf-8") as f:
        return json.load(f)


def test_every_centers_escalator_is_made_or_is_its_shipped_one_on_both_its_cells():
    table = load("rooms.json")
    plans, released = load("room-plans.json")["rooms"], load("room-plans-released.json")["rooms"]
    centers = [r["map"] for r in table["rooms"] if r["map"].endswith("_PokemonCenter_1F")]
    assert len(centers) >= 18
    for name in centers:
        piece = [p for p in plans[name] if p["kind"] == "escalator up"]
        assert len(piece) == 1 and piece[0]["size"] == [1.0, 2.0], (name, piece)
        pin = released.get(name, {}).get("pieces", {}).get("escalator up")
        kept = pin and not rooms.pin_yields(pin["source"], "", "escalator up", False, False)
        assert rooms.made_how(table, name, "escalator up") == "escalator_up" or kept, (name, pin)


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_viridians_center_is_made_with_its_escalator(tmp_path):
    row = next(r for r in load("rooms.json")["rooms"] if r["map"] == "ViridianCity_PokemonCenter_1F")
    run = rooms.RoomRun(ROMFS, str(tmp_path / "out"), PROTO, str(tmp_path / "work"))
    made = rooms.make_rooms(run, [row], log=lambda *a: None)
    assert made["rooms"][row["map"]]["pieces"]["escalator up"]["source"] == "made:escalator_up"
    assert not any(k == "escalator up" for _, k in made.get("unbound", {}))
    assert rooms.end_checks(made) == []
