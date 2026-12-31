"""The maker of added zones (design 2.0.0, sections 5 and 7; reports/added-zones-maker-1223.md), first piece: one place Let's Go
lacks as a zone of the form world/FORM.md names, made of FireRed's own cells, and its layer, each event on its own cell.
`write` puts places into a made world: zone, layer, index.json; it returns what the plan checks find, which in a made place is a fault of this maker's.
`dress`: what the place wears, ours per kind of place: {"floor": a floor kind, "light": a light set's name}. The model is seat 2's."""
import glob
import json
import os

import acts
import anchors
import boulders
import centre
from added import copy, seats
import checks
import dress2
import gates
import off_table
import walks
from world import added_cells
import wall_kinds
import zone_form

KINDS = {"MAP_TYPE_TOWN": "town", "MAP_TYPE_CITY": "town", "MAP_TYPE_ROUTE": "route", "MAP_TYPE_OCEAN_ROUTE": "route",
         "MAP_TYPE_UNDERGROUND": "cave", "MAP_TYPE_INDOOR": "room", "MAP_TYPE_SECRET_BASE": "room"}
ARROWS = {0x62: "east", 0x63: "west", 0x64: "north", 0x65: "south"}
LEDGES = {(1, 0): ">", (-1, 0): "<", (0, -1): "^", (0, 1): "v"}
SIDES = {"up": "north", "down": "south", "left": "west", "right": "east"}
WAY_CODES = {kind: {way: code for code, way in ways.items()} for kind, ways in (("arrow", zone_form.ARROW_WAYS), ("current", zone_form.CURRENT_WAYS), ("ice", {0: None}))}
TALL_GRASS = 0x02  # MB_TALL_GRASS
SPOTS = {"person": "person", "trainer": "trainer", "item": "item", "sign": "a", "trigger": "step", "cut_tree": "object", "boulder": "object"}
MODELS = {"cut_tree": "iaigiri_tree", "boulder": "kairiki_rock"}
FACES = {"MOVEMENT_TYPE_FACE_UP": "north", "MOVEMENT_TYPE_FACE_DOWN": "south", "MOVEMENT_TYPE_FACE_LEFT": "west", "MOVEMENT_TYPE_FACE_RIGHT": "east"}


HOT_SPRING = 0x28      # MB_HOT_SPRINGS: walked in, and water lies round the walker's feet
PUDDLE = 0x16      # MB_PUDDLE: FireRed's small ponds, walked through (Four Island): the same shallow sheet (R15)


def _cells(place):
    width = len(place["tiles"][0])
    _, ledges = zone_form.fr_grid(place)

    def cell(i):
        at, behavior = (i % width, i // width), place["behaviors"][i]
        if at in ledges:
            return LEDGES[ledges[at]]
        if place["terrains"][i] & 2 and behavior != 0x13:  # the game's water rule (lib.rs water): not the waterfall
            return "~"
        return "#" if (place["cells"][i] >> 10) & 3 else "."

    return ["".join(cell(y * width + x) for x in range(width)) for y in range(len(place["tiles"]))]


def _doors(place, name, opened=()):
    warps = {"warp:%d,%d" % tuple(w["at"]): w for w in place.get("warps", [])}
    out = []
    events = [e for e in anchors.events(place) if e["kind"] == "warp" and (not e.get("arrival") or e["at"] in opened)]
    for n, door in enumerate(anchors._doors(events)):
        cells = sorted((e["at"] for e in door), key=lambda c: (c[1], c[0]))
        first = warps["warp:%d,%d" % cells[0]]
        way = next((ARROWS[b] for b in (place["behaviors"][y * len(place["tiles"][0]) + x] for x, y in cells) if b in ARROWS), None)
        out.append({"id": "%s:door:%d" % (name, n), "cells": [list(c) for c in cells], "dir": way, "to": first["map"],
                    "arrive": list(first["to"]), "face": way or "north"})
    return out


def _spots(place, name):
    npcs = {"npc:%d" % n["local_id"]: n for n in place.get("npcs", [])}
    out, count = [], {}
    for e in anchors.events(place):
        kind = SPOTS.get(e["kind"])
        if not kind:
            continue
        spot = {"id": "%s:%s:%d" % (name, kind, count.get(kind, 0)), "kind": kind, "cell": list(e["at"]),
                "at": [e["at"][0] + 0.5, 0.0, e["at"][1] + 0.5], "event": e["id"]}
        count[kind] = count.get(kind, 0) + 1
        if kind == "step":
            spot["cells"] = [list(e["at"])]
        if e["kind"] in MODELS:
            spot.update(model=MODELS[e["kind"]], turn=0.0, scale=[1.0, 1.0, 1.0])
        face = FACES.get(npcs.get(e["id"], {}).get("movement"))
        if face:
            spot["facing"] = face
        out.append(spot)
    movers = zone_form.fr_grid(place)[1].movers
    for n, (cell, (way, kind)) in enumerate(sorted(movers.items(), key=lambda m: (m[0][1], m[0][0]))):
        out.append({"id": "%s:mover:%d" % (name, n), "kind": "mover", "cell": list(cell), "at": [cell[0] + 0.5, 0.0, cell[1] + 0.5],
                    "way": WAY_CODES[kind][way], "type": {"arrow": 0, "current": 1, "ice": 2}[kind]})
    return out


def _joins(place, width, height, sizes):
    """FireRed's connections: `offset` slides the other map along the edge they meet on."""
    out = []
    for c in place.get("connections", []):
        if c["map"] not in sizes or c["direction"] not in SIDES:  # (a dive or a surface is no edge)
            continue
        (other_width, other_height), slid = sizes[c["map"]], c["offset"]
        offset = {"up": [slid, -other_height], "down": [slid, height], "left": [-other_width, slid], "right": [width, slid]}[c["direction"]]
        out.append({"to": c["map"], "side": SIDES[c["direction"]], "offset": offset})
    return out


def size(place):
    return len(place["tiles"][0]), len(place["tiles"])


def opened(place, field):
    """The cells of ways FireRed's scripts open later (the Dotted Hole, the Ruby Path): a warp with no warp tile until a script sets one there."""
    later = {e["at"] for e in anchors.events(place) if e["kind"] == "warp" and e.get("arrival")}
    if not later or not field:
        return set()
    return {cell for cell, bits in walks.read(place, field).tiles.items() if cell in later and bits}  # its door set, whatever its collision


def zone(place, dress, sizes=None, inside=(), opened=()):
    """`sizes`: FireRed place -> (width, height), for the joins; `inside`: place -> (cell, face) where its copied room takes one in; `opened`: ways a script opens later, walked and
    shut by the layer's gate."""
    name, cells = place["id"], _cells(place)
    for x, y in opened:
        cells[y] = cells[y][:x] + "." + cells[y][x + 1:]
    for x, y in (w["at"] for w in place.get("warps", [])):  # FireRed's door metatile is blocked; one stands there, and the game takes no door on a wall
        if cells[y][x] == "#":
            cells[y] = cells[y][:x] + "." + cells[y][x + 1:]
    width, height = len(cells[0]), len(cells)
    grass = [[x, y] for y in range(height) for x in range(width) if place["behaviors"][y * width + x] == TALL_GRASS]
    hot = [[x, y] for y in range(height) for x in range(width) if place["behaviors"][y * width + x] in (HOT_SPRING, PUDDLE) and cells[y][x] == "."]
    # the spring's shut cells are FireRed's water too (Ember Spa's two pools, where its falls land): a pool, not rock
    pools = [[x, y] for y in range(height) for x in range(width) if place["behaviors"][y * width + x] == HOT_SPRING and cells[y][x] == "#"]
    forms = {a["name"]: {"cells": _cells(dict(place, cells=a["cells"], behaviors=a["behaviors"], terrains=a.get("terrains", place["terrains"])))}
             for a in place.get("alt_layouts") or () if len(a["cells"]) == len(place["cells"])}
    tilesets = place.get("tilesets") or ()      # FireRed's second tileset says which kind of room it is: the maker's wall goes by it
    kind = KINDS.get(place.get("map_type"), "room")
    floor = ["".join(" " if c == "#" else "p" if kind in ("town", "route") and c == "." and wall_kinds.path(place, y * width + x) else "f"
                     for x, c in enumerate(row)) for y, row in enumerate(cells)]
    pathed = {"p": "path"} if any("p" in row for row in floor) else {}
    return {**({"hot": hot} if hot else {}), **({"pools": pools} if pools else {}), **({"forms": forms} if forms else {}), **({"tileset": tilesets[1].split("/")[-1]} if len(tilesets) > 1 else {}), "format": 1, "zone": name, "area": name, "kind": kind, "origin": [0, 0],
            "width": width, "height": height, "cells": cells, "floor_kinds": {"f": dress["floor"], **pathed},
            "floor": floor, "heights": [[0] * width for _ in range(height)],
            "grass": grass, "doors": [dict(d, arrive=list(inside[d["to"]][0]), face=inside[d["to"]][1]) if d["to"] in dict(inside) else d for d in _doors(place, name, opened)], "joins": _joins(place, width, height, sizes or {}), "spots": _spots(place, name), "light": dress["light"],
            "model": "models/%s.glb" % name}


def _plan(place, made):
    cells = {s["event"]: tuple(s["cell"]) for s in made["spots"] if "event" in s}
    cells.update({"warp:%d,%d" % tuple(w["at"]): tuple(w["at"]) for w in place.get("warps", [])})
    return anchors.Anchored(cells, {s["event"]: s["id"] for s in made["spots"] if "event" in s}, [])


def opened_of(place, field, doors=()):
    """What opens each cell the place's on-load script shuts (walks.opened), where it has one."""
    label = "%s_OnLoad" % place.get("source")
    return walks.opened(field, label, zone_form.fr_grid(place)[0], doors) if label in field["labels"] else {}


def _scripted(place, made, field):
    """(what the walks lay, the place's gates)"""
    if not field:
        return walks.Laid([], [], []), []
    found = walks.read(place, field)
    laid = walks.lay(found, place, zone_form.zone(made), _plan(place, made))
    # The grid being FireRed's, what a script sets or opens stands on its own cell, wall or not.
    laid = laid._replace(named=[[c[0], c[1], c[0], c[1]] for c in sorted({(n[0], n[1]) for n in laid.named})])
    walked = zone_form.fr_grid(place)[0]
    doors = opened(place, field)
    tiles = {c: {0} if c in doors else bits for c, bits in found.tiles.items()}  # a way that appears is shut until it does
    return laid, gates.started(gates.lay(tiles, laid.named, made, walked, place.get("tilesets"), opened_of(place, field, doors), exact=True), laid.named, walked)


HOLES = {"icefall_cave_b1f": "icefall_cave_1f"}  # a floor fallen to -> the floor above it (FireRed's hole warps)
ICE = {0x26, 0x27}  # MB_THIN_ICE, MB_CRACKED_ICE: a step does something on them
STAIRS = frozenset(range(0x6C, 0x70))  # the stair warps: walked sideways into, as FireRed's
SOUNDS = frozenset((0x16, 0x17, 0x21))  # MB_PUDDLE, MB_SHALLOW_WATER, MB_SAND: what a step sounds on
EDGES = frozenset(range(0x30, 0x38))  # MB_IMPASSABLE_EAST .. SOUTHEAST: a wall on a cell's edge, which the made grid cannot say
BREAKS = ICE | {0x66}  # and MB_FALL_WARP


def landings(above):
    """The cells one falls to from the floor `above`: straight down from where its floor gives way."""
    width = len(above["tiles"][0])
    return [(i % width, i // width) for i, b in enumerate(above["behaviors"]) if b in BREAKS]


def walked_ever(place):
    """The cells walked in any layout the story gives the place."""
    walked = set(zone_form.fr_grid(place)[0])
    for other in place.get("alt_layouts") or ():
        if len(other.get("cells", ())) == len(place["cells"]):
            walked |= zone_form.fr_grid(dict(place, cells=other["cells"], behaviors=other["behaviors"]))[0]
    return walked


# the `what` of a shut row that nothing is drawn for (world/make_zone.py BEHIND_ROCKS)
BEHIND = "water behind the rocks"


def shut_rows(place, rows):
    """The layer's `blocked` rows of an added place: water FireRed blocks (a rock in it, a cliff's foot) that touches a cell FireRed lets one
    on is a rock in the made water too (nothing shuts unseen). The blocked water behind those is shut with nothing drawn: nobody gets
    there now, and a save left out there by a version before the rocks is sent to the last heal point, which takes a shut cell
    (persistence.rs at load). A door's cell and one another layout of the place opens stay. `rows`: the made zone's cells."""
    width = len(place["tiles"][0])
    free = {(i % width, i // width) for i, c in enumerate(place["cells"]) if not c & 0x0C00}
    terrains = place.get("terrains") or [0] * len(place["cells"])
    wet = {(i % width, i // width) for i, c in enumerate(place["cells"]) if c & 0x0C00 and terrains[i] & 2}
    held = {tuple(w["at"]) for w in place.get("warps", [])}
    for other in place.get("alt_layouts") or ():
        if len(other.get("cells", ())) == len(place["cells"]):
            held |= {(i % width, i // width) for i, c in enumerate(other["cells"]) if not c & 0x0C00}
    # the water a boat lies on (two cells off its own, in its column) is drawn by the boat
    hull = {(n["at"][0], n["at"][1] + d) for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith("SEAGALLOP") for d in (-2, -1, 1, 2)}
    out = []
    for x, y in sorted(wet, key=lambda c: (c[1], c[0])):
        if rows[y][x] != "~":
            continue
        if (x, y) not in hull and any((x + a, y + b) in free for a, b in anchors.STEPS):
            out.append({"cell": [x, y], "what": "rock"})
        elif (x, y) not in held:
            out.append({"cell": [x, y], "what": BEHIND})
    return out


def stair_shut(place):
    """The `blocked` rows of a Center's stair up: the upper floor is out (D-1501), the escalator stands as scenery (D-2319) and nobody
    steps onto it. Nothing is drawn for them."""
    return [{"cell": list(w["at"]), "what": BEHIND} for w in place.get("warps", [])
            if str(place["id"]).endswith("_center") and w.get("map") == place["id"] + "_2f"]


ISLAND = 30      # dry ground of this many cells or more is someone's way in (a script's arrival), door or none


def behind(folder, names):
    """After every place is written: the water and islets of the places `names` that no door's ground reaches over the made maps are shut
    too (the sea past the rocks, which FireRed itself cannot surf to): a save left out there goes to the last heal point at load. Water at an edge whose
    neighbour is not made counts as reached; ledges are walked both ways."""
    zones, layers = {}, {}

    def read(path):
        if not os.path.isfile(path):
            return None
        with open(path, encoding="utf-8") as f:
            return json.load(f)

    todo = list(names)
    for name in todo:
        zone = read(os.path.join(folder, "zones", name + ".json"))
        if zone is None:
            continue
        zones[name], layers[name] = zone, read(os.path.join(folder, "layers", name + ".json")) or {}
        todo += [j["to"] for j in zone.get("joins", []) if j["to"] not in todo]
    floor, dry = set(), set()
    for name, zone in zones.items():
        layer = layers[name]
        cells = {(x, y) for y, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c in ".~"}
        cells |= {tuple(c) for c in layer.get("open", [])} | {tuple(row["cell"]) for row in layer.get("ledges", [])}
        cells -= {tuple(b["cell"]) for b in layer.get("blocked", [])} | {tuple(c) for c in layer.get("stands", [])}
        floor |= {(name, c) for c in cells}
        dry |= {(name, (x, y)) for x, y in cells if 0 <= y < len(zone["cells"]) and 0 <= x < len(zone["cells"][y]) and zone["cells"][y][x] == "."}

    def beside(name, cell, ground):
        rows = zones[name]["cells"]
        for dx, dy in anchors.STEPS:
            x, y = cell[0] + dx, cell[1] + dy
            if (name, (x, y)) in ground:
                yield name, (x, y)
            elif not (0 <= y < len(rows) and 0 <= x < len(rows[y])) or rows[y][x] == " ":
                for j in zones[name].get("joins", []):
                    over = (j["to"], (x - j["offset"][0], y - j["offset"][1]))
                    if over in ground:
                        yield over

    def flood(start, ground):
        found = list(start)
        seen = set(found)
        for name, cell in found:
            for other in beside(name, cell, ground):
                if other not in seen:
                    seen.add(other)
                    found.append(other)
        return seen

    sources = set()
    for name, zone in zones.items():
        rows = zone["cells"]
        for key, (x, y) in layers[name].get("cells", {}).items():
            if key.startswith("warp:"):
                sources |= {(name, (x + dx, y + dy)) for dx, dy in anchors.STEPS + ((0, 0),)} & floor
        for j in zone.get("joins", []):
            if j["to"] not in zones:
                edge = {"east": lambda x, y: x == len(rows[0]) - 1, "west": lambda x, y: x == 0, "south": lambda x, y: y == len(rows) - 1,
                        "north": lambda x, y: y == 0}[j["side"]]
                sources |= {(n, c) for n, c in floor if n == name and edge(*c)}
    for name, zone in zones.items():      # no way in of its own (a lift: FireRed warps there by a script): reached whole, not water behind rocks
        if not zone.get("joins") and not any(k.startswith("warp:") for k in layers[name].get("cells", {})):
            sources |= {(n, c) for n, c in floor if n == name}
    left = set(dry)
    while left:
        island = flood([left.pop()], dry)
        left -= island
        if len(island) >= ISLAND:
            sources |= island
    reached = flood(sources, floor)
    for name, layer in layers.items():      # where FireRed's own walks take a person: floor, whatever a door's ground reaches
        for walk in layer.get("walks", []):
            for end in walk["ends"] if walk["actor"] != walks.CAMERA else []:
                reached.add((name, tuple(end["from"])))
                for i in range(len(walk["steps"])):
                    reached.add((name, walks._after(end["from"], walk["steps"][:i + 1])))
    for name in names:
        if name not in zones:
            continue
        rows = zones[name]["cells"]
        new = sorted((c for n, c in floor - reached if n == name and 0 <= c[1] < len(rows) and 0 <= c[0] < len(rows[c[1]]) and rows[c[1]][c[0]] in ".~"),
                     key=lambda c: (c[1], c[0]))
        if new:
            layers[name].setdefault("blocked", []).extend({"cell": list(c), "what": BEHIND} for c in new)
            with open(os.path.join(folder, "layers", name + ".json"), "w", encoding="utf-8") as f:
                json.dump(layers[name], f)


TILED = ("trainer_tower", "safari_zone_building", "silph_co", "lab")      # the second tilesets whose things the maker reads from their tiles (world/made_tiled.py)
MACHINE = 0x2C5      # the west cell of the Trainer Tower's healing machine


def tiles_of(place):
    """(FireRed's tile number on every cell, {form: the same of each other layout}) of a place the maker reads tiles in; ([], {}) elsewhere."""
    sets = place.get("tilesets") or ()
    if len(sets) < 2 or sets[1].split("/")[-1] not in TILED:
        return [], {}
    w = len(place["tiles"][0])
    rows = lambda cells: [[c & 0x3FF for c in cells[y * w:(y + 1) * w]] for y in range(len(place["tiles"]))]
    return rows(place["cells"]), {a["name"]: rows(a["cells"]) for a in place.get("alt_layouts") or () if len(a["cells"]) == len(place["cells"])}


# What FireRed draws flat on a floor or on a rock's top and no other maker reads: tileset -> {tile number: the mark the world maker lays
# there (world/made_gates.py)}. A tile number is its own tileset's: under 640 the first's, else the second's.
MARKS = {
    "building": {m: "door_mat" for m in (0x1A, 0x1B, 0x1C, 0x13F, 0x14F)},
    "game_corner": {m: "door_mat" for m in (0x2D0, 0x2D2, 0x30A, 0x30C)},
    "pokemon_center": {m: "door_mat" for m in (0x2C2, 0x2C4)},
    "generic_building_2": {**{m: "door_mat" for m in (0x2D1, 0x2D9, 0x2E1, 0x2D2, 0x2F6, 0x2DA, 0x2E2)},      # a side door's, down its column
                           **{m: "blue_carpet" for m in (0x28E, 0x29A, 0x29B, 0x29D, 0x2A2, 0x2A3, 0x2C2, 0x2CA, 0x2CB)}},
    "seafoam_islands": {**{m: "snow_lumps" for m in (0x2CF, 0x2D7)},
                        **{m: "pebble_heap" for m in (0x2D5, 0x2D6, 0x2DD, 0x2DE)}},      # Icefall's heaps of ice pebbles, two by two
    "mt_ember": {**{m: "floor_crack" for m in (0x2F0, 0x2F1)}, **{m: "sand_dimples" for m in (0x328, 0x329, 0x32A, 0x32B)},
                 **{m: "pale_specks" for m in (0x321, 0x323)}},
    "navel_rock": {m: "floor_blot" for m in (0x2D5, 0x2D6, 0x2DD, 0x2DE)},
    "rock_tunnel": {m: "floor_blot" for m in (0x2D5, 0x2D6, 0x2DD, 0x2DE)},      # Altering Cave's, in its own olive
}


def marks_of(place):
    """[[x, z, mark]] of the cells FireRed draws one of MARKS on."""
    sets = [s.split("/")[-1] for s in place.get("tilesets") or ()]
    if len(sets) < 2:
        return []
    w = len(place["tiles"][0])
    found = ((i, MARKS.get(sets[int((c & 0x3FF) >= 640)], {}).get(c & 0x3FF)) for i, c in enumerate(place["cells"]))
    return [[i % w, i // w, mark] for i, mark in found if mark and not added_cells.ground_tile(place["tilesets"], place["cells"][i] & 0x3FF)]      # ground or a thing on it, never both (BUG-5e1a7c48)


def machine_of(tiles):
    """The cell of FireRed's healing machine where the tiles name one, else None."""
    return next(([x, z] for z, row in enumerate(tiles) for x, tile in enumerate(row) if tile == MACHINE), None)


def healer_cell(tiles, place, spots, cells, walked):
    """The healing machine's west cell: FireRed's own where the tiles name one, but never so near the nurse that she stands in its screen
    (4.2 cells wide): the centre's rule wins (centre.healer). None where neither says one."""
    tower = (place.get("tilesets") or ["", ""])[-1].endswith("/trainer_tower")      # tile numbers are a tileset's own (BUG-5e1a7bf3)
    named, clear = machine_of(tiles) if tower else None, centre.healer(place, spots, cells, walked)
    return clear if clear and named and clear[0] < named[0] else named or clear


def layer(place, made, field=None):
    """The zone's layers file: nothing to match, the grid being FireRed's."""
    plan, (laid, shut) = _plan(place, made), _scripted(place, made, field)
    seen = zone_form.zone(made)
    ground = seen["walked"] | seen["water"]
    for walk in laid.walks:  # no path leads there: the script's own steps are right as they stand, the grid being FireRed's
        if any(anchors._met(anchors.distances(ground, tuple(e["from"]), seen["ledges"]), tuple(e["to"])) >= anchors.FAR for e in walk["ends"]):
            walk["kind"] = "still"
    answers = [{"cell": [i % w, i // w], "behavior": b} for w in (len(place["tiles"][0]),)
               for i, b in enumerate(place["behaviors"]) if b in acts.ACTS or b in ICE or b in (boulders.BUTTON, boulders.HOLE, anchors.COUNTER) or b in EDGES or b in STAIRS or b in SOUNDS]  # the grid being FireRed's, each on its own cell
    flows = acts.currents(place, made["cells"], own=True)      # a fall is floor to FireRed's collision: only this shuts it
    rocks = shut_rows(place, made["cells"]) + stair_shut(place)
    second = dress2.of(place)
    tiles, forms = tiles_of(place)
    sitting = seats.sitters(place)
    ways = [tuple(w["at"]) for w in place.get("warps", [])] + [tuple(c) for d in made.get("doors", []) for c in d["cells"]]
    passage = (seen["walked"] - {tuple(r["cell"]) for r in rocks}, zone_form.fr_grid(place)[1], ways)
    seats.clear(place.get("npcs", []), seats.rows_of(made["zone"]), made["cells"], plan.cells, keep=sitting if seats.SITS else (), ground=passage)
    healer = healer_cell(tiles, place, seen["spots"], plan.cells, seen["walked"])
    marks = marks_of(place)
    return {**({"marks": marks} if marks else {}), **({"tiles": tiles} if tiles else {}), **({"tiles_forms": forms} if forms else {}), **({"dress2": second} if second else {}), **({"acts": answers} if answers else {}), **({"currents": flows} if flows else {}), **({"gates": shut} if shut else {}), **({"blocked": rocks} if rocks else {}), **({"seat_sitters": sitting} if sitting else {}), **({"sits": sitting} if sitting and seats.SITS else {}), "format": 1, "zone": made["zone"], "firered": place["id"], "cells": {k: list(v) for k, v in plan.cells.items()}, "spots": plan.spot_of,
            "unplaced": [], "triggers": [], "walks": laid.walks, "named": laid.named, "stands": [], "trees": [], "faces": checks.faces(place, zone_form.zone(made), plan, zone_form.fr_grid(place)[0]), "doors_made": [], "pc": None, **({"healer": healer} if healer else {})}


def stood(place, made, laid):
    """A thing FireRed draws on a stand of its own (the gems' flat stone, off_table.KINDS) gets that stand. Its cell is floor under it, so that no
    wall of rock is stood there, and the layer's row shuts it, as in a room (BUG-5e1a7c10: an added place's layer never asked for one)."""
    for ident, _, (x, z) in off_table.off(place, laid, made):
        if kind := off_table.kind_of(place, ident):
            laid["blocked"] = [b for b in laid.get("blocked", []) if tuple(b["cell"]) != (x, z)] + [{"cell": [x, z], "what": off_table.LIES_ON, "piece": kind}]
            made["cells"][z] = made["cells"][z][:x] + "." + made["cells"][z][x + 1:]
            if kind in off_table.TOPS:
                floor = made["heights"][z][x] / 100 if "heights" in made else 0.0
                laid.setdefault("shown", {})["npc:%d" % ident] = [x + 0.5, round(floor + off_table.TOPS[kind], 2), z + 0.5]


def faults(place, made, field=None, above=None):
    """The plan checks over a made place, and its walks' starts: nothing, unless the maker is wrong. The grid being FireRed's, what FireRed's own grid
    cannot walk to either (a part the story opens) is left to the story."""
    seen, plan = zone_form.zone(made), _plan(place, made)
    walked, ledges = zone_form.fr_grid(place)
    door = next((tuple(w["at"]) for w in place.get("warps", [])), None)
    start = door or next((zone_form._edge(walked, SIDES[c["direction"]]) for c in place.get("connections", []) if c["direction"] in SIDES), None)
    start = start or min(walked)  # an elevator: its way in is the game's own
    events = {e["id"]: e["at"] for e in anchors.events(place)}
    far = anchors.distances(walked, start, ledges)
    fallen = set()
    for cell in landings(above) if above else ():
        fallen |= set(anchors.distances(walked, cell, ledges))
    opened = walked_ever(place) - walked
    seen = dict(seen, walked=seen["walked"] | opened)
    found = [f for f in checks.check(place, seen, plan, walked | opened, start, start, ledges, beyond=fallen)
             if not (f.endswith("cannot be reached from the entrance") and anchors._met(far, events[f.split()[0]]) >= anchors.FAR)]
    return found + [f for f in _scripted(place, made, field)[0].faults if "cannot be reached" not in f]


def retarget(folder, names, beside=()):
    """A door's target is always a zone: one to a FireRed place Let's Go has is turned to that zone, arriving on its cell for FireRed's warp. `beside`: other folders that hold the world's zones and layers."""
    def read(path):
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    zones = {os.path.basename(p)[:-5]: read(p) for f in (*beside, folder) for p in glob.glob(os.path.join(f, "zones", "*.json"))}
    held = {}
    for path in [p for f in (folder, *beside) for p in sorted(glob.glob(os.path.join(f, "layers", "*.json")))]:
        data = read(path)
        for layer in [data] + data.get("also", []):
            held.setdefault(layer["firered"], []).append(layer)
    for name in names:
        changed = False
        for door in zones.get(name, {}).get("doors", []):
            if door["to"] in zones:
                continue
            for layer in held.get(door["to"], []):
                cell = layer.get("cells", {}).get("warp:%d,%d" % tuple(door["arrive"]))
                if cell and layer["zone"] in zones:
                    door.update(to=layer["zone"], arrive=list(cell))
                    changed = True
                    break
        if changed:
            with open(os.path.join(folder, "zones", name + ".json"), "w", encoding="utf-8") as f:
                json.dump(zones[name], f)


def lead_in(folder, names, beside=()):
    """Let's Go's own door on the cell a made place's door comes out on leads back in, where it led to a zone that holds no place of
    FireRed's (Route 16's gate: the road's doors are Let's Go's, the room is made of FireRed's cells)."""
    def read(path):
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    zones = {os.path.basename(p)[:-5]: read(p) for f in (*beside, folder) for p in glob.glob(os.path.join(f, "zones", "*.json"))}
    laid = {os.path.basename(p)[:-5] for f in (*beside, folder) for p in glob.glob(os.path.join(f, "layers", "*.json"))}
    changed = set()
    for name in names:
        for way in zones.get(name, {}).get("doors", []):
            for door in zones.get(way["to"], {}).get("doors", []):
                if way["arrive"] in door["cells"] and door["to"] not in laid and door["to"] != name:
                    door.update(to=name, arrive=way["cells"][0])
                    changed.add(way["to"])
    for name in changed:
        with open(os.path.join(folder, "zones", name + ".json"), "w", encoding="utf-8") as f:
            json.dump(zones[name], f)


def drop_left_layers(folder, ids):
    """A layer of another zone's name for a place made here is an earlier build's (the place was laid on a Let's Go room then): it goes."""
    layers = os.path.join(folder, "layers")
    for name in os.listdir(layers):
        path = os.path.join(layers, name)
        if name.endswith(".json") and name[:-5] not in ids:
            with open(path, encoding="utf-8") as f:
                left = json.load(f).get("firered") in ids
            if left:
                os.remove(path)


def write(folder, places, dress, field=None, rooms=(), heals=()):
    """The places' zones and layers into the made world `folder`, each listed once in index.json. Returns {place: faults}, the faulty ones only.
    `rooms`: place -> the made Let's Go zone it is a copy of (copy.source_of), written after the places its door leads to. `heals`: place -> the
    cell FireRed wakes one on there (the game's `respawns`): a made place's heal spot, facing north as at every Center's counter."""
    rooms, heals = dict(rooms), dict(heals)
    by_id = {p["id"]: p for p in places}
    sizes = {p["id"]: size(p) for p in places}
    with open(os.path.join(folder, "index.json"), encoding="utf-8") as f:
        index = json.load(f)
    inside = {name: copy.inside(source) for name, source in rooms.items()}
    found, written = {}, {}
    for sub in ("zones", "layers"):
        os.makedirs(os.path.join(folder, sub), exist_ok=True)
    for place in sorted(places, key=lambda p: p["id"] in rooms):
        if place["id"] in rooms:
            made, laid, wrong = copy.lay(rooms[place["id"]], place, written, field or {})
        else:
            made = zone(place, dress, sizes, inside, opened(place, field))
            if place["id"] in heals:
                x, y = heals[place["id"]]
                made["spots"].append({"id": "%s:heal:0" % place["id"], "kind": "heal", "cell": [x, y], "at": [x + 0.5, 0.0, y + 0.5], "facing": "north"})
            laid, wrong = layer(place, made, field), faults(place, made, field, by_id.get(HOLES.get(place["id"])))
            stood(place, made, laid)
        written[place["id"]] = made
        for sub, data in (("zones", made), ("layers", laid)):
            if data is None:
                continue
            with open(os.path.join(folder, sub, place["id"] + ".json"), "w", encoding="utf-8") as f:
                json.dump(data, f)
        if place["id"] not in index["zones"]:
            index["zones"].append(place["id"])
            index["areas"][place["id"]] = [place["id"]]
        if wrong:
            found[place["id"]] = wrong
    drop_left_layers(folder, {p["id"] for p in places})
    retarget(folder, [p["id"] for p in places])
    lead_in(folder, [p["id"] for p in places])
    behind(folder, [p["id"] for p in places])
    with open(os.path.join(folder, "index.json"), "w", encoding="utf-8") as f:
        json.dump(index, f)
    return found
