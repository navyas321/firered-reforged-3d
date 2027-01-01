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
