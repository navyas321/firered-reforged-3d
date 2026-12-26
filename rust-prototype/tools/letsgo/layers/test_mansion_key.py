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


@MADE
def test_the_secret_key_is_reached_from_the_front_door_with_the_switches():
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
    signs = {z: {tuple(v) for k, v in x["cells"].items() if k.startswith("sign:")} for z, x in by_zone.items()}
    # in by the front door: the cells of 1F beside a door out of the Mansion
    out = [tuple(c) for d in zones[floors["1f"]["zone"]]["doors"] if d["to"] not in by_zone for c in d["cells"]]
    seen = {(floors["1f"]["zone"], (x + dx, y + dy), False) for x, y in out for dx, dy in gates.anchors.STEPS
            if (x + dx, y + dy) in ground[floors["1f"]["zone"], False]}
    todo = collections.deque(seen)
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
            if s not in seen:
                seen.add(s)
                todo.append(s)
    b1f = floors["b1f"]
    key = next(b1f["cells"]["npc:%d" % n["local_id"]] for n in maps["pokemon_mansion_b1f"]["npcs"] if str(n.get("script", "")).endswith("ItemSecretKey"))
    beside = {(key[0] + dx, key[1] + dy) for dx, dy in gates.anchors.STEPS}
    assert any(z == b1f["zone"] and c in beside for z, c, _ in seen), "no way to the SECRET KEY at %s" % key
