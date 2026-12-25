"""Every trainer and every item ball of FireRed's can be met in the made world: from a way into its place one walks to a cell he sees
(a trainer), or to a cell beside it (an item ball). Nobody finds that out by starting a game.

    python layers/met.py <the made world> <the game's data folder>      (from tools/letsgo): the ones that cannot be met, one a line
"""
import json
import os
import sys

import anchors
import close
import own_people

STEPS = anchors.STEPS
LOOK = {"FACE_UP": [(0, -1)], "FACE_DOWN": [(0, 1)], "FACE_LEFT": [(-1, 0)], "FACE_RIGHT": [(1, 0)]}


def _walked(layer, zone, arrivals, place):
    """What is walked from the ways into the place with every gate open, every tree and rock of FireRed's gone and everyone else standing."""
    rows = zone["cells"]
    floor = {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c in ".~"}
    floor |= {tuple(c) for key in ("open", "land") for c in layer.get(key, [])}
    floor |= {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
    floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
    people = {tuple(layer["cells"]["npc:%d" % n["local_id"]]) for n in place.get("npcs", [])
              if "npc:%d" % n["local_id"] in layer["cells"] and not any(word in n["graphics"] for word in close.CLEARED)
              and str(n.get("flag", "0")) == "0" and "TRAINER_TYPE_NORMAL" != n.get("trainer_type")}
    cells = layer["cells"]
    seeds = {tuple(v) for k, v in cells.items() if k.startswith("warp:")} | set(arrivals.get(layer["zone"], ()))
    seeds |= {(c[0] + dx, c[1] + dy) for d in zone.get("doors", []) for c in d["cells"] for dx, dy in STEPS}
    if zone.get("joins") or not seeds:
        wide = max(len(row) for row in rows)
        seeds |= {c for c in floor if c[0] in (0, wide - 1) or c[1] in (0, len(rows) - 1)}
    walk = floor - people
    seen = set()
    for seed in seeds:
        if seed not in seen:
            seen |= set(anchors.distances(walk, seed))
    return floor, seen & walk, people


def unmet(place, zone, layer, arrivals):
    """[(event, why)] of one layer."""
    floor, seen, people = _walked(layer, zone, arrivals, place)
    out = []
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        trainer = n.get("trainer_type") == "TRAINER_TYPE_NORMAL"
        if ident not in layer["cells"] or not (trainer or "ITEM_BALL" in n["graphics"]):
            continue
        x, y = layer["cells"][ident]
        if (x, y) not in floor:
            out.append((ident, "stands on no walkable cell"))
            continue
        reach = int(n.get("trainer_sight") or 0) if trainer else 0
        faced = next((v for k, v in LOOK.items() if n.get("movement", "").endswith(k)), STEPS)
        if reach == 0:
            faced, reach = STEPS, 1
        met_at = False
        for dx, dy in faced:
            for k in range(1, reach + 1):
                c = (x + dx * k, y + dy * k)
                if c not in floor or c in people:
                    break
                met_at = met_at or c in seen
        if not met_at:
            out.append((ident, "no cell he sees is walked to" if trainer else "no cell beside it is walked to"))
    return out


def world(folder, data):
    """[(place, event, FireRed cell, made cell, why)] over every written layer, and how many trainers and balls were asked."""
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}

    def read(sub):
        out = {}
        for name in sorted(os.listdir(os.path.join(folder, sub))):
            if name.endswith(".json"):
                with open(os.path.join(folder, sub, name), encoding="utf-8") as f:
                    out[name[:-5]] = json.load(f)
        return out

    zones = read("zones")
    layers = [x for d in read("layers").values() for x in [d] + d.get("also", []) if x["firered"] in maps and x["zone"] in zones]
    arrivals = {}
    for z in zones.values():
        for d in z.get("doors", []):
            if d.get("arrive") and d.get("to"):
                arrivals.setdefault(d["to"], set()).add(tuple(d["arrive"]))
    out, asked = [], [0, 0]
    for layer in layers:
        place = maps[layer["firered"]]
        for n in place.get("npcs", []):
            if "npc:%d" % n["local_id"] in layer["cells"]:
                asked[0] += n.get("trainer_type") == "TRAINER_TYPE_NORMAL"
                asked[1] += "ITEM_BALL" in n["graphics"]
        for ident, why in unmet(place, zones[layer["zone"]], layer, arrivals):
            n = next(n for n in place["npcs"] if "npc:%d" % n["local_id"] == ident)
            out.append((layer["firered"], ident, n["at"], layer["cells"][ident], why))
    return out, asked


if __name__ == "__main__":
    found, asked = world(sys.argv[1], sys.argv[2])
    for row in found:
        print("%s %s FireRed %s made %s: %s" % row)
    print("%d trainers and %d item balls asked, %d cannot be met" % (asked[0], asked[1], len(found)))
