"""The rows files made by rule from the places table (made-up rows): one place on one zone is written, the rest is listed."""
import json

import make_rows

TABLE = """# x
## 1. Zones
| zone | kind | holds | FireRed's place on it | brings | adds | grade |
|---|---|---|---|---|---|---|
| made001 | town | P1 | made_town | P1 | all | plain |
| made002 | room | P1 | none |  | nothing | none |
| made003 | route | P1 | made_road | P1 | all | plain |
| made004 | route | P1 | made_road | P1 | all | plain |
| made005 | route | P1 | made_sea_north, made_sea_south | P1 | all | plain |
| made006 | room | P1 | made_gone | P1 | all | plain |
## 2. Added
| made_island | town | P1 | Let's Go's |
"""


def test_one_place_on_one_zone_is_written_and_nothing_else_is_guessed(tmp_path):
    made, listed = make_rows.make(TABLE, {"made_town", "made_road", "made_sea_north", "made_sea_south"}, str(tmp_path))
    assert made == ["made001"]
    assert json.loads((tmp_path / "made001.json").read_text(encoding="utf-8")) == {"zone": "made001", "firered": "made_town", "rows": []}
    assert listed == ["made_gone: no place of that name in the game (made006)", "made_road: on 2 zones (made003, made004)",
                      "made005: 2 places on one zone (made_sea_north, made_sea_south)"]


def test_a_file_that_is_there_keeps_its_rows(tmp_path):
    (tmp_path / "made001.json").write_text('{"zone": "made001", "firered": "made_town", "rows": [{"event": "npc:1", "cell": [1, 1]}]}', encoding="utf-8")
    made, _ = make_rows.make(TABLE, {"made_town"}, str(tmp_path))
    assert made == [] and "npc:1" in (tmp_path / "made001.json").read_text(encoding="utf-8")
