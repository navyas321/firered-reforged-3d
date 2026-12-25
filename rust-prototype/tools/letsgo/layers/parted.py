"""A cave FireRed makes the only way stays it: where two doors of an outdoor place lead into one cave and FireRed's own cells (walked and
surfed) do not join them (Seafoam on Route 20, Victory Road on Route 23), no walk on the made world joins them either. The fewest made
cells that part the two sides, the next maps' edges each with its own side, get a rock (in water) or a tree."""
import json
import os
import re
import struct

import anchors
import close
import zone_form

OUTDOORS = ("MAP_TYPE_TOWN", "MAP_TYPE_CITY", "MAP_TYPE_ROUTE", "MAP_TYPE_OCEAN_ROUTE")
STEPS = anchors.STEPS
SIDES = {"up": "north", "down": "south", "left": "west", "right": "east"}
WAY = {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0)}


def cave(name):
    """A dungeon's floors are one place to the player: seafoam_islands_b1f -> seafoam_islands."""
    return re.sub(r"_(b?\d+f)$", "", name or "")


def theirs(place):
    """-> ({way: its FireRed cells}, {way: every cell walked or surfed from it}); a way is a door "warp:x,y" or a side "north"."""
    walked, ledges = zone_form.fr_grid(place)
    width, height = len(place["tiles"][0]), len(place["tiles"])
    walked = set(walked) | {(i % width, i // width) for i, t in enumerate(place.get("terrains", [])) if t & 2 and not place["cells"][i] & 0x0C00}
    ways = {"warp:%d,%d" % tuple(w["at"]): [c for c in ((w["at"][0] + x, w["at"][1] + y) for x, y in STEPS) if c in walked] for w in place.get("warps", [])}
    edge = {"north": lambda c: c[1] == 0, "south": lambda c: c[1] == height - 1, "west": lambda c: c[0] == 0, "east": lambda c: c[0] == width - 1}
    for side in place.get("connections", []):
        compass = SIDES.get(side.get("direction"))
        if compass:
            ways[compass] = [c for c in walked if edge[compass](c)]
    got = {}
    for name, cells in ways.items():
        got[name] = set()
        for c in cells:
            if c in walked and c not in got[name]:
                got[name] |= set(anchors.distances(walked, c, ledges)) & walked
    return ways, got


def frame(names, zones):
    """Each zone's offset in the first one's cells (a zone's join says where the next one lies)."""
    off = {names[0]: (0, 0)}
    for _ in names:
        for name in list(off):
            for j in zones[name].get("joins", []):
                if j["to"] in names and j["to"] not in off:
                    off[j["to"]] = (off[name][0] + j["offset"][0], off[name][1] + j["offset"][1])
    return off


def side_cells(place, side, floor_of, off, zones, layers):
    """The made cells that step over `side` into the next map's zones."""
    # by the made zones' own joins: a run of named places lays no layer of a neighbour it does not name, and its edge is one all the same
    there = {j["to"] for name in off for j in zones[name].get("joins", []) if j["side"] == side and j["to"] in zones} - set(off)
    dx, dy = WAY[side]
    out = set()
    for name, (ox, oy) in off.items():
        joins = [j for j in zones[name].get("joins", []) if j["to"] in there and j["side"] == side]
        for x, y in floor_of[name]:
            q = (x + dx, y + dy)
            rows = zones[name]["cells"]
            if 0 <= q[1] < len(rows) and 0 <= q[0] < len(rows[q[1]]) and rows[q[1]][q[0]] != " ":
                continue
            for j in joins:
                rows_b = zones[j["to"]]["cells"]
                a, b = q[0] - j["offset"][0], q[1] - j["offset"][1]
                if 0 <= b < len(rows_b) and 0 <= a < len(rows_b[b]) and rows_b[b][a] in ".~":
                    out.add((x + ox, y + oy))
    return out


def tie(floor, door, sides):
    """The cells of the shortest walks from a door to each of its `sides`: -> them with the door's, None where a side is not walked to."""
    came = {c: None for c in door & floor}
    todo = list(came)
    for x, y in todo:
        for dx, dy in STEPS:
            c = (x + dx, y + dy)
            if c in floor and c not in came:
                came[c] = (x, y)
                todo.append(c)
    order = {c: n for n, c in enumerate(todo)}
    out = set()
    for cells in sides:
        if not cells:
            continue
        near = min((c for c in cells if c in came), key=order.get, default=None)
        if near is None:
            return None
        while near is not None:
            out.add(near)
            near = came[near]
    return out or set(door & floor) or None


def around(cells):
    return cells | {(x + dx, y + dy) for x, y in cells for dx, dy in STEPS}


def drawn(world, zone):
    """The cells under which the zone's own model draws a sea rock above the water (Let's Go's reefs): a cut lies there before it lies
    on open sea."""
    try:
        with open(os.path.join(world, "models", zone + ".glb"), "rb") as f:
            data = f.read()
    except OSError:
        return set()
    size = struct.unpack("<I", data[12:16])[0]
    head, body = json.loads(data[20:20 + size]), data[20 + size + 8:]

    def read(i):
        a = head["accessors"][i]
        view = head["bufferViews"][a["bufferView"]]
        kind = {5126: "f", 5123: "H", 5125: "I", 5121: "B"}[a["componentType"]]
        count = {"SCALAR": 1, "VEC3": 3}[a["type"]]
        step = view.get("byteStride") or struct.calcsize(kind) * count
        start = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        return [struct.unpack_from("<%d%s" % (count, kind), body, start + n * step) for n in range(a["count"])]

    sea, rocks = [], []
    for mesh in head.get("meshes", []):
        for part in mesh["primitives"]:
            name = head["materials"][part["material"]]["name"]
            if not name.startswith(("sea_", "searock")):
                continue
            at = read(part["attributes"]["POSITION"])
            order = [n[0] for n in read(part["indices"])] if "indices" in part else range(len(at))
            (rocks if name.startswith("searock") else sea).extend([at[n] for n in order])
    level = min((p[1] for p in sea), default=None)
    if level is None:
        return set()
    out = set()
    for n in range(0, len(rocks) - 2, 3):
        tri = rocks[n:n + 3]
        if max(p[1] for p in tri) > level + 0.05:
            out.add((int(sum(p[0] for p in tri) // 3), int(sum(p[2] for p in tri) // 3)))
    return out


def keep(maps, zones, layers, world=None):
    """Lay the rocks and trees. -> [(place, way, way, cells laid; None where nothing parts them)]."""
    out = []
    by_place = {}
    for layer in layers:
        by_place.setdefault(layer["firered"], []).append(layer)
    for name, mine in sorted(by_place.items()):
        place = maps.get(name)
        if not place or place.get("map_type") not in OUTDOORS:
            continue
        doors = [("warp:%d,%d" % tuple(w["at"]), cave(w.get("map"))) for w in place.get("warps", [])
                 if maps.get(w.get("map"), {}).get("map_type") == "MAP_TYPE_UNDERGROUND"]
        twins = [(a, b) for i, (a, c) in enumerate(doors) for b, d in doors[i + 1:] if c == d]
        if not twins:
            continue
        ways, got = theirs(place)
        parted = lambda a, b: not (got[a] & set(ways[b])) and not (got[b] & set(ways[a]))
        twins = [(a, b) for a, b in twins if got[a] and got[b] and parted(a, b)]
        names = [l["zone"] for l in mine if l["zone"] in zones]
        if not twins or not names:
            continue
        off = frame(names, zones)
        floor_of = {}
        for layer in mine:
            zone = layer["zone"]
            if zone not in off:
                continue
            cells = {(x, z) for z, row in enumerate(zones[zone]["cells"]) for x, c in enumerate(row) if c in ".~"} | {tuple(c) for c in layer.get("open", [])}
            cells -= {tuple(b["cell"]) for b in layer.get("blocked", [])} | {tuple(c) for c in layer.get("stands", [])}
            floor_of[zone] = floor_of.get(zone, cells) & cells
        shift = lambda zone, c: (c[0] + off[zone][0], c[1] + off[zone][1])
        reef = {shift(z, c) for z in off for c in drawn(world, z)} if world else set()
        floor = {shift(z, c) for z, cells in floor_of.items() for c in cells}
        named = {shift(l["zone"], tuple(c)) for l in mine if l["zone"] in off for k, c in l["cells"].items() if not k.startswith("trigger")}

        things = [{(c[0] + dx, c[1] + dy) for dx, dy in STEPS + ((0, 0),)} for c in sorted(shift(l["zone"], tuple(c)) for l in mine if l["zone"] in off for k, c in l["cells"].items()
                                                                              if k.startswith(("sign", "hidden", "npc")))]

        def made(way):
            if way in WAY:
                return side_cells(place, way, floor_of, off, zones, layers)
            return {shift(l["zone"], (l["cells"][way][0] + x, l["cells"][way][1] + y)) for l in mine if l["zone"] in off and way in l["cells"] for x, y in STEPS}

        for a, b in twins:
            ends = [next((shift(l["zone"], l["cells"][w]) for l in mine if l["zone"] in off and w in l["cells"]), None) for w in (a, b)]
            if None in ends:
                continue
            middle = ((ends[0][0] + ends[1][0]) / 2, (ends[0][1] + ends[1][1]) / 2)
            groups = [[way for way in ways if way not in (a, b) and not parted(door, way)] for door in (a, b)]
            tried = []
            # which door Let's Go lays on which side is its own (Seafoam's two are crossed in FireRed): either way the cave is the only way
            for pair, first in ((p, f) for p in ((a, b), (b, a)) for f in (0, 1)):
                # each side keeps a way from its door to each of its edges; the other's is laid clear of it, and the cut goes between
                ties = [None, None]
                for side in (first, 1 - first):
                    other = ties[1 - side] or set()
                    ties[side] = tie(floor - around(other), made(pair[side]), [made(w) for w in groups[side]])
                    if ties[side] is None:
                        break
                if None in ties:
                    continue
                for thing in things:      # nothing is shut in: each keeps a way from the nearer side
                    walks = [(side, tie(floor - around(ties[1 - side]), ties[side], [thing])) for side in (0, 1)]
                    walks = [(len(w), side, w) for side, w in walks if w]
                    if walks:
                        _, side, way = min(walks)
                        ties[side] = way | ties[side]
                sources, sinks = ties
                allowed = {c: 1 if c in reef else 1000 + int(abs(c[0] - middle[0]) + abs(c[1] - middle[1])) for c in floor - named - sources - sinks}
                cells = close.cut(floor, sources, sinks, allowed)
                if cells is not None:
                    tried.append((len(cells), cells))
            found = min(tried, key=lambda t: t[0])[1] if tried else None
            if not found:
                if found is None:
                    out.append((name, a, b, None))
                continue
            out.append((name, a, b, len(found)))
            floor -= found
            for layer in mine:
                zone = layer["zone"]
                if zone not in off:
                    continue
                rows = zones[zone]["cells"]
                for x, y in sorted(found):
                    a_, b_ = x - off[zone][0], y - off[zone][1]
                    if 0 <= b_ < len(rows) and 0 <= a_ < len(rows[b_]) and rows[b_][a_] != " ":
                        layer.setdefault("blocked", []).append({"cell": [a_, b_], "what": "rock" if rows[b_][a_] == "~" else "tree"})
    return out
