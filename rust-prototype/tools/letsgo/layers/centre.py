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
