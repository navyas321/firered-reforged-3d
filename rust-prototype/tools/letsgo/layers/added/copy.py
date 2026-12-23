"""An added place that is a Let's Go room of its kind (design 2.0.0, section 5; world/FORM.md, "Added zones"): that zone's file under
FireRed's name, only zone, area and the door's way out differing. The seven islands' Centers: a heal place of a save wakes on the copy's
heal spot (reports/heal-places-1223.md)."""
import copy

import alias
import dress2
import plan

BACK = {"north": "south", "south": "north", "east": "west", "west": "east"}


def room(source, place):
    """`source`: the made zone of the Let's Go room, with one door; `place`: FireRed's map. The upper floor's warp has no door (left out)."""
    out, name = copy.deepcopy(source), place["id"]
    way_out = next(w for w in place["warps"] if not w["map"].endswith("_center_2f"))
    out["zone"] = out["area"] = name
    for entry in out["doors"] + out["spots"]:
        entry["id"] = name + entry["id"][len(source["zone"]):]
    (door,) = out["doors"]
    door.update(to=way_out["map"], arrive=list(way_out["to"]))
    return out


def inside(source):
    """Where the town's door puts one down in the room, and the way one faces."""
    (door,) = source["doors"]
    return list(door["cells"][0]), BACK[door["dir"] or "south"]


def wake(zone):
    """A heal place's (zone, cell, facing)."""
    heal = next(s for s in zone["spots"] if s["kind"] == "heal")
    return zone["zone"], list(heal["cell"]), heal["facing"]


def lay(source, place, zones, field):
    """The copy of `source` for FireRed's `place` and its layer, laid by the ordinary anchors: (zone, layer, faults). `zones`: the made zones
    it has a way to."""
    zone = room(source, place)
    name, town = zone["zone"], zone["doors"][0]["to"]
    file = {"zone": name, "firered": name, "from": town, "rows": []}
    table = alias.Table({name: name, town: town}, {name: file}, {name: [name], town: [town]})
    firered = {name: place}
    got = plan._lay(name, place, table, name, dict(zones, **{name: zone}), firered, field)
    if not isinstance(got, plan.Place):
        return zone, None, [got[1]]
    second = dress2.of(place)
    made = {**({"dress2": second} if second else {}), **({"acts": got.acts} if got.acts else {}), **({"gates": got.gates} if got.gates else {}), "format": 1, "zone": name, "firered": name, "cells": {k: list(v) for k, v in sorted(got.anchored.cells.items())}, "spots": got.anchored.spot_of,
            "unplaced": got.anchored.unplaced, "triggers": got.triggers, "walks": got.walks, "named": got.named, "stands": [list(c) for c in got.stands],
            "trees": [], "faces": got.faces, "doors_made": [dict(d, cell=list(d["cell"])) for d in got.doors_made], "pc": got.pc, **({"shown": got.shown} if got.shown else {})}
    return zone, made, got.faults


def source_of(place, firered, zones_of, zones):
    """The zone an added room copies: that of the place Let's Go has which FireRed built the same way (tilesets and size, then the most tiles alike), with
    one door; None when there is none. `firered`: the aliased places by name; `zones`: the made zones."""
    if not place.get("indoor"):
        return None
    size = lambda p: (tuple(p.get("tilesets") or ()), len(p["tiles"][0]), len(p["tiles"]))
    alike = lambda p: sum(a == b for mine, its in zip(place["tiles"], p["tiles"]) for a, b in zip(mine, its))
    found = sorted((-alike(p), name) for name, p in firered.items() if p.get("indoor") and size(p) == size(place)
                   and len((zones.get(zones_of[name][0]) or {}).get("doors", ())) == 1)
    return zones_of[found[0][1]][0] if found else None
