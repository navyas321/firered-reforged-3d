"""What a script opens or shuts (the game's `gates`): the FireRed cells its set-tile commands change the walking of, side by side as one
gate on the zone's cells, with the zone's own piece that stands there; a gate with no piece says so (`model` None)."""
import collections
import itertools
import json
import os
import re

import anchors
import close
import rooms
import things
import walks
import zone_form

PIECES = ("door", "wall", "curtain", "gimmick")  # the zone's object models that shut a way
NEAR = 2
MANSION = ("pokemon_mansion_1f", "pokemon_mansion_2f", "pokemon_mansion_3f", "pokemon_mansion_b1f")
REACH = 4  # cells round the matched ones a gate is set in
# What FireRed shows where Let's Go has no piece, by the place's second tileset: seat 2 makes it (nothing shuts unseen, nothing dropped).
MAKES = {"cave": "rock_barrier", "mart": "counter", "vermilion_gym": "electric_beam", "silph_co": "shutter",
         "cinnabar_gym": "gym_barrier", "pokemon_mansion": "mansion_gate", "pokemon_league": "league_door",
         "sevii_islands_123": "rock_barrier", "sevii_islands_67": "rock_barrier"}


def made(tilesets):
    return next((MAKES[t.split("/")[-1]] for t in tilesets or () if t.split("/")[-1] in MAKES), "barrier")


def doorways(spots, ground):
    """The cells of each of the zone's own shutting doors: the walked run through the door spot's cell along the door's length (turned a
    quarter it runs north and south), wall to wall, where that is two cells at most; else the spot's cell and the one north or west of it."""
    out = []
    for s in spots:
        if s["kind"] == "object" and "door01" in str(s.get("model")) and s.get("conditioned"):
            x, z = s["cell"]
            dx, dz = (0, 1) if s.get("turn") == 90.0 else (1, 0)
            run = {(x, z)} & set(ground)
            for way in (-1, 1):
                k = 1
                while run and k < 4 and (x + way * k * dx, z + way * k * dz) in ground:
                    run.add((x + way * k * dx, z + way * k * dz))
                    k += 1
            out.append(run if 0 < len(run) <= 2 else {c for c in ((x, z), (x - dx, z - dz)) if c in ground})
    return out


def _joined(cells):
    """`cells` as its parts, each of cells side by side."""
    left, out = set(cells), []
    while left:
        stack = [min(left)]
        left.discard(stack[0])
        for x, y in stack:
            for n in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if n in left:
                    left.discard(n)
                    stack.append(n)
        out.append(set(stack))
    return out


def _sides(doors, ground, warps):
    """For each of `doors`, what the rooms beside it are with every door shut: (where the room's ways lead, how many doors it has)."""
    beside = lambda room, cells: any(n in room for x, y in cells for n in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)))
    told = []
    for room in _joined(set(ground) - set().union(set(), *doors)):
        leads = frozenset(to for c, to in warps if c in room or beside(room, [c]))
        told.append((room, (leads, sum(1 for d in doors if beside(room, d)))))
    return [[what for room, what in told if beside(room, d)] for d in doors]


def pair_doors(flags, walked, warps, own, ground, own_warps, some=False):
    """A key door stands in the room's own doorway. `flags`: {FireRed cell: the flag that opens it}; `walked` and `warps` ([(cell, the
    place it leads to)]) are FireRed's; `own` (doorways()), `ground` and `own_warps` the zone's. Each FireRed door takes the doorway whose two rooms read as its own (where their ways lead, how many doors they
    have), rooms that read alike by where the door lies in its own floor's span (FireRed's cells and the zone's differ in count).
    -> what lay() takes as `said`, or {} where the zone has not one doorway for each door."""
    doors = []
    for flag in sorted(set(flags.values())):
        doors += sorted(_joined(c for c, f in flags.items() if f == flag), key=min)
    if not doors or not own or len(doors) != len(own) and not some:
        return {}
    theirs, ours = _sides(doors, walked, warps), _sides(own, ground, own_warps)

    def apart_by(a, b):
        one = lambda x, y: len(x[0] ^ y[0]) + abs(x[1] - y[1])
        if some and len(b) < len(a):      # the floor goes round this shutter (a cell the maker shuts later): its one room tells nothing
            return 100 * (len(a) - len(b))
        return min(sum(map(one, a, order)) for order in (b, b[::-1])) + 100 * abs(len(a) - len(b))

    def at(cells, floor):
        span = lambda i: (min(c[i] for c in floor), max(c[i] for c in floor))
        return [(sum(c[i] for c in cells) / len(cells) - span(i)[0]) / max(1, span(i)[1] - span(i)[0]) for i in (0, 1)]

    def far(d, o):
        return sum(abs(a - b) for a, b in zip(at(d, walked), at(o, ground)))

    # each door one doorway and each doorway one door; with `some`, those over stay unpaired
    fits = ([(i, j) for i, j in enumerate(p)] for p in itertools.permutations(range(len(own)), len(doors))) if len(doors) <= len(own) else \
        ([(i, j) for j, i in enumerate(p)] for p in itertools.permutations(range(len(doors)), len(own)))
    best = min(fits, key=lambda pairs: (sum(apart_by(theirs[i], ours[j]) for i, j in pairs), sum(far(doors[i], own[j]) for i, j in pairs)))
    out = {}
    for i, j in best:
        row = {"cells": [list(x) for x in sorted(own[j], key=lambda x: (x[1], x[0]))]}
        out.update({c: row for c in doors[i]})
    return out


def by_rooms(place, zone, opened, walked, zones_of):
    """pair_doors() of a place and its zone: `opened` what its on-load script opens by cell (walks.opened), `zones_of` {FireRed place: its zones}."""
    sides = {}
    for o in opened.values():
        sides.setdefault(o.get("flag"), set()).add(o.get("set"))
    # a key opens its doors and no others; a flag that opens some as it shuts the rest is a switch's (the Mansion's statues), laid as gates
    flags = {c: o["flag"] for c, o in opened.items() if "flag" in o and len(sides[o["flag"]]) == 1}
    ground = {(x, z) for z, row in enumerate(zone.get("cells", ())) for x, c in enumerate(row) if c in ".~"}
    named_by = {z: m for m, zones in zones_of.items() for z in zones}
    own_warps = [(tuple(c), named_by.get(d["to"], d["to"])) for d in zone.get("doors", ()) for c in d["cells"]]
    warps = [(tuple(w["at"]), w["map"]) for w in place.get("warps", ())]
    shutters = doorways(zone.get("spots", ()), ground)
    got = pair_doors(flags, walked, warps, shutters, ground, own_warps)
    switch = {c: (o["flag"], o.get("set")) for c, o in opened.items() if "flag" in o and len(sides[o["flag"]]) > 1}
    if switch:      # a switch gate is the door between two rooms: Let's Go's shutter between the same two wears it
        theirs = {to for _, to in own_warps}
        made = [at for at, to in warps if to not in theirs]      # a landing or door of ours says nothing of its room
        rows = pair_doors(switch, walked, warps, shutters, ground, own_warps, some=True)
        got.update({c: dict(row, made=made) for c, row in rows.items()})
    return got


def together(piece, to, ground, pieces, taken, watched=()):
    """A gate is one thing: FireRed's own shape, set where most of its cells lie on the zone's ground, by the zone's own piece if it has
    one there, else nearest where its cells were matched one by one. -> {FireRed cell: zone cell}"""
    off = [(to[c][0] - c[0], to[c][1] - c[1]) for c in piece]
    mid = sorted(o[0] for o in off)[len(off) // 2], sorted(o[1] for o in off)[len(off) // 2]
    tries = set(off) | {(mid[0] + dx, mid[1] + dz) for dx in range(-REACH, REACH + 1) for dz in range(-REACH, REACH + 1)}

    wide, tall = len({x for x, _ in piece}), len({y for _, y in piece})
    along = [(1, 0)] if wide > tall else [(0, 1)] if tall > wide else [(1, 0), (0, 1)]

    def score(o):
        cells = [(x + o[0], y + o[1]) for x, y in piece]
        far = abs(o[0] - mid[0]) + abs(o[1] - mid[1])
        by = min((abs(px - x) + abs(pz - z) for px, pz in pieces for x, z in cells), default=NEAR + 1)
        had = set(cells)
        walls = sum(n not in ground for a, b in along for x, y in cells for n in ((x + a, y + b), (x - a, y - b)) if n not in had)
        return (sum(c in taken for c in cells), -sum(c in ground for c in cells), by > NEAR, -walls, sum(c in watched for c in cells), far, o[1], o[0])  # it shuts a way: its ends on the way's walls, and not in a trainer's sight

    best = min(tries, key=score)
    return {c: (c[0] + best[0], c[1] + best[1]) for c in piece}


def passage(piece, to, ground, taken, span, marks=(), walked=frozenset()):
    """A switch gate Let's Go has no shutter for: it fills a gap of our floor no wider than itself, wall to wall, whose shutting parts the floor;
    where walls already part it, it stands against such a wall and parts nothing. -> {FireRed cell: zone cell} or None (none such)."""
    wide, tall = len({x for x, _ in piece}), len({y for _, y in piece})
    long_ = max(wide, tall)
    mid = [sum(to[c][i] for c in piece) / len(piece) for i in (0, 1)]
    near = lambda run: (abs(sum(c[0] for c in run) / len(run) - mid[0]) + abs(sum(c[1] for c in run) / len(run) - mid[1]), sorted(run))
    pieces = _joined(ground)
    wide_, tall_ = span

    def onto(run):      # each cell of FireRed's gate to the run's cell in its own column (or row): a gate two deep shuts one row
        along = 0 if len({x for x, _ in run}) > 1 or len(run) == 1 else 1
        order = sorted({c[along] for c in piece})
        return {c: run[min(order.index(c[along]), len(run) - 1)] for c in piece}
    steps = ((1, 0), (0, 1))
    gaps = []
    for x, y in ground:
        for dx, dy in steps:
            if (x - dx, y - dy) in ground:
                continue
            run = []
            while (x + dx * len(run), y + dy * len(run)) in ground:
                run.append((x + dx * len(run), y + dy * len(run)))
            ends = [(x - dx, y - dy), (x + dx * len(run), y + dy * len(run))]      # between two walls of the floor, not the grid's edge
            if not all(0 <= a < wide_ and 0 <= b < tall_ for a, b in ends):
                continue
            if len(run) <= long_ and not set(run) & taken and len(_joined(ground - set(run))) > len(pieces):
                gaps.append(run)
    # it parts what FireRed's parts and nothing else: `marks` [(FireRed's cell, ours)] of everything laid
    def apart(floor, cells):
        parts_ = _joined(floor)
        return [{i for i, p in enumerate(parts_) for dx, dy in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)) if (x + dx, y + dy) in p} for x, y in cells]

    def parted(floor, shut, cells):
        was, now = apart(floor, cells), apart(floor - shut, cells)
        return {(i, j) for i in range(len(cells)) for j in range(i) if was[i] & was[j] and not now[i] & now[j]}
    theirs = parted(set(walked) | set(piece), set(piece), [f for f, _ in marks]) if marks else set()
    wrong = lambda run: len(theirs ^ parted(set(ground), set(run), [m for _, m in marks])) if marks else 0
    if gaps and not marks:
        return onto(sorted(min(gaps, key=lambda r: (len(r),) + near(r))))
    other = {c: i for i, p in enumerate(pieces) for c in p}
    walls = []      # runs along a wall that has another piece of the floor past it
    for x, y in ground:
        for dx, dy in steps:
            run = [(x + dx * i, y + dy * i) for i in range(long_)]
            if not all(c in ground and c not in taken for c in run):
                continue
            for side in ((dy, dx), (-dy, -dx)):
                past = [(a + 2 * side[0], b + 2 * side[1]) for a, b in run]
                if all((a + side[0], b + side[1]) not in ground for a, b in run) and (marks or all(other.get(c, other[run[0]]) != other[run[0]] for c in past)):
                    if len(_joined(ground - set(run))) == len(pieces):
                        walls.append(run)
    if marks:      # fewest things parted otherwise than FireRed's, then a gap before a stretch of wall
        both = [(0, r) for r in gaps] + [(1, r) for r in walls]
        return onto(sorted(min(both, key=lambda t: (wrong(t[1]), t[0], len(t[1])) + near(t[1]))[1])) if both else None
    if walls:
        return onto(sorted(min(walls, key=near)))
    return None


def marks(place, cells):
    """[(FireRed's cell, ours)] of every laid event, for passage()."""
    at = {"npc:%d" % n["local_id"]: tuple(n["at"]) for n in place.get("npcs", [])}
    out = []
    for ident, made_ in cells.items():
        kind, _, rest = ident.partition(":")
        fr = at.get(ident) if kind == "npc" else tuple(map(int, rest.split(","))) if kind in ("sign", "hidden", "warp") else None
        if fr:
            out.append((fr, tuple(made_)))
    return out


def across(cells, ground):
    """A door's cells reach the walls of its passage: each row of it (the longer way) goes on over walked ground until it meets what is
    not, at most REACH cells further; as they were where a row meets no wall so near (a door in an open room is as FireRed has it)."""
    axis = 0 if len({x for x, _ in cells}) >= len({y for _, y in cells}) else 1
    step = (1, 0) if axis == 0 else (0, 1)
    out = set()
    for line in {c[1 - axis] for c in cells}:
        row = sorted((c for c in cells if c[1 - axis] == line), key=lambda c: c[axis])
        grown = list(row)
        for way, end in ((-1, row[0]), (1, row[-1])):
            at = (end[0] + way * step[0], end[1] + way * step[1])
            while at in ground and len(grown) <= len(row) + REACH:
                grown.append(at)
                at = (at[0] + way * step[0], at[1] + way * step[1])
        if len(grown) > len(row) + REACH:
            return cells
        out.update(grown)
    return sorted(out, key=lambda c: (c[1], c[0]))


def starts_shut(opens, shut_cells):
    """Whether a gate stands at a new game: no flag set, every variable 0, no trainer beaten. `opens`: what is true when it is open (each of
    its cells' conditions); with none, `shut_cells`: whether FireRed's own layout shuts a cell of it."""
    if not opens:
        return shut_cells
    ops = {"==": lambda v: 0 == v, "!=": lambda v: 0 != v, "<": lambda v: 0 < v, ">=": lambda v: 0 >= v, "<=": lambda v: 0 <= v, ">": lambda v: 0 > v}
    now = lambda o: not o["set"] if "flag" in o else ops[o["op"]](o["value"]) if "var" in o else False
    return not all(now(o) for o in opens)


def signs_on_doors(layer):
    """A sign FireRed lays on a door's cell (Silph Co.'s card key doors are read by one on each cell) lies on that cell of the laid door, where
    `named` says the cell went: pressing A at the shut door finds it. -> how many moved; changes layer["cells"]."""
    to = {(n[0], n[1]): [n[2], n[3]] for n in layer.get("named", [])}
    shut = {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
    moved = 0
    for ident, at in layer.get("cells", {}).items():
        if ident.startswith("sign:"):
            cell = to.get(tuple(map(int, ident[5:].split(","))))
            if cell and tuple(cell) in shut and cell != at:
                layer["cells"][ident] = list(cell)
                moved += 1
    return moved


def mark_ours(world):
    """`ours: true` on every piece a written layer places: a made gate (one with no Let's Go model), a blocked thing, a made door
    and the PC. A gate that is Let's Go's own piece on its own spot carries none."""
    folder = os.path.join(world, "layers")
    for name in sorted(os.listdir(folder)):
        path = os.path.join(folder, name)
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
        for layer in [data] + data.get("also", []):
            placed = [g for g in layer.get("gates", []) if not g.get("model")] + layer.get("blocked", []) + layer.get("doors_made", [])
            for piece in placed + ([layer["pc"]] if layer.get("pc") else []):
                piece["ours"] = True
        with open(path, "w", encoding="utf-8") as f:
            json.dump(data, f, separators=(",", ":"))


def signs_on_doors_of(world):
    """signs_on_doors over every written layer of the world. -> how many signs moved."""
    folder, total = os.path.join(world, "layers"), 0
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            data = json.load(f)
        moved = sum(signs_on_doors(layer) for layer in [data] + data.get("also", []))
        if moved:
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
        total += moved
    return total


def off_gates(layer, place, zone):
    """Nobody and nothing is laid on a gate's own cell unless FireRed has it on one: it is drawn inside the shutter or the door. One the
    pairing set there takes the nearest free floor that is reached from the place's own ways with every gate shut, shutting no way itself.
    A counter is furniture its keeper stands at. -> [(id, from, to)]; changes layer["cells"]."""
    gates = [g for g in layer.get("gates", []) if g.get("make") != "counter"]
    shut = {tuple(c) for g in gates for c in g["cells"]}
    back = {(n[2], n[3]): (n[0], n[1]) for n in layer.get("named", [])}
    theirs = {back[c] for c in shut if c in back}
    at = {"npc:%d" % n["local_id"]: tuple(n["at"]) for n in place.get("npcs", [])}
    at.update({"hidden:%d,%d" % tuple(h["at"]): tuple(h["at"]) for h in place.get("hidden_items", [])})
    cells = {i: tuple(c) for i, c in layer.get("cells", {}).items()}
    there = [i for i in sorted(cells) if cells[i] in shut and i in at and at[i] not in theirs and i not in layer.get("hand", ())]
    if not there:
        return []
    walked = {(x, y) for y, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
    walked -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
    floor, moved = walked - shut, []
    ways = {i: {c} for i, c in cells.items() if i.startswith("warp:")}
    for ident in there:
        others = {c for i, c in cells.items() if i != ident and not i.startswith("warp:")}
        reached = set().union(set(), *(anchors.distances(floor - others, w) for w, in ways.values() if w in floor))
        goals = dict(ways, **{i: {(x + dx, y + dy) for dx, dy in anchors.STEPS} for i, (x, y) in cells.items() if i != ident and i.startswith(("npc:", "hidden:", "sign:"))})
        x, y = cells[ident]
        for c in sorted(reached - others - {w for w, in ways.values()}, key=lambda c: (abs(c[0] - x) + abs(c[1] - y), c[1], c[0])):
            if not close.shuts_a_way(floor - others, goals, c):
                moved.append((ident, list(cells[ident]), list(c)))
                cells[ident], layer["cells"][ident] = c, list(c)
                layer.get("spots", {}).pop(ident, None)
                break
    return moved


def mansion_shut(maps, field):
    """{(pressed, floor): FireRed's cells shut in that state} of the Pokemon Mansion: at rest the layout's own, pressed what each floor's
    switch sets."""
    out = {}
    for name, script in zip(MANSION, ("1F", "2F", "3F", "B1F")):
        place, tiles = maps[name], {}
        size = len(place["tiles"][0]), len(place["tiles"])
        walks._explore(field, field["labels"]["PokemonMansion_EventScript_PressSwitch_" + script], (0, 0), None, {}, size, {}, set(), set(), tiles=tiles)
        ground = zone_form.fr_grid(place)[0]
        out[False, name] = {c for c in tiles if c not in ground}
        out[True, name] = {c for c, bits in tiles.items() if (1 in bits) or (0 not in bits and c not in ground)}
    return out


def _runs(floor, long_, taken):
    """Every straight run of `floor` no longer than `long_` that shuts a way (wall to wall) or lies along a wall."""
    out, was = [], len(rooms.parts(floor))
    for x, y in sorted(floor):
        for dx, dy in ((1, 0), (0, 1)):
            run = []
            while len(run) < long_ and (x + dx * len(run), y + dy * len(run)) in floor - taken:
                run.append((x + dx * len(run), y + dy * len(run)))
                before, after = (x - dx, y - dy), (x + dx * len(run), y + dy * len(run))
                if before not in floor and after not in floor:      # alone it may part nothing: there may be two ways
                    out.append((tuple(run), True))
                elif any(all((a + i * dy, b + i * dx) not in floor for a, b in run) for i in (1, -1)) and len(rooms.parts(floor - set(run))) == was:
                    out.append((tuple(run), False))
    return out


def settle(layer, place, zone, theirs):
    """The last mover of a place with switch gates (D-1957, D-1962): in each state the made floor falls into FireRed's rooms, judged with all
    gates at once, and no thing leaves its room. `theirs`: FireRed's walked cells with the switch off and on. A cut is weighed by what never
    moves (the stairs and doors that take the player, the statues): gates of our own make are moved, a way still open gets a barrier more,
    a gate left over stands in its empty hall; then each thing goes to its room's piece. Changes layer. -> [(what, from, to)]."""
    walked = {(x, y) for y, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
    walked -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
    at = {"npc:%d" % n["local_id"]: tuple(n["at"]) for n in place.get("npcs", [])}
    cells = {i: tuple(c) for i, c in layer.get("cells", {}).items()}
    for ident in cells:
        kind, _, rest = ident.partition(":")
        if kind in ("sign", "hidden", "warp"):
            at[ident] = tuple(map(int, rest.split(",")))
    ids = sorted(i for i in cells if i in at)
    doors = {"warp:%d,%d" % tuple(w["at"]) for w in place.get("warps", []) if anchors.fires(place, w)}      # Let's Go's own never move
    statues = {"sign:%d,%d" % tuple(s["at"]) for s in place.get("signs", []) if str(s.get("script", "")).endswith("Statue")}
    fixed = [i for i in ids if i in doors or i in statues]
    there = lambda pieces, c: rooms.of(c, pieces)
    fr_state = [rooms.parts(floor) for floor in theirs]
    joined = [{(a, b): bool(there(fr_state[n], at[a]) & there(fr_state[n], at[b])) for k, a in enumerate(fixed) for b in fixed[:k]} for n in (0, 1)]
    gates_ = layer.get("gates", [])
    closed = lambda g, on: any(o.get("set", on) != bool(on) for o in g.get("opens", ()))
    things = {cells[i] for i in fixed}

    def wrong(list_):
        total = 0
        for on in (0, 1):
            pieces = rooms.parts(walked - {tuple(c) for g in list_ if closed(g, on) for c in g["cells"]})
            where = {i: there(pieces, cells[i]) for i in fixed}
            total += sum(bool(where[a] & where[b]) != same for (a, b), same in joined[on].items())
        return total

    every_room = rooms.parts(theirs[0] & theirs[1])
    members = collections.Counter(min(there(every_room, at[i]), default=None) for i in ids)

    def cramped(list_):
        """How many things a room's piece has no cell for."""
        pieces = rooms.parts(walked - {tuple(c) for g in list_ if g.get("opens") for c in g["cells"]})
        return sum(max(0, members[min(there(every_room, at[i]), default=None)] - len(pieces[p])) for i in fixed for p in there(pieces, cells[i]))

    movable = [g for g in gates_ if g.get("make") and not g.get("spot") and g.get("opens")]
    switched = [g for g in gates_ if g.get("opens")]
    if not switched:
        return []
    long_ = max([3] + [len(g["cells"]) for g in switched])
    runs = _runs(walked, long_, things)
    back = {}
    for row in layer.get("named", []):
        back.setdefault((row[2], row[3]), []).append(row)
    order = {id(g): min((tuple(row[:2]) for c in g["cells"] for row in back.get(tuple(c), ())), default=(0, 0)) for g in movable}
    start = {id(g): [tuple(c) for c in g["cells"]] for g in movable}
    middle = lambda run: (sum(c[0] for c in run) / len(run), sum(c[1] for c in run) / len(run))
    away = lambda run, g: sum(abs(a - b) for a, b in zip(middle(run), middle(start[id(g)])))

    open_floor = rooms.parts(walked)

    def wall(g):
        """The cells that lie across a wall from the other room, where Let's Go's walls already part all this gate parts; else None."""
        on = int(bool(g["opens"][0].get("set", True)))
        apart = [(a, b) for (a, b), same in joined[on].items() if same and not joined[1 - on][a, b]]
        if not apart or any(there(open_floor, cells[a]) & there(open_floor, cells[b]) for a, b in apart):
            return None
        sides = [set().union(*(open_floor[p] for i in pair for p in there(open_floor, cells[i]))) for pair in zip(*apart)]
        return {c for c in walked for dx, dy in anchors.STEPS for near, far in ((0, 1), (1, 0))
                if c in sides[near] and (c[0] + dx, c[1] + dy) not in walked and (c[0] + 2 * dx, c[1] + 2 * dy) in sides[far]}

    def cost(g, run, gap):
        beside = wall(g)
        was, g["cells"] = g["cells"], [list(c) for c in run]
        used = {tuple(c) for h in gates_ if h is not g for c in h["cells"]}
        # gates of one sense keep FireRed's order along the floor
        crossed = sum((order[id(g)] < order[id(h)]) != (middle(run) < middle([tuple(c) for c in h["cells"]]))
                      for h in movable if h is not g and h["opens"] == g["opens"])
        got = (wrong(gates_), cramped(gates_), bool(set(run) & used), crossed, not gap and not any(
            (a + dx, b + dy) not in walked for a, b in run for dx, dy in anchors.STEPS),
               beside is not None and not set(run) <= beside, away(run, g), len(run), run)
        g["cells"] = was
        return got

    for _ in range(4):
        changed = False
        for g in sorted(movable, key=lambda g: order[id(g)]):
            now = tuple(tuple(c) for c in g["cells"])
            gap = any(r == now and shuts for r, shuts in runs)
            best = min([(cost(g, now, gap), now)] + [(cost(g, r, shuts), r) for r, shuts in runs])
            if best[1] != now:
                g["cells"], changed = [list(c) for c in best[1]], True
        if not changed:
            break
    while True:      # a way between the two rooms still open: the same FireRed gate takes a barrier more
        score = wrong(gates_)
        senses = list({json.dumps(g["opens"], sort_keys=True): g for g in switched}.values())      # the shutter's gate too takes barriers
        more = [(wrong(gates_ + [dict(g, cells=[list(c) for c in r])]), len(r), r, i) for i, g in enumerate(senses) for r, shuts in runs
                if shuts and not set(r) & {tuple(c) for h in gates_ for c in h["cells"]}]
        best = min(more, default=None)
        if not best or best[0] >= score:
            break
        gates_.append({"cells": [list(c) for c in best[2]], "make": "mansion_gate", "opens": senses[best[3]]["opens"]})
    theirs_gates = _joined((theirs[0] | theirs[1]) - (theirs[0] & theirs[1]))
    for g in movable:      # a gate that parts nothing fixed stands in its empty hall, against the wall toward the other room, at FireRed's length
        rest = [h for h in gates_ if h is not g]
        fr = next((f for f in theirs_gates if any(tuple(row[:2]) in f for c in g["cells"] for row in back.get(tuple(c), ()))), None)
        if not fr or wrong(rest) > wrong(gates_):
            continue
        length = max(len({x for x, _ in fr}), len({y for _, y in fr}))
        pieces = rooms.parts(walked - {tuple(c) for h in rest if h.get("opens") for c in h["cells"]})
        halls = [p for p in pieces if not p & things]
        known = set().union(set(), *(p for p in pieces if p & things))
        found = []
        for run, _ in _runs(walked, length, {tuple(c) for h in rest for c in h["cells"]} | things):
            if len(run) != length or not any(set(run) <= h for h in halls) or not known:
                continue
            x, y = middle(run)
            to = min(known, key=lambda c: (abs(c[0] - x) + abs(c[1] - y), c))
            dx, dy = ((1 if to[0] > x else -1), 0) if abs(to[0] - x) >= abs(to[1] - y) else (0, (1 if to[1] > y else -1))
            against = sum((a + dx, b + dy) not in walked for a, b in run)
            if against:
                found.append((-against, abs(to[0] - x) + abs(to[1] - y), run))
        if found:
            g["cells"] = [list(c) for c in min(found)[2]]
    moved = []
    for g in movable:
        if [tuple(c) for c in g["cells"]] != start[id(g)]:
            moved.append(("gate", [list(c) for c in start[id(g)]], g["cells"]))
            for k, c in enumerate(start[id(g)]):
                for row in back.get(c, ()):
                    row[2], row[3] = g["cells"][min(k, len(g["cells"]) - 1)]
    # things: each into the piece of its own FireRed room, every switch gate shut
    every = {tuple(c) for g in gates_ if g.get("opens") for c in g["cells"]}
    fr_rooms, pieces = rooms.parts(theirs[0] & theirs[1]), rooms.parts(walked - every)
    room_of = {i: min(there(fr_rooms, at[i]), default=None) for i in ids}
    home, held = {}, {}      # a room's made piece: where its fixed things are; else across its own gate's doorway from a room known
    for room in range(len(fr_rooms)):
        votes = collections.Counter(p for i in fixed if room_of[i] == room for p in there(pieces, cells[i]))
        free = [p for p in votes if p not in held]
        if free:
            home[room] = min(free, key=lambda p: (-votes[p], -len(pieces[p]), p))
            held[home[room]] = room
    beside = lambda cells_: {(x + dx, y + dy) for x, y in cells_ for dx, dy in anchors.STEPS}
    changed = True
    while changed:
        changed = False
        for fr in theirs_gates:
            border = [r for r, floor in enumerate(fr_rooms) if beside(fr) & floor]
            made = {tuple(c) for g in gates_ if any(tuple(row[:2]) in fr for c_ in g["cells"] for row in back.get(tuple(c_), ())) for c in g["cells"]}
            if not any(r in home for r in border):
                continue
            for r in border:
                free = [p for p, piece in enumerate(pieces) if p not in held and beside(made) & piece]
                if r not in home and free:
                    home[r] = max(free, key=lambda p: (len(pieces[p]), -p))
                    held[home[r]] = r
                    changed = True
    talk = lambda c: {(c[0] + dx, c[1] + dy) for dx, dy in anchors.STEPS}
    for ident in ids:
        room = room_of[ident]
        if ident in fixed or room not in home or there(pieces, cells[ident]) == {home[room]}:
            continue
        others = {c for i, c in cells.items() if i != ident}
        goals = {i: {c} if i.startswith("warp:") else talk(c) for i, c in cells.items() if i != ident}
        floor = walked - every - {c for i, c in cells.items() if i != ident and i.startswith("npc:")}
        x, y = cells[ident]
        for c in sorted(pieces[home[room]] - others, key=lambda c: (abs(c[0] - x) + abs(c[1] - y), c[1], c[0])):
            if there(pieces, c) == {home[room]} and not close.shuts_a_way(floor, goals, c):
                moved.append((ident, list(cells[ident]), list(c)))
                cells[ident], layer["cells"][ident] = c, list(c)
                layer.get("spots", {}).pop(ident, None)
                break
    return moved


def freed(layer, zone, ident, wanted):
    """`ident` takes the nearest free floor that is walked to in every state FireRed reaches it (`wanted`: [our reached cells] of each), one
    cell beside it or on it, shutting no way. -> (id, from, to), or None; changes layer["cells"]."""
    cells = {i: tuple(c) for i, c in layer["cells"].items()}
    shut = {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
    walked = {(x, y) for y, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
    walked -= {tuple(b["cell"]) for b in layer.get("blocked", [])} | shut
    talk = lambda c: {(c[0] + dx, c[1] + dy) for dx, dy in anchors.STEPS}
    others = {c for i, c in cells.items() if i != ident}
    goals = {i: {c} if i.startswith("warp:") else talk(c) for i, c in cells.items() if i != ident}
    floor = walked - {c for i, c in cells.items() if i != ident and i.startswith("npc:")}
    x, y = cells[ident]
    for c in sorted(walked - others, key=lambda c: (abs(c[0] - x) + abs(c[1] - y), c[1], c[0])):
        if all(c in got and talk(c) & got for got in wanted) and not close.shuts_a_way(floor, goals, c):
            old, layer["cells"][ident] = list(cells[ident]), list(c)
            layer.get("spots", {}).pop(ident, None)
            return ident, old, list(c)
    return None


def freed_of(world, maps, field, data):
    """What FireRed reaches of the Mansion in a state of its switches, the made floors reach in that state: a ball or a sign that a gate of
    ours (Let's Go's own shutter among them) shuts off where FireRed's leaves it free is moved to the side that is walked to. -> report
    lines."""
    import reach
    if not all(n in maps for n in MANSION):
        return []
    _, _, zones, layers = things.read(world, data)
    mine = [x for x in layers if x["firered"] in MANSION]
    if not mine:
        return []
    targets = {(m, n["local_id"]) for m in MANSION for n in maps[m].get("npcs", [])}
    cut = mansion_shut(maps, field)
    states = []
    for pressed in (False, True):
        floors, jumps, starts = reach.their_world(maps, field, targets)
        for n in MANSION:
            floors[n] = (floors[n][0] - cut[pressed, n], floors[n][1])
        theirs = reach.flood(floors, jumps, starts)
        floors, jumps, starts = reach.our_world(maps, zones, layers, targets)
        closed = {(x["zone"], tuple(c)) for x in layers for g in x.get("gates", [])
                  if any(o.get("set", pressed) != pressed for o in g.get("opens", ())) or (g.get("shut") and not g.get("opens")) for c in g["cells"]}
        ours = reach.flood({n: ({c for c in cells if (n, c) not in closed}, ledges) for n, (cells, ledges) in floors.items()}, jumps, starts)
        states.append((theirs, ours))
    out = []
    for layer in mine:
        name, zone = layer["firered"], layer["zone"]
        npcs = {n["local_id"]: tuple(n["at"]) for n in maps[name].get("npcs", [])}
        moved = []
        for ident, cell in sorted(layer["cells"].items()):
            kind, _, rest = ident.partition(":")
            at = npcs.get(int(rest)) if kind == "npc" else tuple(map(int, rest.split(","))) if kind in ("sign", "hidden") else None
            if at is None:
                continue
            here = reach.talked_from(tuple(cell))
            wanted = [ours for theirs, ours in states if any((name, c) in theirs for c in reach.talked_from(at))]
            if all(any((zone, c) in ours for c in here) for ours in wanted):
                continue
            got = freed(layer, zones[zone], ident, [{c for z, c in ours if z == zone} for ours in wanted])
            if got:
                moved.append(got)
        if moved:
            path = os.path.join(world, "layers", "%s.json" % zone)
            with open(path, encoding="utf-8") as f:
                raw = json.load(f)
            for one in [raw] + raw.get("also", []):
                if one.get("firered") == name:
                    for ident, _, to in moved:
                        one["cells"][ident] = to
                        one.get("spots", {}).pop(ident, None)
            with open(path, "w", encoding="utf-8", newline=chr(10)) as f:
                json.dump(raw, f, separators=(",", ":"))
            out += ["%s: %s reached again %s -> %s" % (zone, i, a, b) for i, a, b in moved]
    return out


def settle_of(world, maps, field, data):
    """`settle` over the Mansion's made floors, after every other mover. -> report lines."""
    if not all(n in maps for n in MANSION):
        return []
    _, _, zones, layers = things.read(world, data)
    cut, out = mansion_shut(maps, field), []
    for layer in layers:
        name, zone = layer["firered"], layer["zone"]
        if name not in MANSION:
            continue
        floor = zone_form.fr_grid(maps[name])[0] | cut[False, name] | cut[True, name]
        moved = settle(layer, maps[name], zones[zone], [floor - cut[False, name], floor - cut[True, name]])
        if not moved:
            continue
        path = os.path.join(world, "layers", "%s.json" % zone)
        with open(path, encoding="utf-8") as f:
            raw = json.load(f)
        for one in [raw] + raw.get("also", []):
            if one.get("firered") == name:
                one["cells"], one["gates"], one["named"] = layer["cells"], layer.get("gates", []), layer.get("named", [])
                for ident, _, _ in moved:
                    one.get("spots", {}).pop(ident, None)
        with open(path, "w", encoding="utf-8", newline=chr(10)) as f:
            json.dump(raw, f, separators=(",", ":"))
        out += ["%s: %s to its FireRed room %s -> %s" % (zone, i, a, b) for i, a, b in moved]
    return out


def off_gates_of(world, maps):
    """off_gates over every written layer of the world. -> report lines."""
    folder, out = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            data = json.load(f)
        moved = []
        for layer in [data] + data.get("also", []):
            path = os.path.join(world, "zones", "%s.json" % layer["zone"])
            if layer.get("firered") in maps and os.path.isfile(path):
                with open(path, encoding="utf-8") as f:
                    zone = json.load(f)
                moved += off_gates(layer, maps[layer["firered"]], zone)
        if moved:
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
            out += ["%s: %s off a gate's cell %s -> %s" % (name[:-5], i, a, b) for i, a, b in moved]
    return out


def apart(layer):
    """A made gate's cells that do not touch by a side are gates of their own, each drawn straight: two that touch at a corner alone were one
    piece leaning across the floor. Three or more along one diagonal are a slanted line, and stay one gate. A gate with the zone's own piece stays as it is. -> how many gates more; changes layer["gates"]."""
    out = []
    for gate in layer.get("gates", []):
        if gate.get("model"):
            out.append(gate)
            continue
        left = {tuple(c) for c in gate["cells"]}
        all_ = set(left)
        slant = lambda x, y, dx, dy: (x + dx, y + dy) in all_ and ((x - dx, y - dy) in all_ or (x + 2 * dx, y + 2 * dy) in all_)
        while left:
            part = [min(left, key=lambda c: (c[1], c[0]))]
            left.discard(part[0])
            for x, y in part:
                along = [(x + dx, y + dy) for dx in (1, -1) for dy in (1, -1) if slant(x, y, dx, dy)]
                for n in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] + along:
                    if n in left:
                        left.discard(n)
                        part.append(n)
            out.append(dict(gate, cells=[list(c) for c in sorted(part, key=lambda c: (c[1], c[0]))]))
    more = len(out) - len(layer.get("gates", []))
    if more:
        layer["gates"] = out
    return more


def apart_of(world):
    """apart over every written layer of the world. -> report lines."""
    folder, lines = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            data = json.load(f)
        more = sum(apart(layer) for layer in [data] + data.get("also", []))
        if more:
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
            lines.append("%s: %d more gates, each straight" % (name[:-5], more))
    return lines


def started(laid, named, walked):
    """The laid gates, each saying whether it stands at a new game (`shut`)."""
    back = {(n[2], n[3]): (n[0], n[1]) for n in named}
    return [dict(g, shut=starts_shut(g.get("opens"), any(back[tuple(c)] not in walked for c in g["cells"] if tuple(c) in back))) for g in laid]


def posts(tiles, named, piece, to, ground, walked):
    """What a script sets beside a gate and keeps shut (a beam's posts) stands in the way's wall past the gate's end, never on the floor: a cell
    there that shuts with nothing standing is a wall nobody sees. Moves those rows of `named`."""
    for row in named:
        c = (row[0], row[1])
        if c in walked or (row[2], row[3]) not in ground or set(tiles.get(c, ())) != {1}:
            continue
        for q in piece:
            step = (c[0] - q[0], c[1] - q[1])
            if abs(step[0]) + abs(step[1]) == 1:
                at = to[q]
                for _ in range(REACH * 2):
                    at = (at[0] + step[0], at[1] + step[1])
                    if at not in ground:
                        row[2], row[3] = at
                        break
                break


def lifted(zone, gated):
    """A room's shutters of Let's Go's that no gate wears: they stand open for good (the maker stands none)."""
    worn = {g.get("spot") for g in gated}
    return [s["id"] for s in zone.get("spots", []) if zone.get("kind") == "room" and s["kind"] == "object" and "door01" in str(s.get("model"))
            and "gym_door" not in str(s.get("model")) and s.get("conditioned") and s["id"] not in worn]


def seen_and_shut(layer, zone):
    """What a gate state shows against what it shuts, the statues' flag off and on: [("unseen", cell)] a shut cell under no drawn piece,
    [("walked through", spot, cell)] a drawn shutter over a walked cell, [("wall", cell)] a wall of ours beside a gate's doorway."""
    ground = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c in ".~"}
    ways = {s["id"]: doorways([s], ground) for s in zone.get("spots", []) if s["kind"] == "object" and "door01" in str(s.get("model")) and s.get("conditioned")}
    ways = {i: {c for way in w for c in way} for i, w in ways.items()}
    gates_, lifted = layer.get("gates", []), set(layer.get("lifted", []))
    worn = {g["spot"] for g in gates_ if g.get("spot") in ways}
    out = []
    for flag in (False, True):
        shut_now = [g for g in gates_ if any(o.get("set", flag) != flag for o in g.get("opens", ())) or (g.get("shut") and not g.get("opens"))]
        shut = {tuple(c) for g in shut_now for c in g["cells"]}
        under = {c for g in shut_now for c in (ways[g["spot"]] if g.get("spot") in ways else map(tuple, g["cells"]))}
        drawn = [i for i in ways if i not in lifted and (i not in worn or any(g.get("spot") == i for g in shut_now))]
        out += [("unseen", c) for c in sorted(shut - under)]
        out += [("walked through", i, c) for i in drawn for c in sorted(ways[i] - shut)]
    walls = {tuple(b["cell"]) for b in layer.get("blocked", []) if b.get("what") == "wall"}
    beside = {(x + dx, z + dz) for g in gates_ if g.get("spot") in ways for x, z in ways[g["spot"]] for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))}
    out += [("wall", c) for c in sorted(walls & beside)]
    return sorted(set(out), key=str)


def lay(tiles, named, zone, walked, tilesets=None, when=None, exact=False, watched=(), said=None, kept=(), marks=()):
    """`tiles`: {FireRed cell: the shut bits scripts set there}; `named`: [[FireRed x, y, zone x, z]]; `walked`: FireRed's walked cells.
    `kept`: [(FireRed cell, zone cell)] of doors and stairs: a gate lies over one only if the cell is its own in FireRed.
    A gate of more than one cell is laid as one, and `named` follows it: the script sets the cells the gate stands on.
    `said`: {a FireRed cell of a door: its row {"cells": the zone cells it stands on, "drawn": false where Let's Go's own piece is it}}."""
    to = {(n[0], n[1]): (n[2], n[3]) for n in named}
    changed = {c for c, bits in tiles.items() if c in to and any(bit in (0, 1) and bool(bit) != (c not in walked) for bit in bits)}
    ground = {(x, z) for z, row in enumerate(zone.get("cells", ())) for x, c in enumerate(row) if c in ".~"}
    doors = [tuple(s["cell"]) for s in zone["spots"] if s["kind"] == "object" and any(word in str(s.get("model")) for word in PIECES)]
    out, worn = [], set()
    ways = {}
    for o in (when or {}).values():
        ways.setdefault(o.get("flag"), set()).add(o.get("set"))
    switch = {c for c, o in (when or {}).items() if o.get("flag") is not None and len(ways[o["flag"]]) > 1}
    while changed:
        piece = [min(changed)]
        changed.discard(piece[0])
        for x, y in piece:
            for n in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if n in changed:
                    changed.discard(n)
                    piece.append(n)
        row = next(((said or {})[c] for c in piece if c in (said or {})), None)
        if row:
            own = [tuple(c) for c in row["cells"]]
            for n in named:
                if (n[0], n[1]) in piece:
                    n[2], n[3] = own[min(sorted(piece).index((n[0], n[1])), len(own) - 1)]
            to.update({c: own[min(i, len(own) - 1)] for i, c in enumerate(sorted(piece))})
        lone = not row and set(piece) <= switch      # no shutter of Let's Go's: its own piece, in the gap, borrowing none
        rows_ = zone.get("cells") or [""]
        gap = passage(piece, to, ground, {z for c, z in to.items() if c not in piece} | {z for at, z in kept if at not in piece},
                      (len(rows_[0]), len(rows_)), marks, walked) if lone else None
        if gap:
            for n in named:
                if (n[0], n[1]) in gap:
                    n[2], n[3] = gap[(n[0], n[1])]
            to.update(gap)
        elif len(piece) > 1 and not exact and not row:
            moved = together(piece, to, ground, doors, {z for c, z in to.items() if c not in piece} | {z for at, z in kept if at not in piece}, watched)
            for n in named:
                if (n[0], n[1]) in moved:
                    n[2], n[3] = moved[(n[0], n[1])]
            to.update(moved)
        cells = sorted({tuple(c) for c in row["cells"]} if row else {to[c] for c in piece}, key=lambda c: (c[1], c[0]))
        near = [(min(abs(s["cell"][0] - x) + abs(s["cell"][1] - z) for x, z in cells), s["id"], s) for s in zone["spots"]
                if s["kind"] == "object" and any(word in str(s.get("model")) for word in PIECES) and s["id"] not in worn]
        gate = {"cells": [list(c) for c in cells], "model": None}
        if row and row.get("drawn") is False:
            pass
        elif near and not lone and min(near)[0] <= (0 if row else NEAR):
            s = min(near)[2]
            gate.update(model=s["model"], spot=s["id"], at=s.get("at"), turn=s.get("turn", 0))
            door = [c for way in doorways([s], ground) for c in way]
            if door and not row:      # Let's Go's own shutter shuts its doorway and no more: FireRed's row says which door and state
                worn.add(s["id"])
                door.sort(key=lambda c: (c[1], c[0]))
                gate["cells"] = [list(c) for c in door]
                for n in named:
                    if (n[0], n[1]) in piece:
                        n[2], n[3] = door[min(sorted(piece).index((n[0], n[1])), len(door) - 1)]
                        to[n[0], n[1]] = (n[2], n[3])
        else:
            gate["make"] = made(tilesets)
        if not row and not gap and gate.get("spot") not in worn and (gate.get("make") in ("shutter", "electric_beam") or "door" in str(gate.get("model"))):      # a beam shuts the whole way it stands in
            gate["cells"] = [list(c) for c in across(cells, ground)]
        if len(piece) > 1 and not row:
            posts(tiles, named, piece, to, ground, walked)
        opens = []
        for c in sorted(piece):
            if (when or {}).get(c) and when[c] not in opens:
                opens.append(when[c])
        if opens:
            gate["opens"] = opens
        out.append(gate)
    return sorted(out, key=lambda g: (g["cells"][0][1], g["cells"][0][0]))
