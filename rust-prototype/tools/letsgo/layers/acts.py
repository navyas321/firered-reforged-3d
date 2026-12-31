"""FireRed furniture that answers by its CELL'S BEHAVIOUR (a Mart's shelves, a bookshelf, a TV, a trash can): a made zone's cells carry no
behaviour, so the layer names, for each such piece, the zone cell that takes it (D-1540). Let's Go's own answer spots first, the pieces and the
spots both in the order met from the way in; what has none stands on the nearest shut cell to where it stood in FireRed, seen from the anchored
thing nearest it. What finds no cell is named, never dropped."""
import math
import re

import anchors
import hang
import walks

# the behaviours FireRed's table answers (metatile_scripts.rs ROWS)
ACTS = frozenset(range(0x81, 0x84)) | frozenset(range(0x85, 0xA4)) - {0x9C, 0x9D}
FACING_NORTH = frozenset((0x86, 0x87, 0x88, 0x8D, 0x8E))  # answer only one who faces north
PC, COMPUTER = 0x83, 0x97
FALL, TALL_GRASS = 0x66, 0x02  # MB_FALL_WARP, MB_TALL_GRASS
HUNG = frozenset((0x85, 0x8E, 0x93, 0x94, 0x96, 0x98))  # what FireRed hangs on a wall: the region map, boards, a picture, the telephone, a poster (BUG-893e1a13)
ON_A_WALL = HUNG | frozenset((0x8D, 0x97, 0xA3))  # and the screens, made as a Let's Go wall screen
SMALL = frozenset((0x8C, 0x90, 0x95, 0x99, 0x9B, 0x9E, 0xA0))  # what lies on something: dishes, a cup, fruit, a kettle (BUG-1a24b07d), the machine of a table's height (BUG-5e1a7bd8)
PLANTS = frozenset(("plant", "planter"))
HOLDERS = frozenset(("table", "desk", "counter", "kitchen", "kitchenset"))  # words of a part that holds a small thing
# the made wall things' own sizes (wide, tall, foot, cells), for the wall each takes (hang.py); the maker fits the real piece inside it
HANG = {0x85: (1.52, 1.31, 0.65), 0x8D: (1.28, 0.71, 0.9), 0x8E: (1.8, 1.0, 0.7), 0x93: (1.8, 1.0, 0.7), 0x94: (0.85, 0.5, 1.2), 0x96: (0.32, 0.4, 0.8),
        0x97: (1.28, 0.71, 0.9), 0x98: (0.99, 0.47, 1.53), 0xA3: (0.56, 0.72, 0.76)}
NEAR_DESK = 2      # cells: how far from where FireRed had it a computer's desk is stood
PHONE_GAP = 0.25  # cells: how far a telephone hangs from what else the wall wears (BUG-893e1a13)
PHONE, NEAR = 0x96, 1.5      # a telephone with no wall's face this near stands on the top of what stands on its cell (W4)
# FireRed's behaviour -> the words of Let's Go's part names that are that kind (a name's words: `bm_shelf05_1` holds bm and shelf)
KINDS = {0x81: "bookshelf books shelf woodshelf", 0x82: "shelf showcase shelfglass", 0x83: "pc", 0x85: "map", 0x86: "tv", 0x89: "shelf woodshelf kitchenset",
         0x8A: "kitchen kitchenset cookware microwave", 0x8B: "shelf woodshelf", 0x8C: "dish plate", 0x8D: "moniter tv", 0x8E: "board whiteboard",
         0x8F: "stationery pamphlet", 0x90: "dish plate fruit cafejuice", 0x93: "paper board whiteboard", 0x94: "picture pic", 0x95: "machine", 0x96: "telephone phone interphone extension",
         0x97: "pc server moniter", 0x98: "poster flyer pic", 0x99: "dish plate cookware kettle", 0x9A: "dustbox", 0x9B: "cup teaset", 0x9E: "machine server",
         0x9F: "tools shelf woodshelf showcase", 0xA0: "machine", 0xA1: "tv moniter", 0xA2: "shelf", 0xA3: "moniter tv"}
KINDS = {behavior: frozenset(words.split()) for behavior, words in KINDS.items()}


def of_kind(behavior, spots, furniture):
    """The zone's cells a piece of this kind stands on: its room's named parts and its placed things."""
    placed = [(f["name"], f["cells"]) for f in furniture] + [(s["model"], [s["cell"]]) for s in spots if s.get("kind") == "object" and s.get("model")]
    words = KINDS.get(behavior, frozenset())
    return {tuple(c) for name, cells in placed if words & set(re.findall("[a-z]+", name.lower().split(".")[0])) for c in cells}


def near_own(cells, cell):
    """The room's own cells `cells` near `cell`: a telephone of the room's own answers for FireRed's beside it, not for one across the room."""
    return {c for c in cells if abs(c[0] - cell[0]) + abs(c[1] - cell[1]) <= NEAR_DESK}


def holders(furniture, more=()):
    """The cells under a part that holds a small thing (`more`: further words that count)."""
    return {tuple(c) for f in furniture if (HOLDERS | set(more)) & set(re.findall("[a-z]+", f["name"].lower().split("/")[-1])) for c in f["cells"]}


def _own(place, cells):
    """Of FireRed's cells, those of this half of a place Let's Go cuts in two (split.py `walked_part`): the other half's are the other zone's."""
    x0, z0, x1, z1 = place.get("walked_part") or (0, 0, len(place["tiles"][0]), 1 << 30)
    return [c for c in cells if x0 <= c[0] < x1 and z0 <= c[1] < z1]


def _pieces(place):
    """Touching cells of one behaviour are one piece."""
    width = len(place["tiles"][0])
    cells = {(i % width, i // width): b for i, b in enumerate(place["behaviors"]) if b in ACTS}
    cells = {c: cells[c] for c in _own(place, cells)}
    out = []
    while cells:
        first = min(cells)
        behavior, piece = cells.pop(first), [first]
        for x, y in piece:
            for dx, dy in anchors.STEPS:
                if cells.get((x + dx, y + dy)) == behavior:
                    del cells[(x + dx, y + dy)]
                    piece.append((x + dx, y + dy))
        out.append((behavior, sorted(piece, key=lambda c: (c[1], c[0]))))
    return out


def falls(place, cells):
    """The acts rows of FireRed's holes: a made cell has no behaviour, so each hole's warp, on the cell it is laid on, says it is one."""
    width = len(place["tiles"][0])
    out = []
    for w in place.get("warps", []):
        x, y = w["at"]
        at = cells.get("warp:%d,%d" % (x, y))
        if at and place["behaviors"][y * width + x] == FALL and {"cell": list(at), "behavior": FALL} not in out:
            out.append({"cell": list(at), "behavior": FALL})
    return out


def grass(place, zone, walked, pairs, ways=()):
    """FireRed's tall grass on a zone where Let's Go has none: each cell moved as its nearest anchored thing was (`pairs`: (FireRed's cell,
    the plan's)), then the nearest walked cell no grass lies on yet, never a door's or one of `ways`' (warps, where one arrives). -> [[x, z]]."""
    width = len(place["tiles"][0])
    theirs = _own(place, [(i % width, i // width) for i, b in enumerate(place["behaviors"]) if b == TALL_GRASS])
    if zone.get("grass") or not pairs:
        return []
    free, out = set(walked) - set(ways) - {tuple(c) for d in zone.get("doors", []) for c in d["cells"]}, []
    for x, y in theirs:
        fr, to = min(pairs, key=lambda p: (abs(p[0][0] - x) + abs(p[0][1] - y), p))
        want = (to[0] + x - fr[0], to[1] + y - fr[1])
        if not free:
            break
        cell = min(free, key=lambda c: (abs(c[0] - want[0]) + abs(c[1] - want[1]), c[1], c[0]))
        free.remove(cell)
        out.append(list(cell))
    return out


# FireRed's forced water: MB_WATERFALL and the four currents (metatile_behaviors.h), by the way the game carries a surfer there
CURRENTS = {0x13: "waterfall", 0x50: "east", 0x51: "west", 0x52: "north", 0x53: "south"}


def currents(place, rows, part=None, own=False):
    """A made cell has no behaviour: FireRed's water, stretched from end to end over the zone's (or its part's), says the way of each
    water cell. `own`: the zone is FireRed's place cell for cell (an added one), so each of its cells says its own, a waterfall's too, which
    FireRed's collision leaves open and the zone therefore has as floor. -> [[x, z, way]]."""
    width = len(place["tiles"][0])
    ways = {(i % width, i // width): CURRENTS[b] for i, b in enumerate(place["behaviors"]) if b in CURRENTS}
    ways = {c: ways[c] for c in _own(place, ways)}
    if own:
        return [[x, z, way] for (x, z), way in sorted(ways.items(), key=lambda w: (w[0][1], w[0][0])) if rows[z][x] in ".~"]
    theirs = set(_own(place, [(i % width, i // width) for i, t in enumerate(place.get("terrains") or ()) if t == 2])) | set(ways)
    x0, z0, x1, z1 = part or (0, 0, max(map(len, rows)), len(rows))
    ours = [(x, z) for z in range(z0, min(z1, len(rows))) for x in range(x0, min(x1, len(rows[z]))) if rows[z][x] == "~"]
    if not ways or not ours:
        return []
    out = []
    low = [min(c[k] for c in ours) for k in (0, 1)]
    size = [max(c[k] for c in ours) - low[k] + 1 for k in (0, 1)]
    start = [min(c[k] for c in theirs) for k in (0, 1)]
    span = [max(c[k] for c in theirs) - start[k] + 1 for k in (0, 1)]
    for cell in ours:
        at = tuple(start[k] + int((cell[k] - low[k] + 0.5) * span[k] / size[k]) for k in (0, 1))
        if at not in theirs:  # FireRed's ground there: the nearest of its water
            at = min(theirs, key=lambda c: (abs(c[0] - at[0]) + abs(c[1] - at[1]), c[1], c[0]))
        if at in ways:
            out.append([cell[0], cell[1], ways[at]])
    return out


def on_current(place, events, flows):
    """A step FireRed has on a current lies on the made current of that shape and way, cell for cell (Seafoam's pocket: its three steps are
    its mouth). `events`: "trigger:x,y"; `flows`: the made [[x, z, way]]. -> the steps' made cells, or None: not such a step, or no group of that shape."""
    width = len(place["tiles"][0])
    theirs = {(i % width, i // width): CURRENTS[b] for i, b in enumerate(place["behaviors"]) if b in CURRENTS}
    at = [tuple(map(int, e.split(":")[1].split(","))) for e in events if e.startswith("trigger:")]
    ways = {theirs.get(c) for c in at}
    if len(at) != len(events) or len(ways) != 1 or None in ways:
        return None
    way = ways.pop()
    mine = next((g for g in _groups({c for c, w in theirs.items() if w == way}) if at[0] in g), set())
    shape = lambda g: {(x - min(c[0] for c in g), y - min(c[1] for c in g)) for x, y in g}
    found = [g for g in _groups({(x, z) for x, z, w in flows if w == way}) if shape(g) == shape(mine)]
    if not found or not set(at) <= set(mine):
        return None
    move = lambda g: [min(c[k] for c in g) - min(c[k] for c in mine) for k in (0, 1)]
    dx, dy = min((move(g) for g in found), key=lambda m: (abs(m[0]) + abs(m[1]), m))   # of two alike, the one nearest FireRed's
    return [(x + dx, y + dy) for x, y in at]


# Let's Go's own ways of a current's box (the arrow floors' numbers); 4 is where it stops
BOX_WAYS = ("north", "south", "west", "east")


def _under_boxes(zone, part=None):
    """-> (the zone's water cells, {cell: the way number of the box that covers most of it})."""
    rows = zone["cells"]
    x0, z0, x1, z1 = part or (0, 0, max(map(len, rows)), len(rows))
    water = {(x, z) for z in range(z0, min(z1, len(rows))) for x in range(x0, min(x1, len(rows[z]))) if rows[z][x] == "~"}
    covered = {}
    for s in zone.get("spots", ()):
        if s["kind"] != "mover" or s.get("type") != 1 or "half" not in s:
            continue
        (x, _, z), (hx, hz) = s["at"], s["half"]
        for c in water:
            share = max(0.0, min(x + hx, c[0] + 1) - max(x - hx, c[0])) * max(0.0, min(z + hz, c[1] + 1) - max(z - hz, c[1]))
            if share > 1e-6 and share >= covered.get(c, (0.0,))[0]:
                covered[c] = (share, s["way"])
    return water, {c: w for c, (_, w) in covered.items()}


def boxed(zone, part=None):
    """Let's Go's current boxes on the zone's water (D-1727): a water cell takes the way of the box that covers most of it (equal: the
    later row), and a current goes on over open water to the next box, door or shore. -> [[x, z, way]]."""
    water, covered = _under_boxes(zone, part)
    doors = {tuple(c) for d in zone.get("doors", ()) for c in d["cells"]}
    ways = {c: BOX_WAYS[w] for c, w in covered.items() if w < len(BOX_WAYS)}
    for c, way in list(ways.items()):
        dx, dz = {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0)}[way]
        n = (c[0] + dx, c[1] + dz)
        while n in water and n not in covered and n not in doors and n not in ways:
            ways[n] = way
            n = (n[0] + dx, n[1] + dz)
    return [[x, z, way] for (x, z), way in sorted(ways.items())]


WAY_STEP = {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0), "waterfall": (0, 1)}
BESIDE = ((0, 1), (0, -1), (1, 0), (-1, 0))


def current_faults(zone, ways):
    """No current cell with no way out (D-1727 step 3): each is followed; a loop, or an end that is no door, no stop box and not beside
    walked ground, is a fault line. `ways`: [[x, z, way]]. -> [str]."""
    rows = zone["cells"]
    at = {(x, z): way for x, z, way in ways}
    doors = {tuple(c) for d in zone.get("doors", ()) for c in d["cells"]}
    stops = {c for c, w in _under_boxes(zone)[1].items() if w >= len(BOX_WAYS)}
    ground = lambda c: 0 <= c[1] < len(rows) and 0 <= c[0] < len(rows[c[1]]) and rows[c[1]][c[0]] == "."
    def onward(start):
        """Whether he surfs on from the calm water `start` to ground or a door (FireRed's own currents end so: SEAFOAM B3F, B4F)."""
        seen, todo = {start}, [start]
        while todo:
            x, z = todo.pop()
            for dx, dz in [WAY_STEP[at[(x, z)]]] if (x, z) in at else BESIDE:
                n = (x + dx, z + dz)
                if n in doors or ground(n):
                    return True
                if n not in seen and 0 <= n[1] < len(rows) and 0 <= n[0] < len(rows[n[1]]) and rows[n[1]][n[0]] == "~":
                    seen.add(n)
                    todo.append(n)
        return False

    out = []
    for start in sorted(at):
        cell, seen = start, set()
        while cell in at and cell not in seen:
            seen.add(cell)
            last, cell = cell, (cell[0] + WAY_STEP[at[cell]][0], cell[1] + WAY_STEP[at[cell]][1])
        if cell in seen:
            line = "a current goes round at %d,%d" % cell
        elif cell in doors or cell in stops or ground(cell) or any(ground((e[0] + dx, e[1] + dz)) for e in (last, cell) for dx, dz in BESIDE) or (0 <= cell[1] < len(rows) and 0 <= cell[0] < len(rows[cell[1]]) and rows[cell[1]][cell[0]] == "~" and onward(cell)):
            continue
        else:
            line = "a current ends with no way out at %d,%d" % last
        if line not in out:
            out.append(line)
    return out


def water_pairs(place, zone, holes=(), rides=()):
    """Rule 3: where FireRed's water places lie on the zone's (FireRed's cell, the made cell). `holes`: (the cell of this place a fall lands
    on, the zone door's arrive); `rides`: the same of a script's warp after a ride. -> (pairs, fault lines)."""
    ways = {(x, z): way for x, z, way in boxed(zone)}
    pairs, faults, taken = [], [], {}
    for fr, made in sorted((tuple(a), tuple(b)) for a, b in holes):
        n = taken.get(made, 0)
        taken[made] = n + 1
        dx, dz = WAY_STEP.get(ways.get(made), (0, 1))
        pairs.append((fr, (made[0] + n * abs(dz), made[1] + n * abs(dx))))  # two on one cell lie side by side across the channel
    landed = sorted(tuple(n["at"]) for n in place.get("npcs", ()) if n.get("graphics", "").endswith("PUSHABLE_BOULDER") and n.get("script") in (None, "0x0"))
    sunk = sorted(tuple(s["cell"]) for s in zone.get("spots", ()) if s["kind"] == "object" and "kairiki_rock" in str(s.get("model")) and s["at"][1] < 0)
    if len(landed) == len(sunk):
        pairs += list(zip(landed, sunk))
    else:
        faults.append("%d landed boulders and %d sunk ones" % (len(landed), len(sunk)))
    return pairs + [(tuple(a), tuple(b)) for a, b in rides], faults


def _groups(cells):
    """Cells that touch, whatever their ways."""
    left, out = set(cells), []
    while left:
        group = [left.pop()]
        for x, z in group:
            for dx, dz in BESIDE:
                if (x + dx, z + dz) in left:
                    left.remove((x + dx, z + dz))
                    group.append((x + dx, z + dz))
        out.append(sorted(group))
    return sorted(out)


def _behaviour_cells(behaviours, width):
    return {(i % width, i // width): CURRENTS[b] for i, b in enumerate(behaviours) if b in CURRENTS}


def currents_laid(place, zone, pairs, part=None):
    """Rules 4 and 5: Let's Go's boxes, and FireRed's own current cells only where Let's Go has none, by group (cells that touch side by
    side, of any way, each layout by itself): a group the stopped layout keeps, and a group whose nearest pair lies in water no box
    touches. The nearest pair has the least Manhattan distance, in FireRed's cells, from its FireRed cell to any cell of the group (equal:
    the lower z, then x); the whole group moves by its step, on water only. -> (currents, currents_stopped)."""
    boxes = {(x, z): way for x, z, way in boxed(zone, part)}
    water = _under_boxes(zone, part)[0]
    pools = _groups(water)
    width = len(place["tiles"][0])
    kept = {}
    for other in place.get("alt_layouts") or ():
        if other["name"] == "current_stopped":
            kept = _behaviour_cells(other["behaviors"], width)

    def moved(theirs, calm_only):
        out = {}
        for group in _groups(theirs):
            if not pairs:
                break
            fr, made = min(pairs, key=lambda p: (min(abs(p[0][0] - x) + abs(p[0][1] - z) for x, z in group), p[0][1], p[0][0]))
            pool = next((g for g in pools if tuple(made) in g), [])
            if calm_only and (not pool or any(c in boxes for c in pool)):
                continue
            for x, z in group:
                cell = (x + made[0] - fr[0], z + made[1] - fr[1])
                if cell in water:
                    out[cell] = theirs[(x, z)]
        return out

    stopped = moved(kept, False)
    ways = dict(boxes)
    for cell, way in list(moved(_behaviour_cells(place["behaviors"], width), True).items()) + list(stopped.items()):
        ways.setdefault(cell, way)
    listed = lambda d: [[x, z, way] for (x, z), way in sorted(d.items())]
    return listed(ways), listed(stopped)


def ride_end(zone, ways, start):
    """A scripted ride ends on the last cell of the made stream that is no door cell. -> the cell, or None with no current at `start`."""
    at = {(x, z): way for x, z, way in ways}
    doors = {tuple(c) for d in zone.get("doors", ()) for c in d["cells"]}
    cell, end, seen = tuple(start), None, set()
    while cell in at and cell not in seen and cell not in doors:
        seen.add(cell)
        end = cell
        cell = (cell[0] + WAY_STEP[at[cell]][0], cell[1] + WAY_STEP[at[cell]][1])
        if cell not in at and cell not in doors and 0 <= cell[1] < len(zone["cells"]) and 0 <= cell[0] < len(zone["cells"][cell[1]]) and zone["cells"][cell[1]][cell[0]] == "~":
            end = cell
    return end


def comes_to(zone, ways, start, goal):
    """Whether a player afoot or surfing comes from `start` to `goal`: on a current cell the only step is its way."""
    rows = zone["cells"]
    at = {(x, z): way for x, z, way in ways}
    seen, todo = {tuple(start)}, [tuple(start)]
    while todo:
        x, z = todo.pop()
        for dx, dz in ([WAY_STEP[at[(x, z)]]] if (x, z) in at else BESIDE):
            n = (x + dx, z + dz)
            if n not in seen and 0 <= n[1] < len(rows) and 0 <= n[0] < len(rows[n[1]]) and rows[n[1]][n[0]] in ".~":
                seen.add(n)
                todo.append(n)
    return tuple(goal) in seen


def water_places(name, place, zone_id, data, zones_of, firered, field):
    """Rule 3's holes and rides for the place `name` on `zone_id`, from the other floors: a hole of theirs that drops here and the door of
    their zones that arrives on water; a ride's script warp and the wide door the stream leaves by. -> (holes, rides, fault lines)."""
    rows = data[zone_id]["cells"]
    wet = lambda c: 0 <= c[1] < len(rows) and 0 <= c[0] < len(rows[c[1]]) and rows[c[1]][c[0]] == "~"
    falls, arrivals, rides = [], [], []
    for other, theirs in sorted(firered.items()):
        if not theirs.get("tiles") or "behaviors" not in theirs:
            continue
        width = len(theirs["tiles"][0])
        down = [w for w in theirs.get("warps", ()) if w.get("map") == name and theirs["behaviors"][w["at"][1] * width + w["at"][0]] == FALL]
        if not down:
            continue
        doors = [d for z in zones_of.get(other, ()) if z in data for d in data[z].get("doors", ()) if d.get("to") == zone_id and d.get("arrive") and wet(d["arrive"])]
        falls += [tuple(w["to"]) for w in down]
        arrivals += [tuple(d["arrive"]) for d in doors if len(d["cells"]) == 1]
        label = "%s_OnFrame" % theirs.get("source")
        if field and label in field["labels"]:
            names = [h.replace("ScrCmd_", "") for h in field["handlers"]]
            warps = [(arg(3), arg(5)) for command, arg in walks._block(bytes(field["bytes"]), names, field["labels"][label]) if command == "warp"]
            rides += [(cell, tuple(d["arrive"])) for cell in warps for d in doors if len(d["cells"]) > 1]
    falls, arrivals = sorted(set(falls)), sorted(arrivals)
    if len(falls) == len(arrivals):
        return list(zip(falls, arrivals)), rides, []
    return [], rides, ["%d falls onto water and %d hole doors" % (len(falls), len(arrivals))] if arrivals else []


def currents_stopped(place, rows, part=None):
    """The same of FireRed's `current_stopped` layout (Seafoam's B3F and B4F once the boulders are down), which keeps some."""
    for other in place.get("alt_layouts") or ():
        if other["name"] == "current_stopped":
            return currents(dict(place, behaviors=other["behaviors"], terrains=other.get("terrains") or place.get("terrains")), rows, part)
    return []

def land(place, rows, cells, part=None):
    """FireRed land with something on it where Let's Go has open sea (no FireRed thing is dropped, R15): each islet of FireRed's in its own
    shape, round the plan cell of a thing on it, else as far between the zone's (or its part's) ends as it lies between FireRed's.
    `rows`: the zone's cell rows; `cells`: event id -> plan cell. -> (land [[x, z]], the tall grass among them)."""
    width, height = len(place["tiles"][0]), len(place["tiles"])
    dry = set(_own(place, [(i % width, i // width) for i, c in enumerate(place["cells"]) if not (c >> 10) & 3 and (place.get("terrains") or [0] * len(place["cells"]))[i] != 2]))
    things = {tuple(n["at"]): "npc:%d" % n["local_id"] for n in place.get("npcs", [])}
    things.update({tuple(s["at"]): "sign:%d,%d" % tuple(s["at"]) for s in place.get("signs", [])})
    things.update({tuple(s["at"]): "hidden:%d,%d" % tuple(s["at"]) for s in place.get("hidden_items", [])})
    x0, z0, x1, z1 = part or (0, 0, max(map(len, rows)), len(rows))
    at = lambda x, z: rows[z][x] if 0 <= z < len(rows) and 0 <= x < len(rows[z]) else " "
    out, grass = set(), set()
    while dry:
        first = min(dry)
        dry.remove(first)
        islet = [first]
        for x, y in islet:
            for dx, dy in anchors.STEPS:
                if (x + dx, y + dy) in dry:
                    dry.remove((x + dx, y + dy))
                    islet.append((x + dx, y + dy))
        tall = {c for c in islet if place["behaviors"][c[1] * width + c[0]] == TALL_GRASS}
        held = sorted(c for c in islet if c in things)
        if not tall and not held:
            continue
        placed = next(((c, cells[things[c]]) for c in held if things[c] in cells), None)
        if placed:
            move = (placed[1][0] - placed[0][0], placed[1][1] - placed[0][1])
        else:
            mx, my = sum(x for x, _ in islet) / len(islet), sum(y for _, y in islet) / len(islet)
            move = (round(x0 + mx * (x1 - x0) / width - mx), round(z0 + my * (z1 - z0) / height - my))
        # whole inside the zone (or its part) where it fits there: nothing of FireRed's falls off an edge
        move = tuple(max(start - min(c[k] for c in islet), min(move[k], end - 1 - max(c[k] for c in islet))) for k, (start, end) in enumerate(((x0, x1), (z0, z1))))
        there = {c: (c[0] + move[0], c[1] + move[1]) for c in islet}
        if sum(at(*c) == "~" for c in there.values()) * 2 <= len(islet):  # it lies on Let's Go's own ground (or wall): not the sea's
            continue
        out |= {c for c in there.values() if at(*c) == "~"}
        grass |= {there[c] for c in tall if at(*there[c]) == "~"}
    return [list(c) for c in sorted(out)], [list(c) for c in sorted(grass)]


def ashore(place, cells, rows, walked):
    """A thing FireRed has on dry land never stands on water: it goes to the nearest walked cell nothing holds. Changes `cells`."""
    width = len(place["tiles"][0])
    terrains = place.get("terrains") or [0] * len(place["cells"])
    ats = {"npc:%d" % n["local_id"]: tuple(n["at"]) for n in place.get("npcs", [])}
    ats.update({"sign:%d,%d" % tuple(s["at"]): tuple(s["at"]) for s in place.get("signs", [])})
    ats.update({"hidden:%d,%d" % tuple(s["at"]): tuple(s["at"]) for s in place.get("hidden_items", [])})
    for ident, at in sorted(ats.items()):
        to = cells.get(ident)
        if not to or tuple(to) in walked or terrains[at[1] * width + at[0]] == 2:
            continue
        x, z = to
        if not (0 <= z < len(rows) and 0 <= x < len(rows[z]) and rows[z][x] == "~"):
            continue
        free = walked - {tuple(c) for c in cells.values()}
        if free:
            cells[ident] = min(free, key=lambda c: (abs(c[0] - x) + abs(c[1] - z), c[1], c[0]))


def afloat(place, cells, rows, walked):
    """A swimmer FireRed has on water stands on made water (BUG-ed2623fb: a layer stood him on a wall it opened): the nearest water cell nothing
    holds, first those with made floor where FireRed's has floor ahead of him. -> the ids moved; changes `cells`."""
    width = len(place["tiles"][0])
    terrains = place.get("terrains") or []
    moved = []
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        to, (x, y) = cells.get(ident), n.get("at", (0, 0))
        if "_SWIMMER" not in "_" + str(n.get("graphics", "")) or not to or not terrains or terrains[y * width + x] != 2:
            continue
        if 0 <= to[1] < len(rows) and 0 <= to[0] < len(rows[to[1]]) and rows[to[1]][to[0]] == "~":
            continue
        water = {(a, b) for b, row in enumerate(rows) for a, c in enumerate(row) if c == "~"} - {tuple(c) for c in cells.values()}
        if not water:
            continue
        step = {"LEFT": (-1, 0), "RIGHT": (1, 0), "UP": (0, -1), "DOWN": (0, 1)}.get(str(n.get("movement", "")).rsplit("_", 1)[-1])
        ahead = step and (x + step[0], y + step[1])
        ashore_ahead = ahead and 0 <= ahead[0] < width and 0 <= ahead[1] * width + ahead[0] < len(terrains) and terrains[ahead[1] * width + ahead[0]] != 2
        cells[ident] = min(water, key=lambda c: (bool(ashore_ahead) and (c[0] + step[0], c[1] + step[1]) not in walked,
                                                 abs(c[0] - to[0]) + abs(c[1] - to[1]), c[1], c[0]))
        moved.append(ident)
    return moved


def _beside(cell, floor, sides):
    return any((cell[0] + dx, cell[1] + dy) in floor for dx, dy in sides)


def lay(place, grid, spots, spot_of, at, fr_walked, fr_entrance, zone_entrance, pc, furniture=(), faces=()):
    """`grid`: the zone's cell rows; `spots`: the zone's; `spot_of`, `at`: the anchored events' spots and cells; `furniture`: the zone's named
    parts. Returns (acts [{"cell", "behavior"}], left [{"behavior", "from"}])."""
    pieces = [p for p in _pieces(place) if not (p[0] == PC and pc)]
    if not pieces:
        return [], []
    floor = {(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    shut = {(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c == "#"}
    taken = {tuple(c) for c in at.values()}
    fr_far, far = anchors.distances(fr_walked, fr_entrance), anchors.distances(floor, zone_entrance)
    events = {e["id"]: e["at"] for e in anchors.events(place)}
    marks = sorted((events[i], tuple(c)) for i, c in at.items() if i in events)
    used = set(spot_of.values())
    answers = {tuple(s["cell"]) for s in spots if s["kind"] == "a" and s["id"] not in used}
    theirs = {behavior: of_kind(behavior, spots, furniture) for behavior in {b for b, _ in pieces}}
    named = set().union(*(of_kind(behavior, spots, furniture) for behavior in KINDS))  # what some other answer would stand on
    out, left = [], []
    hung = []      # (rectangle, its face's z) of the wall things hung so far
    middles = {(math.floor(f["at"][0]), y) for f in furniture if "at" in f for _, y in f["cells"]}      # the cell that holds a part's middle

    covered = {tuple(c) for f in furniture if "_obj/" in f["name"] for c in f["cells"]}  # a placed thing stands on it, not the room's shell
    covered |= {tuple(s["cell"]) for s in spots if s.get("kind") == "object" and s.get("model")}

    busy = {tuple(c) for f in furniture if re.search("window|picture|icebox|fridge", f["name"].lower().split("/")[-1]) for c in f["cells"]}

    walls = {tuple(c) for f in furniture if "wall" in f["name"].lower().split("/")[-1] for c in f["cells"]}
    doors = {tuple(c) for f in furniture if re.search("shutter|door", f["name"].lower().split("/")[-1]) for c in f["cells"]}
    seats = {tuple(c) for f in furniture if re.search("chair|sofa|bench", f["name"].lower().split("/")[-1]) for c in f["cells"]}

    def unbacked(cell):
        """No wall behind it: up its shut cells one comes to floor, not to the room's edge or a wall (a sofa, a cooker, a fountain)."""
        x, z = cell
        while z and grid[z - 1][x] == "#":
            z -= 1
        return bool(z) and grid[z - 1][x] != " " and (x, z) not in walls

    def sides_of(behavior, piece, own):
        if behavior in FACING_NORTH or (behavior in HUNG and not own):  # a wall's face looks south
            return [(0, 1)]
        if own:  # Let's Go's own piece is come to from where its room lets one
            return list(anchors.STEPS)
        return [s for s in anchors.STEPS if any((x + s[0], y + s[1]) in fr_walked for x, y in piece)] or list(anchors.STEPS)

    def put(behavior, piece, cell, pool, sides):
        first = len(out)
        for n in range(len(piece)):
            if n:  # a long piece answers along its length, as far as there are cells of it beside those taken
                along = [c for c in pool - taken if _beside(c, floor, sides) and any(abs(c[0] - a["cell"][0]) + abs(c[1] - a["cell"][1]) == 1 for a in out[first:])]
                if not along:
                    return
                cell = min(along, key=lambda c: (c[1], c[0]))
            taken.add(cell)
            out.append({"cell": list(cell), "behavior": behavior})

    def wanted(piece):
        """The zone's cell where FireRed had `piece`, by the nearest piece that stands in both."""
        anchor = min(marks, key=lambda m: (abs(m[0][0] - piece[0][0]) + abs(m[0][1] - piece[0][1]), m), default=(piece[0], piece[0]))
        return anchor[1][0] + piece[0][0] - anchor[0][0], anchor[1][1] + piece[0][1] - anchor[0][1]

    def own_of(behavior, piece):
        return near_own(theirs[behavior], wanted(piece)) if behavior == PHONE else theirs[behavior]

    rest = []
    for behavior, piece in sorted(pieces, key=lambda p: (anchors._met(fr_far, p[1][0]), p[1][0][1], p[1][0][0])):
        sides = sides_of(behavior, piece, True)
        here = [c for c in own_of(behavior, piece) - taken if _beside(c, floor, sides)]
        if here:  # a piece of its kind, the pieces in the order met from the way in
            put(behavior, piece, min(here, key=lambda c: ((behavior in ON_A_WALL or behavior == 0x86) and c not in middles, c not in answers, anchors._met(far, c), c[1], c[0])), theirs[behavior], sides)
        else:
            rest.append((behavior, piece))
    for behavior, piece in rest:  # no piece of its kind: the nearest shut cell to where it stood, off the furniture of another kind if it can be
        sides = sides_of(behavior, piece, False)
        want = wanted(piece)
        own_ = own_of(behavior, piece)
        pool = shut - named
        if behavior == COMPUTER and any(abs(c[0] - want[0]) + abs(c[1] - want[1]) <= NEAR_DESK and _beside(c, floor, sides) for c in shut - taken - covered - walls):
            desk = True      # a free cell by where FireRed had it: the computer stands there with its desk
        else:
            desk = False
        if faces and behavior in HANG and not own_ and not desk and (behavior != PHONE or any(abs(want[1] + 0.5 - f["z"]) <= NEAR for f in faces)):
            # a telephone moves along the wall from what hangs there, never over or under it
            clear = faces if behavior != PHONE else [dict(f, taken=[[b[0] - PHONE_GAP, b[1] + PHONE_GAP, 0.0 if b[2] > 0 else b[2], f["top"] if b[2] > 0 else b[3], *b[4:]] for b in f["taken"]]) for f in faces]
            found = hang.place(clear, want, HANG[behavior], grid, taken, hung)
            if found:
                rect, z, act, walked, instead = found
                hung.append((rect, z))
                taken.add(act)
                out.append({"cell": list(act), "behavior": behavior, "hang": [*rect, z], "from": list(walked), **({"instead_of": instead} if instead else {})})
                continue
        if own_:  # the room has its own behind its furniture: read from in front of it, FireRed's not laid again
            want, sides, pool = min(own_, key=lambda c: (c[1], c[0])), list(anchors.STEPS), shut
        elif behavior in ON_A_WALL:  # onto a wall's face, never onto furniture
            pool -= covered
        elif behavior in SMALL:  # onto a table's top, where the room has one
            planted = {tuple(c) for f in furniture if PLANTS & set(re.findall("[a-z]+", f["name"].lower().split("/")[-1])) for c in f["cells"]}
            pool = holders(furniture) & shut or (pool - planted) or pool
        cell = min((c for c in shut - taken if _beside(c, floor, sides)),
                   key=lambda c: (c in seats and not own_, behavior in ON_A_WALL and c in doors, behavior in ON_A_WALL and not own_ and unbacked(c), c not in pool, behavior in HUNG and c in busy, abs(c[0] - want[0]) + abs(c[1] - want[1]), c[0] != want[0], c[1], c[0]), default=None)  # in its column: in front
        if cell is None:
            left.append({"behavior": behavior, "from": list(piece[0])})
        else:
            first = len(out)
            put(behavior, piece, cell, pool, sides)
            if faces and behavior == PHONE and not own_:      # no wall near (W4): on what stands there
                for row in out[first:]:
                    row["on_top"] = True
    return out, left
