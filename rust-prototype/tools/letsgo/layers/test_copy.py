"""A place that is a Let's Go room of its kind (an island's Center): a copy of that zone under FireRed's name (made-up rooms)."""
from added import copy

ROOM = {"format": 1, "zone": "made_pc", "area": "made_pc", "kind": "room", "width": 6, "height": 5,
        "cells": ["######", "#....#", "#....#", "#....#", "######"],
        "doors": [{"id": "made_pc:door:0", "cells": [[2, 3], [3, 3]], "dir": "south", "to": "made_town", "arrive": [9, 9], "face": "south"}],
        "joins": [], "spots": [{"id": "made_pc:heal:0", "kind": "heal", "cell": [3, 2], "at": [3.5, 0, 2.5], "facing": "north"},
                               {"id": "made_pc:person:0", "kind": "person", "cell": [2, 1], "at": [2.5, 0, 1.5]}]}
ISLAND = {"id": "one_island_center", "warps": [{"at": [9, 9], "map": "one_island", "to": [14, 5]}, {"at": [1, 5], "map": "one_island_center_2f", "to": [1, 6]}]}


def test_the_copy_is_the_room_under_firereds_name_with_its_door_to_firereds_town():
    z = copy.room(ROOM, ISLAND)
    assert (z["zone"], z["area"], z["cells"]) == ("one_island_center", "one_island_center", ROOM["cells"])
    assert z["doors"] == [{"id": "one_island_center:door:0", "cells": [[2, 3], [3, 3]], "dir": "south", "to": "one_island", "arrive": [14, 5], "face": "south"}]
    assert [s["id"] for s in z["spots"]] == ["one_island_center:heal:0", "one_island_center:person:0"]
    assert ROOM["zone"] == "made_pc" and ROOM["spots"][0]["id"] == "made_pc:heal:0", "the source is not touched"


def test_the_town_comes_in_on_the_rooms_door_facing_into_it():
    assert copy.inside(ROOM) == ([2, 3], "north")


def test_a_heal_place_wakes_on_the_copys_heal_spot():
    assert copy.wake(copy.room(ROOM, ISLAND)) == ("one_island_center", [3, 2], "north")


def test_the_copys_layer_is_laid_by_the_ordinary_anchors():
    mine = dict(ISLAND, tiles=["a" * 6] * 5, cells=[0x3400 if y in (0, 4) or x in (0, 5) else 0x3000 for y in range(5) for x in range(6)],
                behaviors=[0] * 30, connections=[], signs=[], hidden_items=[], coords=[],
                npcs=[{"local_id": 1, "at": [2, 1], "graphics": "OBJ_EVENT_GFX_NURSE"}],
                warps=[{"at": [2, 3], "map": "one_island", "to": [14, 5]}])
    town = {"zone": "one_island", "area": "one_island", "width": 20, "height": 8, "cells": ["." * 20] * 8, "joins": [], "spots": [],
            "doors": [{"id": "one_island:door:0", "cells": [[14, 5]], "dir": None, "to": "one_island_center", "arrive": [2, 3], "face": "north"}]}
    z, layer, faults = copy.lay(ROOM, mine, {"one_island": town}, {})
    assert layer["zone"] == "one_island_center" and layer["cells"]["npc:1"] == [2, 1] and layer["cells"]["warp:2,3"] == [2, 3]
    assert layer["spots"]["npc:1"] == "one_island_center:person:0" and faults == []


def test_the_room_to_copy_is_the_one_firered_built_the_same_way():
    """Marts, houses and Centers: the place Let's Go has with the same tilesets and size, the most tiles alike; a zone of one door."""
    mine = {"id": "new_house", "indoor": True, "tilesets": ["b", "house"], "tiles": ["abcd", "abcd"]}
    like = lambda name, tiles, **more: dict({"id": name, "indoor": True, "tilesets": ["b", "house"], "tiles": tiles}, **more)
    have = {"far": like("far", ["zzzz", "abcd"]), "near": like("near", ["abcd", "abcz"]), "other": like("other", ["abcd", "abcd"], tilesets=["b", "mart"]),
            "two": like("two", ["abcd", "abcd"])}
    zones_of = {n: ["z_" + n] for n in have}
    one, two = {"doors": [{}]}, {"doors": [{}, {}]}
    zones = {"z_far": one, "z_near": one, "z_other": one, "z_two": two}
    assert copy.source_of(mine, have, zones_of, zones) == "z_near"
    assert copy.source_of(dict(mine, tiles=["abcd"]), have, zones_of, zones) is None, "no room of its kind: made of FireRed's own cells"
    assert copy.source_of(dict(mine, indoor=False), have, zones_of, zones) is None


def test_writing_a_town_and_its_copied_center_joins_the_two(tmp_path):
    import json
    from added import make
    (tmp_path / "index.json").write_text(json.dumps({"format": 1, "zones": [], "areas": {}}))
    town = {"id": "one_island", "indoor": False, "map_type": "MAP_TYPE_TOWN", "tiles": ["a" * 8] * 8, "cells": [0x3000] * 64, "behaviors": [0x69 if i == 5 * 8 + 4 else 0 for i in range(64)],
            "terrains": [0] * 64, "encounter_types": [0] * 64, "connections": [], "npcs": [], "signs": [], "hidden_items": [], "coords": [],
            "warps": [{"at": [4, 5], "map": "one_island_center", "to": [9, 9]}]}
    center = dict(ISLAND, tiles=["a" * 6] * 5, cells=[0x3000] * 30, behaviors=[0] * 30, connections=[], npcs=[], signs=[], hidden_items=[], coords=[],
                  warps=[{"at": [2, 3], "map": "one_island", "to": [4, 5]}])
    assert make.write(str(tmp_path), [town, center], {"floor": "f", "light": "l"}, {}, rooms={"one_island_center": ROOM}) == {}
    made = json.loads((tmp_path / "zones" / "one_island_center.json").read_text())
    there = json.loads((tmp_path / "zones" / "one_island.json").read_text())
    assert made["cells"] == ROOM["cells"] and made["doors"][0]["to"] == "one_island"
    assert there["doors"][0]["arrive"] == [2, 3], "on the copy's mat, not on FireRed's cell"
    assert json.loads((tmp_path / "index.json").read_text())["zones"] == ["one_island", "one_island_center"]
