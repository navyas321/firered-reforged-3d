"""A floor FireRed parts into rooms joined only by warps is parted so on the made one: each thing lies in the room its own way leads to
(Silph 11F: GIOVANNI stood in the room the stairs reach, the pad's room empty, and 7F's rival was passed by)."""
import anchors
import close

STEPS = anchors.STEPS
NEAR = ((0, 0),) + tuple(STEPS)
OUTDOORS = ("MAP_TYPE_TOWN", "MAP_TYPE_CITY", "MAP_TYPE_ROUTE", "MAP_TYPE_OCEAN_ROUTE")


def parts(floor):
    """-> [set]: the pieces of `floor` walked side by side."""
    left, out = set(floor), []
    while left:
        out.append(set(anchors.distances(left, min(left))))
        left -= out[-1]
    return out


def of(cell, pieces):
    """The pieces `cell` lies in or beside: their numbers."""
    return {n for n, p in enumerate(pieces) for dx, dy in NEAR if (cell[0] + dx, cell[1] + dy) in p}


def their_floor(place):
    width = len(place["tiles"][0])
    return {(x, y) for y in range(len(place["tiles"])) for x in range(width) if not (place["cells"][y * width + x] >> 10) & 3}


def paired(place, cells, walked):
    """-> (FireRed's rooms, the made floor's pieces, {room: piece}) of each room whose warps all lie in one made piece."""
    theirs, ours = parts(their_floor(place)), parts(walked)
    got = {}
    for w in place.get("warps", []):
        ident = "warp:%d,%d" % tuple(w["at"])
        room, piece = of(tuple(w["at"]), theirs), of(tuple(cells[ident]), ours) if ident in cells else set()
        if len(room) == 1 and len(piece) == 1:
            got.setdefault(min(room), set()).update(piece)
    return theirs, ours, {r: min(p) for r, p in got.items() if len(p) == 1}


def run_together(place, cells, walked):
    """FireRed's rooms that are one piece of the made floor: -> [[FireRed warp, ...] of each room of the piece]."""
    theirs, _, pair = paired(place, cells, walked)
    by = {}
    for room, piece in pair.items():
        by.setdefault(piece, []).append(sorted(tuple(w["at"]) for w in place["warps"] if room in of(tuple(w["at"]), theirs)))
    return [sorted(rooms) for rooms in by.values() if len(rooms) > 1]


def own(place, cells, walked, triggers=(), held=()):
    """One who lies in another room's piece goes to his own room's, as far from its way as FireRed has him, on the nearest free walked cell
    that shuts nothing off. Moves `cells` and the lines of `triggers`; -> the events moved. Out of doors nobody is parted by warps."""
    if place.get("map_type") in OUTDOORS:
        return []
    theirs, ours, pair = paired(place, cells, walked)
    wrong = {piece: room for room, piece in pair.items()}
    out = []
    warps = [(tuple(w["at"]), "warp:%d,%d" % tuple(w["at"])) for w in place.get("warps", [])]
    for e in sorted(anchors.events(place), key=lambda e: e["id"]):
        ident, at = e["id"], tuple(e["at"])
        if e["kind"] == "warp" or ident not in cells:
            continue
        room, piece = of(at, theirs), of(tuple(cells[ident]), ours)
        if len(room) != 1 or min(room) not in pair:
            continue
        room = min(room)
        if pair[room] in piece or not any(wrong.get(p, room) != room for p in piece):
            continue
        way = min((w for w in warps if w[1] in cells and room in of(w[0], theirs)), key=lambda w: abs(w[0][0] - at[0]) + abs(w[0][1] - at[1]))
        want = tuple(cells[way[1]][k] + at[k] - way[0][k] for k in (0, 1))
        floor = ours[pair[room]]
        taken = {tuple(c) for i, c in cells.items() if i != ident} | {tuple(c) for c in held}
        lines = [t for t in triggers if ident in t["events"]]
        for cell in sorted(floor - taken, key=lambda c: (abs(c[0] - want[0]) + abs(c[1] - want[1]), c[1], c[0])):
            if ident.startswith("trigger") or len(parts(floor - {cell})) <= 1:
                break
        else:
            continue
        cells[ident] = cell
        out.append(ident)
        for line in lines:
            mine = [tuple(cells[i]) for i in line["events"] if i in cells and pair[room] in of(tuple(cells[i]), ours)]
            line["cells"] = [list(c) for c in sorted(set(mine))]
    return out


APART = 4      # a thing lies so many cells nearer its own room's doors than any other's: two rooms' things are never side by side


def keep_apart(place, cells, walked, held=()):
    """Where FireRed's rooms are one piece of the made floor, each person and hidden thing lies in his own room's stretch of it: nearer, walked,
    to his own doors than to another room's by `APART`, so that a wall can go between. Moves `cells`; -> the events moved."""
    if place.get("map_type") in OUTDOORS or not run_together(place, cells, walked):
        return []
    theirs, floor = parts(their_floor(place)), set(walked)
    far = {}      # FireRed's room -> {made cell: walk from its nearest made door}
    for w in place.get("warps", []):
        ident, room = "warp:%d,%d" % tuple(w["at"]), of(tuple(w["at"]), theirs)
        if len(room) != 1 or ident not in cells:
            continue
        door = tuple(cells[ident])
        start = door if door in floor else next(((door[0] + dx, door[1] + dy) for dx, dy in STEPS if (door[0] + dx, door[1] + dy) in floor), None)
        if start:
            best = far.setdefault(min(room), {})
            for c, d in anchors.distances(floor, start).items():
                best[c] = min(d, best.get(c, d))
    if len(far) < 2:
        return []

    def mine(room, c):
        return c in far[room] and all(far[room][c] + APART <= far[o].get(c, len(floor)) for o in far if o != room)

    out = []
    for e in sorted(anchors.events(place), key=lambda e: e["id"]):
        ident, room = e["id"], of(tuple(e["at"]), theirs)
        if e["kind"] in ("warp", "trigger", "sign") or ident not in cells or len(room) != 1 or min(room) not in far:
            continue
        room, here = min(room), tuple(cells[ident])
        if here not in floor or mine(room, here):
            continue
        taken = {tuple(c) for i, c in cells.items() if i != ident} | {tuple(c) for c in held}
        for cell in sorted((c for c in far[room] if c not in taken and mine(room, c)), key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0])):
            if len(parts(floor - {cell})) <= len(parts(floor)):
                cells[ident] = cell
                out.append(ident)
                break
    return out


GAP = 4  # the most cells a wall across a gap takes: more is no gap, and no cells are scattered to make one


def joined(floor, cut, marks):
    """Which of `marks` (cells of things, ways and gates) are walked between with `cut` walled: {(one, another)}."""
    pieces = parts(floor - cut)
    touched = [(m, of(m, pieces)) for m in sorted(marks)]
    return {(a, b) for a, x in touched for b, y in touched if a <= b and x & y}


def straight(floor, sources, sinks, free, got, marks=()):
    """A straight run of `free` cells, as few as `got`, that parts `sources` from `sinks` as `got` does: the nearest to it. `got` where
    there is none: a wall of blocks set cornerwise stands like a flight of steps. It leaves every two of `marks` joined or parted as `got`
    does: a third room's way must not be shut with it (Pokemon Mansion 2F: the way to B1F)."""
    sources, sinks = sources & floor, sinks & floor
    lines, as_got = [], joined(floor, got, marks)
    for x, y in free:
        for dx, dy in ((1, 0), (0, 1)):
            run = {(x + k * dx, y + k * dy) for k in range(len(got))}
            if run <= free and not run & (sources | sinks) and not any(p & sources and p & sinks for p in parts(floor - run)) \
                    and joined(floor, run, marks) == as_got:
                lines.append((sum(min(abs(a - c) + abs(b - d) for c, d in got) for a, b in run), sorted(run)))
    return set(min(lines)[1]) if lines else got


def walls(place, cells, walked, held=(), gap=GAP):
    """Where two rooms FireRed parts are one piece of the made floor and a gap of at most `gap` cells joins them: the cells of the wall
    across it. Everything of each room stays walked to from its own way, and no thing or way is walled over. -> {cell}."""
    if place.get("map_type") in OUTDOORS:
        return set()
    theirs, _, _ = paired(place, cells, walked)
    taken = {tuple(c) for c in cells.values()} | {tuple(c) for c in held}
    found = {e["id"]: (tuple(e["at"]), tuple(cells[e["id"]])) for e in anchors.events(place) if e["id"] in cells}
    by = {}
    for ident, (at, made) in found.items():
        room = of(at, theirs)
        if len(room) == 1:
            by.setdefault(min(room), []).append(made)
    floor, out = set(walked), set()
    beside = lambda some: {(x + dx, y + dy) for x, y in some for dx, dy in NEAR} & floor
    for group in run_together(place, cells, walked):
        asked = [min(of(ws[0], theirs)) for ws in group]
        for i, room in enumerate(asked[:-1]):
            sources = beside(by.get(room, []))
            sinks = beside([c for other in asked[i + 1:] for c in by.get(other, [])])
            if not sources or not sinks or sources & sinks:
                continue
            got = close.cut(floor, sources, sinks, floor - taken)
            if not got or len(got) > gap:
                continue
            got = straight(floor, sources, sinks, floor - taken, got, taken)
            left = floor - got
            # everything of each room stays on the piece its own way opens onto
            whole = True
            for r in asked:
                ways = [m for i2, (at, m) in found.items() if i2.startswith("warp:") and of(at, theirs) == {r}]
                reach = [p for p in parts(left) if any((w[0] + dx, w[1] + dy) in p for w in ways for dx, dy in NEAR)]
                opened = set().union(set(), *reach)
                for c in by.get(r, []):
                    near = {(c[0] + dx, c[1] + dy) for dx, dy in NEAR}
                    whole &= bool(near & opened) or not near & floor
            if whole:
                floor, out = left, out | got
    return out


def ground(zone, layer):
    """The layout's floor as walls are reckoned on it: walked and water, what the layer cuts, less what it has shut."""
    out = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c in ".~"}
    out |= {tuple(c) for key in ("open", "land") for c in layer.get(key, [])}
    return out - {tuple(b["cell"]) for b in layer.get("blocked", [])}


def shut_ways(place, zone, layer, opened=()):
    """-> [(warp, warp)]: two ways of one FireRed room walked between without the made walls and parted by them. A wall parts rooms
    FireRed parts and never closes a way of his."""
    walls_ = {tuple(b["cell"]) for b in layer.get("blocked", []) if b.get("what") == "wall"}
    if not walls_:
        return []
    floor = ground(zone, dict(layer, blocked=[b for b in layer["blocked"] if b.get("what") != "wall"]))
    theirs = parts(their_floor(place) | {tuple(c) for c in opened})      # `opened`: what FireRed's scripts open (gates, switches)
    ways = {}
    for w in place.get("warps", []):
        ident, room = "warp:%d,%d" % tuple(w["at"]), of(tuple(w["at"]), theirs)
        if len(room) == 1 and ident in layer["cells"]:
            ways[tuple(layer["cells"][ident])] = (ident, min(room))
    open_, shut = joined(floor, set(), ways), joined(floor, walls_, ways)
    return sorted((ways[a][0], ways[b][0]) for a, b in open_ - shut if a != b and ways[a][1] == ways[b][1])


def part(maps, zones, layers):
    """Indoors on Let's Go's own floor, a gap between two rooms FireRed parts is walled (`blocked`, "wall": the maker stands a wall block),
    with the start's shut gates as walls; then whoever lies in the other room's piece goes to his own."""
    for layer in layers:
        place, zone = maps[layer["firered"]], zones[layer["zone"]]
        if not zone.get("source") or place.get("map_type") in OUTDOORS:
            continue
        floor = ground(zone, layer)
        gates = layer.get("gates", [])
        gated = {tuple(c) for g in gates for c in g["cells"]}
        start = floor - {tuple(c) for g in gates if g.get("shut") for c in g["cells"]}
        cells = {i: tuple(c) for i, c in layer["cells"].items()}
        got = walls(place, cells, start, gated)
        if not got:
            continue
        layer.setdefault("blocked", []).extend({"cell": list(c), "what": "wall"} for c in sorted(got))
        for ident in own(place, cells, start - got, layer.get("triggers", []), gated):
            layer["cells"][ident] = list(cells[ident])


SHUTTERS = ("CUT_TREE", "ROCK_SMASH_ROCK", "SNORLAX")  # a thing that shuts a way until the player earns its way through
SHUTS = {"SNORLAX": 2}


def walked_round(place, cells, floor, kind, trees=()):
    """What FireRed parts while things of `kind` stand and joins without them is one floor on the made map with those things standing.
    -> [(one side's event, the other side's)], one per pair of FireRed's sides. Water is no floor: SURF is not held."""
    things = [n for n in place.get("npcs", []) if n.get("graphics", "").endswith(kind)]
    if not things:
        return []
    width = len(place["tiles"][0])
    wet = {(i % width, i // width) for i, t in enumerate(place.get("terrains", [])) if t & 2}
    dry = their_floor(place) - wet
    shut = dry - {tuple(n["at"]) for n in things}
    loose, held = parts(dry), parts(shut)
    made = floor - {tuple(cells["npc:%d" % n["local_id"]]) for n in things if "npc:%d" % n["local_id"] in cells} - {tuple(c) for c in trees}
    pieces = parts(made)
    seen = {}
    for e in anchors.events(place):
        ident = e["id"]
        if ident not in cells or not ident.startswith(("warp:", "npc:")) or any(ident == "npc:%d" % n["local_id"] for n in things):
            continue
        a, b, c = of(tuple(e["at"]), held), of(tuple(e["at"]), loose), of(tuple(cells[ident]), pieces)
        if len(a) == len(b) == len(c) == 1:
            seen[ident] = (min(a), min(b), min(c))
    out = {}
    for one, (a, b, c) in sorted(seen.items()):
        for two, (x, y, z) in sorted(seen.items()):
            if a < x and b == y and c == z:
                out.setdefault((a, x), (one, two))
    return sorted(out.values())


def lines_round(place, cells, floor, triggers):
    """Two ways FireRed lets nobody between without crossing a step line, joined on the made floor with every line shut. -> [(way, way)]."""
    if not place.get("coords"):
        return []
    width = len(place["tiles"][0])
    wet = {(i % width, i // width) for i, t in enumerate(place.get("terrains", [])) if t & 2}
    npcs = {tuple(n["at"]) for n in place.get("npcs", [])}
    dry = their_floor(place) - wet - npcs
    loose, held = parts(dry), parts(dry - {tuple(c["at"]) for c in place["coords"]})
    stood = {tuple(cells["npc:%d" % n["local_id"]]) for n in place.get("npcs", []) if "npc:%d" % n["local_id"] in cells}
    lines = {tuple(c) for t in triggers for c in t["cells"]} | {tuple(c) for i, c in cells.items() if i.startswith("trigger:")}
    pieces = parts(floor - stood - lines)
    seen = {}
    for w in place.get("warps", []):
        ident = "warp:%d,%d" % tuple(w["at"])
        if ident in cells:
            a, b, c = of(tuple(w["at"]), held), of(tuple(w["at"]), loose), of(tuple(cells[ident]), pieces)
            if len(a) == len(b) == len(c) == 1:
                seen[ident] = (min(a), min(b), min(c))
    return [(one, two) for one, (a, b, c) in sorted(seen.items()) for two, (x, y, z) in sorted(seen.items()) if a < x and b == y and c == z]
