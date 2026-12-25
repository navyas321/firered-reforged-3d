"""The census of FireRed's cells on a made world (R15): what a cell of FireRed's map does by its behaviour (grass, water, a waterfall, a
current, a spinner, ice, a switch, a hole, a ledge, what answers A) against what the laid map has, as world_zone.rs and world_layer.rs lay
it: the zone's `~`, ledges, grass and movers, then the layer's acts, land, currents and grass. A thing counts where one gets at it.

Run: python cells.py <world folder> <data folder> [report.md]"""
import collections
import json
import os
import re
import sys

import acts
import anchors
import own_people
import things

ENCOUNTERS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "data", "encounters.json")
GRASS, WATER = (0x02, 0xD1), (0x10, 0x11, 0x12, 0x13, 0x15, 0x1A, 0x1B, 0x50, 0x51, 0x52, 0x53)
CAVE_FLOOR = (0x08, 0x0B, 0x0C)
STOOD = {"tall grass": GRASS, "waterfall": (0x13,), "current": (0x50, 0x51, 0x52, 0x53), "spinner": (0x54, 0x55, 0x56, 0x57), "spinner stop": (0x58,),
         "ice": (0x23,), "strength switch": (0x20,), "hole": (0x66,)}
THIN_ICE = (0x26, 0x27)
# metatile_scripts.rs: what answers A, and whether only to one who faces north
ANSWERS = {0x81: "bookshelf", 0x82: "mart shelf", 0x83: "PC", 0x85: "town map", 0x86: "TV", 0x87: "Center sign", 0x88: "Mart sign", 0x89: "cabinet",
           0x8A: "kitchen", 0x8B: "dresser", 0x8C: "snacks", 0x8D: "wireless screen", 0x8E: "battle records", 0x8F: "questionnaire", 0x90: "food",
           0x91: "Indigo sign", 0x92: "Indigo sign", 0x93: "blueprints", 0x94: "painting", 0x95: "power plant machine", 0x96: "telephone",
           0x97: "computer", 0x98: "poster", 0x99: "tasty food", 0x9A: "trash bin", 0x9B: "cup", 0x9E: "blinking lights", 0x9F: "tools", 0xA0: "machine",
           0xA1: "video game", 0xA2: "burglary", 0xA3: "tower monitor"}
MOVERS = {(0, 0): 0x56, (0, 1): 0x57, (0, 2): 0x55, (0, 3): 0x54, (0, 4): 0x58}


def laid(data, layer):
    """{zone cell: behaviour} of a zone under a layer."""
    out = {}
    marks = {"~": 0x15, ">": 0x38, "<": 0x39, "^": 0x3A, "v": 0x3B}
    for z, row in enumerate(data["cells"]):
        for x, c in enumerate(row):
            if c in marks:
                out[x, z] = marks[c]
    out.update((tuple(c), 0x02) for c in data.get("grass", []))
    for s in data.get("spots", []):
        if s.get("kind") == "mover":
            floor, way = s.get("type"), s.get("way")
            b = 0x23 if floor == 2 else MOVERS.get((floor, way))
            if b:
                out[tuple(s["cell"])] = b
    out.update((tuple(a["cell"]), a["behavior"]) for a in layer.get("acts", []))
    for c in layer.get("land", []):
        out.pop(tuple(c), None)
    ways = {"east": 0x50, "west": 0x51, "north": 0x52, "south": 0x53, "waterfall": 0x13}
    out.update(((x, z), ways[way]) for x, z, way in layer.get("currents", []))
    out.update((tuple(c), 0x02) for c in layer.get("grass", []))
    return out


def behaviours(place):
    width = len(place["tiles"][0])
    return {(i % width, i // width): b for i, b in enumerate(place["behaviors"]) if b}


def pieces(cells):
    """Touching cells are one piece."""
    left, out = set(cells), []
    while left:
        piece = [left.pop()]
        for x, y in piece:
            for dx, dy in anchors.STEPS:
                if (x + dx, y + dy) in left:
                    left.remove((x + dx, y + dy))
                    piece.append((x + dx, y + dy))
        out.append(piece)
    return out


def faced(cell, behaviour, seen):
    return any((cell[0] + x, cell[1] + y) in seen for x, y in (((0, 1),) if behaviour in acts.FACING_NORTH else anchors.STEPS))


def table_key(place):
    """fishing.rs table_key: the map's FireRed name in snake case (a capital after a digit is no new word)."""
    return re.sub(r"(?<=[a-z])(?=[A-Z])", "_", place.get("source") or place["id"]).lower()


def census(maps, zones, layers, tables):
    """-> [(kind, place, FireRed's count, the made world's)], one a kind a place where FireRed has any."""
    theirs, ours = things.their_ground(maps), things.our_ground(zones, layers)
    by_place = collections.defaultdict(list)
    for layer in layers:
        by_place[layer["firered"]].append(layer)
    out = []
    for name, place in sorted(maps.items()):
        mine = by_place.get(name, [])
        if things.LEFT_OUT.search(name) or not mine:
            continue
        fr, seen_fr = behaviours(place), theirs[name][0]
        made, seen, water, meets = [], [], [], False
        for layer in mine:
            zone = zones[layer["zone"]]
            inside = (lambda c, l=layer: own_people._inside(l, c)) if layer.get("part") else (lambda c: True)
            here = {c: b for c, b in laid(zone, layer).items() if inside(c)}
            walked = {c for c in ours[layer["zone"]] if inside(c)}
            made.append((here, walked))
            warps = {tuple(v) for k, v in layer["cells"].items() if k.startswith("warp:")}
            floor_meets = any(b in CAVE_FLOOR and place["encounter_types"][y * len(place["tiles"][0]) + x] == 1 for (x, y), b in fr.items())
            water += [c for c in walked if here.get(c) in WATER]
            meets |= any(here.get(c) in GRASS or (floor_meets and c not in warps and here.get(c) not in WATER) for c in walked)
        for kind, kinds in STOOD.items():
            count = sum(1 for c, b in fr.items() if b in kinds and (c in seen_fr or kind.startswith("spinner")))
            got = sum(1 for here, walked in made for c, b in here.items() if b in kinds and (c in walked or kind in ("hole", "strength switch")))
            if kind.startswith("spinner"):
                got = sum(1 for here, _ in made for b in here.values() if b in kinds)
            if kind == "hole":      # a hole is fallen into, never walked over, and touching cells are one
                count, got = len(pieces(c for c, b in fr.items() if b in kinds)), sum(len(pieces(c for c, b in here.items() if b in kinds)) for here, _ in made)
            if count and name != "hall_of_fame":      # (its floor is MB_ICE and a script walks him over it)
                out.append((kind, name, count, got))
        for behaviour in sorted(set(fr.values()) & set(ANSWERS)):
            count = sum(1 for p in pieces(c for c, b in fr.items() if b == behaviour) if any(faced(c, behaviour, seen_fr) for c in p))
            if not count:
                continue
            got = sum(1 for here, walked in made for c, b in here.items() if b == behaviour and faced(c, behaviour, walked))
            if behaviour == 0x83:
                got += sum(1 for layer in mine if layer.get("pc"))
            out.append(("A: " + ANSWERS[behaviour], name, count, got))
        if not any(zones[layer["zone"]].get("source") for layer in mine):     # FireRed's place cell for cell: its water is water
            count = sum(1 for c, b in fr.items() if b in WATER and c in seen_fr)
            if count:
                out.append(("water on FireRed's own ground", name, count, sum(1 for here, _ in made for b in here.values() if b in WATER)))
        ice = sorted(c for c, b in fr.items() if b in THIN_ICE)
        if ice:
            known = [own_people.known_of(place, layer) + [((n[0], n[1]), (n[2], n[3])) for n in layer.get("named", [])] for layer in mine]
            got = {own_people.plan_cell(k, c) for k in known for c in ice}
            out.append(("thin ice", name, len(ice), len(got & set().union(*(walked for _, walked in made)))))
        table = tables.get(table_key(place), {})
        met = {place["encounter_types"][y * len(place["tiles"][0]) + x] for x, y in seen_fr}   # what FireRed's player meets on
        if table.get("land") and 1 in met:
            out.append(("wild: grass or cave floor", name, 1, int(meets)))
        for key, kind in (("water", "wild: surfing"), ("fishing", "wild: fishing")):
            if table.get(key) and 2 in met:
                out.append((kind, name, 1, int(bool(water))))
        if any("ledge" for b in fr.values() if 0x38 <= b <= 0x3B) and not any(zones[layer["zone"]].get("source") for layer in mine):
            count = sum(1 for b in fr.values() if 0x38 <= b <= 0x3B)
            if count:
                out.append(("ledge (FireRed's own ground)", name, count, sum(1 for here, _ in made for b in here.values() if 0x38 <= b <= 0x3B)))
    return out


def state(kind, theirs, ours):
    """Missing where FireRed has one and the made world none; short where it has fewer of what is used one at a time."""
    if not ours:
        return "missing"
    if (kind.startswith("A: ") or kind in ("strength switch", "hole", "thin ice", "waterfall")) and ours < theirs:
        return "short"
    return "carried"


def species(rows, maps, tables):
    """Every species a wild table holds where FireRed's player meets it -> {species: [(table, way)]} of those no made map still meets."""
    lost = {(table_key(maps[place]), kind) for kind, place, theirs, ours in rows if kind.startswith("wild: ") and not ours}
    ways = {"land": "wild: grass or cave floor", "water": "wild: surfing", "fishing": "wild: fishing"}
    met, gone = set(), collections.defaultdict(list)
    for kind, place, _, _ in rows:
        key = table_key(maps[place])
        for way, name in ways.items():
            if kind == name:
                for slot in tables[key][way]["slots"]:
                    if (key, name) in lost:
                        gone[slot["species"]].append((key, way))
                    else:
                        met.add(slot["species"])
    return {s: w for s, w in gone.items() if s not in met}


def all_of(world, data):
    _, maps, zones, layers = things.read(world, data)
    with open(ENCOUNTERS, encoding="utf-8") as f:
        tables = json.load(f)["encounters"]
    return census(maps, zones, layers, tables)


def report(rows):
    kinds = collections.defaultdict(collections.Counter)
    for kind, _, theirs, ours in rows:
        kinds[kind].update({"maps": 1, "theirs": theirs, "ours": ours, state(kind, theirs, ours): 1})
    out = ["| kind | maps | FireRed's | the made world's | maps missing it | maps short of it |", "|---|---|---|---|---|---|"]
    out += ["| %s | %d | %d | %d | %d | %d |" % (k, v["maps"], v["theirs"], v["ours"], v["missing"], v["short"]) for k, v in sorted(kinds.items())]
    lost = collections.defaultdict(list)
    for kind, place, theirs, ours in rows:
        if state(kind, theirs, ours) != "carried":
            lost[place].append("%s %d of %d" % (kind, ours, theirs))
    return out + ["", "## Missing or short, by map (made of FireRed's)", ""] + ["- %s: %s" % (p, "; ".join(v)) for p, v in sorted(lost.items())]


if __name__ == "__main__":
    found = report(all_of(sys.argv[1], sys.argv[2]))
    print("\n".join(found))
    if len(sys.argv) > 3:
        with open(sys.argv[3], "w", encoding="utf-8", newline="\n") as f:
            f.write("\n".join(found) + "\n")
