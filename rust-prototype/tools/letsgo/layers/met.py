"""Every trainer and every item ball of FireRed's can be met in the made world: from a way into its place one walks to a cell he sees
(a trainer), or to a cell beside it (an item ball). Nobody finds that out by starting a game.

    python layers/met.py <the made world> <the game's data folder>      (from tools/letsgo): the ones that cannot be met, one a line
"""
import json
import os
import sys

import anchors
import close
import own_people
import zone_form

STEPS = anchors.STEPS
LOOK = {"FACE_UP": [(0, -1)], "FACE_DOWN": [(0, 1)], "FACE_LEFT": [(-1, 0)], "FACE_RIGHT": [(1, 0)]}


def _ledges(zone):
    """The zone's one-way cells, each with the way it is jumped."""
    return {(x, y): zone_form.SIDES[zone_form.LEDGES[c]] for y, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c in zone_form.LEDGES}


def _walked(layer, zone, arrivals, place):
    """What is walked from the ways into the place with every gate open, every tree and rock of FireRed's gone and everyone else standing."""
    rows = zone["cells"]
    floor = {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c in ".~"}
    floor |= {tuple(c) for key in ("open", "land") for c in layer.get(key, [])}
    floor |= {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
    floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
    people = {tuple(layer["cells"]["npc:%d" % n["local_id"]]) for n in place.get("npcs", [])
              if "npc:%d" % n["local_id"] in layer["cells"] and not any(word in n["graphics"] for word in close.CLEARED)
              and str(n.get("flag", "0")) == "0" and "TRAINER_TYPE_NORMAL" != n.get("trainer_type")}
    cells = layer["cells"]
    seeds = {tuple(v) for k, v in cells.items() if k.startswith("warp:")} | set(arrivals.get(layer["zone"], ()))
    seeds |= {(c[0] + dx, c[1] + dy) for d in zone.get("doors", []) for c in d["cells"] for dx, dy in STEPS}
    if zone.get("joins") or not seeds:  # a way on to the next place: floor where the zone's own cells end
        there = lambda x, y: 0 <= y < len(rows) and 0 <= x < len(rows[y]) and rows[y][x] != " "
        seeds |= {c for c in floor if not all(there(c[0] + dx, c[1] + dy) for dx, dy in STEPS)}
    walk = floor - people
    seen = set()
    for seed in seeds:
        if seed not in seen:
            seen |= set(anchors.distances(walk, seed, _ledges(zone)))
    return floor, seen & walk, people


SIDES = {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0)}


def _faced(n, ident, zone, layer, trainer):
    """The way he looks (world_layer.rs `turn`): the layer's `faces`, else his spot's facing where FireRed stands him facing one way."""
    movement = n.get("movement", "")
    own = next((v for k, v in LOOK.items() if movement.endswith(k)), None)
    spot = layer.get("spots", {}).get(ident)
    facing = next((s.get("facing") for s in zone.get("spots", []) if s.get("id") == spot), None)
    forced = layer.get("faces", {}).get(ident)
    turned = forced or (facing if trainer and own else None)
    return [SIDES[turned]] if turned in SIDES else own or STEPS


def unmet(place, zone, layer, arrivals):
    """[(event, why)] of one layer."""
    floor, seen, people = _walked(layer, zone, arrivals, place)
    out = []
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        trainer = n.get("trainer_type") == "TRAINER_TYPE_NORMAL"
        if ident not in layer["cells"] or not (trainer or "ITEM_BALL" in n["graphics"]):
            continue
        x, y = layer["cells"][ident]
        if trainer and (x, y) not in floor:
            out.append((ident, "stands on no walkable cell"))
            continue
        reach = int(n.get("trainer_sight") or 0) if trainer else 0
        faced = _faced(n, ident, zone, layer, trainer)
        if reach == 0:
            faced, reach = STEPS, 1
        met_at = False
        for dx, dy in faced:
            for k in range(1, reach + 1):
                c = (x + dx * k, y + dy * k)
                if c not in floor or c in people:
                    break
                met_at = met_at or c in seen
        if not met_at:
            out.append((ident, "no cell he sees is walked to" if trainer else "no cell beside it is walked to"))
    return out


def _fire_red(place):
    """FireRed's own ground: (walked cells, ledges)."""
    walked, ledges = zone_form.fr_grid(place)
    return walked, ledges


def _side(at, walked):
    return [c for c in ((at[0] + dx, at[1] + dy) for dx, dy in STEPS) if c in walked]


def unmet_ways(place, zone, layer, arrivals):
    """[(warp event, why)]: a door or warp with no floor before it, or cut off in the made world from a way FireRed joins it to."""
    walked, ledges = _fire_red(place)
    ways = {"warp:%d,%d" % tuple(w["at"]): tuple(w["at"]) for w in place.get("warps", [])}
    laid = {i: tuple(layer["cells"][i]) for i in ways if i in layer["cells"]}
    out = []
    for ident, at in laid.items():
        floor, _, people = _walked(layer, zone, arrivals, place)
        near = [c for c in [at] + [(at[0] + dx, at[1] + dy) for dx, dy in STEPS] if c in floor - people]
        if not near:
            out.append((ident, "no floor before it"))
            continue
        theirs = set()
        for c in _side(ways[ident], walked) + ([ways[ident]] if ways[ident] in walked else []):
            theirs |= set(anchors.distances(walked, c, ledges))
        joined = [o for o in laid if o != ident and any(c in theirs for c in _side(ways[o], walked) + [ways[o]])]
        if not joined:
            continue
        ours = set()
        for c in near:
            ours |= set(anchors.distances(floor - people, c, _ledges(zone)))
        if not any(tuple(n) in ours for o in joined for n in [laid[o]] + [(laid[o][0] + dx, laid[o][1] + dy) for dx, dy in STEPS]):
            out.append((ident, "cut off from a way FireRed joins it to"))
    return out


# Where one stands to read a thing that FireRed reads facing one way.
FRONT = {"north": (0, 1), "south": (0, -1), "west": (1, 0), "east": (-1, 0)}


def unmet_read(place, zone, layer, arrivals):
    """[(sign or hidden item event, why)]: no walked cell beside it, where FireRed has one. The game reads a sign from any side
    (lib.rs interact takes the cell ahead). Where a script walks somebody up to the player (a gym's quiz machines), a thing FireRed
    reads facing one way has that side walked and nobody on it: the walk counts on the player standing there."""
    walked, _ = _fire_red(place)
    floor, seen, people = _walked(layer, zone, arrivals, place)
    out = []
    for kind, key in (("sign", "signs"), ("hidden", "hidden_items")):
        for s in place.get(key, []):
            ident = "%s:%d,%d" % ((kind,) + tuple(s["at"]))
            if ident not in layer["cells"] or not _side(tuple(s["at"]), walked):
                continue
            if not _side(tuple(layer["cells"][ident]), seen):
                out.append((ident, "no walked cell beside it to read it from"))
                continue
            way = FRONT.get(s.get("facing")) if any("Approach" in w.get("label", "") for w in layer.get("walks", [])) else None
            if way and (s["at"][0] + way[0], s["at"][1] + way[1]) in walked:
                x, y = layer["cells"][ident]
                taken = {tuple(v) for k, v in layer["cells"].items() if k.startswith(("npc:", "sign:"))}
                if (x + way[0], y + way[1]) not in seen - taken:
                    out.append((ident, "the cell it is read from is not walked"))
    return out


def mend(place, zone, layer, arrivals):
    """Each trainer and item ball of the layer that cannot be met takes the nearest free floor on which it can, where standing there
    takes no walked cell from anything else. -> how many moved; changes layer["cells"]."""
    moved = 0
    for ident, _ in unmet(place, zone, layer, arrivals):
        floor, seen, _ = _walked(layer, zone, arrivals, place)
        x, y = layer["cells"][ident]
        held = {tuple(v) for v in layer["cells"].values()} | {tuple(c) for t in layer.get("triggers", []) for c in t["cells"]}
        held |= {tuple(c) for d in zone.get("doors", []) for c in d["cells"]}
        failing = {i for i, _ in unmet(place, zone, layer, arrivals)}
        for c in sorted(floor & seen - held, key=lambda c: (abs(c[0] - x) + abs(c[1] - y), c[1], c[0])):
            layer["cells"][ident] = list(c)
            after = _walked(layer, zone, arrivals, place)[1]
            if seen - after <= {c} and {i for i, _ in unmet(place, zone, layer, arrivals)} < failing:
                moved += 1
                break
            layer["cells"][ident] = [x, y]
    return moved


def unmet_own(ours, place, zone, layer, arrivals):
    """[(id, why)] of the game's own people and things (own-scenes.json rows of this place): each has a walked cell beside it."""
    _, seen, _ = _walked(layer, zone, arrivals, place)
    out = []
    for p in ours:
        at = layer["cells"].get("npc:%d" % p["local_id"]) or own_people.plan_cell(own_people.known_of(place, layer), tuple(p["at"]))
        if at is None:
            out.append((p["id"], "not laid"))
        elif not _side(tuple(at), seen):
            out.append((p["id"], "no walked cell beside it"))
    return out


def own(folder, data, table=own_people.TABLE):
    """unmet_own over the world. -> ([(id, map, why)], how many asked)."""
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    with open(table, encoding="utf-8") as f:
        rows = [p for p in json.load(f)["people"] if p.get("built", True)]
    zones, arrivals = _zones(folder)
    layers = {}
    for name in sorted(os.listdir(os.path.join(folder, "layers"))):
        if name.endswith(".json"):
            with open(os.path.join(folder, "layers", name), encoding="utf-8") as f:
                got = json.load(f)
            for x in [got] + got.get("also", []):
                layers.setdefault(x["firered"], []).append(x)
    out = []
    for where in sorted({p["map"] for p in rows}):
        mine = [p for p in rows if p["map"] == where]
        found = None
        for layer in layers.get(where, []):  # a place on two zones: one that fails on every one of them fails
            got = dict(unmet_own(mine, maps[where], zones[layer["zone"]], layer, arrivals))
            found = got if found is None else {k: v if v != "not laid" else got.get(k, v) for k, v in found.items() if k in got}
        out += [(k, where, v) for k, v in (found if found is not None else {p["id"]: "not laid" for p in mine}).items()]
    return out, len(rows)


def mend_read(place, zone, layer, arrivals):
    """Each sign and hidden item with no walked cell to read it from takes the nearest free cell that has one, a wall or furniture where
    there is one. -> how many moved; changes layer["cells"]."""
    moved = 0
    floor, _, _ = _walked(layer, zone, arrivals, place)
    rows = zone["cells"]
    own = [(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c != " "]
    for ident, _ in unmet_read(place, zone, layer, arrivals):
        x, y = layer["cells"][ident]
        held = {tuple(v) for v in layer["cells"].values()} | {tuple(c) for t in layer.get("triggers", []) for c in t["cells"]}
        held |= {tuple(c) for d in zone.get("doors", []) for c in d["cells"]} | {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
        for c in sorted(set(own) - held, key=lambda c: (c in floor, abs(c[0] - x) + abs(c[1] - y), c[1], c[0])):
            layer["cells"][ident] = list(c)
            if ident not in dict(unmet_read(place, zone, layer, arrivals)):
                moved += 1
                break
            layer["cells"][ident] = [x, y]
    return moved


def mend_world(folder, data):
    """`mend` over every written layer of the world. -> [report line]."""
    out = ["%s: %d trainers or item balls moved to where they can be met" % (name, n) for name, n in _each(folder, data, mend) if n]
    return out + ["%s: %d signs or hidden items moved to where they can be read" % (name, n) for name, n in _each(folder, data, mend_read) if n]


def _each(folder, data, step):
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    zones, arrivals = _zones(folder)
    for name in sorted(os.listdir(os.path.join(folder, "layers"))):
        if not name.endswith(".json"):
            continue
        path = os.path.join(folder, "layers", name)
        with open(path, encoding="utf-8") as f:
            got = json.load(f)
        n = sum(step(maps[x["firered"]], zones[x["zone"]], x, arrivals) for x in [got] + got.get("also", []) if x["firered"] in maps and x["zone"] in zones)
        if n:
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                json.dump(got, f, separators=(",", ":"))
        yield name[:-5], n


def _zones(folder):
    """(the zones by id, the cells a door arrives on by zone): those index.json names, which this run's reader has just written; a zone an
    earlier run added stands in the folder of an updated install alone, and its doors are not read."""
    zones, arrivals = {}, {}
    index = os.path.join(folder, "index.json")
    listed = None
    if os.path.isfile(index):
        with open(index, encoding="utf-8") as f:
            named = json.load(f).get("zones")
            listed = None if named is None else set(named)
    for name in sorted(os.listdir(os.path.join(folder, "zones"))):
        if name.endswith(".json") and (listed is None or name[:-5] in listed):
            with open(os.path.join(folder, "zones", name), encoding="utf-8") as f:
                zones[name[:-5]] = json.load(f)
    for z in zones.values():
        for d in z.get("doors", []):
            if d.get("arrive") and d.get("to"):
                arrivals.setdefault(d["to"], set()).add(tuple(d["arrive"]))
    return zones, arrivals


def world(folder, data):
    """[(place, event, FireRed cell, made cell, why)] over every written layer, and how many trainers and balls were asked."""
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}

    def read(sub):
        out = {}
        for name in sorted(os.listdir(os.path.join(folder, sub))):
            if name.endswith(".json"):
                with open(os.path.join(folder, sub, name), encoding="utf-8") as f:
                    out[name[:-5]] = json.load(f)
        return out

    zones = read("zones")
    layers = [x for d in read("layers").values() for x in [d] + d.get("also", []) if x["firered"] in maps and x["zone"] in zones]
    arrivals = {}
    for z in zones.values():
        for d in z.get("doors", []):
            if d.get("arrive") and d.get("to"):
                arrivals.setdefault(d["to"], set()).add(tuple(d["arrive"]))
    out, asked = [], [0, 0]
    for layer in layers:
        place = maps[layer["firered"]]
        for n in place.get("npcs", []):
            if "npc:%d" % n["local_id"] in layer["cells"]:
                asked[0] += n.get("trainer_type") == "TRAINER_TYPE_NORMAL"
                asked[1] += "ITEM_BALL" in n["graphics"]
        for ident, why in unmet(place, zones[layer["zone"]], layer, arrivals):
            n = next(n for n in place["npcs"] if "npc:%d" % n["local_id"] == ident)
            out.append((layer["firered"], ident, n["at"], layer["cells"][ident], why))
    return out, asked


def others(folder, data):
    """[(place, event, made cell, why)] of every door, warp, sign and hidden item over the written layers, and how many were asked."""
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    zones, arrivals = _zones(folder)
    out, asked = [], 0
    for name in sorted(os.listdir(os.path.join(folder, "layers"))):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, "layers", name), encoding="utf-8") as f:
            got = json.load(f)
        for layer in [got] + got.get("also", []):
            if layer["firered"] in maps and layer["zone"] in zones:
                place, zone = maps[layer["firered"]], zones[layer["zone"]]
                asked += sum(1 for i in layer["cells"] if i.startswith(("warp:", "sign:", "hidden:")))
                for ident, why in unmet_ways(place, zone, layer, arrivals) + unmet_read(place, zone, layer, arrivals):
                    out.append((layer["firered"], ident, layer["cells"][ident], why))
    return out, asked


def walled(zone, layer):
    """[(movement, from, to)] of the player's scripted walks that no way leads round the people standing: the game walks him round them,
    and where it cannot, through them. Those who walk in the place's scenes are no wall."""
    rows = zone["cells"]
    walkers = {w["actor"] for w in layer.get("walks", [])}
    held = {tuple(c) for k, c in layer["cells"].items() if k.startswith("npc:") and int(k[4:]) not in walkers}

    def reaches(a, b, shut):
        seen, todo = {a}, [a]
        while todo:
            x, y = todo.pop()
            for c in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if c not in seen and c not in shut and 0 <= c[1] < len(rows) and 0 <= c[0] < len(rows[c[1]]) and (rows[c[1]][c[0]] == "." or c == b):
                    seen.add(c)
                    todo.append(c)
        return b in seen

    ends = [(w["movement"], tuple(e["from"]), tuple(e["to"])) for w in layer.get("walks", []) if w["actor"] == 255 and w.get("kind") != "still"
            for e in w.get("ends", [])]
    return [(m, a, b) for m, a, b in ends if not reaches(a, b, held) and reaches(a, b, set())]


if __name__ == "__main__":
    for row in others(sys.argv[1], sys.argv[2])[0]:
        print("%s %s made %s: %s" % row)
    print("%d doors, warps, signs and hidden items asked, %d fail" % (others(sys.argv[1], sys.argv[2])[1], len(others(sys.argv[1], sys.argv[2])[0])))
    mine, many = own(sys.argv[1], sys.argv[2])
    for row in mine:
        print("%s on %s: %s" % row)
    print("%d of the game's own asked, %d cannot be met" % (many, len(mine)))
    found, asked = world(sys.argv[1], sys.argv[2])
    for row in found:
        print("%s %s FireRed %s made %s: %s" % row)
    print("%d trainers and %d item balls asked, %d cannot be met" % (asked[0], asked[1], len(found)))
