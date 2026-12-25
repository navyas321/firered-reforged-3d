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


# MB_LADDER, the arrow mats, MB_FALL_WARP, MB_REGULAR_WARP, the escalators and stairs, MB_UNION_ROOM_WARP
WALKED_ONTO = frozenset((0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x6A, 0x6B, 0x6C, 0x6D, 0x6E, 0x6F, 0x71))


def own_doors(room):
    """The cells of the doors Let's Go's room holds as pieces of its own: a door it places, a lift's doors."""
    placed = [s["cell"] for s in room.get("spots", []) if s.get("kind") == "object" and "door" in str(s.get("model", ""))]
    lifts = [c for f in room.get("furniture", []) if f["name"].split("/")[-1].startswith("elevator0") for c in f["cells"]]
    return [tuple(c) for c in placed + lifts]


def marked(place, made, room=None):
    """No door leaf is made where FireRed has stairs, a ladder, a pad or a mat (those are walked onto), nor within a cell of a door
    that `room` (Let's Go's zone) holds of its own."""
    width = len(place["tiles"][0])
    own = own_doors(room or {})
    for door in made:
        x, y = map(int, door["event"].split(":")[1].split(","))
        cx, cy = door["cell"]
        if place["behaviors"][y * width + x] in WALKED_ONTO or any(max(abs(cx - a), abs(cy - b)) <= 1 for a, b in own):
            door["mark"] = False


def unled(place, zone, cells, made, zones_of, arrivals):
    """A way to another place that neither a door of the zone nor a made one serves (its warp lies on a shut cell, a leaf stands there):
    a made door on the walked cell by it, the one before it first. Not where one only lands (`arrivals`: those events). Moves `cells`,
    adds to `made`; -> the doors added."""
    served = {d["to"] for d in made}
    out = []
    for w in place.get("warps", []):
        ident, to = "warp:%d,%d" % tuple(w["at"]), w["map"]
        here, theirs = cells.get(ident), zones_of.get(to, ())
        if to in served or not theirs or here is None or ident in arrivals or any(s["kind"] == "warp" and s.get("to") in theirs for s in zone["spots"]):
            continue
        taken = {tuple(c) for k, c in cells.items() if k != ident}
        near = [c for c in zone["walked"] - taken if max(abs(c[0] - here[0]), abs(c[1] - here[1])) <= 2]
        if not near:
            continue
        cell = min(near, key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1] <= here[1], c[0]))
        cells[ident] = cell
        served.add(to)
        out.append({"cell": cell, "to": to, "event": ident})
    made.extend(out)
    return out


def agree(places, firered):
    """A way's two ends take Let's Go's door together, by FireRed's own warp table: a door that is Let's Go's on one side arrives where Let's
    Go's door arrives, so both ends must give it to the same pair of warps. Where a place's made door leads to a warp on Let's Go's door there,
    while another of its warps to that place holds Let's Go's door here and leads to a made one, the two change cells.
    `places`: [(FireRed id, {event: cell}, made doors)], a place cut in two twice. Rooms change before the open maps. Changes them.
    -> [(FireRed id, event, event)] changed."""
    named = lambda at: "warp:%d,%d" % tuple(at)
    made = {(name, door["event"]) for name, _, doors_made in places for door in doors_made}
    changed = []
    for name, cells, doors_made in sorted(places, key=lambda p: (bool(firered[p[0]].get("connections")), p[0])):
        warps = {named(w["at"]): (w["map"], named(w.get("to") or (0, 0))) for w in firered[name].get("warps", [])}
        for door in doors_made:
            mine = door["event"]
            to, theirs = warps.get(mine, (None, None))
            if (name, mine) not in made or (to, theirs) in made:
                continue
            other = next((b for b, (m, a) in sorted(warps.items()) if m == to and b in cells and (name, b) not in made and (to, a) in made
                          and cells[b] != cells.get(mine)), None)
            if other:
                cells[mine], cells[other] = cells[other], cells[mine]
                door["event"] = other
                made.remove((name, mine))
                made.add((name, other))
                changed.append((name, mine, other, cells))
    return changed

