"""The alias table and the rows files: one small file a zone."""
import json
import os

import pytest

import alias


def write(folder, zone, firered, from_, rows=()):
    with open(os.path.join(folder, zone + ".json"), "w", encoding="utf-8") as f:
        json.dump({"zone": zone, "firered": firered, "from": from_, "rows": list(rows)}, f)


def test_the_table_is_read_from_the_zones_files(tmp_path):
    write(tmp_path, "made001", "made_town", "made_house")
    write(tmp_path, "made002", "made_house", "made_town", [{"event": "npc:1", "cell": [1, 1]}])
    table = alias.read(str(tmp_path))
    assert table.zone_of == {"made_town": "made001", "made_house": "made002"}
    assert table.files["made002"]["rows"] == [{"event": "npc:1", "cell": [1, 1]}]
    assert alias.hand_rows(table) == 1


def test_a_place_named_twice_or_a_file_under_another_name_is_refused(tmp_path):
    write(tmp_path, "made001", "made_town", "made_house")
    write(tmp_path, "made002", "made_town", "made_house")
    with pytest.raises(ValueError, match="made_town"):
        alias.read(str(tmp_path))
    os.remove(os.path.join(tmp_path, "made002.json"))
    os.rename(os.path.join(tmp_path, "made001.json"), os.path.join(tmp_path, "made009.json"))
    with pytest.raises(ValueError, match="made009"):
        alias.read(str(tmp_path))


def test_wave_0s_table_is_six_places():
    table = alias.read(alias.ROWS)
    assert sorted(table.zone_of) == ["bedroom", "home", "lab", "pallet", "rival_home", "route1"]
    assert all(f["from"] in table.zone_of for f in table.files.values())
