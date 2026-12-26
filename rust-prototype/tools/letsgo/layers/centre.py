"""The Centers' one rule (design 2.0.0, section 3; the owner: "Add PC only"): FireRed's nurse on the people spot behind the
counter straight north of Let's Go's heal spot, and a made storage PC on the first floor cell east of the counter."""


def lay(place, zone, plan):
    """Moves the nurse in `plan` (whoever had her spot takes hers) and returns the PC {"cell", "from"}; None where there is no such rule to lay."""
    heal = next((s for s in zone["spots"] if s["kind"] == "heal"), None)
    nurse = next(("npc:%d" % n["local_id"] for n in place.get("npcs", []) if n.get("graphics") == "OBJ_EVENT_GFX_NURSE"), None)
    if heal is None or nurse is None:
        return None
    x, z = heal["cell"]
    behind = [s for s in zone["spots"] if s["kind"] == "person" and s["cell"][0] == x and s["cell"][1] < z]
    if not behind:
        return None
    spot = max(behind, key=lambda s: s["cell"][1])
    at = tuple(spot["cell"])
    held = next((k for k, c in plan.cells.items() if c == at and k != nurse), None)
    if held and nurse in plan.cells:
        plan.cells[held] = plan.cells[nurse]
        if nurse in plan.spot_of:
            plan.spot_of[held] = plan.spot_of[nurse]
        else:
            plan.spot_of.pop(held, None)
    plan.cells[nurse], plan.spot_of[nurse] = at, spot["id"]
    east, row = x, at[1]
    while (east + 1, row) not in zone["walked"] and east < x + 8:
        east += 1
    cell = (east + 1, row - 1)
    return {"cell": cell, "from": (cell[0], row)} if cell in zone["walked"] and (cell[0], row) in zone["walked"] else None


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
