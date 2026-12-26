"""A thing FireRed has on something (its cell shut, floor beside it: a table, a desk) stands on a made part that holds a thing."""
import json
import os

import pytest

import off_table

PLACE = {'tiles': ['XXXX', '.X..', '....'], 'npcs': [{'local_id': 1, 'graphics': 'X_ITEM_BALL', 'at': [1, 1]}, {'local_id': 2, 'graphics': 'X_SCIENTIST', 'at': [1, 0]},
                                                    {'local_id': 3, 'graphics': 'X_POKEDEX', 'at': [3, 0]}]}
TABLE = {'name': 'room/obj/balltable7_1', 'cells': [[5, 5]]}


def test_a_thing_on_a_table_that_stands_on_no_holder_is_named():
    zone = {'furniture': [TABLE, {'name': 'room/obj/plant01', 'cells': [[6, 6]]}]}
    on = {'cells': {'npc:1': [6, 6], 'npc:2': [7, 7], 'npc:3': [8, 8]}}
    assert off_table.off(PLACE, on, zone) == [(1, 'X_ITEM_BALL', (6, 6)), (3, 'X_POKEDEX', (8, 8))], 'a person is no thing'


def test_a_thing_on_a_holder_and_one_on_the_floor_are_not():
    zone = {'furniture': [TABLE]}
    assert off_table.off(PLACE, {'cells': {'npc:1': [5, 5], 'npc:2': [0, 0], 'npc:3': [5, 5]}}, zone) == []


def test_a_thing_the_layer_has_no_cell_for_is_left_to_the_layer_s_own_count():
    assert off_table.off(PLACE, {'cells': {}}, {'furniture': []}) == []


def test_a_thing_firered_has_on_something_and_that_would_lie_on_the_floor_gets_a_stand_of_its_own(tmp_path):
    """The Museum's Old Amber and two balls of the Hideout B4F lay on bare floor: the cell is shut as the table it was, and the maker stands
    one there. A thing on a shut cell is drawn on the top that stands there, and stays; a cell the floor needs stays walked."""
    (tmp_path / "layers").mkdir()
    (tmp_path / "zones").mkdir()
    (tmp_path / "zones" / "z.json").write_text(json.dumps({"cells": [".....", "....#", "....."]}))
    layer = {"zone": "z", "firered": "m", "cells": {"npc:1": [1, 1], "npc:2": [4, 1], "npc:3": [3, 2]},
             "blocked": [{"cell": [3, 2], "what": "under"}]}
    (tmp_path / "layers" / "z.json").write_text(json.dumps(layer))
    maps = {"m": {"tiles": ["....."], "npcs": [{"local_id": i, "at": [i, 1], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"} for i in (1, 2, 3)]}}
    maps["m"]["tiles"] = [".....", ".XXX.", "....."]
    assert off_table.stand_under(str(tmp_path), maps) == ["m: a stand is made under npc:1, npc:3"]
    got = json.loads((tmp_path / "layers" / "z.json").read_text())["blocked"]
    assert sorted((b["cell"], b["what"]) for b in got) == [([1, 1], off_table.LIES_ON), ([3, 2], off_table.LIES_ON)]
    assert off_table.stand_under(str(tmp_path), maps) == [], "once"
    (tmp_path / "zones" / "z.json").write_text(json.dumps({"cells": ["#.###", "....#", "#.###"]}))
    layer["blocked"] = []
    (tmp_path / "layers" / "z.json").write_text(json.dumps(dict(layer, cells={"npc:1": [1, 1]})))
    assert off_table.stand_under(str(tmp_path), maps) == [], "the way goes through it"


@pytest.mark.parametrize("read", [{"acts": [{"cell": [2, 0], "behavior": 0x85}]}, {"cells": {"npc:1": [2, 1], "sign:2,0": [2, 0]}}], ids=["a town map", "a sign"])
def test_a_stand_never_shuts_the_only_cell_a_thing_is_read_from(tmp_path, read):
    """A clipboard under FireRed's town map: the map is read from the clipboard's cell alone, so no stand is made there."""
    (tmp_path / "layers").mkdir()
    (tmp_path / "zones").mkdir()
    (tmp_path / "zones" / "z.json").write_text(json.dumps({"cells": ["#####", ".....", "....."]}))
    layer = dict({"zone": "z", "firered": "m", "cells": {"npc:1": [2, 1]}, "blocked": []}, **read)
    (tmp_path / "layers" / "z.json").write_text(json.dumps(layer))
    maps = {"m": {"tiles": [".....", ".XXX.", "....."], "npcs": [{"local_id": 1, "at": [1, 1], "graphics": "OBJ_EVENT_GFX_CLIPBOARD"}]}}
    assert off_table.stand_under(str(tmp_path), maps) == []


@pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
def test_no_thing_of_a_made_place_takes_the_only_cell_something_is_read_from():
    """Vermilion house 3 (checker, 12-25 22:48): the clipboard lay on (9, 3), the one cell the town map above it is read from."""
    import glob
    world = os.environ["FIRERED_MADE_WORLD"]
    with open(os.path.join(world, "..", "..", "..", "data", "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    taken = []
    for path in glob.glob(os.path.join(world, "layers", "*.json")):
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
        for layer in [data] + data.get("also", []):
            zone, place = os.path.join(world, "zones", "%s.json" % layer.get("zone")), maps.get(layer.get("firered"))
            if not place or not os.path.exists(zone):
                continue
            with open(zone, encoding="utf-8") as f:
                walked = {(x, z) for z, row in enumerate(json.load(f)["cells"]) for x, c in enumerate(row) if c == "."}
            things = {tuple(layer["cells"]["npc:%d" % n["local_id"]]) for n in place.get("npcs", [])
                      if str(n.get("graphics", "")).endswith(off_table.THINGS[1:]) and "npc:%d" % n["local_id"] in layer["cells"]}      # (a ball is picked up: its cell comes free)
            for read in off_table._read_from(layer):
                free = walked.intersection(read)
                if len(free) == 1 and free <= things:
                    taken.append((layer["firered"], sorted(free)))
    assert not taken, taken


def test_the_stand_is_of_the_kind_fire_red_s_own_tile_shows_under_the_thing(tmp_path):
    """The Museum's amber stands on a display stand, the Ruby on a stone one; the gem's cell is shut in the zone already."""
    (tmp_path / "layers").mkdir()
    (tmp_path / "zones").mkdir()
    (tmp_path / "zones" / "z.json").write_text(json.dumps({"cells": [".....", "..#..", "....."]}))
    (tmp_path / "layers" / "z.json").write_text(json.dumps({"zone": "z", "firered": "m", "cells": {"npc:1": [2, 1], "npc:2": [4, 1]}, "blocked": []}))
    cells = [0] * 15
    cells[6], cells[8] = 852, 688 | 0x400
    maps = {"m": {"tiles": [".....", ".X.X.", "....."], "cells": cells, "tilesets": ["primary/general", "secondary/mt_ember"],
                  "npcs": [{"local_id": 1, "at": [1, 1], "graphics": "OBJ_EVENT_GFX_RUBY"}, {"local_id": 2, "at": [3, 1], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"}]}}
    off_table.stand_under(str(tmp_path), maps)
    got = json.loads((tmp_path / "layers" / "z.json").read_text())["blocked"]
    assert [(b["cell"], b.get("piece")) for b in got] == [([2, 1], "stone_stand"), ([4, 1], None)]
