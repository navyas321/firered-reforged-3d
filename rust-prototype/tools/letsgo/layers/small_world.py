"""A small made world for the game's tests (python small_world.py <out>): wave 0's six places as zones, their floors made up from FireRed's
own grids in data/world.json (the zone's cells are FireRed's cells), with layers laid on them by lay.py. It holds nothing of Let's Go's files.
The game's tests read the copy under rust-prototype/tests/fixtures/made-world when no real made world is named (test_small_world.py keeps it
in step with this script)."""
import json
import os
import sys
import tempfile

import lay

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "data")
# zone -> (the FireRed place, its kind)
SIX = {"t001r0101": ("home", "room"), "t001r0102": ("bedroom", "room"), "t001r0201": ("rival_home", "room"),
       "t001r0301": ("lab", "room"), "town001": ("pallet", "town"), "road001": ("route1", "route")}
SIDES = {"up": "north", "down": "south", "left": "west", "right": "east"}


def _zone(zone, maps, zone_of):
    place, kind = SIX[zone]
    m = maps[place]
    cells = ["".join({"X": "#", "f": "#", "W": "~"}.get(c, ".") for c in row) for row in m["tiles"]]
    for w in m["warps"]:  # a door's own cell is stepped on
        x, y = w["at"]
        cells[y] = cells[y][:x] + "." + cells[y][x + 1:]
    # Route 1 has no door to walk from: its people and sign get spots of their own.
    spots = [{"id": "%s:%s:%d" % (zone, k, i), "kind": k, "cell": list(e["at"]), "at": [e["at"][0] + 0.5, 0.0, e["at"][1] + 0.5], "facing": "south"}
             for k, key in (("person", "npcs"), ("sign", "signs")) for i, e in enumerate(m.get(key, [])) if place == "route1"]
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
            "heights": [[0] * len(cells[0]) for _ in cells], "doors": list(doors.values()), "joins": joins, "spots": spots, "grass": []}


def _write(path, value):
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(value, separators=(",", ":")) + "\n")


def make(out):
    """Writes the world into `out` (index.json, zones/, layers/) and returns lay.py's report."""
    with open(os.path.join(DATA, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    zone_of = {place: zone for zone, (place, _) in SIX.items()}
    os.makedirs(os.path.join(out, "zones"), exist_ok=True)
    with tempfile.TemporaryDirectory() as rows:
        for zone, (place, _) in SIX.items():
            _write(os.path.join(out, "zones", zone + ".json"), _zone(zone, maps, zone_of))
            _write(os.path.join(rows, zone + ".json"), {"zone": zone, "firered": place, "rows": []})
        _write(os.path.join(out, "index.json"), {"format": 1, "zones": list(SIX), "areas": {z: [z] for z in SIX},
                                                 "start": {"zone": "t001r0102", "cell": [6, 6]}})
        return lay.lay(out, DATA, lambda w: None, rows=rows)


if __name__ == "__main__":
    print(make(sys.argv[1]))
