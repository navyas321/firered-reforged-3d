import json
import os

import pytest

import reach
import things
from test_things import place, zone

WORLD = os.environ.get("FIRERED_MADE_WORLD")
SCRIPTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "reference", "pokefirered", "data", "event_scripts.s")


def test_a_leader_past_an_arrow_and_one_past_a_person_who_stays():
    door = [{"at": [0, 0], "map": "town", "to": [0, 0]}]
    boss = {"local_id": 1, "at": [3, 0], "script": "A_Gym_EventScript_Brock", "flag": "0"}
    guard = {"local_id": 2, "at": [1, 0], "script": "s", "flag": "0"}
    gym = place("gym", ["...."], npcs=[boss], warps=door, map_type="MAP_TYPE_INDOOR")
    town = place("town", ["."], warps=[{"at": [0, 0], "map": "gym", "to": [0, 0]}], map_type="MAP_TYPE_TOWN")
    maps = {"gym": gym, "town": town}
    floors = reach.their_world(maps, None, {("gym", 1)})
    assert ("gym", (2, 0)) in reach.flood(*floors)
    gym["npcs"].append(guard)
    assert ("gym", (2, 0)) not in reach.flood(*reach.their_world(maps, None, {("gym", 1)}))
    guard["flag"] = "FLAG_HIDE_HIM"
    assert ("gym", (2, 0)) not in reach.flood(*reach.their_world(maps, None, {("gym", 1)})), "his flag is not set yet"
    assert ("gym", (2, 0)) in reach.flood(*reach.their_world(maps, None, {("gym", 1)}, {"FLAG_HIDE_HIM"}))


def test_a_stair_a_made_wall_cuts_off_is_named():
    stair = [{"at": [0, 0], "map": "town", "to": [0, 0]}, {"at": [3, 0], "map": "up", "to": [0, 0]}]
    gym = place("gym", ["...."], warps=stair, map_type="MAP_TYPE_INDOOR")
    town = place("town", ["."], warps=[{"at": [0, 0], "map": "gym", "to": [0, 0]}], map_type="MAP_TYPE_TOWN")
    maps = {"gym": gym, "town": town}
    layers = [{"firered": "gym", "zone": "g", "cells": {"warp:0,0": [0, 0], "warp:3,0": [3, 0]}},
              {"firered": "town", "zone": "t", "cells": {"warp:0,0": [0, 0]}}]
    zones = {"g": dict(zone(["...."]), zone="g"), "t": dict(zone(["."]), zone="t")}
    assert reach.doors_shut(maps, zones, layers, None) == []
    zones["g"]["cells"] = ["..#."]
    assert reach.doors_shut(maps, zones, layers, None) == [("gym", (3, 0), "not reached")]
    zones["g"]["cells"] = ["...."]
    layers[0]["blocked"] = [{"cell": [2, 0], "what": "wall"}]
    assert reach.doors_shut(maps, zones, layers, None) == [("gym", (3, 0), "not reached")]
    layers[0]["gates"] = [{"cells": [[2, 0]], "shut": True}]
    assert reach.doors_shut(maps, zones, layers, None) == [], "the open gate is walked, walled by a row or not"
    del layers[0]["cells"]["warp:3,0"]
    assert reach.doors_shut(maps, zones, layers, None) == [("gym", (3, 0), "not laid")]


def test_the_new_game_s_hidden_people_are_read_from_its_script():
    assert "FLAG_HIDE_OAK_IN_PALLET_TOWN" in reach.new_game_flags(SCRIPTS)


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_leader_and_story_person_is_walked_to():
    rows = reach.all_of(WORLD, os.path.join(WORLD, "..", "..", "..", "data"), reach.new_game_flags(SCRIPTS))
    assert not [r for r in rows if r[2] and r[3] is False], rows


def test_no_person_is_behind_a_wall_firered_has_not_and_a_joined_road_is_walked_across():
    way = [{"at": [0, 0], "map": "town", "to": [0, 0]}]
    man = {"local_id": 1, "at": [3, 0], "script": "s", "flag": "0", "graphics": "OBJ_EVENT_GFX_MAN"}
    town = place("town", ["."], warps=[{"at": [0, 0], "map": "road", "to": [0, 0]}], map_type="MAP_TYPE_TOWN")
    maps = {"road": place("road", ["....."], npcs=[man], warps=way, map_type="MAP_TYPE_INDOOR"), "town": town}
    layers = [{"firered": "road", "zone": "one", "cells": {"warp:0,0": [0, 0]}}, {"firered": "road", "zone": "two", "cells": {"npc:1": [1, 0]}},
              {"firered": "town", "zone": "t", "cells": {"warp:0,0": [0, 0]}}]
    zones = {"one": {"zone": "one", "width": 2, "cells": [".."], "doors": [], "spots": [], "joins": [{"to": "two", "offset": [2, 0]}]},
             "two": {"zone": "two", "width": 3, "cells": ["..."], "doors": [], "spots": [], "joins": [{"to": "one", "offset": [-2, 0]}]},
             "t": {"zone": "t", "width": 1, "cells": ["."], "doors": [], "spots": [], "joins": []}}
    assert reach.unreached(maps, zones, layers, None) == [], "he is across the join"
    zones["two"]["cells"] = [".#."]
    layers[1]["cells"]["npc:1"] = [2, 0]
    assert reach.unreached(maps, zones, layers, None) == [("road", 1, (3, 0), (2, 0))]


def test_a_join_of_zones_that_lie_over_one_another_is_crossed_at_a_blank():
    way = [{"at": [0, 0], "map": "town", "to": [0, 0]}]
    man = {"local_id": 1, "at": [3, 0], "script": "s", "flag": "0", "graphics": "OBJ_EVENT_GFX_MAN"}
    town = place("town", ["."], warps=[{"at": [0, 0], "map": "road", "to": [0, 0]}], map_type="MAP_TYPE_TOWN")
    maps = {"road": place("road", ["....."], npcs=[man], warps=way, map_type="MAP_TYPE_INDOOR"), "town": town}
    layers = [{"firered": "road", "zone": "one", "cells": {"warp:0,0": [0, 0]}}, {"firered": "road", "zone": "two", "cells": {"npc:1": [1, 0]}},
              {"firered": "town", "zone": "t", "cells": {"warp:0,0": [0, 0]}}]
    # "two" begins one column inside "one"'s own array, whose cells there are blank
    zones = {"one": {"zone": "one", "width": 3, "cells": [".  "], "doors": [], "spots": [], "joins": [{"to": "two", "offset": [1, 0]}]},
             "two": {"zone": "two", "width": 3, "cells": ["..."], "doors": [], "spots": [], "joins": [{"to": "one", "offset": [-1, 0]}]},
             "t": {"zone": "t", "width": 1, "cells": ["."], "doors": [], "spots": [], "joins": []}}
    assert reach.unreached(maps, zones, layers, None) == [], "the game crosses at the blank"
    zones["one"]["cells"] = [".# "]
    assert reach.unreached(maps, zones, layers, None) == [("road", 1, (3, 0), (1, 0))], "a wall of one's own is no seam"


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_person_or_ball_stands_where_only_firered_s_walk_comes():
    data = os.path.join(WORLD, "..", "..", "..", "data")
    _, maps, zones, layers = things.read(WORLD, data)
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    assert not reach.unreached(maps, zones, layers, field)


def test_our_people_stand_as_walls_in_their_own_state():
    maps = {"a": {"npcs": [{"local_id": 1}]}}
    layer = {"firered": "a", "cells": {"npc:1": [1, 0], "npc:303": [2, 0]}, "blocked": [{"cell": [9, 9]}]}
    assert [b["cell"] for b in reach.with_ours(maps, [layer])[0]["blocked"]] == [[9, 9], [2, 0]] and layer["blocked"] == [{"cell": [9, 9]}]


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_door_stair_or_pad_firered_reaches_is_shut_in_the_made_world():
    data = os.path.join(WORLD, "..", "..", "..", "data")
    _, maps, zones, layers = things.read(WORLD, data)
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    assert not reach.doors_shut(maps, zones, layers, field)


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_in_every_story_state_each_story_person_and_center_is_reached():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    rows = reach.states(maps, zones, layers)
    assert not [r for r in rows if r[3] is None], rows


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_giver_is_reached_as_early_as_firered_reaches_him_and_no_posted_person_keeps_his_post():
    data = os.path.join(WORLD, "..", "..", "..", "data")
    _, maps, zones, layers = things.read(WORLD, data)
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    assert not [p for p in reach.GIVERS if p not in maps]
    assert not reach.posted_faults(maps, layers, field)
    assert not reach.giver_faults(maps, zones, layers, field)


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_after_the_last_step_no_boulder_tree_or_guard_closes_a_way_firered_leaves_open():
    """Asked of the written layers, so whatever placed a thing last is judged."""
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    assert not reach.ways_closed(maps, zones, layers)


def test_a_strip_walked_into_over_a_ledge_and_left_by_none_is_a_pocket():
    door = [{"at": [0, 0], "map": "town", "to": [0, 0]}]
    gym = place("gym", ["...."], warps=door, map_type="MAP_TYPE_INDOOR")
    town = place("town", ["."], warps=[{"at": [0, 0], "map": "gym", "to": [0, 0]}], map_type="MAP_TYPE_TOWN")
    maps = {"gym": gym, "town": town}
    layers = [{"firered": "gym", "zone": "g", "cells": {"warp:0,0": [0, 0]}}, {"firered": "town", "zone": "t", "cells": {"warp:0,0": [0, 0]}}]
    zones = {"g": dict(zone([".>.."]), zone="g"), "t": dict(zone(["."]), zone="t")}
    assert reach.pocketed(maps, zones, layers) == [[("g", (2, 0)), ("g", (3, 0))]]
    zones["g"]["cells"] = [".<.."]
    assert reach.pocketed(maps, zones, layers) == [], "jumped towards the door, it is left again (and not entered)"
    zones["g"]["cells"] = [".>..", "...."]
    assert reach.pocketed(maps, zones, layers) == [], "a way round"


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_cell_walked_to_from_a_door_has_a_way_back_to_one():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    assert not reach.pocketed(maps, zones, layers)


def test_the_fewest_trees_cut_on_the_way_to_a_leader_are_counted():
    door = [{"at": [0, 0], "map": "town", "to": [0, 0]}]
    boss = {"local_id": 1, "at": [4, 0], "script": "s", "flag": "0"}
    trees = [{"local_id": n, "at": [x, 0], "script": "s", "flag": "0", "graphics": "OBJ_EVENT_GFX_CUT_TREE"} for n, x in ((2, 1), (3, 2))]
    gym = place("gym", ["....."], npcs=[boss] + trees, warps=door, map_type="MAP_TYPE_INDOOR")
    town = place("town", ["."], warps=[{"at": [0, 0], "map": "gym", "to": [0, 0]}], map_type="MAP_TYPE_TOWN")
    maps = {"gym": gym, "town": town}
    layers = [{"firered": "gym", "zone": "g", "cells": {"warp:0,0": [0, 0], "npc:1": [4, 0], "npc:2": [1, 0], "npc:3": [2, 0]}},
              {"firered": "town", "zone": "t", "cells": {"warp:0,0": [0, 0]}}]
    zones = {"g": dict(zone(["....."]), zone="g"), "t": dict(zone(["."]), zone="t")}
    assert reach.least_cuts(maps, zones, layers, "gym", 1) == 2
    zones["g"]["cells"] = [".....", "....."]
    assert reach.least_cuts(maps, zones, layers, "gym", 1) == 0, "a way round the trees"
    zones["g"]["cells"] = ["..#..", "#...#"]
    assert reach.least_cuts(maps, zones, layers, "gym", 1) is not None


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_celadon_s_leader_is_come_to_by_cutting_one_tree():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    erika = next(n["local_id"] for n in maps["celadon_gym"]["npcs"] if "Erika" in n["script"])
    assert reach.least_cuts(maps, zones, layers, "celadon_gym", erika) == 1


def shut_in(zones, layers, small=6):
    """[(zone, the landing)]: a door's landing whose floor, every shut gate standing, is `small` cells or fewer with a gate cell beside it: who
    arrives there is shut in (Victory Road 2F's ladder). `zones`: name -> made zone file."""
    lands = {}
    for z in zones.values():
        for d in z.get("doors", []):
            if d.get("arrive") and d.get("to") in zones:
                lands.setdefault(d["to"], set()).add(tuple(d["arrive"]))
    out = []
    for name, cells in sorted(lands.items()):
        mine = [x for x in layers if x["zone"] == name]
        floor = {(x, y) for y, row in enumerate(zones[name]["cells"]) for x, c in enumerate(row) if c in ".~"}
        floor = floor - {tuple(b["cell"]) for x in mine for b in x.get("blocked", [])} | {tuple(c) for x in mine for c in x.get("open", [])}
        floor -= {tuple(c) for d in zones[name].get("doors", []) for c in d.get("cells", [])}      # stepped on, one is gone from the floor
        # (a gate before a way a script shows, `veils`, shuts in nobody: he comes there by that way, so it was open before him)
        gates = {tuple(c) for x in mine for g in x.get("gates", []) if g.get("shut") and not g.get("veils") for c in g["cells"]}
        for start in sorted(cells - gates):
            got, todo, met = {start}, [start], False
            for x, y in todo:
                for n in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                    met |= n in gates
                    if n in floor and n not in gates and n not in got and len(got) <= small:
                        got.add(n)
                        todo.append(n)
            if met and len(got) <= small:
                out.append((name, start))
    return out


def test_a_landing_in_a_pocket_behind_a_gate_is_told_from_one_on_open_floor():
    zones = {"a": {"doors": []}, "b": {"cells": ["."], "doors": [{"to": "a", "arrive": [0, 0]}, {"to": "a", "arrive": [7, 0]}]}}
    layer = {"zone": "a", "gates": [{"shut": True, "cells": [[2, 0], [2, 1]]}]}
    zones["a"]["cells"] = ["........", "........"]
    zones["a"]["doors"] = [{"cells": [[0, 1]]}]      # the ladder itself, under the landing: floor past it is no way on
    assert shut_in(zones, [layer]) == [("a", (0, 0))]


def test_a_landing_behind_a_gate_before_a_hidden_way_is_not_shut_in():
    zones = {"a": {"cells": ["....."], "doors": [{"cells": [[0, 0]], "to": "b"}]}, "b": {"cells": ["."], "doors": [{"to": "a", "arrive": [1, 0]}]}}
    gate = {"shut": True, "cells": [[2, 0]]}
    assert shut_in(zones, [{"zone": "a", "gates": [gate]}]) == [("a", (1, 0))]
    assert shut_in(zones, [{"zone": "a", "gates": [dict(gate, veils=True)]}]) == []


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_made_landing_is_shut_in_by_gate_cells():
    _, _, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    assert not shut_in(zones, layers)


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_way_from_the_museum_s_door_to_its_exhibits_crosses_the_ticket_line_at_the_counter():
    """The story proof's pewter_museum-1 and AerodactylFossil (12-25 22:50): the line lay inside the front door, where the scene fired at once."""
    with open(os.path.join(WORLD, "layers", "t003r0101.json"), encoding="utf-8") as f:
        layer = json.load(f)
    with open(os.path.join(WORLD, "zones", "t003r0101.json"), encoding="utf-8") as f:
        rows = json.load(f)["cells"]
    floor = {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c == "."} - {tuple(b["cell"]) for b in layer["blocked"]}
    line = {tuple(c) for t in layer["triggers"] for c in t["cells"]}
    seen, todo = set(), [(15, 11)]
    while todo:
        x, y = todo.pop()
        if (x, y) in floor - line - seen:
            seen.add((x, y))
            todo += [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]
    # The exhibits lie west of the line and north of the counter's row. A line keeps only the cells that part a way (close.trim_lines), so
    # the two dead ends of the row's run beside the counter, (15, 7) and (17, 7), are walked and lead nowhere.
    assert (15, 10) in seen and all(x >= 15 and y >= 7 for x, y in seen), sorted(seen)
    walks = [w for w in layer["walks"] if "ApproachCounter" in w["label"] and w["ends"]]
    people = {tuple(c) for k, c in layer["cells"].items() if k.startswith("npc:")}
    ends = [tuple(e["to"]) for w in walks for e in w["ends"]]
    assert ends and not [c for c in ends if c not in floor or c in people], ends


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_vermilion_s_cut_tree_stands_clear_of_ours_and_no_way_is_opened():
    """A fir lay diagonal of the cut tree at (38, 27) and grew into it (a0bc4907): the gates hold without it."""
    import held

    data = os.path.join(WORLD, "..", "..", "..", "data")
    _, maps, zones, layers = things.read(WORLD, data)
    mine = [x for x in layers if x["firered"] == "vermilion"]
    assert [39, 28] not in [b["cell"] for x in mine for b in x.get("blocked", [])]
    found = held.leaks({"vermilion": maps["vermilion"]}, zones, mine, {"vermilion": set()}, [])
    assert not {k: v[:3] for k, v in found.items() if v}


# The Mansion's floors are walked in test_mansion_key.py: Let's Go's own shutters and statues work them (D-1971), so the tests that set our
# floor against FireRed's switch states here went with FireRed's puzzle.


def boxed_doors(zones, layers, hand=()):
    """[(zone, the door's cells)]: a door walked to from another way into its place that is not once the barriers the lay sets stand: the
    barrier boxed it (Cerulean's Mart). `zones`: name -> made zone file; `hand`: the cells a rows file's own `gate` stands on."""
    steps = ((1, 0), (-1, 0), (0, 1), (0, -1))
    beside = lambda cells: {(c[0] + dx, c[1] + dy) for c in cells for dx, dy in steps} | set(cells)
    out = []
    for name, zone in sorted(zones.items()):
        mine = [x for x in layers if x["zone"] == name]
        shut = {tuple(c) for x in mine for g in x.get("gates", []) if g.get("shut") and g.get("make") == "barrier" for c in g["cells"]} - set(hand.get(name, ()) if hand else ())
        if not shut:
            continue
        floor = {(x, y) for y, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c in ".~"} | {tuple(c) for x in mine for c in x.get("open", [])}
        floor -= {tuple(b["cell"]) for x in mine for b in x.get("blocked", [])}
        wide = max(len(row) for row in zone["cells"])
        entries = {c for c in floor if zone.get("joins") and (c[0] in (0, wide - 1) or c[1] in (0, len(zone["cells"]) - 1))}
        doors = [[tuple(c) for c in d["cells"]] for d in zone.get("doors", []) if d.get("to")]
        entries |= {tuple(d["arrive"]) for z in zones.values() for d in z.get("doors", []) if d.get("to") == name and d.get("arrive")}

        def walked(ground, starts):
            got = set(starts) & ground
            todo = list(got)
            for x, y in todo:
                for dx, dy in steps:
                    n = (x + dx, y + dy)
                    if n in ground and n not in got:
                        got.add(n)
                        todo.append(n)
            return got

        for door in doors:
            others = (entries | {c for o in doors if o != door for c in beside(o)}) - beside(beside(door))
            if walked(floor, beside(door)) & others and not walked(floor - shut, beside(door)) & others:
                out.append((name, door))
    return out


def test_a_door_a_barrier_boxes_is_told_from_one_it_stands_beyond():
    zones = {"town": {"cells": [".....", "....."], "joins": [{"side": "east"}], "doors": [{"cells": [[0, 0]], "to": "mart"}]}}
    gate = lambda *cells: [{"zone": "town", "gates": [{"cells": [list(c) for c in cells], "make": "barrier", "shut": True}]}]
    assert boxed_doors(zones, gate((2, 0), (2, 1))) == [("town", [(0, 0)])]
    assert boxed_doors(zones, gate((4, 0))) == [], "the other way out stays"
    assert boxed_doors(zones, gate((2, 0), (2, 1)), {"town": {(2, 0), (2, 1)}}) == [], "a row's own barrier is meant"


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_barrier_of_the_lay_boxes_a_door_of_any_made_town_or_room():
    import alias

    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    layers = [part for layer in layers for part in [layer] + layer.get("also", [])]
    hand = {name: {tuple(c) for r in file["rows"] if "gate" in r for c in r["gate"]} for name, file in alias.read().files.items()}
    assert boxed_doors(zones, layers, hand) == []
