"""A made zone's file (world/FORM.md, format 1) as the layers see it: walked cells, ledges, spots by FireRed's kinds, doors as spots, and the entrances of both games."""
import anchors

SIDES = {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0)}
LEDGES = {"^": "north", "v": "south", ">": "east", "<": "west"}
KINDS = {"person": "person", "trainer": "trainer", "item": "item", "a": "sign", "step": "trigger", "heal": "heal"}
# Let's Go's zone files name these with their file endings (iaigiri_tree01.gfbmdl), left unmatched on purpose: read into anchoring they move people and open Vermilion's Cut gate (its trees are read by `cut_trees`).
MODELS = {"iaigiri_tree": "cut_tree", "kairiki_rock": "boulder"}
# FireRed: a ledge's metatile behaviour (MB_JUMP_EAST .. MB_JUMP_SOUTH) and a connection's side as world.json names it.
FR_LEDGES = {0x38: (1, 0), 0x39: (-1, 0), 0x3A: (0, -1), 0x3B: (0, 1)}
# A one-way wall's sides (MB_IMPASSABLE_EAST 0x30 .. SOUTHWEST 0x37).
_E, _W, _N, _S = (1, 0), (-1, 0), (0, -1), (0, 1)
FR_WALLS = {0x30: (_E,), 0x31: (_W,), 0x32: (_N,), 0x33: (_S,), 0x34: (_N, _E), 0x35: (_N, _W), 0x36: (_S, _E), 0x37: (_S, _W)}
# A mover spot's `way`, by its `type`. 0, an arrow floor: seen in Let's Go's own picture of Viridian's gym (D-1536).
ARROW_WAYS = {0: _N, 1: _S, 2: _W, 3: _E, 4: None}
# 1, a water current: NOT CONFIRMED by that picture. Read as the arrows' numbers (FORM.md), kept a table of its own until a current is seen.
CURRENT_WAYS = {0: _N, 1: _S, 2: _W, 3: _E, 4: None}
# FireRed's forced floors: MB_EASTWARD_CURRENT .. MB_SOUTHWARD_CURRENT, MB_SPIN_RIGHT .. MB_SPIN_DOWN, MB_STOP_SPINNING.
FR_MOVERS = {0x50: (_E, "current"), 0x51: (_W, "current"), 0x52: (_N, "current"), 0x53: (_S, "current"),
             0x54: (_E, "arrow"), 0x55: (_W, "arrow"), 0x56: (_N, "arrow"), 0x57: (_S, "arrow"), 0x58: (None, "arrow"), 0x23: (None, "ice")}  # MB_ICE
FR_SIDES = {"up": "north", "down": "south", "left": "west", "right": "east"}


def movers(spots):
    """The zone's moving floors and currents (FORM.md, "mover"), for anchors.distances."""
    out = anchors.Ledges()
    out.movers = {tuple(s["cell"]): (None, "ice") if s.get("type") == 2 else (CURRENT_WAYS[s["way"]], "current") if s.get("type") == 1 else (ARROW_WAYS[s["way"]], "arrow") for s in spots if s["kind"] == "mover"}
    return out


# the grounds no cut tree grows on: water, and the decks laid over it
BARE = frozenset(("sea", "bridge", "bridge02", "waterfall", "poolice", "poolhanada"))


def bare(data):
    """The zone's cells of a ground no tree grows on."""
    kinds = data.get("floor_kinds", {})
    return {(x, z) for z, line in enumerate(data.get("floor", ())) for x, c in enumerate(line) if kinds.get(c) in BARE}


def zone(data):
    walked, ledges, water = set(), {}, set()
    for z, line in enumerate(data["cells"]):
        for x, c in enumerate(line):
            if c == ".":
                walked.add((x, z))
            elif c == "~":
                water.add((x, z))
            elif c in LEDGES:
                ledges[(x, z)] = SIDES[LEDGES[c]]
    spots = []
    for s in data["spots"]:
        kind = MODELS.get(s.get("model")) if s["kind"] == "object" else KINDS.get(s["kind"])
        if kind:
            spot = {"id": s["id"], "kind": kind, "cell": tuple(s["cell"])}
            if "cells" in s:
                spot["cells"] = [tuple(c) for c in s["cells"]]
            if "facing" in s:
                spot["facing"] = SIDES[s["facing"]]
            spots.append(spot)
    spots += [{"id": d["id"], "kind": "warp", "cell": tuple(d["cells"][0]), "cells": [tuple(c) for c in d["cells"]], "to": d["to"], "arrive": tuple(d.get("arrive") or d["cells"][0])} for d in data["doors"]]
    cut_trees = [{"id": s["id"], "cell": tuple(s["cell"]), "at": s["at"], "turn": s.get("turn", 0)} for s in data["spots"] if str(s.get("model", "")).startswith("iaigiri") and "at" in s]  # Let's Go's own (D-1743)
    carried = movers(data["spots"])
    carried.update(ledges)
    ledges = carried
    return {"id": data["zone"], "width": data["width"], "height": len(data["cells"]), "walked": walked, "water": water, "ledges": ledges, "spots": spots, "cut_trees": cut_trees, "joins": data["joins"], "bare": bare(data)}


def _edge(walked, side):
    """The middle of the walked cells furthest towards `side`."""
    dx, dy = SIDES[side]
    far = max((x * dx + y * dy for x, y in walked), default=None)
    row = sorted(c for c in walked if c[0] * dx + c[1] * dy == far)
    return row[len(row) // 2] if row else None


def entrance(z, come_from):
    """The zone's cell where one comes in from the zone `come_from`: its door there, else the edge it is joined by."""
    for s in z["spots"]:
        if s["kind"] == "warp" and s["to"] == come_from:
            return s["cell"]
    for join in z["joins"]:
        if join["to"] == come_from:
            return _edge(z["walked"] | z.get("water", set()), join["side"])  # one surfs in too
    return None


def _crossing(place, neighbour, way, walked):
    """The middle of the stretch of the edge the walked way crosses: of its stretches walked on both sides, the one whose two sides open onto
    the most floor (never a side one, a pocket walled off on either side: Route 24's beside Nugget Bridge)."""
    wide, tall = len(place["tiles"][0]), len(place["tiles"])
    over, far = len(neighbour["tiles"][0]), len(neighbour["tiles"])
    off, theirs = int(way["offset"]), fr_grid(neighbour)[0]
    if way["direction"] in ("up", "down"):
        y, ny = (0, far - 1) if way["direction"] == "up" else (tall - 1, 0)
        line = [((x, y), (x - off, ny)) for x in range(wide)]
    else:
        x, nx = (0, over - 1) if way["direction"] == "left" else (wide - 1, 0)
        line = [((x, y), (nx, y - off)) for y in range(tall)]
    stretches, run = [], []
    for here, there in line + [(None, None)]:
        if here in walked and there in theirs:
            run.append((here, there))
        elif run:
            stretches.append(run)
            run = []
    opens = lambda s: (min(len(anchors.distances(walked, s[len(s) // 2][0])), len(anchors.distances(theirs, s[len(s) // 2][1]))), len(s))
    best = max(stretches, key=opens, default=None)
    return best and best[len(best) // 2][0]


def fr_entrance(place, come_from, walked, neighbour=None):
    """`neighbour`: FireRed's place `come_from`, where it is at hand: the edge to it is then entered on the stretch its way crosses."""
    for w in place.get("warps", []):
        if w["map"] == come_from:
            return tuple(w["at"])
    for c in place.get("connections", []):
        if c["map"] == come_from:
            found = neighbour and c.get("offset") is not None and "tiles" in neighbour and "tiles" in place and _crossing(place, neighbour, c, walked)
            return found or _edge(walked, FR_SIDES[c["direction"]])
    return None


def fr_grid(place):
    """A FireRed place of world.json: (walked cells, ledges). A cell's collision is bits 10-11."""
    width = len(place["tiles"][0])
    walked, ledges, walls = set(), anchors.Ledges(), set()
    for i, cell in enumerate(place["cells"]):
        at = (i % width, i // width)
        walls.update((at, side) for side in FR_WALLS.get(place["behaviors"][i], ()))
        way = FR_LEDGES.get(place["behaviors"][i])
        if way:
            ledges[at] = way
        elif not (cell >> 10) & 3:
            walked.add(at)
    ledges.walls = walls
    ledges.movers = {(i % width, i // width): FR_MOVERS[b] for i, b in enumerate(place["behaviors"]) if b in FR_MOVERS}
    return walked, ledges


def join_warps(place, zone, plan, zones_of):
    """A FireRed door to a neighbour Let's Go meets by an edge instead: the door's cells are the middle of that edge."""
    for w in place.get("warps", []):
        ident = "warp:%d,%d" % tuple(w["at"])
        side = next((j["side"] for j in zone["joins"] if j["to"] in zones_of.get(w["map"], ())), None)
        if ident in plan.unplaced and side:
            plan.cells[ident] = _edge(zone["walked"], side)
            plan.unplaced.remove(ident)
