"""FireRed's ways with no Let's Go door (after the anchors and the joins): each by its kind, none by hand.
1. Another door to the same place stands within 4 cells: Let's Go's one door serves both.
2. Let's Go has the way from the other side only (the League's rooms, the ship): a made door where that door puts one down.
3. Any other (a lift, a room Let's Go lacks, a gate's far side): a made door in a wall, as far from the nearest anchored thing
   as FireRed's door was from it."""

NEAR = 4


def lay(place, zone, plan, arrivals, ats, side=None):
    """`arrivals`: warp event -> cells of this zone where a door of the other side's puts one down; `ats`: anchored event ->
    FireRed's cell; `side`: anchors.sides of the place. Returns the made doors [{"cell", "to", "event"}] and takes their warps off `plan.unplaced`."""
    warps = {"warp:%d,%d" % tuple(w["at"]): (tuple(w["at"]), w["map"]) for w in place.get("warps", [])}
    ats = dict(ats, **{k: at for k, (at, _) in warps.items()})
    walked = zone["walked"]
    wall = sorted(c for c in walked if (c[0], c[1] - 1) not in walked)  # a door in a north wall
    made = []
    for ident in [i for i in plan.unplaced if i in warps]:
        at, to = warps[ident]
        near = next((k for k, (a, t) in warps.items() if t == to and k in plan.cells and max(abs(a[0] - at[0]), abs(a[1] - at[1])) <= NEAR), None)
        if near:
            plan.cells[ident] = plan.cells[near]
        else:
            taken = set(plan.cells.values())
            cell = next((c for c in arrivals.get(ident, ()) if c not in taken), None)
            if cell is None:
                by = min((k for k in plan.cells if k in ats), key=lambda k: (abs(ats[k][0] - at[0]) + abs(ats[k][1] - at[1]), k), default=None)
                want = (plan.cells[by][0] + at[0] - ats[by][0], plan.cells[by][1] + at[1] - ats[by][1]) if by else at
                there = side(at) if side else set()
                cell = min((c for c in ([c for c in wall if c in there] or wall) if c not in taken), key=lambda c: (abs(c[0] - want[0]) + abs(c[1] - want[1]), c[1], c[0]), default=None)
            if cell is None:
                continue
            plan.cells[ident] = cell
            made.append({"cell": cell, "to": to, "event": ident})
        plan.unplaced.remove(ident)
    return made
