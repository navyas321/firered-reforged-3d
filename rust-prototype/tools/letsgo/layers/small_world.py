"""A small made world for the game's tests (python small_world.py <out>): wave 0's six places (and six after them) as zones, their floors made up from FireRed's
own grids in data/world.json (the zone's cells are FireRed's cells), with layers laid on them by lay.py. It holds nothing of Let's Go's files.
The game's tests read the copy under rust-prototype/tests/fixtures/made-world when no real made world is named (test_small_world.py keeps it
in step with this script)."""
import hashlib
import json
import os
import sys
import tempfile

import anchors
import lay

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "data")
# zone -> (the FireRed place, its kind)
SIX = {"t001r0101": ("home", "room"), "t001r0102": ("bedroom", "room"), "t001r0201": ("rival_home", "room"),
       "t001r0301": ("lab", "room"), "town001": ("pallet", "town"), "road001": ("route1", "route")}
# ... and the next places the checks ask for: a Center, a clerk's counter, standing trainers, items and Pewter's guides.
MORE = {"town002": ("viridian", "town"), "t002pc01": ("viridian_center", "room"), "t002fs01": ("viridian_mart", "room"),
        "road002_1": ("route2", "route"), "town003": ("pewter", "town"), "t003gym01": ("pewter_gym", "room")}
PLACES = dict(SIX, **MORE)
SIDES = {"up": "north", "down": "south", "left": "west", "right": "east"}


def _zone(zone, maps, zone_of, wakes):
    place, kind = PLACES[zone]
    m = maps[place]
    cells = ["".join({"X": "#", "f": "#", "W": "~"}.get(c, ".") for c in row) for row in m["tiles"]]
    for w in m["warps"]:  # a door's own cell is stepped on
        x, y = w["at"]
        cells[y] = cells[y][:x] + "." + cells[y][x + 1:]
    doors = {}
    for w in m["warps"]:
        if w["map"] in zone_of:
            door = doors.setdefault(w["map"], {"id": "%s:door:%d" % (zone, len(doors)), "cells": [], "dir": None, "to": zone_of[w["map"]],
                                               "arrive": list(w["to"]), "face": "south"})
            door["cells"].append(list(w["at"]))
    joins = [{"to": zone_of[c["map"]], "side": SIDES[c["direction"]],
              "offset": [c["offset"], -len(maps[c["map"]]["tiles"]) if c["direction"] == "up" else len(cells)]}
             for c in m.get("connections", []) if c["map"] in zone_of]
    return {"format": 1, "zone": zone, "area": zone, "kind": kind, "origin": [0, 0], "width": len(cells[0]), "height": len(cells), "cells": cells,
            "heights": [[0] * len(cells[0]) for _ in cells], "doors": list(doors.values()), "joins": joins, "grass": [],
            # where one wakes after a heal, as a made zone says it: FireRed's own cell
            "spots": [{"id": "%s:heal:0" % zone, "kind": "heal", "cell": wakes[place]}] if place in wakes else []}


def _rows(place, maps, zone_of):
    """A place with no door to another of these has nothing to walk from: each of its events stays on FireRed's own cell, by a row."""
    if any(w["map"] in zone_of for w in maps[place]["warps"]):
        return []
    return [{"event": e["id"], "cell": list(e["at"])} for e in anchors.events(maps[place])]


def _write(path, value):
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(value, separators=(",", ":")) + "\n")


def made_from():
    """The FireRed grids the small world is made of: a hash of its places in data/world.json, which no repository tracks and trees hold in
    different makings."""
    with open(os.path.join(DATA, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    return hashlib.sha256(json.dumps([maps[place] for place, _ in PLACES.values()], sort_keys=True).encode()).hexdigest()


def make(out):
    """Writes the world into `out` (index.json, zones/, layers/) and returns lay.py's report."""
    with open(os.path.join(DATA, "world.json"), encoding="utf-8") as f:
        world = json.load(f)
    maps = {m["id"]: m for m in world["maps"]}
    wakes = {r["map"]: [r["x"], r["y"]] for r in world["respawns"]}
    zone_of = {place: zone for zone, (place, _) in PLACES.items()}
    os.makedirs(os.path.join(out, "zones"), exist_ok=True)
    with tempfile.TemporaryDirectory() as rows:
        for zone, (place, _) in PLACES.items():
            _write(os.path.join(out, "zones", zone + ".json"), _zone(zone, maps, zone_of, wakes))
            _write(os.path.join(rows, zone + ".json"), {"zone": zone, "firered": place, "rows": _rows(place, maps, zone_of)})
        _write(os.path.join(out, "index.json"), {"format": 1, "zones": list(PLACES), "areas": {z: [z] for z in PLACES},
                                                 "start": {"zone": "t001r0102", "cell": [6, 6]}})
        _write(os.path.join(out, "made-from.json"), made_from())
        return lay.lay(out, DATA, lambda w: None, rows=rows)


if __name__ == "__main__":
    print(make(sys.argv[1]))
