import json
import os

import pytest

import reach
import things
import walks
import zone_form
from test_things import place, zone

WORLD = os.environ.get("FIRERED_MADE_WORLD")
SCRIPTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "reference", "pokefirered", "data", "event_scripts.s")


def doorways(maps):
    """Give each warp its warp tile: a warp on plain floor is only arrived at (lib.rs `fires`)."""
    for m in maps.values():
        for w in m["warps"]:
            m["behaviors"][w["at"][1] * len(m["tiles"][0]) + w["at"][0]] = 0x69


def test_a_leader_past_an_arrow_and_one_past_a_person_who_stays():
    door = [{"at": [0, 0], "map": "town", "to": [0, 0]}]
    boss = {"local_id": 1, "at": [3, 0], "script": "A_Gym_EventScript_Brock", "flag": "0"}
    guard = {"local_id": 2, "at": [1, 0], "script": "s", "flag": "0"}
    gym = place("gym", ["...."], npcs=[boss], warps=door, map_type="MAP_TYPE_INDOOR")
    town = place("town", ["."], warps=[{"at": [0, 0], "map": "gym", "to": [0, 0]}], map_type="MAP_TYPE_TOWN")
    maps = {"gym": gym, "town": town}
    doorways(maps)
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
    doorways(maps)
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
    doorways(maps)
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
    doorways(maps)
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
        gates = {tuple(c) for x in mine for g in x.get("gates", []) if g.get("shut") for c in g["cells"]}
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


MANSION = ("pokemon_mansion_1f", "pokemon_mansion_2f", "pokemon_mansion_3f", "pokemon_mansion_b1f")


def by_statues(maps, zones, layers, targets):
    """reach.our_world() twice over, the statues' flag clear and set: a gate stands in the state that does not open it, and pressing a
    statue from beside it goes over to the other. -> {(zone, cell)} come to in either."""
    floors, jumps, starts = reach.our_world(maps, zones, layers, targets)
    both, ways = {}, {}
    for flag in (False, True):
        shut = {(x["zone"], tuple(c)) for x in layers for g in x.get("gates", [])
                if any(o.get("set", flag) != flag for o in g.get("opens", ())) or (g.get("shut") and not g.get("opens")) for c in g["cells"]}
        for name, (cells, ledges) in floors.items():
            both[flag, name] = ({c for c in cells if (name, c) not in shut}, ledges)
        for (name, cell), out in jumps.items():
            ways.setdefault(((flag, name), cell), []).extend(((flag, n), c) for n, c in out)
        for x in layers:
            for sign in maps[x["firered"]].get("signs", []):
                cell = x["cells"].get("sign:%d,%d" % tuple(sign["at"]))
                if cell and str(sign.get("script", "")).endswith("_EventScript_Statue"):
                    for dx, dy in reach.STEPS:
                        beside = (cell[0] + dx, cell[1] + dy)
                        ways.setdefault(((flag, x["zone"]), beside), []).append(((not flag, x["zone"]), beside))
    return {(name, cell) for (_, name), cell in reach.flood(both, ways, [((False, n), c) for n, c in starts])}


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_by_the_statues_switches_the_mansion_s_secret_key_and_everyone_and_every_way_is_reached():
    data = os.path.join(WORLD, "..", "..", "..", "data")
    _, maps, zones, layers = things.read(WORLD, data)
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    targets = {(m, n["local_id"]) for m in MANSION for n in maps[m]["npcs"]}
    theirs = reach.flood(*reach.their_world(maps, field, targets))
    got = by_statues(maps, zones, layers, targets)
    lost = []
    for x in (x for x in layers if x["firered"] in MANSION):
        for ident, cell in x["cells"].items():
            kind, _, rest = ident.partition(":")
            if kind not in ("npc", "warp"):
                continue
            if kind == "npc":
                at = next((tuple(n["at"]) for n in maps[x["firered"]]["npcs"] if n["local_id"] == int(rest)), None)
                if at is None:
                    continue      # one of our own people
                near = reach.talked_from(tuple(cell))
            else:
                at, near = tuple(map(int, rest.split(","))), [tuple(cell)]
            if any((x["firered"], c) in theirs for c in reach.talked_from(at)) and not any((x["zone"], c) in got for c in near):
                lost.append((x["firered"], ident, at, tuple(cell)))
    key = next(n["local_id"] for n in maps["pokemon_mansion_b1f"]["npcs"] if tuple(n["at"]) == (5, 7))      # the SECRET KEY's ball
    assert ("pokemon_mansion_b1f", "npc:%d" % key) not in {(m, i) for m, i, _, _ in lost}, "the SECRET KEY"
    assert not lost


def mansion_states(maps, field):
    """{(flag, floor): FireRed's cells shut in that state}: at rest the layout's own, pressed what each floor's switch sets."""
    out = {}
    for name, script in zip(MANSION, ("1F", "2F", "3F", "B1F")):
        place, tiles = maps[name], {}
        size = len(place["tiles"][0]), len(place["tiles"])
        walks._explore(field, field["labels"]["PokemonMansion_EventScript_PressSwitch_" + script], (0, 0), None, {}, size, {}, set(), set(), tiles=tiles)
        ground = zone_form.fr_grid(place)[0]
        out[False, name] = {c for c in tiles if c not in ground}
        out[True, name] = {c for c, bits in tiles.items() if (1 in bits) or (0 not in bits and c not in ground)}
    return out


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
@pytest.mark.parametrize("pressed", (False, True))
def test_in_each_state_of_the_switches_alone_all_fire_red_reaches_in_the_mansion_is_reached(pressed):
    """The statue test floods both states together, so a way one state cuts (1F's gate over the west stairs) went unseen."""
    data = os.path.join(WORLD, "..", "..", "..", "data")
    _, maps, zones, layers = things.read(WORLD, data)
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    targets = {(m, n["local_id"]) for m in MANSION for n in maps[m]["npcs"]}
    shut = mansion_states(maps, field)
    floors, jumps, starts = reach.their_world(maps, field, targets)
    for name in MANSION:
        floors[name] = (floors[name][0] - shut[pressed, name], floors[name][1])
    theirs = reach.flood(floors, jumps, starts)
    floors, jumps, starts = reach.our_world(maps, zones, layers, targets)
    closed = {(x["zone"], tuple(c)) for x in layers for g in x.get("gates", [])
              if any(o.get("set", pressed) != pressed for o in g.get("opens", ())) or (g.get("shut") and not g.get("opens")) for c in g["cells"]}
    ours = reach.flood({n: ({c for c in cells if (n, c) not in closed}, ledges) for n, (cells, ledges) in floors.items()}, jumps, starts)
    lost = []
    for x in (x for x in layers if x["firered"] in MANSION):
        for ident, cell in x["cells"].items():
            kind, _, rest = ident.partition(":")
            if kind == "npc":
                at = next((tuple(n["at"]) for n in maps[x["firered"]]["npcs"] if n["local_id"] == int(rest)), None)
                if at is None:
                    continue      # one of our own people
            elif kind in ("warp", "sign"):
                at = tuple(map(int, rest.split(",")))
            else:
                continue
            there = [at] if kind == "warp" else reach.talked_from(at)
            here = [tuple(cell)] if kind == "warp" else reach.talked_from(tuple(cell))
            if any((x["firered"], c) in theirs for c in there) and not any((x["zone"], c) in ours for c in here):
                lost.append((x["firered"], ident, tuple(cell)))
    assert not lost, "%d: %s" % (len(lost), lost)


def test_a_cell_firered_only_lands_on_is_no_way_up():
    """The Mansion's 3F drops the player on a 1F cell that is plain floor: standing there again takes him nowhere (lib.rs `fires`)."""
    drop = {"tiles": [[0, 0, 0]], "behaviors": [0x65, 0, 0], "cells": [0, 0, 0], "terrains": [1, 1, 1], "npcs": [], "map_type": "MAP_TYPE_INDOOR"}
    up = dict(drop, warps=[{"at": [0, 0], "map": "down", "to": [2, 0]}])      # a warp tile: it takes him down
    down = dict(drop, behaviors=[0, 0, 0], warps=[{"at": [2, 0], "map": "up", "to": [0, 0]}])      # where he lands: plain floor
    maps = {"up": up, "down": down}
    layers = [{"firered": "up", "zone": "u", "cells": {"warp:0,0": [0, 0]}}, {"firered": "down", "zone": "d", "cells": {"warp:2,0": [2, 0]}}]
    zones = {name: {"zone": name, "width": 3, "cells": ["..."], "doors": [], "spots": [], "joins": []} for name in ("u", "d")}
    for world in (reach.our_world(maps, zones, layers, set()), reach.their_world(maps, None, set())):
        jumps = world[1]
        assert [k for k, v in jumps.items() if v] and all(k[0] in ("u", "up") for k, v in jumps.items() if v), dict(jumps)
