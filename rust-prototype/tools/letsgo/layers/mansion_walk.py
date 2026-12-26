"""The Pokemon Mansion's floors as made, walked: a position per flag named in the layers' gates (one flag, or one a floor), Let's Go's own
ways between the floors, a statue pressed from below. Also the story test's walk to the SECRET KEY (puzzle-17): in by the front door, the
fewest presses, the key taken, and out by any door. Made cells throughout. Run: mansion_walk.py <world> [out.txt]."""
import heapq
import json
import os
import sys

import gates
import things

WAYS = {"up": (0, -1), "down": (0, 1), "left": (-1, 0), "right": (1, 0)}
FALL = 102      # layers' `acts`: a cell one drops from
SCENE = (9, 34)      # where the story test's scene of puzzle-17 puts him, inside the front door
MANSION = ("pokemon_mansion_1f", "pokemon_mansion_2f", "pokemon_mansion_3f", "pokemon_mansion_b1f")


def floors_of(world):
    """-> maps, {zone: its parts} of the four floors, the front door's (zone, cell, the way out of it)."""
    _, maps, zones, layers = things.read(world, os.path.join(world, "..", "..", "..", "data"))
    mine = {x["zone"]: x for x in layers if x["firered"] in MANSION}
    out, front = {}, None
    for zone, layer in sorted(mine.items()):
        place, rows = maps[layer["firered"]], zones[zone]["cells"]
        floor = {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
        floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        floor -= {tuple(v) for k, v in layer["cells"].items() if k.startswith("npc:")}
        landed = {tuple(layer["cells"]["warp:%d,%d" % tuple(w["at"])]) for w in place.get("warps", [])
                  if "warp:%d,%d" % tuple(w["at"]) in layer["cells"] and not gates.anchors.fires(place, w)}
        doors, outside = {}, {}
        for d in zones[zone]["doors"]:
            for c in map(tuple, d["cells"]):
                if d["to"] in mine and c not in landed:
                    doors[c] = (d["to"], tuple(d["arrive"]))
                elif d["to"] not in mine:      # stepped on, it takes him out of the Mansion
                    outside[c] = {"north": "up", "south": "down", "west": "left", "east": "right"}.get(d.get("dir"), "down")
                    if layer["firered"] == "pokemon_mansion_1f" and front is None:
                        front = (zone, c, outside[c])
        # a cell one only lands on, and a drop that is no door of the zone's, are not walked over
        floor -= set(outside) | ({tuple(c) for c in landed} - set(doors))
        floor -= {tuple(a["cell"]) for a in layer.get("acts", []) if a.get("behavior") == FALL} - set(doors)
        statues = {tuple(layer["cells"]["sign:%d,%d" % tuple(s["at"])]) for s in place.get("signs", [])
                   if str(s.get("script", "")).endswith("Statue") and "sign:%d,%d" % tuple(s["at"]) in layer["cells"]}
        held = {tuple(c): [(o["flag"], o["set"]) for o in g.get("opens", ())] for g in layer.get("gates", []) for c in g["cells"]}
        flags = sorted({f for ways in held.values() for f, _ in ways})      # a floor's statue turns its own floor's flag
        out[zone] = {"name": layer["firered"], "floor": floor, "doors": doors, "outside": outside, "statues": statues, "held": held,
                     "flag": flags[0] if len(flags) == 1 else None, "layer": layer, "maps": place}
    return maps, out, front


def open_(floors, zone, cell, on):
    """Does `cell` let one through with the flags `on` set?"""
    return all((flag in on) == want for flag, want in floors[zone]["held"].get(cell, ()))


def steps(floors, state):
    """-> [(what, way, the state after)] from `state` (zone, cell, flags set)."""
    zone, (x, y), on = state
    here, out = floors[zone], []
    for way, (dx, dy) in WAYS.items():
        n = (x + dx, y + dy)
        if n in here["doors"]:
            out.append(("door", way, (*here["doors"][n], on)))
        elif n in here["outside"]:
            out.append(("out", way, (None, (zone, n), on)))
        elif n in here["floor"] and open_(floors, zone, n, on):
            out.append(("walk", way, (zone, n, on)))
    if (x, y - 1) in here["statues"] and here["flag"] is not None:      # a statue is read from below
        out.append(("press", "up", (zone, (x, y), on ^ {here["flag"]})))
    return out


def start(front):
    zone, door, way = front
    return (zone, (door[0] - WAYS[way][0], door[1] - WAYS[way][1]), frozenset())


def walked(floors, begin, shut=()):
    """-> {state: the states one step on}: everything walked to from `begin`; `shut`: (zone, cell) pairs closed for good."""
    seen, todo = {}, [begin]
    while todo:
        state = todo.pop()
        if state in seen:
            continue
        seen[state] = [s for _, _, s in steps(floors, state) if (s[0], s[1]) not in shut] if state[0] else []
        todo += seen[state]
    return seen


def locked_in(floors, begin):
    """-> the states walked to from which no door leads out of the Mansion."""
    seen = walked(floors, begin)
    back = {}
    for state, then in seen.items():
        for s in then:
            back.setdefault(s, []).append(state)
    good, todo = set(), [s for s in seen if s[0] is None]
    while todo:
        state = todo.pop()
        if state not in good:
            good.add(state)
            todo += back.get(state, [])
    return sorted((s[0], s[1], tuple(sorted(s[2]))) for s in set(seen) - good)


def path(floors, begin, goal):
    """The way of fewest presses, then fewest steps, from the state `begin` to one `goal` takes: [(what, way, state after)]."""
    order = lambda s: (s[0] or "", s[1], tuple(sorted(s[2])))
    best, came = {begin: (0, 0)}, {begin: None}
    todo = [(0, 0, order(begin), begin)]
    while todo:
        presses, count, _, state = heapq.heappop(todo)
        if (presses, count) > best[state]:
            continue
        if goal(state):
            out = []
            while came[state]:
                before, what, way = came[state]
                out.append((what, way, state))
                state = before
            return out[::-1]
        for what, way, new in steps(floors, state) if state[0] else ():
            cost = (presses + 1, count) if what == "press" else (presses, count + 1)
            if cost < best.get(new, (1e9, 0)):
                best[new], came[new] = cost, (state, what, way)
                heapq.heappush(todo, (*cost, order(new), new))
    return None


def lines(moves):
    out, run = [], None
    for what, way, _ in moves:
        if what == "press":
            run = None
            out += ["face up", "a", "talk 10", "wait 30"]
        elif run == way:
            out[-1] = "walk %s %d" % (way, int(out[-1].split()[2]) + 1)
        else:
            out.append("walk %s 1" % way)
            run = way
        if what in ("door", "out"):
            out.append("wait 120")
            run = None
    return out


def key_of(maps, floors):
    """-> the SECRET KEY's zone and cell."""
    b1f = next(z for z, f in floors.items() if f["name"] == "pokemon_mansion_b1f")
    ball = next("npc:%d" % n["local_id"] for n in maps["pokemon_mansion_b1f"]["npcs"] if str(n.get("script", "")).endswith("ItemSecretKey"))
    return b1f, tuple(floors[b1f]["layer"]["cells"][ball])


def walk(world, cell=None):
    """From beside the front door, or from `cell` of its floor. -> (the way to the SECRET KEY, the way out after it, the way he faces to take it, the key's cell), or None."""
    maps, floors, front = floors_of(world)
    b1f, key = key_of(maps, floors)
    facing = {(key[0] - dx, key[1] - dy): way for way, (dx, dy) in WAYS.items()}
    begin = start(front) if cell is None else (front[0], cell, frozenset())
    there = path(floors, begin, lambda s: s[0] == b1f and s[1] in facing)
    if there is None:
        return None
    at = there[-1][2]
    back = path(floors, at, lambda s: s[0] is None)
    return None if back is None else (there, back, facing[at[1]], at[1])


def solve(world):
    """The walk's lines, or None where the key is not reached or no way leads out."""
    got = walk(world, SCENE)
    if got is None:
        return None
    there, back, face, stand = got
    return (["wait 420", "capture a_start", "log"] + lines(there) + ["face %s" % face, "a", "talk 15", "wait 120", "goal at pokemon_mansion_b1f %d,%d" % stand]
            + lines(back) + ["capture z_end", "log", "end"])


if __name__ == "__main__":
    got = solve(sys.argv[1])
    if got is None:
        sys.exit("no walk to the SECRET KEY and out")
    text = "\n".join(got) + "\n"
    if len(sys.argv) > 2:
        with open(sys.argv[2], "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
    else:
        print(text, end="")
