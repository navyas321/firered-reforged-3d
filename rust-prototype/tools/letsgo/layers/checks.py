"""The plan checks of design 2.0.0, section 4 (test 2), for one FireRed place laid on its zone: what is wrong, one line each, or nothing.
Not checked here: the ends of scripted walks (walks.lay checks them) and a door's two ends across zones (with the zone's form)."""
import anchors
import zone_form

BLOCKS = ("cut_tree", "boulder")
FACES = {"MOVEMENT_TYPE_FACE_UP": (0, -1), "MOVEMENT_TYPE_FACE_DOWN": (0, 1), "MOVEMENT_TYPE_FACE_LEFT": (-1, 0), "MOVEMENT_TYPE_FACE_RIGHT": (1, 0)}


def _lines(found):
    """What can shut a way: each cut tree and boulder alone, and trigger cells side by side that run on the same thing as one line."""
    lines = [[e] for e in found if e["kind"] in BLOCKS]
    triggers = []
    for e in (e for e in found if e["kind"] == "trigger"):
        near = [t for t in triggers if any(abs(o["at"][0] - e["at"][0]) + abs(o["at"][1] - e["at"][1]) == 1 and o.get("on") == e.get("on") for o in t)]
        triggers = [t for t in triggers if t not in near] + [[e] + [o for t in near for o in t]]
    return lines + triggers


SIDES = {"up": "north", "down": "south", "left": "west", "right": "east"}


def edge(walked, side, width, height):
    """The walked cells on one side's border."""
    axis, at = {"west": (0, 0), "east": (0, width - 1), "north": (1, 0), "south": (1, height - 1)}[side]
    return {c for c in walked if c[axis] == at}


def joins(place, zone, fr_walked, walked, fr_entrance, fr_ledges=None):
    """The ways to the next maps that are on both: {"the east join": (FireRed's border cells, the zone's)}."""
    if not zone.get("joins") or not place.get("connections"):
        return {}
    theirs = {j["side"] for j in zone["joins"]}
    size = max(c[0] for c in fr_walked) + 1, max(c[1] for c in fr_walked) + 1
    if place.get("tiles"):
        size = len(place["tiles"][0]), len(place["tiles"])
    out = {}
    for side in {SIDES.get(c.get("direction")) for c in place["connections"]} & theirs:
        far = anchors.distances(fr_walked, fr_entrance, fr_ledges)
        here = frozenset(c for c in edge(fr_walked, side, *size) if c in far)
        there = frozenset(edge(walked, side, zone["width"], zone["height"]))
        if here and there:
            out["the %s join" % side] = (here, there)
    return out


def mute(place):
    """The actors nobody talks to and who see nobody: they come on in scenes, and need no way to them."""
    return {"npc:%d" % n["local_id"] for n in place.get("npcs", []) if n.get("script") == "0x0" and not int(n.get("trainer_sight") or 0)}


def felled(place, line):
    """A road block's scene is a way's only while the way round it is shut: FireRed's cut trees then stand (Viridian's north road)."""
    scripts = {tuple(c["at"]): c.get("script") or "" for c in place.get("coords", [])}
    if not any("RoadBlocked" in scripts.get(tuple(e["at"]), "") for e in line):
        return set()
    return {tuple(n["at"]) for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith("_CUT_TREE")}


def _road(place, line):
    """The man of a road block is put down by a script (world.json has him elsewhere): the block is the whole straight run of
    walked cells through its trigger, the shortest one whose shutting parts the place."""
    if len(line) != 1 or not any("RoadBlocked" in (c.get("script") or "") for c in place.get("coords", []) if tuple(c["at"]) == tuple(line[0]["at"])):
        return set()
    walked = zone_form.fr_grid(place)[0] - felled(place, line)
    cell = tuple(line[0]["at"])

    def parts(shut):
        left = walked - shut
        return bool(left) and len(anchors.distances(left, min(left), {})) < len(left)

    runs = []
    for dx, dy in ((1, 0), (0, 1)):
        run = {cell}
        for way in (1, -1):
            x, y = cell
            while (x + dx * way, y + dy * way) in walked:
                x, y = x + dx * way, y + dy * way
                run.add((x, y))
        runs.append(run)
    return next((r for r in sorted(runs, key=len) if not parts({cell}) and parts(r)), set())


def closers(place, line):
    """FireRed's cells a trigger line closes: its own, and those of the people standing at it (Pewter's guide in the way's fourth cell)."""
    own = {e["at"] for e in line}
    by = {tuple(n["at"]) for n in place.get("npcs", []) if any(abs(n["at"][0] - x) + abs(n["at"][1] - y) == 1 for x, y in own)}
    return own | (by | _road(place, line) if line[0]["kind"] == "trigger" else set())


def near(place, plan, ways_on, fr_walked, fr_shut, fr_entrance, entrance, fr_ledges):
    """The zone's cells one comes in by on the near side of a line: the joins FireRed still walks to from its entrance (where one
    comes into a town from), or with none of them the entrance and the doors it walks to (Let's Go may set a house on the line's other side)."""
    far = anchors.distances(fr_walked - fr_shut, fr_entrance, fr_ledges)
    edges = [c for theirs, ours in ways_on.values() if theirs & set(far) for c in ours]
    if edges:
        return sorted(edges)
    doors = [plan.cells[i] for i, at in (("warp:%d,%d" % tuple(w["at"]), tuple(w["at"])) for w in place.get("warps", [])) if i in plan.cells and anchors._met(far, at) < anchors.FAR]
    return [entrance] + doors


def _covers(event, zone, plan):
    """The zone's cells an event fills: its cell, or the whole of its step box."""
    box = next((s.get("cells") for s in zone["spots"] if s["id"] == plan.spot_of.get(event["id"])), None)
    return set(box or [plan.cells[event["id"]]])


def _reaches(walked, ledges, shut, start, cell, pads=()):
    """`pads`: (cells, arrive) of a zone's doors to itself (warp pads): stood on, one is put down and walks on."""
    far, left = anchors.distances(walked - shut, start, ledges), list(pads)
    for _ in range(len(left)):
        for pad in [p for p in left if any(c in far for c in p[0])]:
            left.remove(pad)
            far = {**anchors.distances(walked - shut, pad[1], ledges), **far}
    return anchors._met(far, cell) < anchors.FAR


def _across(walked, ledges, start, cell):
    """Met over a counter: walked two straight cells away, the cell between not walked."""
    far = anchors.distances(walked, start, ledges)
    return any((cell[0] + dx, cell[1] + dy) not in walked and (cell[0] + 2 * dx, cell[1] + 2 * dy) in far for dx, dy in anchors.STEPS)


def _ways_in(zone):
    """The zone's cells one comes in by: every door of it, and the border cells of every side it is joined on."""
    doors = [c for s in zone["spots"] if s["kind"] == "warp" for c in s.get("cells") or [s["cell"]]]
    edges = []
    for side in {j["side"] for j in zone.get("joins", ())}:
        axis, at = {"west": (0, 0), "east": (0, zone["width"] - 1), "north": (1, 0), "south": (1, zone["height"] - 1)}[side]
        edges += [c for c in zone["walked"] | zone.get("water", set()) if c[axis] == at]
    return doors + edges


SIDE_OF = {(0, -1): "north", (0, 1): "south", (-1, 0): "west", (1, 0): "east"}


def _run(walked, cell, side, sight):
    """The walked cells one looks along from `cell`, up to his sight."""
    out = []
    for i in range(1, sight + 1):
        c = (cell[0] + side[0] * i, cell[1] + side[1] * i)
        if c not in walked:
            break
        out.append(c)
    return out


def reach(place, zone, cells, spot_of, turned, fr_walked):
    """{event: cells} of each trainer whose sight FireRed stops at a wall and the zone's way is one cell wider before him (Nugget Bridge's four
    cells for three): he looks to the far rail, so nobody walks by unseen."""
    out, walked = {}, zone["walked"] - zone.get("water", set())      # the rail: water is past it
    sides = {side: way for way, side in SIDE_OF.items()}
    for n in place.get("npcs", []):
        ident, own = "npc:%d" % n["local_id"], FACES.get(n.get("movement"))
        sight = int(n.get("trainer_sight") or 0)
        if sight <= 0 or ident not in cells or not own:
            continue
        spot = next((s for s in zone["spots"] if s["id"] == spot_of.get(ident)), {})
        face = sides[turned[ident]] if ident in turned else tuple(spot.get("facing") or own)
        theirs = len(_run(fr_walked, tuple(n["at"]), own, sight))
        if not theirs or (n["at"][0] + own[0] * (theirs + 1), n["at"][1] + own[1] * (theirs + 1)) in fr_walked:
            continue
        if len(_run(walked, tuple(cells[ident]), face, theirs + 2)) == theirs + 1 and theirs + 1 > sight:
            out[ident] = theirs + 1
    return out


def watched(place, cells):
    """The zone's cells the standing trainers of `place` see as far as FireRed's own trainers do, from where they stand on the zone: no
    gate of ours is laid in them (FireRed has no door or barrier there, and one would stand between a trainer and the player)."""
    out, rows = set(), place.get("tiles") or []
    if not rows or not place.get("cells"):
        return out
    width = len(rows[0])
    free = {(x, y) for y in range(len(rows)) for x in range(width) if not (place["cells"][y * width + x] >> 10) & 3}
    for n in place.get("npcs", []):
        ident, own = "npc:%d" % n["local_id"], FACES.get(n.get("movement"))
        sight_ = int(n.get("trainer_sight") or 0)
        if sight_ > 0 and own and ident in cells:
            (x, y), far = cells[ident], len(_run(free, tuple(n["at"]), own, sight_))
            out.update((x + own[0] * i, y + own[1] * i) for i in range(1, far + 1))
    return out


def _crossed(zone, walked):
    """The cells a shortest way from one of the zone's doors to the others goes over: where a player must pass."""
    doors = [tuple(s["cell"]) for s in zone["spots"] if s.get("kind") == "warp" and tuple(s["cell"]) in walked]
    out = set()
    if not doors:
        return out
    far = anchors.distances(walked, doors[0], zone.get("ledges"))
    for at in doors[1:]:
        while far.get(at):
            out.add(at)
            at = next((n for n in ((at[0] + dx, at[1] + dy) for dx, dy in anchors.STEPS) if far.get(n) == far[at] - 1), None)
    return out


def faces(place, zone, plan, fr_walked):
    """The trainers who must be turned: {event: side}. Let's Go's facing, or FireRed's, is kept where it looks along as many walked cells
    as FireRed's trainer does; else he is turned to the walked run a player must cross."""
    out, walked = {}, zone["walked"] - zone.get("water", set()) - set(plan.trees)      # the rail: water is past it; nor over a laid tree
    crossed = None
    for n in place.get("npcs", []):
        ident, own = "npc:%d" % n["local_id"], FACES.get(n.get("movement"))
        sight = int(n.get("trainer_sight") or 0)
        if sight <= 0 or ident not in plan.cells or not own:
            continue
        spot = next((s for s in zone["spots"] if s["id"] == plan.spot_of.get(ident)), {})
        face, cell = tuple(spot.get("facing") or own), plan.cells[ident]
        want = max(1, len(_run(fr_walked, tuple(n["at"]), own, sight)))
        if len(_run(walked, cell, face, sight)) >= want:
            continue
        if len(_run(walked, cell, own, sight)) >= want:
            out[ident] = SIDE_OF[own]
            continue
        crossed = _crossed(zone, walked) if crossed is None else crossed
        runs = {side: _run(walked, cell, side, sight) for side in SIDE_OF}
        best = max((s for s in runs if runs[s]), key=lambda s: (bool(crossed & set(runs[s])), min(len(runs[s]), want), s == own, len(runs[s])), default=None)
        if best and best != face:
            out[ident] = SIDE_OF[best]
    return out


def sight(place, zone, plan, turned, fr_walked, shut):
    """The cells of `shut` that are walked so that each trainer who looks one way sees as far as FireRed's trainer does: -> [cell]."""
    out, walked = [], zone["walked"] | zone.get("water", set())
    sides = {side: way for way, side in SIDE_OF.items()}
    for n in place.get("npcs", []):
        ident, own = "npc:%d" % n["local_id"], FACES.get(n.get("movement"))
        reach = int(n.get("trainer_sight") or 0)
        if reach <= 0 or ident not in plan.cells or not own:
            continue
        spot = next((s for s in zone["spots"] if s["id"] == plan.spot_of.get(ident)), {})
        face = sides[turned[ident]] if ident in turned else tuple(spot.get("facing") or own)
        (x, y), want = plan.cells[ident], len(_run(fr_walked, tuple(n["at"]), own, reach))
        row = []
        for k in range(1, want + 1):
            cell = (x + face[0] * k, y + face[1] * k)
            if cell not in walked:
                if cell not in shut:
                    break
                row.append(cell)
        out += [c for c in row if c not in out]
    return out


def stranded(zone, walked):
    """A one-way drop whose landing opens onto no way out of the zone: FireRed's ledges are laid in none of Let's Go's (D-1580), so a way
    that leaned on one to come back has to be Let's Go's own."""
    ledges, out, faults = zone.get("ledges") or {}, {tuple(c) for c in _ways_in(zone)}, []
    for cell, (dx, dy) in sorted(ledges.items()):
        landing = (cell[0] + dx, cell[1] + dy)
        if out and (cell[0] - dx, cell[1] - dy) in walked and landing in walked and not out & set(anchors.distances(walked, landing, ledges)):
            faults.append("the drop at %s leads to no way out" % (cell,))
    return faults


def check(place, zone, plan, fr_walked, fr_entrance, zone_entrance, fr_ledges=None, triggers=(), beyond=()):
    """`beyond`: the zone's cells walked to from the entrance through the dungeon's other floors (floors.py)."""
    found = anchors.events(place)
    walked, there, here = zone["walked"] | zone.get("water", set()), tuple(zone_entrance), tuple(fr_entrance)  # water is SURF's way (FireRed's own walked cells hold it)
    ledges = zone.get("ledges")
    pads = [(s["cells"], tuple(s["arrive"])) for s in zone["spots"] if s["kind"] == "warp" and s.get("to") == zone["id"]]
    silent = mute(place)
    faults = ["%s has no cell" % ident for ident in plan.unplaced]
    placed = [e for e in found if e["id"] in plan.cells]
    stood = [e for e in placed if e["id"].startswith("npc:")]
    faults += ["%s and %s stand on one cell %s" % (a["id"], b["id"], plan.cells[a["id"]])
               for i, a in enumerate(stood) for b in stood[i + 1:] if plan.cells[a["id"]] == plan.cells[b["id"]] and a["at"] != b["at"]]
    far = dict.fromkeys(beyond, 0)
    for start in _ways_in(zone):  # one comes into a place by any of its ways, not by the first alone (a ledge lets one only down)
        if start not in far:
            far.update(anchors.distances(walked, start, ledges))
    reached = [e for e in placed if _reaches(walked, ledges, set(), there, plan.cells[e["id"]], pads) or anchors._met(far, plan.cells[e["id"]]) < anchors.FAR]
    # FireRed's own other ways in: a part of a floor walked to only by its own ladder is reached from there.
    ways = [(e["at"], plan.cells[e["id"]]) for e in placed if e["kind"] == "warp"]
    for e in (e for e in placed if e not in reached and not e.get("arrival") and e["id"] not in silent):  # where one only lands is not walked to, nor one nobody talks to
        if not _reaches(fr_walked, fr_ledges, set(), here, e["at"]) and any(
                _reaches(fr_walked, fr_ledges, set(), at, e["at"]) and _reaches(walked, ledges, set(), cell, plan.cells[e["id"]]) for at, cell in ways):
            continue
        counter = not _reaches(fr_walked, fr_ledges, set(), here, e["at"]) and _across(fr_walked, fr_ledges, here, e["at"])
        if not (counter and _across(walked, ledges, there, plan.cells[e["id"]])):
            faults.append("%s at %s cannot be reached from the entrance" % (e["id"], plan.cells[e["id"]]))
    for line in _lines(found):
        if line[0]["kind"] == "cut_tree" or not all(e["id"] in plan.cells for e in line):
            continue  # a tree's way is judged after the walls are built (close.walked_round)
        fr_shut = closers(place, line)
        laid = next((t["cells"] for t in triggers if line[0]["id"] in t["events"]), None)
        shut = set(laid) if laid else set().union(*(_covers(e, zone, plan) for e in line))
        by = [plan.cells.get("npc:%d" % n["local_id"]) for n in place.get("npcs", []) if tuple(n["at"]) in fr_shut]
        shut |= {c for c in by if c and any(abs(c[0] - x) + abs(c[1] - y) == 1 for x, y in shut)}  # he stands at the zone's line too

        ways_on = joins(place, zone, fr_walked, walked, here, fr_ledges) if line[0]["kind"] == "trigger" else {}
        starts = [there] if line[0]["kind"] != "trigger" else near(place, plan, ways_on, fr_walked, fr_shut, here, there, fr_ledges)
        for other in reached:
            if other["kind"] in BLOCKS + ("trigger",) or other["at"] in fr_shut or other["id"] in silent:
                continue
            if _reaches(fr_walked, fr_ledges, set(), here, other["at"]) and not _reaches(fr_walked, fr_ledges, fr_shut, here, other["at"]):
                if any(_reaches(walked, ledges, shut, s, plan.cells[other["id"]]) for s in starts if s not in shut):
                    faults.append("%s does not shut the way to %s" % (min(e["id"] for e in line), other["id"]))
        for name, (theirs, ours) in sorted(ways_on.items()):
            if not any(_reaches(fr_walked, fr_ledges, fr_shut, here, c) for c in theirs - fr_shut):
                if any(set(anchors.distances(walked - shut, s, ledges)) & (ours - shut) for s in starts if s not in shut):
                    faults.append("%s does not shut the way to %s" % (min(e["id"] for e in line), name))
    if "terrains" in place:  # a way on water is surfed to (D-1543): one FireRed walks to lying there is a fault of the reading
        width, water = len(place["tiles"][0]), zone.get("water", set())
        faults += ["%s is walked to in FireRed and its way here is on water" % e["id"] for e in placed
                   if e["kind"] == "warp" and tuple(plan.cells[e["id"]]) in water and not place["terrains"][e["at"][1] * width + e["at"][0]] & 2]
    turned = faces(place, zone, plan, fr_walked)
    for n in place.get("npcs", []):
        ident, own = "npc:%d" % n["local_id"], FACES.get(n.get("movement"))
        if int(n.get("trainer_sight") or 0) > 0 and own and ident in plan.cells:
            spot = next((s for s in zone["spots"] if s["id"] == plan.spot_of.get(ident)), {})
            side = next((v for v, name in SIDE_OF.items() if name == turned.get(ident)), None)
            if not _run(walked, plan.cells[ident], side or tuple(spot.get("facing") or own), 1):
                faults.append("%s sees no walked cell" % ident)
    return faults
