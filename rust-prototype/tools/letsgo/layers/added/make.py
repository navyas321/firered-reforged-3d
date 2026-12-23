"""The maker of added zones (design 2.0.0, sections 5 and 7; reports/added-zones-maker-1223.md), first piece: one place Let's Go
lacks as a zone of the form world/FORM.md names, made of FireRed's own cells, and its layer, each event on its own cell.
`dress`: what the place wears, ours per kind of place: {"floor": a floor kind, "light": a light set's name}. The model is seat 2's."""
import anchors
import zone_form

KINDS = {"MAP_TYPE_TOWN": "town", "MAP_TYPE_CITY": "town", "MAP_TYPE_ROUTE": "route", "MAP_TYPE_OCEAN_ROUTE": "route",
         "MAP_TYPE_UNDERGROUND": "cave", "MAP_TYPE_INDOOR": "room", "MAP_TYPE_SECRET_BASE": "room"}
ARROWS = {0x62: "east", 0x63: "west", 0x64: "north", 0x65: "south"}
LEDGES = {(1, 0): ">", (-1, 0): "<", (0, -1): "^", (0, 1): "v"}
SPOTS = {"person": "person", "trainer": "trainer", "item": "item", "sign": "a", "trigger": "step", "cut_tree": "object", "boulder": "object"}
MODELS = {"cut_tree": "iaigiri_tree", "boulder": "kairiki_rock"}
FACES = {"MOVEMENT_TYPE_FACE_UP": "north", "MOVEMENT_TYPE_FACE_DOWN": "south", "MOVEMENT_TYPE_FACE_LEFT": "west", "MOVEMENT_TYPE_FACE_RIGHT": "east"}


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


def _doors(place, name):
    warps = {"warp:%d,%d" % tuple(w["at"]): w for w in place.get("warps", [])}
    out = []
    events = [e for e in anchors.events(place) if e["kind"] == "warp" and not e.get("arrival")]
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
    return out


def zone(place, dress):
    name, cells = place["id"], _cells(place)
    width, height = len(cells[0]), len(cells)
    grass = [[x, y] for y in range(height) for x in range(width) if place["encounter_types"][y * width + x] == 1]
    return {"format": 1, "zone": name, "area": name, "kind": KINDS.get(place.get("map_type"), "room"), "origin": [0, 0],
            "width": width, "height": height, "cells": cells, "floor_kinds": {"f": dress["floor"]},
            "floor": ["".join(" " if c == "#" else "f" for c in row) for row in cells], "heights": [[0] * width for _ in range(height)],
            "grass": grass, "doors": _doors(place, name), "joins": [], "spots": _spots(place, name), "light": dress["light"],
            "model": "models/%s.glb" % name}


def layer(place, made):
    """The zone's layers file: nothing to match, the grid being FireRed's."""
    cells = {s["event"]: s["cell"] for s in made["spots"]}
    cells.update({"warp:%d,%d" % tuple(w["at"]): list(w["at"]) for w in place.get("warps", [])})
    return {"format": 1, "zone": made["zone"], "firered": place["id"], "cells": cells, "spots": {s["event"]: s["id"] for s in made["spots"]},
            "unplaced": [], "triggers": [], "walks": [], "named": [], "stands": [], "trees": [], "faces": {}, "doors_made": [], "pc": None}
