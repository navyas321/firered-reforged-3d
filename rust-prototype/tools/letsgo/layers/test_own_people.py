import json

import own_people


def zone(rows, doors=()):
    return {"zone": "z", "cells": rows, "doors": list(doors)}


def person(ident, local_id, at):
    return {"id": ident, "local_id": local_id, "at": list(at), "map": "a", "kind": "OBJ_EVENT_GFX_BOY", "script": "x"}


def test_one_of_ours_laid_outside_the_floor_stands_on_the_nearest_floor_one_walks_to():
    """The Mew truck, the Mega Stone people, Mew: laid by the nearest FireRed event, they stood in walls and outside the floor."""
    place = {"npcs": [{"local_id": 1, "at": [0, 0]}]}
    layer = {"zone": "z", "cells": {"npc:1": [1, 1]}}
    room = zone(["######", "#....#", "#....#", "######"], [{"cells": [[1, 3]], "arrive": [1, 2], "to": "z"}])
    assert own_people.lay_place([person("X", 200, (7, 0))], place, layer, room, {"z": {(1, 2)}}) == {}
    assert tuple(layer["cells"]["npc:200"]) in {(3, 1), (4, 1), (4, 2), (3, 2)}
    assert layer["cells"]["npc:200"] != layer["cells"]["npc:1"]


def test_the_truck_keeps_its_parts_in_a_row_and_shuts_no_way():
    place = {"npcs": [{"local_id": 1, "at": [0, 0]}]}
    layer = {"zone": "z", "cells": {"npc:1": [1, 1]}}
    room = zone(["########", "#......#", "#......#", "########"])
    truck = [person("MEW_TRUCK", 761, (55, 3)), person("MEW_TRUCK_MOVED", 762, (56, 3)), person("MEW_SWITCH", 763, (55, 3)), person("MEW_TRUCK_TAIL", 764, (58, 3))]
    assert own_people.lay_place(truck, place, layer, room, {}) == {}
    at = [tuple(layer["cells"]["npc:%d" % i]) for i in (761, 762, 763, 764)]
    assert at[1] == (at[0][0] + 1, at[0][1]) and at[2] == at[0] and at[3] == (at[0][0] + 3, at[0][1])
    floor = {(x, y) for x in range(1, 7) for y in (1, 2)} - set(at)
    assert own_people._flood(floor, [min(floor)]) == floor


def test_the_docks_gate_shuts_its_whole_width():
    """BUG-5e1a7bdd: FireRed's gangway is one cell wide, the made one three; the gate person alone left a way round on both sides."""
    room = zone(["#####", "#...#", "#...#", "#...#", "#####"])
    layer = {"zone": "z", "cells": {}, "named": [[2, 2, 32, 13]]}
    gate = [person("MEW_GATE", 765, (32, 13)), person("MEW_GATE_WEST", 767, (31, 13)), person("MEW_GATE_EAST", 768, (33, 13))]
    own_people.lay_place(gate, {"npcs": []}, layer, room, {}, told={765: (2, 2)})
    assert [layer["cells"]["npc:%d" % i] for i in (765, 767, 768)] == [[2, 2], [1, 2], [3, 2]]


def test_one_that_would_shut_a_passage_stands_elsewhere():
    place = {"npcs": []}
    layer = {"zone": "z", "cells": {}, "named": [[0, 0, 3, 1]]}
    room = zone(["#######", "#.....#", "#..#..#", "#######"])
    own_people.lay_place([person("X", 200, (0, 0))], place, layer, room, {})
    at = tuple(layer["cells"]["npc:200"])
    floor = {(x, y) for y, r in enumerate(room["cells"]) for x, c in enumerate(r) if c == "."} - {at}
    assert own_people._flood(floor, [min(floor)]) == floor


def test_a_place_on_two_zones_takes_each_of_ours_where_firereds_events_are_near():
    place = {"npcs": []}
    north, south = {"zone": "n", "named": [[0, 0, 1, 1]]}, {"zone": "s", "named": [[0, 90, 1, 1]]}
    people = [person("X", 200, (2, 1)), person("Y", 201, (2, 88))]
    got = own_people.halves(people, place, [("n.json", north), ("s.json", south)])
    assert [(name, [p["id"] for p in mine]) for (name, _), mine in got] == [("n.json", ["X"]), ("s.json", ["Y"])]


def test_a_zone_of_two_grounds_still_takes_one_of_ours():
    room = zone(["#########", "#...#...#", "#...#...#", "#########"])
    assert own_people.lay_place([person("X", 200, (0, 0))], {"npcs": []}, {"zone": "z", "cells": {}, "named": [[0, 0, 1, 1]]}, room, {}) == {}


def test_our_own_desk_is_a_desk_of_the_zone_with_the_one_who_sits_at_it_beside_it():
    room = zone(["########", "#......#", "#..##..#", "#......#", "########"])
    room["furniture"] = [{"name": "z_obj/bm_desk02", "cells": [[3, 2], [4, 2]]}]
    group = [person("GF_REMAKER", 742, (6, 14)), person("GF_REMAKER_DESK", 743, (6, 13)), person("GF_REMAKER_DESK_2", 744, (7, 13))]
    group[1]["kind"] = group[2]["kind"] = own_people.DESK
    layer = {"zone": "z", "cells": {}, "named": [[0, 0, 1, 1]]}
    assert own_people.lay_place(group, {"npcs": []}, layer, room, {}) == {}
    assert [layer["cells"]["npc:%d" % i] for i in (742, 743, 744)] == [[3, 3], [3, 2], [4, 2]]


def test_our_desk_runs_back_from_the_sitter_where_no_two_cells_lie_free_side_by_side():
    """Celadon's Game Freak room: the made desks carry FireRed's computers, so no pair of their cells is free side by side."""
    room = zone(["########", "#......#", "#.##...#", "#.##...#", "#......#", "########"])
    room["furniture"] = [{"name": "z_obj/bm_desk02", "cells": [[2, 2], [3, 2], [2, 3], [3, 3]]}]
    group = [person("GF_REMAKER", 742, (6, 14)), person("GF_REMAKER_DESK", 743, (6, 13)), person("GF_REMAKER_DESK_2", 744, (7, 13))]
    group[1]["kind"] = group[2]["kind"] = own_people.DESK
    layer = {"zone": "z", "cells": {"sign:4,9": [3, 3]}, "named": [[0, 0, 1, 1]]}
    assert own_people.lay_place(group, {"npcs": []}, layer, room, {}) == {}
    assert [layer["cells"]["npc:%d" % i] for i in (742, 743, 744)] == [[2, 4], [2, 3], [2, 2]]


def test_the_pushed_truck_has_floor_behind_it_for_red():
    room = zone(["########", "#......#", "#......#", "########"])
    truck = [person("MEW_TRUCK", 761, (55, 3)), person("MEW_TRUCK_MOVED", 762, (56, 3))]
    truck[0]["script"] = own_people.PUSHED
    layer = {"zone": "z", "cells": {}, "named": [[55, 3, 1, 1]]}
    assert own_people.lay_place(truck, {"npcs": []}, layer, room, {}) == {}
    assert layer["cells"]["npc:761"] == [2, 1]
    assert [b["cell"] for b in layer["blocked"]] == [[3, 1], [4, 1]], "the ground under its picture is shut"


def _laid(room, at, arrive=()):
    """One of ours whose nearest FireRed event puts her at `at`."""
    layer = {"zone": "z", "cells": {}, "named": [[0, 0, at[0], at[1]]]}
    assert own_people.lay_place([person("X", 200, (0, 0))], {"npcs": []}, layer, room, {"z": set(arrive)}) == {}
    return tuple(layer["cells"]["npc:200"])


def test_one_of_ours_in_a_wall_or_furniture_stands_on_bare_floor():
    room = zone(["######", "#....#", "#.##.#", "#....#", "######"])
    assert _laid(room, (2, 2)) not in {(2, 2), (3, 2)}
    room = zone(["######", "#....#", "#....#", "######"])
    room["furniture"] = [{"name": "z_obj/bm_table01", "cells": [[2, 1], [3, 1]]}]
    assert _laid(room, (2, 1)) not in {(2, 1), (3, 1)}


def test_one_of_ours_with_no_side_one_can_reach_stands_where_one_can():
    room = zone(["########", "#....#.#", "#....###", "########"])
    assert _laid(room, (6, 1), arrive=[(1, 1)])[0] <= 4


def test_every_person_and_thing_of_the_games_own_table_stands_on_a_reachable_cell():
    """The whole of own-scenes.json on made-up places: FireRed's cells mean nothing on a zone, so every one must still be put on floor."""
    with open(own_people.TABLE, encoding="utf-8") as f:
        ours = {}
        for p in json.load(f)["people"]:
            if p.get("built", True):
                ours.setdefault(p["map"], []).append(p)
    for place, people in sorted(ours.items()):
        side = 40
        rows = ["#" * side] + ["#" + "." * (side - 2) + "#" for _ in range(side - 2)] + ["#" * side]
        room = zone(rows)
        room["furniture"] = [{"name": "z_obj/bm_desk", "cells": [[5, 5], [6, 5]]}]
        # the one FireRed pair throws every one of them outside the floor
        layer = {"zone": "z", "cells": {}, "named": [[0, 0, -500, -500]]}
        assert own_people.lay_place(people, {"npcs": []}, layer, room, {}) == {}, place
        walk, seen, _ = own_people._ground(layer, room, {})
        at = [tuple(layer["cells"]["npc:%d" % p["local_id"]]) for p in people]
        desks = {(5, 5), (6, 5)}
        for p, c in zip(people, at):
            shut = {tuple(b["cell"]) for b in layer.get("blocked", [])}  # the truck's own ground
            assert c in (desks if p["kind"] == own_people.DESK else seen | shut if p["id"].startswith("MEW_") else seen), (place, p["id"], c)
            assert any((c[0] + dx, c[1] + dy) in seen - set(at) for dx, dy in own_people.STEPS) or p["id"].startswith(("MEW_", "GF_")), (place, p["id"], c)


def test_one_of_ours_fire_red_has_on_the_sea_stands_on_made_water():
    """Route 19's Master Trainers are swimmers on FireRed's sea: laid on floor, they stood on the beach twenty cells from their places."""
    place = {"npcs": [{"local_id": 1, "at": [0, 0]}], "tiles": ["......"] * 6, "terrains": [0] * 6 * 3 + [2] * 6 * 3}
    layer = {"zone": "z", "cells": {"npc:1": [1, 1]}}
    room = zone(["######", "#....#", "#....#", "#~~~~#", "#~~~~#", "######"])
    assert own_people.lay_place([person("X", 200, (2, 4))], place, layer, room, {}) == {}
    assert layer["cells"]["npc:200"] == [3, 4]


def test_a_person_of_a_place_that_is_part_of_a_zone_stands_in_its_own_part():
    # two places in one zone, the north one's ground walled at its end: its man once stood on the south one's floor, outside his own map
    zone = {"zone": "z", "cells": ["####", "#..#", "####", "....", "...."]}
    place = {"npcs": []}
    layer = {"zone": "z", "cells": {}, "part": [0, 0, 4, 3], "named": [[1, 0, 1, 0]]}
    left = own_people.lay_place([person("X", 300, (1, 4))], place, layer, zone, {})
    assert left == {}
    assert layer["cells"]["npc:300"][1] == 1


def test_ours_close_no_way_beside_a_guard_of_firereds_who_stays():
    """Route 23 row 94: a three-cell pass, FireRed's Soul Badge guard on one of them; two of ours stood on the other two."""
    place = {"npcs": [{"local_id": 4, "at": [4, 2], "graphics": "OBJ_EVENT_GFX_POLICEMAN", "flag": "0"}]}
    layer = {"zone": "z", "cells": {"npc:4": [4, 2]}}
    room = zone(["#######", "#~~~~~#", "##...##", "#.....#", "#######"], [{"cells": [[1, 0]], "arrive": [1, 1], "to": "z"}])
    own_people.lay_place([person("X", 200, (2, 2)), person("Y", 201, (3, 2))], place, layer, room, {"z": {(1, 1)}})
    shut = {tuple(v) for v in layer["cells"].values()}
    floor = {(x, y) for y, r in enumerate(room["cells"]) for x, c in enumerate(r) if c == "."} - shut
    assert any(y == 3 for x, y in own_people._flood(floor | {(x, 1) for x in range(1, 6)}, [(1, 1)])), layer["cells"]


def test_ours_shut_nobody_of_firereds_into_a_corner():
    """Celadon's and Lavender's Centers: two of ours stood in the only way to the one in the corner."""
    place = {"npcs": [{"local_id": 4, "at": [1, 2]}]}
    layer = {"zone": "z", "cells": {"npc:4": [1, 2]}}
    room = zone(["######", "#....#", "#.#..#", "######"], [{"cells": [[5, 1]], "arrive": [4, 1], "to": "z"}])
    own_people.lay_place([person("X", 200, (2, 1))], place, layer, room, {"z": {(4, 1)}})
    floor = {(x, y) for y, r in enumerate(room["cells"]) for x, c in enumerate(r) if c == "."} - {tuple(layer["cells"]["npc:200"])}
    assert own_people._flood(floor, [(4, 1)]) & {(1, 1), (1, 2)}, layer["cells"]


def test_none_of_ours_stands_where_a_scripted_walk_of_the_player_ends():
    """The Pewter Museum (12-26): the AERODACTYL scientist stood where the player is walked out from the counter."""
    layer = {"zone": "z", "cells": {}, "named": [[3, 1, 3, 1]], "walks": [{"actor": 255, "kind": "short", "ends": [{"from": [3, 2], "to": [3, 1]}]}]}
    room = zone(["#######", "#.....#", "#.....#", "#######"])
    assert own_people.lay_place([person("X", 200, (3, 1))], {"npcs": []}, layer, room, {}) == {}
    assert layer["cells"]["npc:200"] != [3, 1]


def test_none_of_ours_shuts_a_cell_off_behind_a_story_line():
    """The Pewter Museum (12-26): the scientist stood in the one way to the AERODACTYL case that does not cross the ticket line."""
    layer = {"zone": "z", "cells": {}, "named": [[2, 2, 2, 2]], "triggers": [{"events": ["trigger:0,0"], "cells": [[1, 1]]}]}
    room = zone(["#####", "#..##", "#..##", "#...#", "#####"], [{"cells": [[3, 4]], "arrive": [0, 0], "to": "z"}])
    assert own_people.lay_place([person("X", 200, (2, 2))], {"npcs": []}, layer, room, {}) == {}
    assert layer["cells"]["npc:200"] != [2, 2]
