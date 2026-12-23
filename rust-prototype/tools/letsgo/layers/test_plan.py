"""The six-places step run to its end on a made-up world and two made-up FireRed places."""
import json

import pytest

import plan


def put(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data), encoding="utf-8")


def made_zone(name, door_to, arrive, spots=()):
    return {"format": 1, "zone": name, "cells": ["#####", "#...#", "#...#", "##.##"], "width": 5, "height": 4, "joins": [], "spots": list(spots),
            "doors": [{"id": name + ":door:0", "cells": [[2, 3]], "dir": "south", "to": door_to, "arrive": arrive}]}


def firered(name, door_to, npcs=()):
    return {"id": name, "tiles": ["aaaaa"] * 4, "cells": [0x3000] * 20, "behaviors": [0x69 if i == 17 else 0 for i in range(20)], "npcs": list(npcs), "warps": [{"at": [2, 3], "map": door_to}]}


def world(tmp_path, arrive=(2, 2), field=None, coords=(), rows=(), extra=(), town_doors=()):
    put(tmp_path / "rows" / "made001.json", {"zone": "made001", "firered": "made_town", "from": "made_house", "rows": []})
    put(tmp_path / "rows" / "made002.json", {"zone": "made002", "firered": "made_house", "from": "made_town", "rows": list(rows)})
    put(tmp_path / "lg" / "zones" / "made001.json", made_zone("made001", "made002", list(arrive), [{"id": "made001:a:0", "kind": "a", "cell": [1, 1]}]))
    if town_doors:
        town = json.loads((tmp_path / "lg" / "zones" / "made001.json").read_text(encoding="utf-8"))
        put(tmp_path / "lg" / "zones" / "made001.json", dict(town, doors=town["doors"] + list(town_doors)))
    put(tmp_path / "lg" / "zones" / "made002.json", made_zone("made002", "made001", [2, 2]))
    fr = [firered("made_town", "made_house"), firered("made_house", "made_town", [{"local_id": 1, "at": [1, 1], "graphics": "OBJ_EVENT_GFX_BOY"}])]
    fr[0]["coords"] = list(coords)
    fr += list(extra)
    return plan.run(str(tmp_path / "lg"), {m["id"]: m for m in fr}, str(tmp_path / "rows"), field)


def test_the_places_are_laid_and_counted(tmp_path):
    got = world(tmp_path)
    assert got.hand_rows == 0
    assert got.places["made_town"].anchored.cells == {"warp:2,3": (2, 3)}
    assert got.places["made_town"].faults == []
    # The person has no spot and, the door being its only landmark, stands as it stood by the door.
    assert got.places["made_house"].anchored.cells["npc:1"] == (1, 1)
    assert got.doors == []
    assert "made_house (made002): 2 events, 1 on a spot, 1 by rule, 0 unplaced, 0 faults" in plan.report(got)


def test_a_door_that_arrives_on_a_blocked_cell_is_told(tmp_path):
    assert world(tmp_path, arrive=(0, 0)).doors == ["made001:door:0 arrives on a cell of made002 that is not walked"]


def test_the_anchored_cells_are_written_a_file_a_zone(tmp_path):
    got = world(tmp_path)
    plan.write(got, str(tmp_path / "lg"))
    made = json.loads((tmp_path / "lg" / "layers" / "made002.json").read_text(encoding="utf-8"))
    assert made == {"format": 1, "zone": "made002", "firered": "made_house", "cells": {"npc:1": [1, 1], "warp:2,3": [2, 3]}, "spots": {"warp:2,3": "made002:door:0"}, "unplaced": [],
                    "triggers": [], "walks": [], "named": [], "stands": [], "trees": [], "faces": {}, "doors_made": [], "pc": None}


def test_the_walks_and_the_lines_are_laid_with_the_places(tmp_path):
    from test_walks import FIELD
    got = world(tmp_path, field=FIELD, coords=[{"at": [1, 2], "type": "trigger", "script": "Made_EventScript_Trigger"}])
    town = got.places["made_town"]
    assert [t["events"] for t in town.triggers] == [["trigger:1,2"]]
    assert "walk Made_Movement_Turn (255) has no start: a hand row" in town.faults, "three north from (1, 2) is off a place four cells deep"
    plan.write(got, str(tmp_path / "lg"))
    made = json.loads((tmp_path / "lg" / "layers" / "made001.json").read_text(encoding="utf-8"))
    assert made["triggers"] == [{"events": ["trigger:1,2"], "cells": [[1, 2]]}] and [w["kind"] for w in made["walks"]] == ["still", "short", "turn"]
    assert "named" in made


def test_a_rows_file_without_from_takes_the_places_first_way_into_the_table(tmp_path):
    fr = {"id": "made_town", "warps": [{"at": [1, 1], "map": "made_cave"}, {"at": [2, 3], "map": "made_house"}], "connections": [{"direction": "up", "map": "made_road"}]}
    assert plan.come_from(fr, {"made_house": "made002", "made_road": "made003"}) == "made_house"
    assert plan.come_from(fr, {"made_road": "made003"}) == "made_road"
    assert plan.come_from(fr, {}) is None


def test_a_made_stand_is_a_blocked_cell_the_maker_is_told_of(tmp_path):
    got = world(tmp_path, rows=[{"event": "npc:1", "cell": [3, 1], "stand": "small stand, made"}])
    house = got.places["made_house"]
    assert house.anchored.cells["npc:1"] == (3, 1) and house.stands == [(3, 1)]
    assert house.faults == []
    plan.write(got, str(tmp_path / "lg"))
    assert json.loads((tmp_path / "lg" / "layers" / "made002.json").read_text(encoding="utf-8"))["stands"] == [[3, 1]]


def test_a_place_with_no_way_in_to_lay_from_is_named_and_the_rest_are_laid(tmp_path):
    """Wave 2's real zones: a Cerulean house is entered from the town, whose zone holds two places and has no rows file."""
    put(tmp_path / "rows" / "made003.json", {"zone": "made003", "firered": "made_lost", "rows": []})
    put(tmp_path / "lg" / "zones" / "made003.json", made_zone("made003", "made009", [2, 2]))
    got = world(tmp_path, extra=[firered("made_lost", "made_elsewhere")])
    assert sorted(got.places) == ["made_house", "made_town"]
    assert got.no_way == ["made_lost (made003): no way in from a place of the table"]
    assert "made_lost (made003): no way in" in plan.report(got)


def test_a_place_is_come_from_a_neighbour_whose_zone_is_made():
    """Wave 2's real Pewter: its first door leads to the museum, whose zone the reader refused."""
    town = {"warps": [{"map": "made_museum"}, {"map": "made_house"}], "connections": []}
    table = {"made_museum": "made008", "made_house": "made002"}
    assert plan.come_from(town, table, {"made002"}) == "made_house"
    assert plan.come_from(town, table, set()) == "made_museum", "none made: named, and the place is listed as not made"


def test_a_place_on_two_zones_is_laid_part_by_part(tmp_path):
    for zone, to in (("made005", "made001"), ("made006", None)):
        put(tmp_path / "rows" / (zone + ".json"), {"zone": zone, "firered": "made_long", "cut": True, "rows": []})
        data = made_zone(zone, "made001", [2, 2])
        data["joins"] = [{"to": to, "side": "south"}] if to else []
        put(tmp_path / "lg" / "zones" / (zone + ".json"), data)
    long = firered("made_long", "made_town")
    long["connections"] = [{"map": "made_town", "direction": "down"}]
    long["warps"], long["tiles"] = [], ["aaaa"] * 5  # longer than wide
    got = world(tmp_path, extra=[long])
    assert {k.split("@")[0] for k in got.places} >= {"made_long"}
    plan.write(got, str(tmp_path / "lg"))
    low = json.loads((tmp_path / "lg" / "layers" / "made005.json").read_text(encoding="utf-8"))
    assert low["firered"] == "made_long"


def test_a_door_may_arrive_on_water():
    """Seafoam: one is put down in the current."""
    zones = {z: dict(made_zone(z, to, [1, 1]), cells=["#####", "#~..#", "#...#", "##.##"]) for z, to in (("made001", "made002"), ("made002", "made001"))}
    assert plan._door_faults(zones) == []


def test_a_room_with_no_door_back_is_come_into_where_the_other_sides_door_puts_one_down(tmp_path):
    """Let's Go's League and Hall of Fame: the way in is one way."""
    put(tmp_path / "rows" / "made005.json", {"zone": "made005", "firered": "made_hall", "from": "made_town", "rows": []})
    hall = made_zone("made005", "made001", [2, 2])
    hall["doors"] = []
    put(tmp_path / "lg" / "zones" / "made005.json", hall)
    fr = firered("made_hall", "made_town")
    got = world(tmp_path, extra=[fr], town_doors=[{"id": "made001:door:1", "cells": [[1, 2]], "dir": None, "to": "made005", "arrive": [2, 2]}])
    assert "made_hall" in got.places and got.no_way == []


def test_two_places_on_one_zone_are_each_laid_on_their_part(tmp_path):
    put(tmp_path / "rows" / "made007.json", {"zone": "made007", "firered": "made_north", "also": ["made_south"], "rows": []})
    data = made_zone("made007", "made001", [2, 2])
    data.update(height=8, cells=["#####", "#...#", "#...#", "#...#", "#...#", "#...#", "#...#", "##.##"])
    data["joins"] = [{"to": "made001", "side": "north"}]
    put(tmp_path / "lg" / "zones" / "made007.json", data)
    north = dict(firered("made_north", "made_town"), warps=[], connections=[{"map": "made_town", "direction": "up"}, {"map": "made_south", "direction": "down"}])
    south = dict(firered("made_south", "made_town", [{"local_id": 1, "at": [2, 1], "graphics": "OBJ_EVENT_GFX_BOY"}]), warps=[], connections=[{"map": "made_north", "direction": "up"}])
    got = world(tmp_path, extra=[north, south])
    assert {"made_north", "made_south"} <= set(got.places), got.no_way
    assert got.places["made_south"].anchored.unplaced or got.places["made_south"].anchored.cells
    plan.write(got, str(tmp_path / "lg"))
    out = json.loads((tmp_path / "lg" / "layers" / "made007.json").read_text(encoding="utf-8"))
    assert out["firered"] == "made_north" and [a["firered"] for a in out["also"]] == ["made_south"]


def test_a_cell_firered_blocks_and_lets_go_leaves_open_is_blocked_with_what_the_row_names(tmp_path):
    got = world(tmp_path, rows=[{"cell": [1, 1], "blocked": "boulder"}])
    house = got.places["made_house"]
    assert house.blocked == [((1, 1), "boulder")]
    assert house.anchored.cells["npc:1"] != (1, 1), "nobody stands in the blocked cell"
    assert got.hand_rows == 1
    plan.write(got, str(tmp_path / "lg"))
    made = json.loads((tmp_path / "lg" / "layers" / "made002.json").read_text(encoding="utf-8"))
    assert made["blocked"] == [{"cell": [1, 1], "what": "boulder"}]


def test_a_blocked_cell_must_name_something_the_maker_can_stand_there(tmp_path):
    with pytest.raises(ValueError, match="made002.*'hedge'"):
        world(tmp_path, rows=[{"cell": [1, 1], "blocked": "hedge"}])
