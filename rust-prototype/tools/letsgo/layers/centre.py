"""The Centers' one rule (design 2.0.0, section 3; the owner: "Add PC only"): FireRed's nurse on the people spot behind the
counter straight north of Let's Go's heal spot, and a made storage PC on the first floor cell east of the counter."""


import json
import os


def keeper(place, zone):
    """(the nurse's event, Let's Go's people spot behind the counter straight north of its heal spot) of a Center, else None."""
    heal = next((s for s in zone["spots"] if s["kind"] == "heal"), None)
    nurse = next(("npc:%d" % n["local_id"] for n in place.get("npcs", []) if n.get("graphics") == "OBJ_EVENT_GFX_NURSE"), None)
    if heal is None or nurse is None:
        return None
    x, z = heal["cell"]
    behind = [s for s in zone["spots"] if s["kind"] == "person" and s["cell"][0] == x and s["cell"][1] < z]
    if not behind:
        return None
    return nurse, max(behind, key=lambda s: s["cell"][1])


def lay(place, zone, plan):
    """Moves the nurse in `plan` (whoever had her spot takes hers) and returns the PC {"cell", "from"}; None where there is no such rule to lay."""
    kept = keeper(place, zone)
    if kept is None:
        return None
    nurse, spot = kept
    at = tuple(spot["cell"])
    held = next((k for k, c in plan.cells.items() if c == at and k != nurse), None)
    if held and nurse in plan.cells:
        plan.cells[held] = plan.cells[nurse]
        if nurse in plan.spot_of:
            plan.spot_of[held] = plan.spot_of[nurse]
        else:
            plan.spot_of.pop(held, None)
    plan.cells[nurse], plan.spot_of[nurse] = at, spot["id"]
    pc = beside_desk(zone, spot)
    return {"cell": pc[0], "from": pc[1]} if pc else None


def beside_desk(zone, spot):
    """(the PC's cell, the cell it is used from) east of the counter the nurse of `spot` stands behind; None where that is no floor."""
    x, row = spot["cell"]
    east = x
    while (east + 1, row) not in zone["walked"] and east < x + 8:
        east += 1
    cell, used_from = (east + 1, row - 1), (east + 1, row)
    return (cell, used_from) if cell in zone["walked"] and used_from in zone["walked"] else None


def healer(place, spots, cells, walked):
    """Where Let's Go's healing machine is to be stood for a nurse whose zone has none: on her left (the nurse's script turns her left, to the
    machine), as the west cell of its two; None with no nurse, with a machine in the zone, or where one walks. Its screen is 4.2 cells wide at
    head height, so the two stand one cell off her: nearer, she stood in it (One Island's Center)."""
    nurse = next(("npc:%d" % n["local_id"] for n in place.get("npcs", []) if n.get("graphics") == "OBJ_EVENT_GFX_NURSE"), None)
    if nurse not in cells or any(s.get("model") == "pc_machine.gfbmdl" for s in spots):
        return None
    x, z = cells[nurse]
    return None if any((x - k, z) in walked for k in (1, 2, 3)) else [x - 3, z]


def under(pc, walked, held, faced):
    """The cell east of the PC's, to be shut under its desk (the desk is nearly two cells wide), or None: FireRed shuts it already, something is
    there (`held`), or a walk needs it: everything reached from `from` is still reached, and every thing faced (`faced`) still from some side."""
    x, z = pc["cell"]
    east = (x + 1, z)
    if east not in walked or east in held or east in faced:
        return None

    def around(c):
        return [(c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1)]

    def reached(cells):
        seen, todo = {tuple(pc["from"])}, [tuple(pc["from"])]
        while todo:
            for n in around(todo.pop()):
                if n in cells and n not in seen:
                    seen.add(n)
                    todo.append(n)
        return seen

    before, after = reached(walked), reached(walked - {east})
    if after != before - {east} or any(before & set(around(c)) and not after & set(around(c)) for c in faced):
        return None
    return east


def front(pc, cells, floor, held, things=()):
    """Whoever stands on the one cell the PC is used from (pc["from"]) takes the nearest floor that is nobody's and nothing's and leaves
    everything else reached from there still reached. Moves `cells`; -> the ids moved."""
    at, moved = tuple(pc["from"]), []
    shut = {tuple(c) for c in held} | {tuple(pc["cell"]), at}

    def reached(open_):
        seen, todo = {at}, [at]
        while todo:
            x, z = todo.pop()
            for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if n in open_ and n not in seen:
                    seen.add(n)
                    todo.append(n)
        return seen

    for ident in sorted(k for k in cells if k.startswith("npc:") and k not in things and tuple(cells[k]) == at):
        taken = shut | {tuple(c) for i, c in cells.items() if i != ident and not i.startswith("trigger:")}
        open_ = (floor - taken) | {at}
        before = len(reached(open_))
        for c in sorted(floor - taken, key=lambda c: (abs(c[0] - at[0]) + abs(c[1] - at[1]), c[1], c[0])):
            if c in reached(open_) and len(reached(open_ - {c})) >= before - 1:
                cells[ident] = c
                moved.append(ident)
                break
    return moved


# How a person of a Center moves, by FireRed's movement type; its range is not in what the layers read: two cells, no less than any Center's.
WANDERS = {"WANDER_AROUND": ((1, 0), (-1, 0), (0, 1), (0, -1)), "WANDER_UP_AND_DOWN": ((0, 1), (0, -1)),
           "WANDER_LEFT_AND_RIGHT": ((1, 0), (-1, 0))}
RANGE = 2


def _joined(start, open_):
    seen, todo = set(start), list(start)
    while todo:
        x, z = todo.pop()
        for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
            if n in open_ and n not in seen:
                seen.add(n)
                todo.append(n)
    return seen


def roams(movement, home, floor):
    """The cells one of `movement` (FireRed's name of it) is ever on from `home`."""
    ways = WANDERS.get(str(movement).replace("MOVEMENT_TYPE_", ""))
    seen, todo = {home}, [home] if ways else []
    while todo:
        x, z = todo.pop()
        for dx, dz in ways:
            n = (x + dx, z + dz)
            if n in floor and n not in seen and abs(n[0] - home[0]) <= RANGE and abs(n[1] - home[1]) <= RANGE:
                seen.add(n)
                todo.append(n)
    return seen


def ways_open(cells, floor, used, doors, movement, shown=lambda cell: True):
    """{ident: cell} of those of a Center to be moved so that nobody stands on or wanders onto a cell of `used` (where RED uses the PC, talks
    to the nurse, and passes a door or the stairs) or a cell whose loss parts one of them from the doors, and all of `used` is still reached
    with everyone standing where he does (BUG-5e1a7c9d: a man at TWO ISLAND's one way to the PC). `cells`: {ident: cell}; `movement`:
    {ident: FireRed's movement type} of those who may be moved. Each takes the nearest cell to his own that holds and that play's camera
    shows (`shown`)."""
    cells = {k: tuple(v) for k, v in cells.items()}
    open_ = _joined([c for c in doors if c in floor], floor)
    targets = {c for c in used if c in open_}
    needed = {c for c in open_ - targets - set(doors) if not targets <= _joined([d for d in doors if d in floor], floor - {c})}
    barred = targets | needed | set(doors) | set(used)
    moved = {}

    def parted(taken):
        return not targets - taken <= _joined([d for d in doors if d in floor], floor - taken)

    for ident in sorted(movement, key=lambda k: (len(k), k)):
        here = cells.get(ident)
        if here is None:
            continue
        others = {c for i, c in cells.items() if i != ident and not i.startswith("trigger:") and not i.startswith("sign:") and not i.startswith("warp:")}
        standing = {c for i, c in cells.items() if i in movement and i != ident and len(roams(movement[i], c, floor)) == 1}
        fits = lambda c: not roams(movement[ident], c, floor) & barred and not parted(standing | {c})
        if fits(here):
            continue
        for c in sorted(open_ - others - barred, key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0])):
            if fits(c) and shown(c):
                cells[ident] = moved[ident] = c
                break
    return moved


def ways_world(world, maps, seer=None):
    """ways_open over every written layer of a room with a nurse; `seer`: (layer, zone) -> (cell, ball) -> shown. -> [report line]."""
    folder, out = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            data = json.load(f)
        lines = []
        for layer in [data] + data.get("also", []):
            path = os.path.join(world, "zones", "%s.json" % layer.get("zone"))
            place = maps.get(layer.get("firered")) or {}
            npcs = {"npc:%d" % n["local_id"]: n for n in place.get("npcs", [])}
            cells = {k: tuple(v) for k, v in layer.get("cells", {}).items()}
            nurse = next((k for k, n in npcs.items() if str(n.get("graphics", "")).endswith("_NURSE") and k in cells), None)
            if not nurse or not os.path.exists(path):
                continue
            with open(path, encoding="utf-8") as f:
                zone = json.load(f)
            floor = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."}
            floor -= {tuple(p["cell"]) for k in ("blocked", "doors_made") for p in layer.get(k, [])}
            floor -= {tuple(c) for k in ("stands", "trees") for c in layer.get(k, [])}
            doors = [tuple(c) for d in zone.get("doors", []) for c in d.get("cells", [])]
            doors += [c for k, c in cells.items() if k.startswith("warp:")]
            used = {(cells[nurse][0], cells[nurse][1] + 2)} | set(doors)
            if (layer.get("pc") or {}).get("from"):
                used.add(tuple(layer["pc"]["from"]))
            fixed = set(layer.get("sits", ())) | set(layer.get("things", ())) | set(layer.get("hand", ())) | {nurse}
            movement = {k: n.get("movement") for k, n in npcs.items() if k in cells and k not in fixed and "INVISIBLE" not in str(n.get("movement"))}
            seen = seer(layer, zone) if seer else None
            shown = (lambda c: seen(c, False)) if seen else (lambda c: True)
            for ident, cell in ways_open(cells, floor, used, doors, movement, shown).items():
                layer["cells"][ident] = list(cell)
                layer.get("spots", {}).pop(ident, None)
                lines.append("%s: %s moved out of RED's way to %d,%d" % (name[:-5], ident, *cell))
        if lines:
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
            out += lines
    return out


def front_world(world):
    """front over every written layer with a PC: the passes after the plan move people too. -> [report line]."""
    folder, out = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            text = f.read()
        if '"pc"' not in text:
            continue
        data, lines = json.loads(text), []
        for layer in [data] + data.get("also", []):
            pc, path = layer.get("pc"), os.path.join(world, "zones", "%s.json" % layer.get("zone"))
            if not pc or not pc.get("from") or not os.path.exists(path):
                continue
            with open(path, encoding="utf-8") as f:
                zone = json.load(f)
            floor = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."}
            held = [c for k in ("stands", "trees") for c in layer.get(k, [])] + [p["cell"] for k in ("blocked", "doors_made") for p in layer.get(k, [])]
            cells = {k: tuple(v) for k, v in layer.get("cells", {}).items()}
            for ident in front(pc, cells, floor, held, layer.get("things", ())):
                layer["cells"][ident] = list(cells[ident])
                layer.get("spots", {}).pop(ident, None)
                lines.append("%s: %s moved off the cell the PC is used from" % (name[:-5], ident))
        if lines:
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
            out += lines
    return out
