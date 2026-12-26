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


def paired(place, cells, walked, doors=None, floor=None):
    """-> (FireRed's rooms, the made floor's pieces, {room: piece}) of each room whose warps all lie in one made piece, and, `doors` being the key doors' cells and doorways (gates.by_rooms),
    of each room on the other side of a door from such a one; every door is shut."""
    doors = doors or {}
    shut = {tuple(c) for row in doors.values() for c in row["cells"]}
    theirs, ours = parts((their_floor(place) if floor is None else set(floor)) - set(doors)), parts(set(walked) - shut)
    made = {tuple(at) for row in doors.values() for at in row.get("made", ())}
    got = {}
    for w in place.get("warps", []):
        if tuple(w["at"]) in made:
            continue
        ident = "warp:%d,%d" % tuple(w["at"])
        room, piece = of(tuple(w["at"]), theirs), of(tuple(cells[ident]), ours) if ident in cells else set()
        if len(room) == 1 and len(piece) == 1:
            got.setdefault(min(room), set()).update(piece)
    pair = {r: min(p) for r, p in got.items() if len(p) == 1}
    while True:      # a room behind a key door: the other side of a paired one, FireRed's and the made floor's alike
        more, ways = {}, {}
        for c, row in doors.items():      # a door as a whole: FireRed's may be two cells deep, each touching one side alone
            ways.setdefault(tuple(tuple(x) for x in row["cells"]), []).append(c)
        for cells_made, cells_theirs in ways.items():
            sides, mine = set().union(*(of(c, theirs) for c in cells_theirs)), set().union(*(of(x, ours) for x in cells_made))
            known = [r for r in sides if r in pair and pair[r] in mine]
            if len(sides) == 2 and len(mine) == 2 and len(known) == 1:
                more[min(sides - set(known))] = min(mine - {pair[known[0]]})
        more = {r: p for r, p in more.items() if r not in pair}
        if not more:
            return theirs, ours, pair
        pair.update(more)


def run_together(place, cells, walked, states=None):
    """FireRed's rooms that are one piece of the made floor: -> [[FireRed warp, ...] of each room of the piece]. `states`: [(FireRed's floor,
    the made floor)] of each switch state, where the place's gates open and shut: rooms run together in any of them are named."""
    out = []
    for floor, made_floor in states or [(None, walked)]:
        theirs, _, pair = paired(place, cells, made_floor, floor=floor)
        by = {}
        for room, piece in pair.items():
            by.setdefault(piece, []).append(sorted(tuple(w["at"]) for w in place["warps"] if room in of(tuple(w["at"]), theirs)))
        out += [got for got in (sorted(rooms) for rooms in by.values() if len(rooms) > 1) if got not in out]
    return out


def own(place, cells, walked, triggers=(), held=(), doors=None):
    """One who lies in another room's piece goes to his own room's, as far from its way as FireRed has him, on the nearest free walked cell
    that shuts nothing off. Moves `cells` and the lines of `triggers`; -> the events moved. Out of doors nobody is parted by warps."""
    if place.get("map_type") in OUTDOORS:
        return []
    theirs, ours, pair = paired(place, cells, walked, doors)
    wrong = {piece: room for room, piece in pair.items()}
    northward = {"sign:%d,%d" % tuple(s["at"]) for s in place.get("signs", []) if s.get("facing") == "north"}
    out = []
    made = {tuple(at) for row in (doors or {}).values() for at in row.get("made", ())}
    warps = [(tuple(w["at"]), "warp:%d,%d" % tuple(w["at"])) for w in place.get("warps", []) if tuple(w["at"]) not in made]
    for e in sorted(anchors.events(place), key=lambda e: e["id"]):
        ident, at = e["id"], tuple(e["at"])
        if e["kind"] == "warp" and at not in made or ident not in cells:
            continue
        if at in (doors or {}):      # what is on a door is the door's: its card reader is pressed on the made doorway
            made = doors[at]["cells"]
            first = min(c[0] for c, row in doors.items() if row["cells"] == made)
            there = tuple(made[min(len(made) - 1, at[0] - first)])
            if e["kind"] == "sign" and tuple(cells[ident]) != there:
                cells[ident] = there
                out.append(ident)
            continue
        here = tuple(cells[ident])
        wall_read = ident in northward and here not in walked      # read from its south side alone
        if wall_read:
            room, piece = of((at[0], at[1] + 1), theirs), {n for n, p in enumerate(ours) if (here[0], here[1] + 1) in p}
            if len(room) == 1 and min(room) in pair and piece and pair[min(room)] not in piece:
                way = min(((w, cells[i]) for w, i in warps if i in cells and min(room) in of(w, theirs)), key=lambda w: abs(w[0][0] - at[0]) + abs(w[0][1] - at[1]), default=None)
                want = way and tuple(way[1][k] + at[k] - way[0][k] for k in (0, 1))
                shut = {(a, b - 1) for a, b in ours[pair[min(room)]]} - set(walked) - {tuple(c) for i, c in cells.items() if i != ident}
                if want and shut:
                    cells[ident] = min(shut, key=lambda c: (abs(c[0] - want[0]) + abs(c[1] - want[1]), c[1], c[0]))
                    out.append(ident)
            continue
        room, piece = of(at, theirs), of(here, ours)
        if len(room) != 1 or min(room) not in pair:
            continue
        room = min(room)
        if pair[room] in piece or not any(wrong.get(p, room) != room for p in piece):
            continue
        ways = [(w, cells[i]) for w, i in warps if i in cells and room in of(w, theirs)]
        ways += [(c, tuple(row["cells"][0])) for c, row in (doors or {}).items() if room in of(c, theirs)]
        way = min(ways, key=lambda w: abs(w[0][0] - at[0]) + abs(w[0][1] - at[1]))
        want = tuple(way[1][k] + at[k] - way[0][k] for k in (0, 1))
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


SIDES = ((1, 0), (-1, 0), (0, 1), (0, -1))
LEVEL = 0.05      # a wall's cells stand on one floor height, within this (cells)
BY_A_WAY = 1000   # the fewest cut's weight of a cell beside a way: it never shuts a stair or a lift in


def corner_touches(cells, floor):
    """How often a cell of `cells` (walled) meets a shut cell by a corner alone: both cells between them open. Such blocks read as steps.
    `floor`: what is open with nothing of ours on it."""
    open_ = set(floor) - set(cells)
    n = 0
    for x, y in cells:
        for dx in (-1, 1):
            for dy in (-1, 1):
                n += (x + dx, y + dy) not in open_ and (x + dx, y) in open_ and (x, y + dy) in open_
    return n


def shapes(free):
    """Every wall the rule may stand on `free`: a straight run of 1 to GAP cells, or an elbow (two arms from a corner) of 3 to 5. -> {(cells, turned)}."""
    out = set()

    def arm(at, way):
        x, y = at
        got = []
        while (x + way[0], y + way[1]) in free and len(got) < 4:
            x, y = x + way[0], y + way[1]
            got.append((x, y))
        return got

    for at in free:
        arms = [arm(at, way) for way in SIDES]
        for k in (0, 2):      # east, south: a run from its first cell
            out |= {(frozenset([at] + arms[k][:n]), False) for n in range(GAP)if n <= len(arms[k])}
        for a in (0, 1):
            for b in (2, 3):
                out |= {(frozenset([at] + arms[a][:m] + arms[b][:n]), True)
                        for m in range(1, len(arms[a]) + 1) for n in range(1, len(arms[b]) + 1) if m + n <= 4}
    return out


def one_piece_straight(cells):
    return all(len({x for x, _ in p}) == 1 or len({y for _, y in p}) == 1 for p in parts(cells))


def squared(floor, sources, sinks, free, got, marks=(), heights=None, keeps=None):
    """A wall of `free` cells in one straight run or one elbow that parts `sources` from `sinks` as `got` (the fewest cut) does, and leaves every
    two of `marks` joined or parted as `got` does (Pokemon Mansion 2F: the way to B1F stays). Of those: fewest corner touches, fewest cells, no
    turn, fewest beside a thing, nearest `got`. `got` itself where its pieces are straight and touch nothing by a corner, or where no shape passes.
    `keeps`(cells) -> bool: the caller's own test of a wall."""
    sources, sinks = sources & floor, sinks & floor
    if one_piece_straight(got) and not corner_touches(got, floor):
        return got
    as_got, near = joined(floor, got, marks), {(x + dx, y + dy) for x, y in marks for dx, dy in SIDES}
    level = lambda run: heights is None or max(heights[y][x] for x, y in run) - min(heights[y][x] for x, y in run) <= LEVEL
    ranked = sorted((corner_touches(run, floor), len(run), turned, len(run & near),
                     sum(min(abs(a - c) + abs(b - d) for c, d in got) for a, b in run), sorted(run))
                    for run, turned in shapes(free) if len(run) <= max(len(got) + 2, 1) and level(run))
    for touches, *_, cells in ranked:
        run = set(cells)
        if touches > corner_touches(got, floor):
            break
        if (sources - run or not sources) and (sinks - run or not sinks) and not any(p & sources and p & sinks for p in parts(floor - run)) and joined(floor, run, marks) == as_got and (keeps is None or keeps(run)):
            return run
    return got


def walls(place, cells, walked, held=(), gap=GAP, opened=None, heights=None):
    """Where two rooms FireRed parts are one piece of the made floor and a gap of at most `gap` cells joins them: the cells of the wall
    across it. Everything of each room stays walked to from its own way, and no thing or way is walled over. -> {cell}.
    `walked`: the floor with the shut gates shut; `opened`: the same with every gate open (what a room's own way reaches is judged there)."""
    if place.get("map_type") in OUTDOORS:
        return set()
    theirs, _, _ = paired(place, cells, walked)
    taken = {tuple(c) for c in cells.values()} | {tuple(c) for c in held}
    found = {e["id"]: (tuple(e["at"]), tuple(cells[e["id"]])) for e in anchors.events(place) if e["id"] in cells}
    balls = {"npc:%d" % n["local_id"] for n in place.get("npcs", []) if n.get("graphics", "").endswith("ITEM_BALL")}
    by, firm = {}, {}      # `firm`: without the balls and hidden items, which own() carries to their room once a wall stands
    for ident, (at, made) in found.items():
        room = of(at, theirs)
        if len(room) == 1:
            by.setdefault(min(room), []).append(made)
            if ident not in balls and not ident.startswith("hidden:"):
                firm.setdefault(min(room), []).append(made)
    floor, out = set(walked), set()
    every = set(walked) if opened is None else set(opened)
    by_way = {(m[0] + dx, m[1] + dy) for ident, (_, m) in found.items() if ident.startswith("warp:") for dx, dy in NEAR}
    beside = lambda some: {(x + dx, y + dy) for x, y in some for dx, dy in NEAR} & floor
    for group in run_together(place, cells, walked):
        asked = [min(of(ws[0], theirs)) for ws in group]
        for i, room in enumerate(asked[:-1]):
            free = floor - taken
            for marks in (by, firm):      # an item laid in the other room's piece must not spread the cut (Hideout B4F drew no wall)
                sources = beside(marks.get(room, []))
                sinks = beside([c for other in asked[i + 1:] for c in marks.get(other, [])])
                got = None
                if sources and sinks and not sources & sinks:
                    got = close.cut(floor, sources, sinks, {c: BY_A_WAY if c in by_way else 1 for c in free})
                    if got and len(got) <= gap:
                        break
            if not got or len(got) > gap:
                continue

            def keeps(run):      # everything of each room stays on the piece its own way opens onto, every gate open
                left = every - out - run
                pieces = parts(left)
                for r in asked:
                    ways = [m for i2, (at, m) in found.items() if i2.startswith("warp:") and of(at, theirs) == {r}]
                    open_ = set().union(set(), *[p for p in pieces if any((w[0] + dx, w[1] + dy) in p for w in ways for dx, dy in NEAR)])
                    for c in marks.get(r, []):
                        near = {(c[0] + dx, c[1] + dy) for dx, dy in NEAR}
                        if not near & open_ and near & floor:
                            return False
                return True

            got = squared(floor, sources, sinks, free, got, taken, heights, keeps)
            if keeps(got):
                floor, out = floor - got, out | got
    return out


def square_standing(maps, zones, layers):
    """A wall another pass wrote (layers/close.py) that touches a shut cell by a corner alone is stood in the same shapes, each cluster by
    itself: the things, ways and gates stay joined as they were, with the shut gates shut and open. -> the places still with a corner touch."""
    named = []
    for layer in layers:
        place, zone = maps[layer["firered"]], zones[layer["zone"]]
        if not zone.get("source") or place.get("map_type") in OUTDOORS:
            continue
        walls_ = {tuple(b["cell"]) for b in layer.get("blocked", []) if b.get("what") == "wall"}
        if not walls_:
            continue
        rest = [b for b in layer["blocked"] if b.get("what") != "wall"]
        floor = ground(zone, dict(layer, blocked=rest))
        gates = layer.get("gates", [])
        shut = {tuple(c) for g in gates if g.get("shut") for c in g["cells"]}
        marks = {tuple(c) for c in layer["cells"].values()} | {tuple(c) for g in gates for c in g["cells"]}
        left = set(walls_)
        while left:
            cluster, todo = set(), [min(left)]
            while todo:
                x, y = todo.pop()
                if (x, y) in left:
                    left.discard((x, y))
                    cluster.add((x, y))
                    todo += [(x + dx, y + dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1)]
            others = walls_ - cluster
            start = floor - others - shut
            if not corner_touches(cluster, start):
                continue
            opened = floor - others
            as_open = joined(opened, cluster, marks)
            got = squared(start, set(), set(), start - marks, cluster, marks, zone.get("heights"), lambda run: joined(opened, run, marks) == as_open)
            walls_ = others | got
            if corner_touches(got, start):
                named.append("%s: a wall at %s still touches a shut cell by a corner" % (layer["firered"], sorted(got)))
        layer["blocked"] = rest + [{"cell": list(c), "what": "wall"} for c in sorted(walls_)]
    return named


def ground(zone, layer):
    """The layout's floor as walls are reckoned on it: walked and water, what the layer cuts, less what it has shut."""
    out = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c in ".~"}
    out |= {tuple(c) for key in ("open", "land") for c in layer.get(key, [])}
    return out - {tuple(b["cell"]) for b in layer.get("blocked", [])}


def shut_ways(place, zone, layer, opened=()):
    """-> [(warp, warp)]: two ways of one FireRed room walked between without the made walls and parted by them. A wall parts rooms
    FireRed parts and never closes a way of his."""
    walls_ = {tuple(b["cell"]) for b in layer.get("blocked", []) if b.get("what") == "wall"}
    walls_ -= {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}      # an open gate is walked, whatever a row walls there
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
        ways = {}
        for g in gates:
            for o in g.get("opens", ()):
                ways.setdefault(o.get("flag"), set()).add(o.get("set"))
        # a switch gate's two sides are one walk while it is open: no wall of ours parts them, FireRed's own walls stay
        switched = {tuple(c) for g in gates for c in g["cells"] if any(len(ways[o.get("flag")]) > 1 for o in g.get("opens", ()) if o.get("flag") is not None)}
        joined_ = {(n[0], n[1]) for n in layer.get("named", []) if (n[2], n[3]) in switched}
        if joined_:
            width = len(place["tiles"][0])
            place = dict(place, cells=[w & ~0x0C00 if (i % width, i // width) in joined_ else w for i, w in enumerate(place["cells"])])
        gated = {tuple(c) for g in gates for c in g["cells"]}
        start = floor - {tuple(c) for g in gates if g.get("shut") for c in g["cells"]}
        cells = {i: tuple(c) for i, c in layer["cells"].items()}
        got = walls(place, cells, start, gated, opened=floor, heights=zone.get("heights"))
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
