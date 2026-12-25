"""The cells of a made place a scene may start on: walked to from a way in, nobody's, no trigger's, no door's or warp's, and in no
trainer's sight. A scene that starts anywhere else plays something other than its own.

    python layers/starts.py <the made world> <the game's data folder> <FireRed map>      (from tools/letsgo)
"""
import json
import os
import sys

import met


def starts(place, zone, layer, arrivals):
    """{(x, z)} of one layer's zone."""
    _, seen, _ = met._walked(layer, zone, arrivals, place)
    held = {tuple(v) for v in layer["cells"].values()}
    held |= {tuple(c) for t in layer.get("triggers", []) for c in t["cells"]}
    held |= {tuple(c) for d in zone.get("doors", []) for c in d["cells"]}
    held |= {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        if n.get("trainer_type") != "TRAINER_TYPE_NORMAL" or ident not in layer["cells"]:
            continue
        x, y = layer["cells"][ident]
        for dx, dy in met._faced(n, ident, zone, layer, True):
            held |= {(x + dx * k, y + dy * k) for k in range(1, int(n.get("trainer_sight") or 0) + 1)}
    rows = zone["cells"]
    return {c for c in seen - held if 0 <= c[1] < len(rows) and 0 <= c[0] < len(rows[c[1]]) and rows[c[1]][c[0]] == "."}


def of_world(folder, data, where):
    """{zone: sorted starts} of FireRed's map `where`."""
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        place = next(m for m in json.load(f)["maps"] if m["id"] == where)
    zones, arrivals = met._zones(folder)
    out = {}
    for name in sorted(os.listdir(os.path.join(folder, "layers"))):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, "layers", name), encoding="utf-8") as f:
            got = json.load(f)
        for layer in [got] + got.get("also", []):
            if layer["firered"] == where and layer["zone"] in zones:
                out[layer["zone"]] = sorted(starts(place, zones[layer["zone"]], layer, arrivals))
    return out


if __name__ == "__main__":
    for zone, cells in of_world(*sys.argv[1:4]).items():
        print(zone, json.dumps([list(c) for c in cells]))
