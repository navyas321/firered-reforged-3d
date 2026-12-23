"""Two stops of released rooms (rooms-four-stops). The Pewter Museum's desk took the room's own desk, which its pinned computer already stands on (RC-13a); Viridian's School
asked for its shipped picture as its town map, which the map's words no longer find. usage: python -m pytest test_museum_base_and_school_map.py"""
import inspect
import json
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def released():
    with open(os.path.join(PROTO, "room-plans-released.json"), encoding="utf-8") as f:
        return json.load(f)["rooms"]


class Own:
    def __init__(self, key, names):
        self.key, self.names = key, names

    def name(self, bone):
        return self.names[bone]


def test_the_museums_desk_is_not_the_one_under_its_computer():
    pin = released()["PewterCity_Museum_1F"]
    model = Own("t003r01/t003r0101_00", {1: "bm_desk02_1", 2: "desk_other"})
    taken = rooms.pinned_bases(pin, "desk")
    assert (model.key, "bm_desk02_1") in taken
    pick = lambda bone: {"item": (0, model, bone, None, None, None, 1.0)}
    assert rooms.off_the_bases({"a": pick(1)}, taken) == {}      # the only own desk is drawn already: the shipped pick stays
    assert list(rooms.off_the_bases({"a": pick(1), "b": pick(2)}, taken)) == ["b"]
    assert not rooms.pin_yields(pin["pieces"]["desk"]["source"], model.key, "desk", False, False)


def test_no_released_room_offers_a_kind_a_part_another_kind_stands_on():
    for name, pin in released().items():
        for kind in pin.get("pieces", {}):
            for other, piece in pin["pieces"].items():
                key, _, names = piece["source"].partition(":")
                if other != kind and "+" in names:
                    model = Own(key, {1: names.split("+")[1]})
                    assert rooms.off_the_bases({"r": {"item": (0, model, 1)}}, rooms.pinned_bases(pin, kind)) == {}, (name, kind, other)


def test_the_selection_keeps_off_the_bases_before_it_picks():
    src = inspect.getsource(rooms.make_rooms)
    assert src.index("off_the_bases(") < src.index("pin_yields(") < src.index("TAKEN_BASES[0] = pinned_bases(")


def test_the_schools_shipped_picture_is_let_go_as_its_town_map():
    pin = released()["ViridianCity_School"]["pieces"]["town map"]["source"]
    assert rooms.pin_yields(pin, "t002r01/t002r0101_00", "town map", False, False) == "a picture is no town map (D-1411)"
    assert not rooms.pin_yields("t002pc01/t002pc01_00:com_pc_map_01", "t002r01/t002r0101_00", "town map", False, False)
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        kind = json.load(f)["kinds"]["town map"]
    assert kind["named"] == ["t002pc01/t002pc01_00:com_pc_map_01"]      # the part it takes instead


ROMFS = os.environ.get("FIRERED_LETSGO_ROMFS", "")


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
@pytest.mark.parametrize("name", ["ViridianCity_School", "PewterCity_Museum_1F", "CeruleanCity_Gym", "CeruleanCity_House2"])
def test_the_stopped_room_is_made_to_its_end(tmp_path, name):
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        row = next(r for r in json.load(f)["rooms"] if r["map"] == name)
    run = rooms.RoomRun(ROMFS, str(tmp_path / "out"), PROTO, str(tmp_path / "work"))
    made = rooms.make_rooms(run, [row], log=lambda *a: None)
    assert rooms.end_checks(made) == []
