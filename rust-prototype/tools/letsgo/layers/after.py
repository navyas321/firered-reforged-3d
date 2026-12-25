"""What still holds after the layers' last step: each placed thing by its own placing rule. Later steps move what earlier ones placed (the
widening, the pads' rooms, the own people), so the rules are asked again of the written layers."""
import glob
import json
import os

import anchors
import checks
import close
import own_people
import zone_form


def shut_ways(place, data, layer):
    """A story line never shuts a way FireRed leaves open: with the line's cells shut, each door and way side is still walked to on foot
    from each other one that FireRed walks to with its own line shut. -> [("a line shuts a way", line, "from to")]."""
    if not place.get("coords") or not place.get("warps"):
        return []
    zone = zone_form.zone(data)
    cells = {k: tuple(v) for k, v in layer.get("cells", {}).items()}
    # one who is there for good and never walks stands in a way as a wall does
    staying = [n for n in place.get("npcs", []) if str(n.get("flag") or "0") == "0" and "WANDER" not in str(n.get("movement", ""))
               and str(n.get("graphics", "")) not in ("", "0") and not str(n.get("graphics", "")).endswith(anchors.THINGS + anchors.OBSTACLES)]
    land = zone["walked"] - {tuple(b["cell"]) for b in layer.get("blocked", [])} - {cells["npc:%d" % n["local_id"]] for n in staying if "npc:%d" % n["local_id"] in cells}
    fr, ledges = zone_form.fr_grid(place)
    fr = fr - {tuple(n["at"]) for n in staying}
    ways = {k: ([tuple(w["at"])], [cells[k]]) for w in place["warps"] for k in ["warp:%d,%d" % tuple(w["at"])] if k in cells}
    for side, (theirs, ours) in checks.joins(place, zone, fr, land, tuple(place["warps"][0]["at"]), ledges).items():
        ways[side] = (sorted(theirs), sorted(ours))
    met = lambda far, at, floor: at in far if at in floor else anchors._met(far, at) < anchors.FAR
    out = []
    for line in checks._lines(anchors.events(place)):
        if line[0]["kind"] != "trigger" or not all(e["id"] in cells for e in line):
            continue
        laid = next((t["cells"] for t in layer.get("triggers", []) if line[0]["id"] in t["events"]), None)
        shut = {tuple(c) for c in laid} if laid else {cells[e["id"]] for e in line}
        theirs_shut = checks.closers(place, line)
        for a, (from_fr, from_zone) in sorted(ways.items()):
            if from_fr[0] in theirs_shut or not from_zone or from_zone[0] in shut:
                continue
            open_fr = anchors.distances(fr - theirs_shut, from_fr[0], ledges)
            open_ours, far = {}, {}
            for start in from_zone:
                open_ours.update(anchors.distances(land, start, zone["ledges"]))
                far.update(anchors.distances(land - shut, start, zone["ledges"]))
            out += [("a line shuts a way", min(e["id"] for e in line), "%s to %s" % (a, b)) for b, (to_fr, to_zone) in sorted(ways.items())
                    if b != a and any(met(open_fr, c, fr) for c in to_fr) and any(met(open_ours, c, land) for c in to_zone)
                    and not any(met(far, c, land) for c in to_zone)]
    return out


def far_cells(data, layer):
    """A story line keeps by its own events: -> [("a line gains a far cell", line, cell)] of the land cells it took more than close.SEAL_NEAR
    from the box round them (water is where a way round is parted: it is not asked)."""
    cells, out = layer.get("cells", {}), []
    for line in layer.get("triggers", []):
        own = [cells[e] for e in line["events"] if e in cells]
        if not own:
            continue
        x0, x1 = min(c[0] for c in own), max(c[0] for c in own)
        z0, z1 = min(c[1] for c in own), max(c[1] for c in own)
        out += [("a line gains a far cell", line["events"][0], (x, z)) for x, z in sorted(map(tuple, line["cells"]))
                if data["cells"][z][x] == "." and max(x0 - x, x - x1, 0) + max(z0 - z, z - z1, 0) > close.SEAL_NEAR]
    return out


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


def out_of_reach(zone, layer, arrivals, ours):
    """One of the people this game adds (own-scenes.json) stands where one walks to him: -> [("one of ours out of reach", npc, cell)].
    A swimmer's cell is the sea's; the parts of the Mew truck and the Game Freak table stand on ground they shut."""
    cells = layer.get("cells", {})
    mine = [(p["id"], "npc:%d" % p["local_id"]) for p in ours if not p["id"].startswith(("MEW_", "GF_"))]
    mine = [(who, npc, tuple(cells[npc])) for who, npc in mine if npc in cells]
    if not mine:
        return []
    seen = own_people._ground(layer, zone, arrivals)[1]
    return [("one of ours out of reach", npc, at) for _, npc, at in mine if zone["cells"][at[1]][at[0]] != "~"
            and at not in seen and not any((at[0] + dx, at[1] + dy) in seen for dx, dy in own_people.STEPS)]


def world(folder, maps):
    """broken() over every written layer of the world. -> [(place, rule, event, cell)]."""
    out, arrivals, ours = [], {}, {}
    for path in glob.glob(os.path.join(folder, "zones", "*.json")):
        with open(path, encoding="utf-8") as f:
            for d in json.load(f).get("doors", []):
                if d.get("arrive") and d.get("to"):
                    arrivals.setdefault(d["to"], set()).add(tuple(d["arrive"]))
    if os.path.exists(own_people.TABLE):
        with open(own_people.TABLE, encoding="utf-8") as f:
            for p in json.load(f)["people"]:
                if p.get("built", True):
                    ours.setdefault(p["map"], []).append(p)
    for path in sorted(glob.glob(os.path.join(folder, "layers", "*.json"))):
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
        for layer in [data] + data.get("also", []):
            zone = os.path.join(folder, "zones", "%s.json" % layer["zone"])
            if layer["firered"] in maps and os.path.exists(zone):
                with open(zone, encoding="utf-8") as f:
                    read = json.load(f)
                place = maps[layer["firered"]]
                rows = broken(place, read, layer) + shut_ways(place, read, layer) + far_cells(read, layer) + out_of_reach(read, layer, arrivals, ours.get(layer["firered"], ()))
                out += [(layer["firered"],) + row for row in rows]
    return out


if __name__ == "__main__":
    import sys

    with open(os.path.join(sys.argv[2], "world.json"), encoding="utf-8") as f:
        found = world(sys.argv[1], {m["id"]: m for m in json.load(f)["maps"]})
    for row in found:
        print(*row)
    print({r: sum(1 for x in found if x[1] == r) for r in sorted({x[1] for x in found})}, len(found))
