"""The plan checks of design 2.0.0, section 4 (test 2), over ALL plans at once: every aliased place whose zone is made has no fault.
The made world is read where FR3D_LG_WORLD says (with FR3D_WORLD_JSON and FR3D_FIELD_JSON, the player's own game data); without it the same step runs on a made-up world."""
import json
import os

import pytest

import plan
from test_plan import firered, made_zone, put


def faults_of(got):
    return [name + ": " + f for name, p in got.places.items() for f in p.faults] + got.doors


def made_world(tmp_path, cells, npcs, spots):
    """Three places in a row of rows files; only two of their zones are made."""
    for zone, name, come in (("made001", "made_town", "made_house"), ("made002", "made_house", "made_town"), ("made003", "made_later", "made_town")):
        put(tmp_path / "rows" / (zone + ".json"), {"zone": zone, "firered": name, "from": come, "rows": []})
    town = dict(made_zone("made001", "made002", [2, 2], spots), cells=cells)
    put(tmp_path / "lg" / "zones" / "made001.json", town)
    put(tmp_path / "lg" / "zones" / "made002.json", made_zone("made002", "made001", [2, 2]))
    fr = [firered("made_town", "made_house", npcs), firered("made_house", "made_town"), firered("made_later", "made_town")]
    # FireRed's town: a wall across row 1 with one gap, at (2, 1).
    fr[0]["cells"] = [0x3400 if i in (5, 6, 8, 9) else 0x3000 for i in range(20)]
    return plan.run(str(tmp_path / "lg"), {m["id"]: m for m in fr}, str(tmp_path / "rows"))


TREE = {"local_id": 1, "at": [2, 1], "graphics": "OBJ_EVENT_GFX_CUT_TREE"}
BALL = {"local_id": 2, "at": [1, 0], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"}
SPOTS = [{"id": "t", "kind": "object", "cell": [2, 1], "model": "iaigiri_tree"}, {"id": "i", "kind": "item", "cell": [1, 0]}]


def test_every_made_zone_is_checked_and_the_rest_are_named_as_not_made(tmp_path):
    got = made_world(tmp_path, [".....", "##.##", ".....", "##.##"], [TREE, BALL], SPOTS)
    assert faults_of(got) == []
    assert sorted(got.places) == ["made_house", "made_town"] and got.not_made == ["made_later (made003)"]


def test_a_tree_the_zone_lets_one_walk_round_is_a_fault(tmp_path):
    got = made_world(tmp_path, [".....", ".#.##", ".....", "##.##"], [TREE, BALL], SPOTS)
    assert faults_of(got) == ["made_town: npc:1 does not shut the way to npc:2"]


def test_a_thing_across_water_is_reached_by_surfing(tmp_path):
    got = made_world(tmp_path, [".....", "~~.~~", ".....", "##.##"], [BALL], SPOTS)
    assert faults_of(got) == []


@pytest.mark.skipif(not os.environ.get("FR3D_LG_WORLD"), reason="no made world named (FR3D_LG_WORLD)")
def test_all_plans_of_the_made_world():
    with open(os.environ["FR3D_WORLD_JSON"], encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    with open(os.environ["FR3D_FIELD_JSON"], encoding="utf-8") as f:
        field = json.load(f)
    got = plan.run(os.environ["FR3D_LG_WORLD"], maps, field=field)
    assert faults_of(got) == [], plan.report(got)
