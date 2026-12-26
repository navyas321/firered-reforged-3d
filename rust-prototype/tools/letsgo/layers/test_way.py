"""A ball FireRed keeps off the way is never laid on a one-wide way of ours: the Thunder Stone stood in the only way to ZAPDOS."""
import json

import way
from test_things import place


def world(tmp_path, rows, cells):
    (tmp_path / "layers").mkdir()
    (tmp_path / "zones").mkdir()
    (tmp_path / "zones" / "z.json").write_text(json.dumps({"cells": rows}))
    (tmp_path / "layers" / "z.json").write_text(json.dumps({"zone": "z", "firered": "m", "cells": cells}))


def laid(tmp_path):
    return json.loads((tmp_path / "layers" / "z.json").read_text())["cells"]


BALL = {"local_id": 1, "at": [2, 1], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"}


def test_a_pocket_s_ball_in_our_one_wide_way_goes_to_the_nearest_cell_off_it(tmp_path):
    world(tmp_path, [".....", "####.", "#####"], {"npc:1": [2, 0]})
    said = way.clear(str(tmp_path), {"m": place("m", [".....", "##.##", "#####"], npcs=[BALL])})
    assert laid(tmp_path) == {"npc:1": [0, 0]} and said == ["m: a thing is off the way: npc:1"]


def test_a_ball_firered_has_in_the_way_stays_and_a_cell_already_held_is_not_taken(tmp_path):
    world(tmp_path, [".....", "####.", "#####"], {"npc:1": [2, 0], "npc:2": [0, 0]})
    assert way.clear(str(tmp_path), {"m": place("m", ["#####", ".....", "#####"], npcs=[BALL])}) == []
    way.clear(str(tmp_path), {"m": place("m", [".....", "##.##", "#####"], npcs=[BALL])})
    assert laid(tmp_path)["npc:1"] == [4, 1]
