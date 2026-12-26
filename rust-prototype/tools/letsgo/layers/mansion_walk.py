"""The story test's walk to the SECRET KEY (puzzle-17), cut for the Pokemon Mansion's floors as they are made: in by the front door, the
fewest presses of a statue, the key taken, and out again by any door. Made cells throughout. Run: mansion_walk.py <world> [out.txt]."""
import collections
import heapq
import json
import os
import sys

import gates
import things

FLAG = 620
WAYS = {"up": (0, -1), "down": (0, 1), "left": (-1, 0), "right": (1, 0)}
FALL = 102      # layers' `acts`: a cell one drops from


def climbed(place, target, maps):
    """Whether a zone door of FireRed's `place` to the map `target` takes anybody: a warp of the place to it fires, or the place has none."""
    ways = [w for w in place.get("warps", []) if w.get("map") == target]
    return not ways or any(gates.anchors.fires(place, w) for w in ways)


def floors_of(world):
    """-> maps, {zone: its parts} of the four floors, the front door's (zone, cell, the way out of it)."""
    _, maps, zones, layers = things.read(world, os.path.join(world, "..", "..", "..", "data"))
    mine = {x["zone"]: x for x in layers if x["firered"] in gates.MANSION}
    out, front, exits = {}, None, []
    for zone, layer in mine.items():
        place, rows = maps[layer["firered"]], zones[zone]["cells"]
        floor = {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
        floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        floor -= {tuple(v) for k, v in layer["cells"].items() if k.startswith("npc:")}
        landed = {tuple(layer["cells"]["warp:%d,%d" % tuple(w["at"])]) for w in place.get("warps", [])
                  if "warp:%d,%d" % tuple(w["at"]) in layer["cells"] and not gates.anchors.fires(place, w)}
        doors, outside = {}, set()
        for d in zones[zone]["doors"]:
            for c in map(tuple, d["cells"]):
                if d["to"] in mine and c not in landed and climbed(place, mine[d["to"]]["firered"], maps):
                    doors[c] = (d["to"], tuple(d["arrive"]))
                elif d["to"] not in mine:
                    outside.add(c)      # stepped on, it takes him out of the Mansion
                    way = {"north": "up", "south": "down", "west": "left", "east": "right"}.get(d.get("dir"), "down")
                    exits.append((zone, c, way))
                    if layer["firered"] == "pokemon_mansion_1f" and front is None:
                        front = (zone, c, way)
        # a cell one only lands on, and a drop that is no door of the zone's, are not walked over
        dead = {tuple(c) for d in zones[zone]["doors"] if d["to"] in mine for c in d["cells"] if tuple(c) not in doors}
        floor -= outside | dead | ({tuple(c) for c in landed} - set(doors))
        floor -= {tuple(a["cell"]) for a in layer.get("acts", []) if a.get("behavior") == FALL} - set(doors)
        statues = {tuple(layer["cells"]["sign:%d,%d" % tuple(s["at"])]) for s in place.get("signs", [])
                   if str(s.get("script", "")).endswith("Statue") and "sign:%d,%d" % tuple(s["at"]) in layer["cells"]}
        shut = {on: {tuple(c) for g in layer.get("gates", []) if any(o.get("set", on) != on for o in g.get("opens", ())) for c in g["cells"]}
                for on in (False, True)}
        out[zone] = {"name": layer["firered"], "floor": floor, "doors": doors, "statues": statues, "shut": shut, "layer": layer, "maps": place}
    return maps, out, front, exits


def path(floors, start, goal):
    """The way of fewest presses, then fewest steps, from the state `start` to one `goal` takes: [(what, way, state after)]."""
    best, came = {start: (0, 0)}, {start: None}
    todo = [(0, 0, start)]
    while todo:
        presses, steps, state = heapq.heappop(todo)
        if (presses, steps) > best[state]:
            continue
        if goal(state):
            out = []
            while came[state]:
                before, what, way = came[state]
                out.append((what, way, state))
                state = before
            return out[::-1]
        zone, (x, y), on = state
        here, then = floors[zone], []
        for way, (dx, dy) in WAYS.items():
            n = (x + dx, y + dy)
            if n in here["doors"]:
                then.append(((*here["doors"][n], on), "door", way, (presses, steps + 1)))
            elif n in here["floor"] and n not in here["shut"][on]:
                then.append(((zone, n, on), "walk", way, (presses, steps + 1)))
        if (x, y - 1) in here["statues"]:      # a statue is read from below
            then.append(((zone, (x, y), not on), "press", "up", (presses + 1, steps)))
        for new, what, way, cost in then:
            if cost < best.get(new, (1e9, 0)):
                best[new], came[new] = cost, (state, what, way)
                heapq.heappush(todo, (*cost, new))
    return None


def lines(moves, floors):
    out, run = [], None
    for what, way, state in moves:
        if what == "press":
            run = None
            out += ["face up", "a", "talk 10", "wait 30"]
        elif run == way:
            out[-1] = "walk %s %d" % (way, int(out[-1].split()[2]) + 1)
        else:
            out.append("walk %s 1" % way)
            run = way
        if what == "door":
            out.append("wait 120")
            run = None
    return out


def solve(world):
    """The walk's lines, or None where the key is not reached or the front door not come to again."""
    maps, floors, front, exits = floors_of(world)
    zone, door, out_way = front
    b1f = next(z for z, f in floors.items() if f["name"] == "pokemon_mansion_b1f")
    ball = next("npc:%d" % n["local_id"] for n in maps["pokemon_mansion_b1f"]["npcs"] if str(n.get("script", "")).endswith("ItemSecretKey"))
    key = tuple(floors[b1f]["layer"]["cells"][ball])
    facing = {(key[0] - dx, key[1] - dy): way for way, (dx, dy) in WAYS.items()}
    there = path(floors, (zone, door, False), lambda s: s[0] == b1f and s[1] in facing)
    if there is None:
        return None
    at = there[-1][2]
    ways_out = {(z, (c[0] - WAYS[w][0], c[1] - WAYS[w][1])): w for z, c, w in exits}      # out by whichever door, as FireRed lets him
    back = path(floors, at, lambda s: (s[0], s[1]) in ways_out)
    if back is None:
        return None
    last = back[-1][2] if back else at
    inside, out_way, out_of = last[1], ways_out[last[0], last[1]], floors[last[0]]["name"]
    return (["wait 420", "capture a_start", "log"] + lines(there, floors)
            + ["face %s" % facing[at[1]], "a", "talk 15", "wait 120", "goal at pokemon_mansion_b1f %d,%d" % at[1]]
            + lines(back, floors) + ["goal at %s %d,%d" % ((out_of,) + inside), "walk %s 1" % out_way, "wait 120", "capture z_end", "log", "end"])


if __name__ == "__main__":
    got = solve(sys.argv[1])
    if got is None:
        sys.exit("no walk to the SECRET KEY and back")
    text = "\n".join(got) + "\n"
    if len(sys.argv) > 2:
        with open(sys.argv[2], "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
    else:
        print(text, end="")
