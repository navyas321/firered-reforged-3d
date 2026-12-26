"""The census of FireRed's things on a made world (R15: nothing of FireRed's is dropped): every event of every map, its place's layers and
whether one walks to it as FireRed's player walks to its own. Gates stand open and whatever is cleared or pushed blocks nothing: the question
is whether it is there to be had at all, not when.

Run: python things.py <world folder> <data folder> [report.md]"""
import collections
import json
import os
import re
import sys

import anchors
import own_people
import zone_form

STEPS = ((1, 0), (-1, 0), (0, 1), (0, -1))
# places the game does not make: the upper floors of the Centers and the link rooms past them
LEFT_OUT = re.compile(r"_center_2f$|union_room|trade_center|record_corner|battle_colosseum|unused|dodrio_berry|pokemon_jump|berry_crush|wireless|cable_club")
COUNTER = anchors.COUNTER
MISSING, UNREACHED, OFF, CARRIED = "missing", "not reached", "off what it belongs to", "carried"


def near(cell, seen):
    return cell in seen or any((cell[0] + x, cell[1] + y) in seen for x, y in STEPS)


def across(cell, seen, counter):
    """Talked to across a counter: two cells off, the one between it."""
    return any((cell[0] + x, cell[1] + y) in counter and (cell[0] + 2 * x, cell[1] + 2 * y) in seen for x, y in STEPS)


def had(kind, event, cell, seen):
    """Whether one who walks `seen` gets at the thing on `cell`, by FireRed's own rule for its kind."""
    if kind == "trigger" or (kind == "hidden item" and event.get("underfoot")):
        return cell in seen
    return near(cell, seen)


def flood(walk, seeds, ledges):
    seen = set()
    for c in seeds:
        if c in walk and c not in seen:
            seen |= set(anchors.distances(walk, c, ledges))
    return seen


def their_ground(maps):
    """place -> (what FireRed's player walks, on foot and surfing, from any way into it; the counters)."""
    arrive = collections.defaultdict(set)
    for place in maps.values():
        for w in place.get("warps", []):
            if w.get("map") in maps and w.get("to"):
                arrive[w["map"]].add(tuple(w["to"]))
    out = {}
    for name, place in maps.items():
        walk, ledges = zone_form.fr_grid(place)
        width, height = len(place["tiles"][0]), len(place["tiles"])
        walk = walk | {(i % width, i // width) for i, t in enumerate(place.get("terrains", [])) if t & 2 and not place["cells"][i] & 0x0C00}
        ways = set(arrive[name]) | {tuple(w["at"]) for w in place.get("warps", [])}
        sides = {"up": [(x, 0) for x in range(width)], "down": [(x, height - 1) for x in range(width)],
                 "left": [(0, y) for y in range(height)], "right": [(width - 1, y) for y in range(height)]}
        for c in place.get("connections", []):
            ways |= set(sides.get(c.get("direction"), ()))
        seeds = ways | {(c[0] + x, c[1] + y) for c in ways for x, y in STEPS}
        counter = {(i % width, i // width) for i, b in enumerate(place["behaviors"]) if b == COUNTER}
        out[name] = (flood(walk, seeds, ledges), counter)
    return out


def _over(data, other, offset, cell):
    """Whether `cell` of a zone lies outside its own ground and on ground of the neighbour that lies at `offset`."""
    def at(rows, x, y):
        return rows[y][x] if 0 <= y < len(rows) and 0 <= x < len(rows[y]) else " "
    return at(data["cells"], *cell) == " " and at(other["cells"], cell[0] - offset[0], cell[1] - offset[1]) in ".~"


def our_ground(zones, layers):
    """zone -> what is walked, on foot and surfing, from any way into it, with every gate open."""
    arrive = collections.defaultdict(set)
    for z in zones.values():
        for d in z.get("doors", []):
            if d.get("arrive") and d.get("to"):
                arrive[d["to"]].add(tuple(d["arrive"]))
    by_zone = collections.defaultdict(list)
    for layer in layers:
        by_zone[layer["zone"]].append(layer)
    out = {}
    for name, data in zones.items():
        zone = zone_form.zone(data)
        walk = set(zone["walked"] | zone["water"])
        for layer in by_zone[name]:
            walk |= {tuple(c) for key in ("open", "land") for c in layer.get(key, [])}
        for layer in by_zone[name]:
            walk -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        rows = data["cells"]
        wide, high = max(len(r) for r in rows), len(rows)
        doors = {tuple(c) for d in data.get("doors", []) for c in d["cells"]}
        seeds = arrive[name] | doors | {(c[0] + x, c[1] + y) for c in doors for x, y in STEPS}
        edges = {"east": lambda c: c[0] == wide - 1, "west": lambda c: c[0] == 0, "south": lambda c: c[1] == high - 1, "north": lambda c: c[1] == 0}
        for j in data.get("joins", []):
            seeds |= {c for c in walk if edges[j["side"]](c)}
            # two zones lie over each other: the seam between them need not be this one's own edge (Route 20's east zone begins columns
            # inside its array, where the west one ends), and every step from here into the neighbour's ground is a way in
            if j["to"] in zones:
                seeds |= {c for c in walk if any(_over(data, zones[j["to"]], j["offset"], (c[0] + x, c[1] + y)) for x, y in STEPS)}
        # (a lift's made door is a way in: the ride sets him down on it, and the zone need have no door there)
        seeds |= {tuple(d["cell"]) for layer in by_zone[name] for d in layer.get("doors_made", []) if str(d.get("to")).endswith("_elevator")}
        out[name] = flood(walk, seeds or walk, zone["ledges"])
    return out


KINDS = {"person": "person", "trainer": "trainer", "item": "item ball", "cut_tree": "cut tree", "boulder": "strength boulder", "sign": "sign",
         "trigger": "trigger", "warp": "warp", "rock": "smash rock", "smash": "smash rock"}


def kind_of(place, event):
    if event["id"].startswith("hidden:"):
        return "hidden item"
    if event["id"].startswith("npc:"):
        graphics = next((str(n.get("graphics", "")) for n in place["npcs"] if "npc:%d" % n["local_id"] == event["id"]), "")
        if graphics.endswith("ITEM_BALL"):
            return "item ball"
        if graphics.endswith("CUT_TREE"):
            return "cut tree"
        if graphics.endswith("ROCK_SMASH_ROCK"):
            return "smash rock"
        if graphics.endswith("PUSHABLE_BOULDER"):
            return "strength boulder"
        if "BERRY_TREE" in graphics:
            return "berry tree"
        if graphics in ("", "0"):
            return "unseen actor"
    return KINDS.get(event["kind"], event["kind"])


def off_door(place, at, stood, zones=None):
    """A sign FireRed has beside a door is not read away from it (anchors' own rule): -> whether the made sign stands more than three cells
    from its door (any cell of the made one) and, indoors, within two cells of another."""
    dist = lambda a, b: abs(a[0] - b[0]) + abs(a[1] - b[1])
    doors = [tuple(w["at"]) for w in place.get("warps", [])]
    least = min((dist(d, at) for d in doors), default=99)
    if least > 2:
        return False
    mine = [d for d in doors if dist(d, at) <= least]
    out = []
    for layer, cell in stood:
        made = {d: tuple(layer["cells"]["warp:%d,%d" % d]) for d in doors if "warp:%d,%d" % d in layer["cells"]}
        wide = [[tuple(c) for c in door["cells"]] for door in (zones or {}).get(layer.get("zone"), {}).get("doors", [])]
        cells_of = lambda c: next((w for w in wide if c in w), [c])
        own = min((dist(cell, c) for d in mine if d in made for c in cells_of(made[d])), default=None)
        if own is not None:
            out.append(own > 3 and (not place.get("indoor") or any(dist(cell, c) <= 2 and c not in [made[m] for m in mine if m in made] for c in made.values())))
    return bool(out) and all(out)


def census(maps, zones, layers):
    """-> [(kind, place, id, state)] of every thing of every map the game makes. `state`: "carried" (there and had as FireRed's is, or FireRed's
    own is not had either), "not reached" or "missing"."""
    theirs, ours = their_ground(maps), our_ground(zones, layers)
    by_place = collections.defaultdict(list)
    for layer in layers:
        by_place[layer["firered"]].append(layer)
    out = []
    for name, place in sorted(maps.items()):
        if LEFT_OUT.search(name):
            continue
        mine = by_place.get(name, [])
        hidden = {"hidden:%d,%d" % tuple(h["at"]): h for h in place.get("hidden_items", [])}
        seen_fr, counter = theirs[name]
        for event in anchors.events(place):
            ident, kind = event["id"], kind_of(place, event)
            stood = [(layer, tuple(layer["cells"][ident])) for layer in mine if ident in layer.get("cells", {})]
            if not stood and kind == "trigger":
                stood = [(layer, tuple(t["cells"][0])) for layer in mine for t in layer.get("triggers", []) if ident in t["events"] and t["cells"]]
            if not stood:
                out.append((kind, name, ident, MISSING))
                continue
            extra = hidden.get(ident, {})
            at = event["at"]
            theirs_had = had(kind, extra, at, seen_fr) or across(at, seen_fr, counter)
            got = False
            for layer, cell in stood:
                seen = ours[layer["zone"]]
                if kind == "trigger":
                    cells = {tuple(c) for t in layer.get("triggers", []) if ident in t["events"] for c in t["cells"]} | {cell}
                    got |= bool(cells & seen)
                elif at in counter or any((at[0] + x, at[1] + y) in counter for x, y in STEPS):
                    got |= had(kind, extra, cell, seen) or any((cell[0] + 2 * x, cell[1] + 2 * y) in seen for x, y in STEPS)
                else:
                    got |= had(kind, extra, cell, seen)
            state = CARRIED if got or not theirs_had else UNREACHED
            if state == CARRIED and (any(layer.get("part") and not own_people._inside(layer, cell) for layer, cell in stood) or
                                     kind == "sign" and off_door(place, event["at"], stood, zones)):
                state = OFF
            out.append((kind, name, ident, state))
        for side in place.get("connections", []):
            way, other = side.get("direction"), side.get("map")
            # a map with nothing of FireRed's on it (Saffron's outskirts) is ground between two maps and nothing to lose
            if way not in ("up", "down", "left", "right") or other not in maps or not anchors.events(maps[other]) or not anchors.events(place):
                continue
            width, height = len(place["tiles"][0]), len(place["tiles"])
            edge = {"up": lambda c: c[1] == 0, "down": lambda c: c[1] == height - 1, "left": lambda c: c[0] == 0, "right": lambda c: c[0] == width - 1}[way]
            if not any(edge(c) for c in seen_fr):      # FireRed's own never walks that side: what lies past it is scenery
                continue
            compass = {"up": "north", "down": "south", "left": "west", "right": "east"}[way]
            there = {layer["zone"] for layer in by_place.get(other, [])}
            zonal = {layer["zone"] for layer in mine}
            joined = any(z in there or any(j["to"] in there and j["side"] == compass for j in zones[z].get("joins", []))
                         or any(d.get("to") in there or any(e.get("to") in there for e in zones.get(d.get("to"), {}).get("doors", []))  # or through a gate house
                                for d in zones[z].get("doors", [])) for z in zonal)
            out.append(("connection", name, "%s:%s" % (way, other), CARRIED if joined else MISSING))
    return out


def fires(place, at):
    """Whether a warp on `at` takes one who steps there (a door, a ladder, a mat, a hole, stairs, a pad): any other is only landed on."""
    b = place["behaviors"][at[1] * len(place["tiles"][0]) + at[0]]
    return 0x60 <= b <= 0x6F or b == 0x71


def ways(maps, zones, layers):
    """Each way FireRed's warps lead from one map to another: -> [("way", from, "from>to", state)]. Carried as the game lays it: a door of
    a zone of the one leads to a zone of the other, the two share a zone, or the layer has a door made for it."""
    by_place = collections.defaultdict(list)
    for layer in layers:
        by_place[layer["firered"]].append(layer)
    led = collections.defaultdict(set)
    for name, place in maps.items():
        for w in place.get("warps", []):
            other = w.get("map")
            if other in maps and other != name and not LEFT_OUT.search(name) and not LEFT_OUT.search(other) and fires(place, w["at"]):
                led[name, other].add("warp:%d,%d" % tuple(w["at"]))
    out = []
    for (a, b), events in sorted(led.items()):
        there = {layer["zone"] for layer in by_place.get(b, ())}
        got = any(x["zone"] in there or any(d.get("to") in there for d in zones[x["zone"]].get("doors", []))
                  or any(d.get("to") == b or d.get("event") in events for d in x.get("doors_made", [])) for x in by_place.get(a, ()))
        out.append(("way", a, "%s>%s" % (a, b), CARRIED if got else MISSING))
    return out


def spots(data, maps, zones, layers):
    """FireRed's fly and heal spots: the game lays each by the nearest of the place's known cells (own_people.plan_cell) -> as census()."""
    ours = our_ground(zones, layers)
    out = []
    for row in data.get("respawns", []):
        for kind, name, at in (("heal spot", row.get("map"), (row.get("x"), row.get("y"))), ("fly spot", row.get("fly_map"), (row.get("fly_x"), row.get("fly_y")))):
            if name not in maps or LEFT_OUT.search(name):
                continue
            stood = []
            for layer in [x for x in layers if x["firered"] == name]:
                known = own_people.known_of(maps[name], layer) + [((n[0], n[1]), (n[2], n[3])) for n in layer.get("named", [])]
                exact = dict(known).get(at)
                cell = exact or own_people.plan_cell(known, at)
                if cell:
                    stood.append(near(cell, ours[layer["zone"]]))
            out.append((kind, name, "%d,%d" % at, MISSING if not stood else CARRIED if any(stood) else UNREACHED))
    return out


def read(world, data):
    def folder(path):
        out = []
        for name in sorted(os.listdir(path)):
            if name.endswith(".json"):
                with open(os.path.join(path, name), encoding="utf-8") as f:
                    out.append(json.load(f))
        return out

    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        doc = json.load(f)
    maps = {m["id"]: m for m in doc["maps"]}
    zones = {z["zone"]: z for z in folder(os.path.join(world, "zones"))}
    layers = [x for d in folder(os.path.join(world, "layers")) for x in [d] + d.get("also", []) if x["firered"] in maps]
    return doc, maps, zones, layers


def all_of(world, data):
    doc, maps, zones, layers = read(world, data)
    return census(maps, zones, layers) + spots(doc, maps, zones, layers) + ways(maps, zones, layers)


def report(rows):
    kinds = collections.defaultdict(collections.Counter)
    for kind, _, _, state in rows:
        kinds[kind][state] += 1
    out = ["| kind | FireRed's | carried and had | not reached | off what it belongs to | missing |", "|---|---|---|---|---|---|"]
    out += ["| %s | %d | %d | %d | %d | %d |" % (k, sum(v.values()), v[CARRIED], v[UNREACHED], v[OFF], v[MISSING]) for k, v in sorted(kinds.items())]
    lost = collections.defaultdict(list)
    for kind, place, ident, state in rows:
        if state != CARRIED:
            lost[place].append("%s %s (%s)" % (kind, ident, state))
    out += ["", "## Every thing not carried and had, by map", ""] + ["- %s: %s" % (p, "; ".join(v)) for p, v in sorted(lost.items())]
    return out


if __name__ == "__main__":
    found = report(all_of(sys.argv[1], sys.argv[2]))
    print("\n".join(found))
    if len(sys.argv) > 3:
        with open(sys.argv[3], "w", encoding="utf-8", newline="\n") as f:
            f.write("\n".join(found) + "\n")
