"""What still holds after the layers' last step: each placed thing by its own placing rule. Later steps move what earlier ones placed (the
widening, the pads' rooms, the own people), so the rules are asked again of the written layers."""
import glob
import json
import os

import anchors


def broken(place, zone, layer):
    """-> [(rule, event, cell)] of the placed things that break their rule."""
    cells = {k: tuple(v) for k, v in layer.get("cells", {}).items()}
    people = {"npc:%d" % n["local_id"]: n for n in place.get("npcs", [])
              if str(n.get("graphics", "")) not in ("", "0") and not str(n.get("graphics", "")).endswith(anchors.THINGS + anchors.OBSTACLES)}
    furnished = anchors.furnished(zone.get("furniture", [])) | {tuple(s["cell"]) for s in zone.get("spots", []) if str(s.get("pose", "")).startswith("chair")}
    doors = {tuple(c) for g in layer.get("gates", []) if g.get("shut") and g.get("make") == "shutter" for c in g["cells"]}
    gate = {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
    out, on = [], {}
    for ident in sorted(people):
        at = cells.get(ident)
        if at is None:
            continue
        if at in furnished:
            out.append(("in furniture", ident, at))
        if at in doors:
            out.append(("in a shut door", ident, at))
        other = on.setdefault(at, ident)
        if other != ident and tuple(people[other]["at"]) != tuple(people[ident]["at"]):
            out.append(("two on one cell", ident, at))
    for n in layer.get("named", []):
        ident = "sign:%d,%d" % (n[0], n[1])
        if ident in cells and (n[2], n[3]) in gate and cells[ident] != (n[2], n[3]):
            out.append(("a door's sign off its door", ident, cells[ident]))
    return out


def world(folder, maps):
    """broken() over every written layer of the world. -> [(place, rule, event, cell)]."""
    out = []
    for path in sorted(glob.glob(os.path.join(folder, "layers", "*.json"))):
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
        for layer in [data] + data.get("also", []):
            zone = os.path.join(folder, "zones", "%s.json" % layer["zone"])
            if layer["firered"] in maps and os.path.exists(zone):
                with open(zone, encoding="utf-8") as f:
                    out += [(layer["firered"],) + row for row in broken(maps[layer["firered"]], json.load(f), layer)]
    return out


if __name__ == "__main__":
    import sys

    with open(os.path.join(sys.argv[2], "world.json"), encoding="utf-8") as f:
        found = world(sys.argv[1], {m["id"]: m for m in json.load(f)["maps"]})
    for row in found:
        print(*row)
    print({r: sum(1 for x in found if x[1] == r) for r in sorted({x[1] for x in found})}, len(found))
