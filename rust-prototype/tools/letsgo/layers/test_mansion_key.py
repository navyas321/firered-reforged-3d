"""The made Pokemon Mansion lets the player through (BUG-5e1a7bb1): a wall of ours at 3F (20,11), laid under the old wide barrier, stayed
shut in the one doorway once the barrier shut Let's Go's doorway alone, and no way led to the SECRET KEY."""
import collections
import json
import os

import pytest

import gates
import mansion_walk
import things

MADE = pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
FLAG = 620


def statues(place):
    """The ids of FireRed's statue signs: the floor's diaries are signs too, and press nothing."""
    return {"sign:%d,%d" % tuple(s["at"]) for s in place.get("signs", []) if str(s.get("script", "")).endswith("Statue")}


def mansion():
    world = os.environ["FIRERED_MADE_WORLD"]
    _, maps, zones, layers = things.read(world, os.path.join(world, "..", "..", "..", "data"))
    return maps, zones, {x["firered"][len("pokemon_mansion_"):]: x for x in layers if x["firered"].startswith("pokemon_mansion_")}


@MADE
def test_no_wall_of_ours_stands_beside_a_barrier_s_doorway():
    _, zones, floors = mansion()
    said = [(name, c) for name, layer in floors.items() for what, c in gates.seen_and_shut(layer, zones[layer["zone"]]) if what == "wall"]
    assert said == []


def walk():
    """Every (zone, cell, switch) a walk from the front door comes to on the four real floors, and the states each was come to from.
    -> maps, floors, door cells of 1F, seen, back."""
    maps, zones, floors = mansion()
    by_zone = {x["zone"]: x for x in floors.values()}
    open_ = lambda g, on: all(bool(on) == o["set"] for o in g.get("opens", ()) if o.get("flag") == FLAG)
    ground = {}
    for zone, layer in by_zone.items():
        floor = {(x, y) for y, row in enumerate(zones[zone]["cells"]) for x, c in enumerate(row) if c == "."}
        floor |= {tuple(c) for c in layer.get("open", [])}
        floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        floor -= {tuple(v) for k, v in layer["cells"].items() if k.startswith("npc:")}
        for on in (False, True):
            gated = {tuple(c): open_(g, on) for g in layer.get("gates", []) for c in g["cells"]}
            ground[zone, on] = floor - {c for c, o in gated.items() if not o} | {c for c, o in gated.items() if o}
    doors = {(z, tuple(c)): (d["to"], tuple(d["arrive"])) for z in by_zone for d in zones[z]["doors"] if d["to"] in by_zone for c in d["cells"]}
    for (z, c), (to, _) in list(doors.items()):      # a zone door on a cell FireRed only lands on is not climbed
        x = by_zone[z]
        landed = [x["cells"].get("warp:%d,%d" % tuple(w["at"])) for w in maps[x["firered"]].get("warps", [])
                  if not gates.anchors.fires(maps[x["firered"]], w)]
        if list(c) in landed or not mansion_walk.climbed(maps[x["firered"]], by_zone[to]["firered"], maps):
            doors.pop((z, c))
    signs = {z: {tuple(x["cells"][k]) for k in statues(maps[x["firered"]]) if k in x["cells"]} for z, x in by_zone.items()}
    # in by the front door: the cells of 1F beside a door out of the Mansion
    out = [tuple(c) for d in zones[floors["1f"]["zone"]]["doors"] if d["to"] not in by_zone for c in d["cells"]]
    door = {(x + dx, y + dy) for x, y in out for dx, dy in gates.anchors.STEPS}
    seen = {(floors["1f"]["zone"], c, False) for c in door & ground[floors["1f"]["zone"], False]}
    todo, back = collections.deque(seen), collections.defaultdict(set)
    while todo:
        zone, (x, y), on = todo.popleft()
        then = []
        for dx, dy in gates.anchors.STEPS:
            n = (x + dx, y + dy)
            if (zone, n) in doors:
                then.append((*doors[zone, n], on))
            elif n in ground[zone, on]:
                then.append((zone, n, on))
        if (x, y - 1) in signs[zone]:      # a statue is pressed from below
            then.append((zone, (x, y), not on))
        for s in then:
            back[s].add((zone, (x, y), on))
            if s not in seen:
                seen.add(s)
                todo.append(s)
    return maps, floors, door, seen, back


@MADE
def test_the_secret_key_is_reached_from_the_front_door_with_the_switches():
    maps, floors, _, seen, _ = walk()
    b1f = floors["b1f"]
    key = next(b1f["cells"]["npc:%d" % n["local_id"]] for n in maps["pokemon_mansion_b1f"]["npcs"] if str(n.get("script", "")).endswith("ItemSecretKey"))
    beside = {(key[0] + dx, key[1] + dy) for dx, dy in gates.anchors.STEPS}
    assert any(z == b1f["zone"] and c in beside for z, c, _ in seen), "no way to the SECRET KEY at %s" % key


@MADE
def test_from_every_state_the_walk_comes_to_the_front_door_is_reached_again():
    """No press of a statue locks the player in: with the SECRET KEY or without it he can walk out."""
    _, floors, door, seen, back = walk()
    one = floors["1f"]["zone"]
    free = {s for s in seen if s[0] == one and s[1] in door}
    todo = list(free)
    for s in todo:
        for p in back[s]:
            if p not in free:
                free.add(p)
                todo.append(p)
    assert not seen - free, "%d states locked in: %s" % (len(seen - free), sorted(seen - free)[:6])


@MADE
def test_the_story_s_walk_the_solver_cuts_takes_the_secret_key_in_firered_s_presses_and_comes_out():
    """puzzle-17 for the floors as they are made, replayed cell by cell as the story test presses it: nothing stands in its way."""
    maps, zones, floors = mansion()
    by_zone = {x["zone"]: x for x in floors.values()}
    got = mansion_walk.solve(os.environ["FIRERED_MADE_WORLD"])
    assert got, "no walk to the SECRET KEY and back"
    zone = floors["1f"]["zone"]
    x, y = zones[zone]["doors"][0]["cells"][0]      # in by the front door
    on, face, steps, presses, goals = False, "down", mansion_walk.WAYS, 0, []
    for n, words in enumerate((w.split() for w in got), 1):
        if words[:1] == ["walk"]:
            face = words[1]
            for _ in range(int(words[2])):
                c = (x + steps[face][0], y + steps[face][1])
                door = next((d for d in zones[zone]["doors"] if list(c) in d["cells"]), None)
                if door:
                    if door["to"] not in by_zone:
                        assert len(goals) == 2, "line %d: out before the walk is done" % n
                        goals.append("out")
                        continue
                    here = by_zone[zone]
                    landed = [here["cells"].get("warp:%d,%d" % tuple(w["at"])) for w in maps[here["firered"]].get("warps", [])
                              if not gates.anchors.fires(maps[here["firered"]], w)]
                    assert list(c) not in landed, "line %d: up from a landing at %s" % (n, c)
                    zone, (x, y) = door["to"], door["arrive"]
                    continue
                layer, rows = by_zone[zone], zones[zone]["cells"]
                shut = {tuple(b["cell"]) for b in layer.get("blocked", [])} | {tuple(v) for k, v in layer["cells"].items() if k.startswith("npc:")}
                shut |= {tuple(cell) for g in layer.get("gates", []) if any(o.get("set", on) != on for o in g.get("opens", ())) for cell in g["cells"]}
                assert (rows[c[1]][c[0]] == "." or list(c) in layer.get("open", [])) and c not in shut, "line %d: %s shut at %s, switch %s" % (n, zone, c, on)
                x, y = c
        elif words[:1] == ["face"]:
            face = words[1]
        elif words[:1] == ["a"]:
            ahead = [x + steps[face][0], y + steps[face][1]]
            layer = by_zone[zone]
            if any(list(layer["cells"].get(k, [])) == ahead for k in statues(maps[layer["firered"]])):
                on, presses = not on, presses + 1
        elif words[:2] == ["goal", "at"]:
            floor = next(x_ for x_ in floors.values() if x_["firered"] == words[2])
            if words[2] == "pokemon_mansion_b1f" and not goals:
                to_key = presses
            assert (zone, [x, y]) == (floor["zone"], [int(v) for v in words[3].split(",")]), "line %d: %s" % (n, words)
            goals.append(words[2])
    assert len(goals) == 3 and goals[0] == "pokemon_mansion_b1f" and goals[2] == "out", goals
    theirs = key_presses()[0]
    assert (to_key, presses) == (theirs[0], theirs[0] + theirs[1]), "the walk presses %d to the key and %d in all, FireRed's %d and %d" % (
        to_key, presses, theirs[0], theirs[0] + theirs[1])


def both():
    """For each floor, both ways of the switch: FireRed's walked cells and ours, and {id: (FireRed cell, made cell)} of its things.
    -> maps, floors, {floor: [(theirs, ours) off, on]}, {floor: things}."""
    maps, zones, floors = mansion()
    world = os.environ["FIRERED_MADE_WORLD"]
    with open(os.path.join(world, "..", "..", "..", "data", "field.json"), encoding="utf-8") as f:
        cut = gates.mansion_shut(maps, json.load(f))
    states, things_ = {}, {}
    for name, layer in floors.items():
        place, rows = maps["pokemon_mansion_" + name], zones[layer["zone"]]["cells"]
        ground = gates.zone_form.fr_grid(place)[0] | cut[False, place["id"]] | cut[True, place["id"]]
        ours = {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
        ours -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        states[name] = [(ground - cut[on, place["id"]], ours - {tuple(c) for g in layer.get("gates", []) for o in g.get("opens", ())
                                                                if o["set"] != on for c in g["cells"]}) for on in (False, True)]
        at = {"npc:%d" % n["local_id"]: tuple(n["at"]) for n in place.get("npcs", [])}
        at.update({k: tuple(map(int, k.split(":")[1].split(","))) for k in layer["cells"] if k.split(":")[0] in ("warp", "sign", "hidden")})
        things_[name] = {k: (at[k], tuple(v)) for k, v in layer["cells"].items() if k in at}
    return maps, floors, states, things_


def meets(floor, a, b):
    return bool(gates.rooms.of(a, gates.rooms.parts(floor)) & gates.rooms.of(b, gates.rooms.parts(floor)))


def apart(name, on, states, things_, a, b):
    """Whether our floor joins the two things otherwise than FireRed's does."""
    theirs, ours = states[name][on]
    return meets(ours, things_[name][a][1], things_[name][b][1]) != meets(theirs, things_[name][a][0], things_[name][b][0])


@MADE
def test_in_each_switch_state_the_mansion_s_things_are_joined_and_parted_as_firered_s():
    _, _, states, things_ = both()
    wrong = [(name, on, a, b) for name in states for on in (False, True) for i, a in enumerate(sorted(things_[name]))
             for b in sorted(things_[name])[:i] if apart(name, on, states, things_, a, b)]
    assert not wrong, "%d pairs: %s" % (len(wrong), wrong[:12])


def presses(floor_of, jumps, statues, starts, goal):
    """The fewest presses of a statue to stand on a cell of `goal`; None when no walk comes there. A statue is pressed from below."""
    best = {s: 0 for s in starts}
    todo = collections.deque(starts)
    while todo:
        zone, (x, y), on = state = todo.popleft()
        if (zone, (x, y)) in goal:
            return best[state], state
        then = []
        for dx, dy in gates.anchors.STEPS:
            n = (x + dx, y + dy)
            if (zone, n) in jumps:
                then.append(((*jumps[zone, n], on), 0))
            elif n in floor_of(zone, on):
                then.append(((zone, n, on), 0))
        if (zone, (x, y - 1)) in statues:
            then.append(((zone, (x, y), not on), 1))
        for new, cost in then:
            if best[state] + cost < best.get(new, 1e9):
                best[new] = best[state] + cost
                (todo.append if cost else todo.appendleft)(new)
    return None


def key_presses():
    """The fewest statue presses [to the SECRET KEY, then from there out by any door] on FireRed's own maps and on ours: [(in, out), (in, out)]."""
    maps, floors, states, things_ = both()
    ids = {"pokemon_mansion_" + n: n for n in floors}
    ball = next("npc:%d" % n["local_id"] for n in maps["pokemon_mansion_b1f"]["npcs"] if str(n.get("script", "")).endswith("ItemSecretKey"))
    got = []
    for side in (0, 1):
        jumps, posts, front, exits = {}, set(), set(), set()
        for name, things in things_.items():
            place = maps["pokemon_mansion_" + name]
            posts |= {(name, c[side]) for k, c in things.items() if k in statues(place)}
            for w in place["warps"]:
                key = "warp:%d,%d" % tuple(w["at"])
                there = ids.get(w.get("map"))
                if w.get("map") not in ids and key in things:      # a door out of the Mansion
                    exits.add((name, things[key][side]))
                    if name == "1f" and things[key][0][1] == 33:      # (FireRed's front door: the three cells of its row 33 at x 7 to 9)
                        front.add(things[key][side])
                to = "warp:%d,%d" % tuple(w["to"]) if w.get("to") else None
                if there and key in things and to in things_[there] and gates.anchors.fires(place, w):
                    jumps[name, things[key][side]] = (there, things_[there][to][side])
        floor_of = lambda z, on: states[z][on][side]
        starts = [("1f", c, False) for c in {(x + dx, y + dy) for x, y in front for dx, dy in gates.anchors.STEPS} if c in floor_of("1f", False)]
        key_at = things_["b1f"][ball][side]
        goal = {("b1f", (key_at[0] + dx, key_at[1] + dy)) for dx, dy in gates.anchors.STEPS}
        there = presses(floor_of, jumps, posts, starts, goal)
        out = {(z, (c[0] + dx, c[1] + dy)) for z, c in exits for dx, dy in gates.anchors.STEPS}
        back = presses(floor_of, jumps, posts, [there[1]], out) if there else None
        got.append((there and there[0], back and back[0]))
    return got


@MADE
def test_the_secret_key_takes_firered_s_presses():
    theirs, ours = key_presses()
    assert theirs[0] is not None and ours[0] == theirs[0], "to the key FireRed's %s, ours %s" % (theirs[0], ours[0])


@MADE
def test_the_2f_calcium_is_walk_joined_to_the_stairs_firered_joins_it_with():
    maps, _, states, things_ = both()
    calcium = next("npc:%d" % n["local_id"] for n in maps["pokemon_mansion_2f"]["npcs"] if str(n.get("script", "")).endswith("ItemCalcium"))
    stairs = [k for k in ("warp:6,14", "warp:9,14", "warp:9,3") if k in things_["2f"]]
    assert stairs
    assert not [(k, on) for k in stairs for on in (False, True) if apart("2f", on, states, things_, calcium, k)]


@MADE
def test_3f_s_8_3_meets_the_row_18_stairs_exactly_when_firered_s_do():
    _, _, states, things_ = both()
    low = [k for k in things_["3f"] if k.startswith("warp:") and k.endswith(",18")]
    high = next(k for k in things_["3f"] if k.endswith(":8,3"))
    assert low
    assert not [(k, on) for k in low for on in (False, True) if apart("3f", on, states, things_, high, k)]


@MADE
def test_every_drawn_shutter_of_the_mansion_shuts_its_own_doorway_and_nothing_shut_is_undrawn():
    """The statues' flag off and on: no shutter is drawn over a walked cell, no walked cell stops the player under nothing."""
    _, zones, floors = mansion()
    said = [(name, *row) for name, layer in floors.items() for row in gates.seen_and_shut(layer, zones[layer["zone"]])]
    assert not said, "%d: %s" % (len(said), said[:8])
