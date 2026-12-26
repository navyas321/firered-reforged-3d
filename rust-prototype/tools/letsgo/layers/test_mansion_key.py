"""The made Pokemon Mansion lets the player through (BUG-5e1a7bb1): a wall of ours at 3F (20,11), laid under the old wide barrier, stayed
shut in the one doorway once the barrier shut Let's Go's doorway alone, and no way led to the SECRET KEY."""
import collections
import json
import os

import pytest

import gates
import things

MADE = pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
FLAG = 620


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
    for z, x in by_zone.items():      # a cell FireRed only lands on takes nobody anywhere
        for w in maps[x["firered"]].get("warps", []):
            key = "warp:%d,%d" % tuple(w["at"])
            if key in x["cells"] and not gates.anchors.fires(maps[x["firered"]], w):
                doors.pop((z, tuple(x["cells"][key])), None)
    signs = {z: {tuple(v) for k, v in x["cells"].items() if k.startswith("sign:")} for z, x in by_zone.items()}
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


WALK = os.environ.get("FIRERED_STORY_WALK")      # the story test's own command list of the walk to the SECRET KEY (puzzle-17)


@MADE
@pytest.mark.skipif(not WALK, reason="FIRERED_STORY_WALK names no walk")
def test_the_story_s_walk_to_the_secret_key_walks_the_made_floors():
    """Cell by cell, as the story test presses it: no gate, wall or person stands in its way."""
    _, zones, floors = mansion()
    by_zone = {x["zone"]: x for x in floors.values()}
    zone = floors["1f"]["zone"]
    x, y = zones[zone]["doors"][0]["cells"][0]      # in by the front door
    on, face, steps = False, "down", {"up": (0, -1), "down": (0, 1), "left": (-1, 0), "right": (1, 0)}
    with open(WALK, encoding="utf-8") as f:
        lines = [w.split() for w in f]
    for n, words in enumerate(lines, 1):
        if words[:1] == ["walk"]:
            face = words[1]
            for _ in range(int(words[2])):
                c = (x + steps[face][0], y + steps[face][1])
                door = next((d for d in zones[zone]["doors"] if list(c) in d["cells"] and d["to"] in by_zone), None)
                if door:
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
            if any(k.startswith("sign:") and list(v) == ahead for k, v in by_zone[zone]["cells"].items()):
                on = not on
        elif words[:2] == ["goal", "at"]:
            assert (words[2], [x, y]) == ("pokemon_mansion_b1f", [int(v) for v in words[3].split(",")]) and zone == floors["b1f"]["zone"]
