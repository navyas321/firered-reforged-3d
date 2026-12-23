"""BUG-2f7c85f3 (trainer-tower-roof-block): the Trainer Tower's roof. FireRed's lift stands in a raised house of two cells, its aerials are thin."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as R  # noqa: E402
import room_cover  # noqa: E402

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")


def test_the_roofs_lift_door_stands_in_its_house(tmp_path):
    size, y = R.lift_house_piece(str(tmp_path / "lift.glb"), 4.0, 0.0)
    assert size[2] >= 1.0, "a house behind the door, not a pane free in the sky"
    assert size[1] >= 2.1 and y[0] == 0.0
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        rows = json.load(f)["made_by_rule"]
    assert any(r["map"] == "TrainerTower_Roof" and r["kind"] == "elevator door" and r["how"] == "lift_house" for r in rows)


def test_nothing_is_stood_over_the_shaft_of_an_aerial():
    assert "lamp post" in room_cover.NOT_FILLED


def test_the_dojos_windows_are_the_round_ones():
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        rows = json.load(f)["made_by_rule"]
    assert any(r["map"] == "SaffronCity_Dojo" and r["kind"] == "window" and r["how"] == "round_window" for r in rows)
