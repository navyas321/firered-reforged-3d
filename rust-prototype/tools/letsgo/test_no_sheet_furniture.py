"""A standing thing's pick with no depth is no furniture: it is made by rule (the Celadon Department Store 2F's counter). usage: python -m pytest test_no_sheet_furniture.py"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

ROOM = "CeladonCity_DepartmentStore_2F"


@pytest.mark.skipif(not os.environ.get("FIRERED_LETSGO_ROMFS"), reason="needs your Let's Go files")
def test_the_department_stores_counter_is_made_by_rule_and_has_its_corner_bar(tmp_path):
    """The room as the importer makes it, from your files."""
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        row = next(r for r in json.load(f)["rooms"] if r["map"] == ROOM)
    run = rooms.RoomRun(os.environ["FIRERED_LETSGO_ROMFS"], str(tmp_path / "out"), PROTO, str(tmp_path / "work"))
    counter = rooms.make_rooms(run, [row], log=lambda *_: None)["rooms"][ROOM]["pieces"]["counter"]
    assert counter["source"] == "made:counter" and min(counter["size"][0], counter["size"][2]) > 0.5, counter
    assert min(counter["run"]["size"]) > 0.5, counter


def test_a_sheet_is_refused_and_a_counter_with_depth_is_taken():
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        info = json.load(f)["kinds"]["counter"]
    box = lambda w, h, d: ((0.0, w * rooms.UNIT), (0.0, h * rooms.UNIT), (0.0, d * rooms.UNIT))
    assert rooms.stands_as_a_sheet(info, False, box(1.194, 0.65, 0.016))      # as the import read the 2F's part
    assert rooms.stands_as_a_sheet(info, False, box(0.016, 0.65, 1.194))
    assert not rooms.stands_as_a_sheet(info, False, box(2.846, 0.65, 0.3))
    assert not rooms.stands_as_a_sheet(info, True, box(1.194, 0.65, 0.016))
