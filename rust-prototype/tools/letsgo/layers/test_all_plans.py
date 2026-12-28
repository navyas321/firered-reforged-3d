"""The plan checks of design 2.0.0, section 4 (test 2), over ALL plans at once: every aliased place whose zone is made has no fault.
The made world is read where FR3D_LG_WORLD says (with FR3D_WORLD_JSON and FR3D_FIELD_JSON, the player's own game data); without it the same step runs on a made-up world."""
import json
import os

import pytest

import anchors
import checks
import plan
import things
import zone_form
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


def test_a_tree_the_zone_lets_one_walk_round_is_moved_to_shut_it(tmp_path):
    got = made_world(tmp_path, [".....", ".#.##", ".....", "##.##"], [TREE, BALL], SPOTS)
    assert faults_of(got) == []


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


def test_the_plan_is_judged_where_its_people_end_up(tmp_path, monkeypatch):
    """Pewter: the aide was judged where Let's Go has him, before he was stood by his step."""
    def moves(place, cells, *a, **k):
        if "npc:2" in cells:
            cells["npc:2"] = (3, 0)
            return ["npc:2"]
        return []
    seen = []
    real = checks.check
    monkeypatch.setattr(anchors, "by_boxes", moves)
    monkeypatch.setattr(checks, "check", lambda place, zone, made, *a: seen.append(made.cells.get("npc:2")) or real(place, zone, made, *a))
    made_world(tmp_path, [".....", "##.##", ".....", "##.##"], [TREE, BALL], SPOTS)
    assert (3, 0) in seen and (1, 0) not in seen, seen


def key_door_faults(place, zone, layer, opened):
    """Silph: with no key, with every door's flag and with each door's alone, the zone's ground reaches the same people, things and
    signs from the floor's ways as FireRed's does. -> ["<flags held>: <event> ..."], empty where it does."""
    def reach(ground, ways, events):
        seen = {c for w in ways for c in ((w[0], w[1]), (w[0] + 1, w[1]), (w[0] - 1, w[1]), (w[0], w[1] + 1), (w[0], w[1] - 1)) if c in ground}
        todo = list(seen)
        for x, y in todo:
            for n in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if n in ground and n not in seen:
                    seen.add(n)
                    todo.append(n)
        return {i for i, (x, y) in events if {(x, y), (x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)} & seen}

    card = {c: o["flag"] for c, o in opened.items() if "flag" in o}
    theirs = zone_form.fr_grid(place)[0] | set(card)
    ours = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} - {tuple(b["cell"]) for b in layer.get("blocked", [])}
    events = [(e["id"], tuple(e["at"])) for e in anchors.events(place) if e["kind"] not in ("warp", "trigger") and e["id"] in layer["cells"]
              # not the card reader on a door itself: the made doorway is one cell deep and is pressed from both sides, where each of
              # FireRed's two rows is pressed from one (rooms.own holds it on the doorway, test_rooms)
              and tuple(e["at"]) not in card]
    # nor one FireRed's ground never reaches, with every card: who is spoken to over a counter (1F's receptionist), wherever she stands
    spoken = reach(theirs, [tuple(w["at"]) for w in place.get("warps", [])], events)
    events = [e for e in events if e[0] in spoken]
    out = []
    for have in [set(), set(card.values())] + [{f} for f in sorted(set(card.values()))]:
        fr = reach(theirs - {c for c, f in card.items() if f not in have}, [tuple(w["at"]) for w in place.get("warps", [])], events)
        shut = {tuple(c) for g in layer.get("gates", []) if not any(o.get("flag") in have for o in g.get("opens", [])) for c in g["cells"]}
        made = reach(ours - shut, [tuple(c) for d in zone.get("doors", []) for c in d["cells"]],
                     [(i, tuple(layer["cells"][i])) for i, _ in events])
        if fr != made:
            out.append("%s: %s" % (sorted(have), ", ".join(sorted(fr ^ made))))
    return out


def test_a_key_thing_reached_with_no_key_is_said():
    place = {"tiles": [[0] * 5], "cells": [0, 0, 0x400, 0, 0], "behaviors": [0] * 5, "warps": [{"at": [0, 0], "map": "m"}], "npcs": [{"local_id": 1, "at": [4, 0]}]}
    zone = {"cells": ["....."], "doors": [{"cells": [[0, 0]]}]}
    opened = {(2, 0): {"flag": 641}}
    gate = {"cells": [[2, 0]], "opens": [{"flag": 641}]}
    assert key_door_faults(place, zone, {"cells": {"npc:1": [4, 0]}, "gates": [gate]}, opened) == []
    assert key_door_faults(place, zone, {"cells": {"npc:1": [4, 0]}}, opened) == ["[]: npc:1"]


@pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
def test_every_silph_floor_is_shut_and_opened_by_its_doors_as_fire_red_s():
    world = os.environ["FIRERED_MADE_WORLD"]
    _, maps, zones, layers = things.read(world, os.path.join(world, "..", "..", "..", "data"))
    with open(os.path.join(world, "..", "..", "..", "data", "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    said = []
    for layer in layers:
        if layer["firered"].startswith("silph_co_") and layer["firered"] != "silph_co_elevator":
            place = maps[layer["firered"]]
            said += [layer["firered"] + " " + f for f in key_door_faults(place, zones[layer["zone"]], layer, plan.opened_of(place, field))]
            path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "rows", layer["zone"] + ".json")
            with open(path, encoding="utf-8") as f:     # a row's wall is FireRed's own (11F's doorway side)
                rowed = {tuple(c) for r in json.load(f)["rows"] if r.get("what") == "wall" for c in r.get("block", ())}
            assert not [b for b in layer.get("blocked", []) if b.get("what") == "wall" and tuple(b["cell"]) not in rowed], layer["firered"] + " has a wall of ours"
    assert said == []
