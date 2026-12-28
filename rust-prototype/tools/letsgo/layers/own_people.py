"""The people and things this game adds to FireRed's places (own-scenes.json) stand on their zone's floor. The layers name FireRed's own
events only, so the game laid ours by the nearest of those, wherever that fell: in a wall, in furniture, outside the floor. Run last,
over the written layers: each of ours gets a cell the player can walk up to, the nearest to where the game would have put it."""
import collections
import json
import os
import re

import alias
import anchors

STEPS = ((1, 0), (-1, 0), (0, 1), (0, -1))
TABLE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "own-scenes.json")
TOGETHER = (("MEW_TRUCK", "MEW_SWITCH"), ("GF_REMAKER",), ("MEW_GATE",))
DESK = "OBJ_EVENT_GFX_REMAKER_DESK"
PUSHED = "OwnScene_MewTruck"
TRUCK_GROUND = [(0, 0), (1, 0), (2, 0)]  # FireRed's truck: three cells long from the cell its object stands on  # one thing in several parts: their cells keep FireRed's offsets


def plan_cell(known, at):
    """As world_layer.rs plan_cell."""
    if not known:
        return None
    fr, to = min(known, key=lambda p: abs(p[0][0] - at[0]) + abs(p[0][1] - at[1]))
    return (to[0] + at[0] - fr[0], to[1] + at[1] - fr[1])


def known_of(place, layer):
    cells = layer.get("cells", {})
    known = [(tuple(n["at"]), tuple(cells["npc:%d" % n["local_id"]])) for n in place.get("npcs", []) if "npc:%d" % n["local_id"] in cells]
    for ident in sorted(cells):
        m = re.match(r"\w+:(\d+),(\d+)$", ident)
        if m:
            known.append(((int(m[1]), int(m[2])), tuple(cells[ident])))
    return known + [((n[0], n[1]), (n[2], n[3])) for n in layer.get("named", [])]


def _flood(floor, sources):
    seen, todo = set(), [c for c in sources if c in floor]
    seen.update(todo)
    while todo:
        x, z = todo.pop()
        for dx, dz in STEPS:
            n = (x + dx, z + dz)
            if n in floor and n not in seen:
                seen.add(n)
                todo.append(n)
    return seen


def _parts(floor):
    """How many separate grounds `floor` is."""
    left, parts = set(floor), 0
    while left:
        left -= _flood(left, [next(iter(left))])
        parts += 1
    return parts


def _inside(layer, cell):
    """A zone of two places (FORM.md `also`): each is a map of its own, and its people stand in its own `part` of the zone."""
    x0, z0, x1, z1 = layer.get("part") or (cell[0], cell[1], cell[0] + 1, cell[1] + 1)
    return x0 <= cell[0] < x1 and z0 <= cell[1] < z1


def _ground(layer, zone, arrivals):
    """(the floor one walks, what of it is walked to from a way into the zone, the cells something already stands on)."""
    rows = zone["cells"]
    walk = {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c == "."}
    walk |= {tuple(c) for key in ("open", "land") for c in layer.get(key, [])}
    walk -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
    doors = {tuple(c) for d in zone.get("doors", []) for c in d["cells"]}
    seeds = set(arrivals.get(layer["zone"], ())) | {(c[0] + dx, c[1] + dy) for c in doors for dx, dy in STEPS}
    if zone.get("joins"):
        wide = max(len(row) for row in rows)
        seeds |= {c for c in walk if c[0] in (0, wide - 1) or c[1] in (0, len(rows) - 1)}
    if layer.get("part"):
        walk = {c for c in walk if _inside(layer, c)}
        seeds &= walk
    taken = {tuple(v) for v in layer.get("cells", {}).values()} | doors | set(arrivals.get(layer["zone"], ()))
    taken |= {tuple(c) for t in layer.get("triggers", []) for c in t["cells"]}
    taken |= {tuple(c) for c in layer.get("trees", [])} | {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
    # where a script walks the player to (the Museum's way back out from the counter)
    taken |= {tuple(e["to"]) for w in layer.get("walks", []) if w["actor"] == 255 for e in w.get("ends", [])}
    # as FireRed's own (anchors.off_furniture): nobody in the furniture, a seat is for one who sits
    under = anchors.furnished(zone.get("furniture", [])) | {tuple(s["cell"]) for s in zone.get("spots", []) if str(s.get("pose", "")).startswith("chair")}
    return walk, _flood(walk, seeds or walk), taken | under


def _before(place, layer):
    """The cells the place's trainers look along: one of ours standing there is all a trainer then sees."""
    out, sides = set(), {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0)}
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        cell, sight = layer.get("cells", {}).get(ident), int(n.get("trainer_sight") or 0)
        if not cell or sight <= 0:
            continue
        face = layer.get("faces", {}).get(ident)
        for dx, dz in list(anchors.ways(n.get("movement"))) + ([sides[face]] if face in sides else []):
            out |= {(cell[0] + dx * k, cell[1] + dz * k) for k in range(1, sight + 1)}
    return out


def _open(ours, seen):
    """Each of ours keeps a free cell beside it: a later one never boxes an earlier one in."""
    free = seen - ours
    return all(any((x + dx, y + dy) in free for dx, dy in STEPS) for x, y in ours if (x, y) in seen)


def _fits(cells, seen, taken, stood, firm=frozenset(), water=frozenset(), lines=frozenset()):
    """Every part on free floor one walks to, a free cell beside one of them, and nothing shut off behind them."""
    if any(c not in seen or c in taken or c in stood for c in cells):
        return False
    mine = set(cells)
    beside = {(c[0] + dx, c[1] + dy) for c in mine for dx, dy in STEPS} & (seen - mine - stood)
    if not beside:
        return False
    ground = seen - firm      # who FireRed stands there for good holds his cell too: a pass is not ours to close beside him
    # nor the way on by SURF (Route 23's pass ends in water): neither the land nor land with water falls into more parts
    for x, y in firm:      # and each of them stays talked to from where he was
        by = {(x + dx, y + dy) for dx, dy in STEPS} & (seen - stood - firm)
        if by and not by - mine:
            return False
    return _open(mine | stood, seen) and all(_parts(g - mine - stood) <= _parts(g - stood) for g in (ground, ground - lines, ground | (water - firm)))


def _at_desk(cells, on, desk, seen, used):
    free = seen - used
    mine = set(cells)
    if any(c not in (desk if d else free) for c, d in zip(cells, on)):
        return False
    return any((c[0] + dx, c[1] + dy) in free - mine for c, d in zip(cells, on) if d for dx, dy in STEPS) and _parts(free - mine) <= _parts(free)


def _on_the_sea(place, at):
    """FireRed has this cell of its map on water (terrain 2, as layers/acts.py `afloat` reads it)."""
    terrains = place.get("terrains") or []
    return bool(terrains) and 0 <= at[0] < len(place["tiles"][0]) and 0 <= at[1] < len(place["tiles"]) and terrains[at[1] * len(place["tiles"][0]) + at[0]] == 2


def lay_place(people, place, layer, zone, arrivals, told=None):
    """Writes `layer`'s cells for `people` (rows of own-scenes.json on this place). -> {local id: cell} of those it could not stand.
    `told`: {local id: the made cell the zone's rows file gives one of ours}."""
    known = known_of(place, layer)
    walk, seen, taken = _ground(layer, zone, arrivals)
    water = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "~" and _inside(layer, (x, z))}
    water -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
    lines = {tuple(c) for t in layer.get("triggers", []) for c in t["cells"]}      # shut till their scene has played
    stood, left, groups = set(), {}, collections.defaultdict(list)
    firm = {tuple(layer["cells"]["npc:%d" % n["local_id"]]) for n in place.get("npcs", []) if str(n.get("flag", "0")) in ("0", "None")
            and not str(n.get("graphics", "")).endswith(anchors.THINGS + anchors.OBSTACLES) and "npc:%d" % n["local_id"] in layer.get("cells", {})}
    for p in people:
        key = next((names for names in TOGETHER if p["id"].startswith(names)), None)
        groups[key or p["id"]].append(p)
    before, full = _before(place, layer), taken
    for group in groups.values():
        first = group[0]
        start = tuple((told or {}).get(first["local_id"]) or plan_cell(known, tuple(first["at"])) or min(seen or {(0, 0)}))
        off = [(p["at"][0] - first["at"][0], p["at"][1] - first["at"][1]) for p in group]
        ground = TRUCK_GROUND if first["script"] == PUSHED else []  # what the truck's own picture covers, shut as FireRed's is
        # our own desk is a desk of the zone's own: its parts on the desk, the one who sits at it on the floor beside, as in FireRed
        desk = {tuple(c) for f in zone.get("furniture", []) if "desk" in f["name"] for c in f["cells"]} - {tuple(v) for v in layer.get("cells", {}).values()} - stood
        on = [p["kind"] == DESK for p in group]
        if any(on):
            fits = lambda b: _at_desk([(b[0] + dx, b[1] + dz) for dx, dz in off], on, desk, seen, taken | stood)
        elif first["id"].startswith("MEW_GATE"):      # the dock's gate shuts its way on purpose: no rule of passes places it
            fits = lambda b: all((b[0] + dx, b[1] + dz) in seen - taken - stood for dx, dz in off)
        else:
            # one STRENGTH pushes east (the dock's truck) has free floor behind it, where RED stands to push
            behind = [(-1, 0)] if ground else []
            fits = lambda b: (all((b[0] + dx, b[1] + dz) in seen - taken - stood for dx, dz in behind)
                              and _fits(list({(b[0] + dx, b[1] + dz) for dx, dz in off + ground}), seen, taken, stood, firm, water, lines))
        def nearest():
            everywhere = seen | desk | {(x - dx, z - dz) for x, z in desk for dx, dz in off}
            return next((b for b in sorted(everywhere, key=lambda c: (floored(c), abs(c[0] - start[0]) + abs(c[1] - start[1]), c[1], c[0])) if fits(b)), None)

        def floored(b):
            """How many of our desk's parts this base puts on floor one walks: a part of a piece lies on the piece, not before it."""
            return sum((b[0] + dx, b[1] + dz) in seen for (dx, dz), d in zip(off, on) if d)

        base = None
        if len(group) == 1 and not any(on) and _on_the_sea(place, first["at"]):      # a swimmer of ours stands on made water, as FireRed's do
            used = taken | stood | {tuple(v) for v in layer.get("cells", {}).values()}
            water = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "~" and _inside(layer, (x, z))} - used
            base = min(water, key=lambda c: (abs(c[0] - start[0]) + abs(c[1] - start[1]), c[1], c[0]), default=None)
        if not base:      # out of the trainers' lines where the floor has room for that
            taken = full | before
            base = nearest()
            taken = full
        base = base or nearest()
        if any(on):  # ours runs back from the one who sits at it where that leaves fewer of its cells on floor, or where no two lie side by side
            side, held_by, flat = off, base, floored(base) if base else None
            off = [(0, -sum(on[:n + 1]) if d else 0) for n, d in enumerate(on)]
            base = nearest()
            if held_by and (base is None or floored(base) >= flat):
                off, base = side, held_by
        for p, (dx, dz) in zip(group, off):
            if base is None:
                left[p["local_id"]] = start  # keeps the game's own guess
                continue
            layer.setdefault("cells", {})["npc:%d" % p["local_id"]] = [base[0] + dx, base[1] + dz]
            stood.add((base[0] + dx, base[1] + dz))
        for dx, dz in ground[1:] if base is not None else []:
            layer.setdefault("blocked", []).append({"cell": [base[0] + dx, base[1] + dz], "what": "truck"})
            stood.add((base[0] + dx, base[1] + dz))
    return left


def halves(people, place, laid):
    """A place laid on several zones: each of ours goes to the one whose own events are nearest it in FireRed."""
    known = [known_of(place, layer) for _, layer in laid]
    out = collections.defaultdict(list)
    for p in people:
        lead = next((q for names in TOGETHER if p["id"].startswith(names) for q in people if q["id"].startswith(names)), p)
        far = lambda i: min((abs(fr[0] - lead["at"][0]) + abs(fr[1] - lead["at"][1]) for fr, _ in known[i]), default=1 << 30)
        out[min(range(len(laid)), key=far)].append(p)
    return [(laid[i], mine) for i, mine in sorted(out.items())]


def lay(world, maps, table=TABLE):
    """-> report lines."""
    if not os.path.exists(table):
        return []
    with open(table, encoding="utf-8") as f:
        ours = collections.defaultdict(list)
        for p in json.load(f)["people"]:
            if p.get("built", True):
                ours[p["map"]].append(p)

    def read(folder):
        out = {}
        for name in sorted(os.listdir(folder)):
            if name.endswith(".json"):
                with open(os.path.join(folder, name), encoding="utf-8") as f:
                    out[name] = json.load(f)
        return out

    zones = {z["zone"]: z for z in read(os.path.join(world, "zones")).values()}
    files = read(os.path.join(world, "layers"))
    arrivals = collections.defaultdict(set)
    for z in zones.values():
        for d in z.get("doors", []):
            if d.get("arrive") and d.get("to"):
                arrivals[d["to"]].add(tuple(d["arrive"]))
    by_place = collections.defaultdict(list)
    for name, data in files.items():
        for layer in [data] + data.get("also", []):
            by_place[layer["firered"]].append((name, layer))
    said = alias.read().files      # a floor Let's Go's puzzle works names no script cell to measure from: the rows file gives ours their cell
    report, touched = [], set()
    for place_id, people in sorted(ours.items()):
        if place_id not in maps or place_id not in by_place:
            continue
        for (name, layer), mine in halves(people, maps[place_id], by_place[place_id]):
            told = said.get(layer["zone"], {}).get("puzzle", {}).get("ours", {})
            left = lay_place(mine, maps[place_id], layer, zones[layer["zone"]], arrivals, {int(k): v for k, v in told.items()})
            touched.add(name)
            report += ["own people: %s: %d has no floor to stand on" % (place_id, i) for i in sorted(left)]
    for name in touched:
        with open(os.path.join(world, "layers", name), "w", encoding="utf-8", newline="\n") as f:
            json.dump(files[name], f, separators=(",", ":"))
    return report
