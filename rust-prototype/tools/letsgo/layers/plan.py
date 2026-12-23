"""The layers' step over the aliased places: read each zone and its FireRed place, anchor, check, count. Run:
python plan.py <the made world's folder (assets/letsgo/world)> <world.json> <field.json>"""
import json
import os
import sys
from typing import NamedTuple

import alias
import anchors
import checks
import lines
import walks
import zone_form


class Place(NamedTuple):
    zone: str
    events: list
    anchored: anchors.Anchored
    faults: list
    triggers: list
    walks: list
    named: list
    stands: list  # cells a row puts a made stand on (seat 2 makes it): blocked, with a thing on it


class Plan(NamedTuple):
    places: dict  # FireRed place -> Place
    doors: list  # faults of the zones' doors
    hand_rows: int
    not_made: list  # aliased places whose zone (or the zone they are entered from) is not made yet
    no_way: list  # made places that could not be laid: no way in to order their spots from


def _door_faults(zones):
    """A door's two ends: it arrives on a walked cell of its zone, and that zone has a door back. A door out of the zones read is left alone."""
    faults = []
    for data in zones.values():
        for door in data["doors"]:
            to = zones.get(door["to"])
            if to is None:
                continue
            x, z = door["arrive"]
            if not (0 <= z < len(to["cells"]) and 0 <= x < len(to["cells"][z]) and to["cells"][z][x] == "."):
                faults.append("%s arrives on a cell of %s that is not walked" % (door["id"], door["to"]))
            if not any(d["to"] == data["zone"] for d in to["doors"]):
                faults.append("%s leads to %s, which has no door back" % (door["id"], door["to"]))
    return faults


def come_from(place, zone_of, made=None):
    """Where a place's entrance is come from when its rows file does not say: its first door, else its first edge, to a place of the table (a place whose zone is made, when there is one)."""
    ways = [w["map"] for w in place.get("warps", [])] + [c["map"] for c in place.get("connections", [])]
    listed = [w for w in ways if w in zone_of]
    return next((w for w in listed if made is None or zone_of[w] in made), next(iter(listed), None))


def run(folder, firered, rows=alias.ROWS, field=None):
    """`firered`: FireRed place id -> its map of world.json; `field`: field.json, for the scripts' walks."""
    table = alias.read(rows)
    data = {}
    for zone in table.files:
        path = os.path.join(folder, "zones", zone + ".json")
        if os.path.exists(path):
            with open(path, encoding="utf-8") as f:
                data[zone] = json.load(f)
    places, not_made, no_way = {}, [], []
    for name, zone_id in table.zone_of.items():
        place, file = firered[name], table.files[zone_id]
        source = file.get("from") or come_from(place, table.zone_of, data)
        if zone_id not in data or (source and table.zone_of.get(source) not in data):
            not_made.append("%s (%s)" % (name, zone_id))
            continue
        zone = zone_form.zone(data[zone_id])
        stands = sorted(tuple(r["cell"]) for r in file["rows"] if r.get("stand"))
        zone["walked"] -= set(stands)
        walked, ledges = zone_form.fr_grid(place)
        fr_from = zone_form.fr_entrance(place, source, walked)
        zone_from = zone_form.entrance(zone, table.zone_of.get(source))
        if fr_from is None or zone_from is None:
            why = "no way in from a place of the table" if source is None else "no way from %s on %s side" % (source, "FireRed's" if fr_from is None else "the zone's")
            no_way.append("%s (%s): %s" % (name, zone_id, why))
            continue
        made = anchors.anchor(place, zone, fr_from, zone_from, walked, file["rows"], table.zone_of, ledges)
        triggers = lines.lay(place, zone, made, walked, fr_from, zone_from, ledges)
        faults = checks.check(place, zone, made, walked, fr_from, zone_from, ledges, triggers)
        laid = walks.lay(walks.read(place, field), place, zone, made, file["rows"]) if field else walks.Laid([], [], [])
        places[name] = Place(zone_id, anchors.events(place), made, faults + laid.faults, triggers, laid.walks, laid.named, stands)
    return Plan(places, _door_faults(data), alias.hand_rows(table), not_made, no_way)


def write(got, folder):
    """What the game lays on each zone: layers/<zone>.json, FireRed's events by id on the zone's cells. An unplaced event is named, not guessed."""
    os.makedirs(os.path.join(folder, "layers"), exist_ok=True)
    for name, p in got.places.items():
        made = {"format": 1, "zone": p.zone, "firered": name, "cells": {k: list(v) for k, v in sorted(p.anchored.cells.items())},
                "spots": p.anchored.spot_of, "unplaced": p.anchored.unplaced,
                "triggers": p.triggers, "walks": p.walks, "named": p.named,
                "stands": [list(c) for c in p.stands]}
        with open(os.path.join(folder, "layers", p.zone + ".json"), "w", encoding="utf-8") as f:
            json.dump(made, f)


def report(got):
    out = []
    for name, p in got.places.items():
        on_spot = len(p.anchored.spot_of)
        out.append("%s (%s): %d events, %d on a spot, %d by rule, %d unplaced, %d faults" % (
            name, p.zone, len(p.events), on_spot, len(p.anchored.cells) - on_spot, len(p.anchored.unplaced), len(p.faults)))
        if p.walks:
            out.append("  walk lists: %d" % len(p.walks))
        out += ["  " + fault for fault in p.faults]
    out += ["door: " + fault for fault in got.doors]
    out += got.no_way
    if got.not_made:
        out.append("not made yet: %d places" % len(got.not_made))
    out.append("hand rows: %d (over 10 is a stop point)" % got.hand_rows)
    return "\n".join(out)


if __name__ == "__main__":
    with open(sys.argv[2], encoding="utf-8") as f:
        maps = json.load(f)["maps"]
    with open(sys.argv[3], encoding="utf-8") as f:
        script = json.load(f)
    got = run(sys.argv[1], {m["id"]: m for m in maps}, field=script)
    write(got, sys.argv[1])
    print(report(got))
