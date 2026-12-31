"""The layers' step over the aliased places: read each zone and its FireRed place, anchor, check, count. Run:
python plan.py <the made world's folder (assets/letsgo/world)> <world.json> <field.json>"""
import collections
import functools
import json
import os
import sys
from typing import NamedTuple

import acts
import boulders
import alias
import anchors
import rooms
import bands
import centre
import doors
import floors
import gates
import ledges
import checks
import sights
import lines
import meadow
from added import seats
import split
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
    faces: dict  # trainers turned: event -> side
    doors_made: list  # FireRed ways with no Let's Go door (doors.py): {"cell", "to", "event"}
    pc: object  # a Center's made PC {"cell", "from"}, else None
    blocked: list  # [{"cell", "what"}]: cells a block row shuts, and what seat 2 stands there
    entrance: tuple  # FireRed's cell the place was walked from
    opened: list  # the zone's `shut` cells: ground where FireRed's layer is on (its story opens the walls before them)
    part: object  # of a zone that holds two places, this one's cells [x0, z0, x1, z1] (half open), else None
    acts: list = []  # furniture that answers by its cell's behaviour: [{"cell", "behavior"}]
    acts_left: list = []  # pieces no cell was found for
    gates: list = []  # what a script opens or shuts: [{"cells", "model", "spot", "at", "turn"}]
    shown: dict = {}  # things drawn on a point of their furniture: {event: [x, y, z]}
    grass: list = []  # FireRed's tall grass laid by cell where the zone has none: [[x, z]]
    land: list = []  # FireRed land with something on it, where Let's Go has sea: [[x, z]]
    currents: list = []  # FireRed's currents and waterfall on the zone's water: [[x, z, way]]
    currents_stopped: list = []  # those its current_stopped layout keeps
    ledges: list = []  # the one-way ledges a zone's rows ask of the maker: [{"cell", "way"}]
    reach: dict = {}  # trainers who see one cell farther than FireRed's figure, to the far rail: {event: cells}
    off: dict = {}  # keepers drawn off their cell's middle, where Let's Go's own stands: {event: [dx, dz]}
    things: list = []  # events of what lies or is in the way (balls, trees, rocks): no crown moves them (crowns.py)
    hand: list = []  # events a final rows file placed: no later step moves them
    sitters: list = []  # events of those who stand on a seat's metatile (added/seats.py)
    unseated: list = []  # events on a spot of Let's Go's with no seat under it (unseated()): they stand
    lifted: list = []  # spots of Let's Go's shutters no gate wears: not stood
    parts: list = []  # parts of the room's own model a zone's rows move for the maker: [{"part": [names], "by": [dx, dz]}]


class Plan(NamedTuple):
    places: dict  # FireRed place -> Place
    doors: list  # faults of the zones' doors
    hand_rows: int
    not_made: list  # aliased places whose zone (or the zone they are entered from) is not made yet
    no_way: list  # made places that could not be laid: no way in to order their spots from


# FireRed's new game (import_intro.py holds it to the source): the start cell and the console's sign it stands beside, facing south
STARTS = {"bedroom": ((6, 6), (6, 5))}


def opened_of(place, field):
    """What opens each cell the place's on-load script shuts (walks.opened), where it has one."""
    label = "%s_OnLoad" % place.get("source")
    return walks.opened(field, label, zone_form.fr_grid(place)[0]) if field and label in field["labels"] else {}


def hidden_of(place, field):
    """What the place's on-load script hides until a script shows it (walks.hidden_ways)."""
    label = "%s_OnLoad" % place.get("source")
    return walks.hidden_ways(field, label, {tuple(w["at"]) for w in place.get("warps", ())}) if field and label in field["labels"] else {}


def as_planned(faults):
    """The plan's faults that the plan can say: whether a way is shut is judged on the finished layers, every wall and gate built
    (close.walked_round); said here it named ways the walls then shut."""
    return [f for f in faults if " does not shut the way to " not in f]


def _door_faults(zones):
    """A door's two ends: it arrives on a walked cell of its zone, and that zone has a door back. A door out of the zones read is left alone."""
    faults = []
    for data in zones.values():
        for door in data["doors"]:
            to = zones.get(door["to"])
            if to is None:
                continue
            x, z = door["arrive"]
            if not (0 <= z < len(to["cells"]) and 0 <= x < len(to["cells"][z]) and to["cells"][z][x] in ".~"):
                faults.append("%s arrives on a cell of %s that is not walked" % (door["id"], door["to"]))
            if not any(d["to"] == data["zone"] for d in to["doors"]):
                faults.append("%s leads to %s, which has no door back" % (door["id"], door["to"]))
    return faults


def come_from(place, zone_of, made=None):
    """Where a place's entrance is come from when its rows file does not say: its first door, else its first edge, to a place of the table (a place whose zone is made, when there is one)."""
    ways = [w["map"] for w in place.get("warps", [])] + [c["map"] for c in place.get("connections", [])]
    listed = [w for w in ways if w in zone_of]
    return next((w for w in listed if made is None or zone_of[w] in made), next(iter(listed), None))


def _ways(place, file, table, data):
    """The places a place may be come into from: what its rows file says, else every way of its own to a place of the table, made ones first."""
    if file.get("from"):
        return [file["from"]]
    ways = [w["map"] for w in place.get("warps", [])] + [c["map"] for c in place.get("connections", [])]
    listed = [w for w in ways if w in table.zone_of]
    return sorted(listed, key=lambda w: not any(z in data for z in table.zones_of[w]))


def final_rows(file, cells, spot_of):
    """A `final` file's row cells are the last word over every step that moved them (D-1876): -> the events they place."""
    out = []
    for r in file["rows"] if file.get("final") else ():
        if "event" in r and "cell" in r and r["event"] in cells:
            if cells[r["event"]] != tuple(r["cell"]):
                spot_of.pop(r["event"], None)
            cells[r["event"]] = tuple(r["cell"])
            out.append(r["event"])
    return out


def rows_cut(file):
    """The cells of ours a row {"open": [...]} says the place cuts, exactly these; None where no row says."""
    said = [tuple(c) for r in file["rows"] if "open" in r for c in r["open"]]
    return said or None


def seated(rows, spots):
    """The events a row seats on one of Let's Go's chairs with its "sits" switch on: they keep the seat (who FireRed seats keeps it by
    seats.sitters). Without it one FireRed stands is moved off the seat (anchors.off_furniture)."""
    chairs = {s["id"] for s in spots if str(s.get("pose", "")).startswith("chair")}
    return {r.get("event") for r in rows if r.get("spot") in chairs and r.get("sits")}


def unseated(cells, spot_of, zone, sitters=(), chairs=()):
    """Of the events anchored to a spot of Let's Go's and FireRed's sitters, those with no seat: not a chair pose, and no chair, stool,
    sofa or bench on their cell (the zone's own, or `chairs`: an added room's). Who has no seat stands (BUG-5e1a7c80)."""
    seat = {tuple(c) for f in zone.get("furniture", []) if seats.SEAT.search(f.get("name", "")) for c in f.get("cells", [])} | set(chairs)
    posed = {s["id"]: str(s.get("pose", "")).startswith("chair") for s in zone.get("spots", [])}
    asked = set(sitters) | {e for e, s in spot_of.items() if s in posed}
    return sorted(e for e in asked if e in cells and not posed.get(spot_of.get(e)) and tuple(cells[e]) not in seat)


def stand_world(world):
    """unseated over every written layer: who is in `sits` with no seat under him as he now stands stands (BUG-5e1a7c80). The added places are
    written apart from the plan and later steps move people, so the maker asks it after every step. -> [report line]."""
    folder, out = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            text = f.read()
        if '"sits"' not in text:
            continue
        data, lines = json.loads(text), []
        for layer in [data] + data.get("also", []):
            path = os.path.join(world, "zones", "%s.json" % layer.get("zone"))
            if not layer.get("sits") or not os.path.exists(path):
                continue
            with open(path, encoding="utf-8") as f:
                zone = json.load(f)
            cells = {k: tuple(v) for k, v in layer.get("cells", {}).items()}
            chairs = set().union(*(seats.seat_cells(seats.rows_of(n), None) for n in (layer.get("firered"), layer.get("zone")) if n))
            gone = set(unseated(cells, layer.get("spots", {}), zone, layer["sits"], chairs))
            if gone:
                lines += ["%s: %s has no seat and stands" % (name[:-5], i) for i in layer["sits"] if i in gone]
                layer["sits"] = [i for i in layer["sits"] if i not in gone]
        if lines:
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
            out += lines
    return out


def _lay(key, place, table, zone_id, data, firered, field):
    """One place, or a part of one, on one zone: the Place, or ("not made" or "no way", why)."""
    name, file = key.split("@")[0], table.files[zone_id]
    zone = zone_form.zone(data[zone_id])
    here = [file["firered"]] + file.get("also", [])
    part = None
    if len(here) > 1:  # this place's part of a zone that holds two
        box = split.shared({n: firered[n] for n in here}, data[zone_id])
        if box is None:
            return ("no way", "%s (%s): the two places of the zone do not say which comes first" % (key, zone_id))
        part = [x0, y0, x1, y1] = list(box[name])
        inside = lambda c: x0 <= c[0] < x1 and y0 <= c[1] < y1
        zone = dict(zone, walked={c for c in zone["walked"] if inside(c)}, water={c for c in zone["water"] if inside(c)},
                    spots=[s for s in zone["spots"] if inside(s["cell"])])
        unnamed = next((r for r in file["rows"] if r.get("place") not in here), None)
        if unnamed:
            raise ValueError("%s: a row of a zone that holds two places names no place of them: %s" % (zone_id, unnamed))
        file = dict(file, rows=[r for r in file["rows"] if r["place"] == name])
        outside = next((r for r in file["rows"] if "cell" in r and not inside(r["cell"])), None)
        if outside:
            raise ValueError("%s: a row's cell is outside %s's part %s: %s" % (zone_id, name, part, outside))
    opened = [tuple(c) for c in data[zone_id].get("shut", ()) if part is None or inside(c)]
    zone["walked"] |= set(opened)
    stands = sorted(tuple(r["cell"]) for r in file["rows"] if r.get("stand"))
    zone["walked"] -= set(stands)
    blocks = [r for r in file["rows"] if "block" in r]
    unnamed = next((r for r in blocks if not r.get("what")), None)
    if unnamed:
        raise ValueError("%s: a block row does not say what stands there (nothing shuts unseen): %s" % (zone_id, unnamed))
    cuttable = {e["id"] for e in anchors.events(place) if e["kind"] == "cut_tree"}
    blocked = [(tuple(c), r["what"]) for r in blocks if r.get("with") not in cuttable for c in r["block"]]
    trees = [tuple(c) for r in blocks if r.get("with") in cuttable for c in r["block"]]
    for cells in (zone["walked"], zone["water"]):
        cells -= {c for c, _ in blocked}
    walked, ledges = zone_form.fr_grid(place)
    if "walked_part" in place:
        x0, y0, x1, y1 = place["walked_part"]
        walked = {(x, y) for x, y in walked if x0 <= x < x1 and y0 <= y < y1}
    ways = _ways(place, file, table, data)
    for source in ways:
        fr_from = zone_form.fr_entrance(place, source, walked)
        zone_from = next((c for c in (zone_form.entrance(zone, z) for z in table.zones_of.get(source, ())) if c is not None), None)
        if zone_from is None and source in here:  # come from the other part of this zone: the edge of this one that faces it
            side = next((c["direction"] for c in place.get("connections", []) if c["map"] == source), None)
            zone_from = side and zone_form._edge(zone["walked"], zone_form.FR_SIDES[side])
        if zone_from is None:  # a way in that is one way (the League's rooms): where the other side's door puts one down
            zone_from = next((tuple(d["arrive"]) for z in table.zones_of.get(source, ()) if z in data for d in data[z]["doors"] if d["to"] == zone_id), None)
        if fr_from is not None and zone_from is not None:
            door = anchors.door_of(place, zone, fr_from, source, table.zones_of)
            if door is None:  # FireRed has more doors there than Let's Go: walk from the one Let's Go's door stands for
                pairs = ((tuple(w["at"]), anchors.door_of(place, zone, tuple(w["at"]), source, table.zones_of)) for w in place.get("warps", []) if w["map"] == source)
                fr_from, door = next((p for p in pairs if p[1] is not None), (fr_from, None))
            zone_from = door or zone_from
            break
    else:
        fr_from = zone_from = None
        ends = data[zone_id]["doors"] or data[zone_id].get("joins")
        if not ends and place.get("warps") and zone["walked"]:  # a room read with no door at all: entered at its foot; its ways are made
            fr_from = zone_form.fr_entrance(place, place["warps"][0]["map"], walked)
            zone_from = min(zone["walked"], key=lambda c: (-c[1], abs(c[0] - data[zone_id]["width"] // 2)))
        if fr_from is not None and zone_from is not None:
            pass
        elif ways and not any(z in data for w in ways for z in table.zones_of[w]):
            return ("not made", "%s (%s)" % (key, zone_id))
        else:
            return ("no way", "%s (%s): no way in from %s" % (key, zone_id, ", ".join(dict.fromkeys(ways)) or "a place of the table"))
    made = anchors.anchor(place, zone, fr_from, zone_from, walked, file["rows"], table.zones_of, ledges)
    zone_form.join_warps(place, zone, made, table.zones_of)
    for ident in acts.afloat(place, made.cells, data[zone_id]["cells"], zone["walked"]):
        made.spot_of.pop(ident, None)
    for ident, cell in anchors.on_furniture(place, made.cells, walked, data[zone_id]["cells"], {r.get("event") for r in file["rows"]},
                                            acts.holders(data[zone_id].get("furniture", ()), ("showcase",))).items():
        made.cells[ident] = cell
        made.spot_of.pop(ident, None)
    made.trees.extend(c for c in trees if c not in made.trees)
    hand = {r.get("event") for r in file["rows"]}
    served = anchors.across_counters(dict(place, npcs=[n for n in place.get("npcs", []) if "npc:%d" % n["local_id"] not in hand]), made.cells,
                                     data[zone_id]["spots"], set(anchors.distances(zone["walked"], tuple(zone_from), zone.get("ledges"))), data[zone_id]["cells"], data[zone_id].get("furniture", ()),
                                     set(anchors.distances(walked, tuple(fr_from), ledges)) if fr_from else walked)  # what FireRed lets one walk to, not every floor cell
    counters = []  # another than a clerk or nurse behind a counter: the layer says the counter, the game reaches across it for those two alone
    for ident, side in sorted(served.items()):
        if not str(next(n for n in place["npcs"] if "npc:%d" % n["local_id"] == ident).get("graphics", "")).endswith(("_CLERK", "_NURSE")):
            dx, dy = anchors.SIDE_STEPS[side]
            counters.append({"cell": [made.cells[ident][0] + dx, made.cells[ident][1] + dy], "behavior": anchors.COUNTER})
    for ident in served:
        spot = next((s["id"] for s in data[zone_id]["spots"] if s["kind"] == "person" and tuple(s["cell"]) == made.cells[ident]), None)
        made.spot_of.pop(ident, None)
        if spot:
            made.spot_of[ident] = spot
    arrivals = {}
    for w in place.get("warps", []):
        there = [data[z] for z in table.zones_of.get(w["map"], ()) if z in data]
        if not any(s["kind"] == "warp" and s["to"] in table.zones_of.get(w["map"], ()) for s in zone["spots"]):
            arrivals["warp:%d,%d" % tuple(w["at"])] = [tuple(d["arrive"]) for other in there for d in other["doors"] if d["to"] == zone_id]
    found = anchors.events(place)
    side = anchors.sides(found, made.cells, walked, ledges, zone["walked"] | zone["water"], zone["ledges"])
    doors_made = doors.lay(place, zone, made, arrivals, {e["id"]: e["at"] for e in found}, side)
    doored = {c for s in zone["spots"] if s["kind"] == "warp" for c in s["cells"]}
    leads = {"warp:%d,%d" % tuple(w["at"]): w["map"] for w in place.get("warps", [])}
    for row in (r for r in file["rows"] if r.get("event") in leads and "cell" in r and tuple(r["cell"]) not in doored):  # a row's way with no door there
        doors_made.append({"cell": tuple(row["cell"]), "to": leads[row["event"]], "event": row["event"]})
    doors.unled(place, zone, made.cells, doors_made, table.zones_of, {e["id"] for e in found if e.get("arrival")})
    doors.marked(place, doors_made, data[zone_id])
    pc = centre.lay(place, zone, made)
    if pc:
        zone["walked"] -= {pc["cell"]}
    triggers = lines.lay(place, zone, made, walked, fr_from, zone_from, ledges, file["rows"])
    banded = bands.lay(place, zone, made, walked, fr_from, zone_from, ledges)  # a road's check lines cut it wall to wall
    used = {c for line in banded for c in line["cells"]}
    ids = {i for line in banded for i in line["events"]}
    triggers = banded + [dict(t, cells=[c for c in t["cells"] if c not in used] or t["cells"]) for t in triggers if not ids & set(t["events"])]
    for ident in anchors.by_boxes(place, made.cells, zone["walked"], data[zone_id]["cells"], data[zone_id].get("furniture", ()), tuple(zone_from),
                                  [c for c, _ in blocked] + list(stands), set(served), walks.addressed(place, field) if field else None, triggers):  # before the walks: a walk is from his cell
        made.spot_of.pop(ident, None)
    for ident in anchors.off_lines(place, made.cells, zone["walked"], data[zone_id]["cells"], triggers, tuple(zone_from), [c for c, _ in blocked] + list(stands), list(made.trees) + [c for c, w in blocked if "tree" in w]):
        made.spot_of.pop(ident, None)
    # judged where they end up: the two steps above move people (Pewter's aide was judged where Let's Go has him, west of the guide's line)
    faults = checks.check(place, zone, made, walked, fr_from, zone_from, ledges, triggers, floors.reach(data, zone_id, zone_from))
    faults = as_planned(faults)
    found_walks = walks.read(place, field) if field else walks.Found([], [], {})
    if data[zone_id].get("kind", "room") == "room":  # a story person is seen by the one who talks to him; a walk is from his cell
        for ident in anchors.unhidden(place, made.cells, zone["walked"], data[zone_id].get("furniture", ()), {w["actor"] for w in found_walks.walks}):
            made.spot_of.pop(ident, None)
    laid = walks.lay(found_walks, place, zone, made, file["rows"]) if field else walks.Laid([], [], [])
    ground = data[zone_id]["cells"]
    if part:  # the zone's other place has its own half
        ground = ["".join(c if part[0] <= x < part[2] and part[1] <= z < part[3] else " " for x, c in enumerate(row)) for z, row in enumerate(ground)]
    land, tall = acts.land(place, data[zone_id]["cells"], made.cells, part)
    land += [c for c in bands.pedestals(place, data[zone_id]["cells"], made.cells) if c not in land] if place.get("terrains") else []
    zone["walked"] |= {tuple(c) for c in land}
    acts.ashore(place, made.cells, data[zone_id]["cells"], zone["walked"])
    held = list(stands) + list(made.trees) + [c for c, _ in blocked] + [d["cell"] for d in doors_made] + ([pc["cell"]] if pc else [])
    if place["id"] in STARTS:
        row = anchors.console(made.cells, data[zone_id].get("furniture", ()), zone["walked"], *STARTS[place["id"]])
        if row:
            made.spot_of.pop("sign:%d,%d" % STARTS[place["id"]][1], None)
            laid.named[:] = [n for n in laid.named if n[:2] != row[:2]] + [row]
    for ident in anchors.fossils(place, made.cells, data[zone_id]["spots"], zone["walked"]):
        made.spot_of.pop(ident, None)
    led = anchors.leaders(dict(place, npcs=[n for n in place.get("npcs", []) if "npc:%d" % n["local_id"] not in hand]), made.cells, data[zone_id]["spots"], zone["walked"])
    made.spot_of.update(led)
    for ident in anchors.off_furniture(place, made.cells, zone["walked"], data[zone_id]["cells"], data[zone_id].get("furniture", ()), tuple(zone_from), held,
                                       set(served) | set(led) | seated(file["rows"], data[zone_id]["spots"]) | (set(seats.sitters(place)) if seats.SITS else set()), data[zone_id]["spots"]):
        made.spot_of.pop(ident, None)
    for ident in anchors.workable(place, made.cells, zone["walked"], tuple(zone_from), held, set(served) | set(led)):
        made.spot_of.pop(ident, None)
    unmatched = []
    for ident in anchors.open_ways(place, made.cells, zone["walked"], tuple(zone_from), walked, fr_from and tuple(fr_from), held, made.trees):
        made.spot_of.pop(ident, None)
    for ident in anchors.sealed_things(place, made.cells, zone["walked"], tuple(zone_from), walked, fr_from and tuple(fr_from), held, made.trees):
        made.spot_of.pop(ident, None)
    shown = anchors.on_points(place, made.cells, data[zone_id].get("furniture", ()), unmatched)
    shown.update(anchors.papers(place, made.cells, data[zone_id]["spots"]))
    shown.update(anchors.on_tables(place, made.cells, data[zone_id].get("furniture", ()), shown))
    # the furniture's end: shut as the table it was, where the thing is drawn on that cell (drawn on a neighbour's, its own is bare floor)
    for cell in sorted({(int(at[0]), int(at[2])) for at in shown.values()} & zone["walked"]):
        blocked.append((cell, "what the thing lies on"))
        zone["walked"] -= {cell}
    walls = {(x, z) for z, row in enumerate(data[zone_id]["cells"]) for x, c in enumerate(row) if c == "#" and (part is None or inside((x, z)))} - {c for c, _ in blocked} - set(stands) - set(made.trees) - level_walls(data[zone_id])
    blank = {(x, z) for z, row in enumerate(data[zone_id]["cells"]) for x, c in enumerate(row) if c == " " and (part is None or inside((x, z)))}
    pushed = []  # walls of the zone that are walked here: a boulder's push way (D-1546)
    goals, set_on, unsolved, holes = boulders.lay(place, zone["walked"], made.cells, laid.named, field, walls, pushed, blank,
                                                  functools.partial(joins_levels, data[zone_id]),
                                                  {tuple(c) for c in data[zone_id].get("plates", ())})
    zone["walked"] |= set(pushed)
    opened += pushed
    for ident, cell in set_on.items():
        if ident.startswith("trigger"):  # a floor switch: its event goes with it
            made.cells[ident] = cell
            for line in triggers:
                if ident in line["events"]:
                    line["cells"] = [list(cell)] if len(line["events"]) == 1 else line["cells"]
    faults += ["%s: no boulder can be pushed there" % n for n in unsolved]
    answers = acts.lay(place, ground, data[zone_id]["spots"], made.spot_of, {**made.cells, **{"held:%d" % n: c for n, c in enumerate(held)}, **{"counter:%d" % n: tuple(c["cell"]) for n, c in enumerate(counters)}}, walked, fr_from, zone_from, pc, data[zone_id].get("furniture", ()), data[zone_id].get("wall_faces", ()))
    if pc:  # its desk is two cells wide: the cell east is shut under it where no walk needs it
        stood = ("npc:", "trigger:", "warp:")
        taken = ([tuple(c) for i, c in made.cells.items() if i.startswith(stood)] + held
                 + [tuple(c) for t in triggers for c in t["cells"]] + [tuple(d["cell"]) for d in doors_made])
        east = centre.under(pc, zone["walked"], taken,
                            [tuple(c) for i, c in made.cells.items() if not i.startswith(stood)] + [tuple(a["cell"]) for a in answers[0]])
        if east:
            blocked.append((east, "under the computer"))
            zone["walked"] -= {east}
    turned = dict(checks.faces(place, zone, made, walked), **served)
    seen = checks.sight(place, zone, made, turned, walked, (walls | blank) - set(stands) - level_walls(data[zone_id]))  # Mt. Moon B2F: a wall right before a trainer
    seen = [] if rows_cut(file) else seen
    seen = [] if joins_levels(data[zone_id], set(seen) | set(pushed)) else seen
    zone["walked"] |= set(seen)
    opened += [c for c in seen if c not in opened]
    ways = {made.cells[e["id"]] for e in anchors.events(place) if e["kind"] == "warp" and e["id"] in made.cells} | {tuple(d["cell"]) for d in doors_made}
    ways |= {tuple(d["arrive"]) for other in data.values() for d in other.get("doors", []) if d.get("to") == zone_id and d.get("arrive")}
    tall = [c for c in tall if tuple(c) not in ways]
    # Seafoam's currents (D-1727): Let's Go's boxes with FireRed's own cells where it has none; a zone with no box keeps the stretch
    flows = acts.boxed(data[zone_id], part)
    if flows:
        table_of = table.zones_of
        holes_on, rides, missed = acts.water_places(name, place, zone_id, data, table_of, firered, field)
        pairs, unpaired = acts.water_pairs(place, data[zone_id], holes_on, rides)
        flows, still = acts.currents_laid(place, data[zone_id], pairs, part)
        faults += missed + unpaired + acts.current_faults(data[zone_id], flows)
    else:
        own = not data[zone_id].get("source") and (len(data[zone_id]["cells"][0]), len(data[zone_id]["cells"])) == (len(place["tiles"][0]), len(place["tiles"]))
        flows, still = acts.currents(place, data[zone_id]["cells"], part, own), acts.currents_stopped(place, data[zone_id]["cells"], part)
    for line in triggers:
        got = acts.on_current(place, line["events"], flows)
        if got:
            line["cells"] = got
            for ident, cell in zip(line["events"], got):
                made.cells[ident] = cell
    puzzle = file.get("puzzle")      # Let's Go's own shutters and statues work this floor: FireRed's rooms and set-tile cells say nothing of it
    key_doors = {} if puzzle else gates.by_rooms(place, data[zone_id], opened_of(place, field), zone_form.fr_grid(place)[0], table.zones_of)
    for ident in rooms.own(place, made.cells, zone["walked"] | zone["water"], triggers, held, key_doors):  # each in the room his own way leads to
        made.spot_of.pop(ident, None)
    for ident in [] if puzzle else rooms.keep_apart(place, made.cells, zone["walked"] | zone["water"], held):  # two rooms on one made floor: apart
        made.spot_of.pop(ident, None)
    for ident in anchors.at_the_players_side(place, made.cells, zone["walked"], found_walks, held):      # the scene's picture
        made.spot_of.pop(ident, None)
    for ident in anchors.where_firered_has_them(place, made.cells, zone["walked"], found_walks, held, triggers,
                                                 {r.get("event") for r in file["rows"] if "cell" in r}):      # beside his trigger
        made.spot_of.pop(ident, None)
    if field:  # again, now that everybody stands where he stays: a walk starts from its actor's own cell
        again = walks.lay(found_walks, place, zone, made, file["rows"])
        laid = walks.Laid(again.walks, laid.named, again.faults)
    final_rows(file, made.cells, made.spot_of)
    posts = walks.posted(field, "%s_OnTransition" % place.get("source")) if field else {}
    for ident in anchors.aside(place, made.cells, posts, laid.named, zone["walked"], held):
        made.spot_of.pop(ident, None)
    if puzzle:
        gated, named = gates.lets_go(data[zone_id], puzzle, found_walks.tiles, laid.named)
        laid = walks.Laid(laid.walks, named, laid.faults)
    else:
        gated = gates.started(gates.lay(found_walks.tiles, laid.named, data[zone_id], walked, place.get("tilesets"), opened_of(place, field), hidden=hidden_of(place, field), watched=checks.watched(place, made.cells), kept=[(tuple(map(int, k.split(':')[1].split(','))), tuple(v)) for k, v in made.cells.items() if k.startswith('warp:')], said={**key_doors, **{tuple(r["door"]): r for r in file["rows"] if "door" in r}}), laid.named, walked)
    # a shut gate is a wall to a trainer too: FireRed's own door may lie further from him than the zone's does
    shut = [c for g in gated if g.get("shut") for c in g["cells"]]
    for ident in anchors.seeing(place, made.cells, zone["walked"], data[zone_id]["cells"], tuple(zone_from), held + shut, triggers, under=anchors.furnished(data[zone_id].get("furniture", ()))):
        made.spot_of.pop(ident, None)
    # and no two of them in each other's way where FireRed has none so: one walk would start two battles
    ways_of = {side: way for way, side in checks.SIDE_OF.items()}
    looks = {s["id"]: s.get("facing") for s in data[zone_id]["spots"]}
    facing = {e: ways_of[looks[s]] for e, s in made.spot_of.items() if looks.get(s) in ways_of}
    for ident in sights.apart(place, made.cells, zone["walked"] | zone.get("water", set()), data[zone_id]["cells"], tuple(zone_from), turned, facing, held + shut, triggers,
                              under=anchors.furnished(data[zone_id].get("furniture", ()))):
        made.spot_of.pop(ident, None)
    for ident in anchors.off_rocks(made.cells, zone.get("water", set()), data[zone_id].get("rocks", ()), held):  # a swimmer clear of the model's rocks
        made.spot_of.pop(ident, None)
    anchors.statues(place, made.cells, made.spot_of, data[zone_id]["spots"], data[zone_id].get("furniture", ()), shut=(statues := []))
    for cell in sorted(set(statues) - {c for c, _ in blocked}):  # one presses a statue from before it and never stands in it
        blocked.append((cell, "let's go's own"))
        zone["walked"] -= {cell}
    anchors.computers(place, made.cells, made.spot_of, data[zone_id].get("furniture", ()))
    walled = {(x, z) for z, row in enumerate(data[zone_id]["cells"]) for x, c in enumerate(row) if c == "#"} - zone["walked"] | {c for c, _ in blocked}
    for ident in anchors.on_pieces(place, made.cells, zone["walked"], walled, {r.get("event") for r in file["rows"]}):
        made.spot_of.pop(ident, None)
    for cell in anchors.posts_shut(place, made.cells, zone["walked"], {tuple(s["cell"]) for s in data[zone_id]["spots"] if s["kind"] == "a"},
                                   {tuple(c) for g in gated for c in g["cells"]} | {tuple(v) for k, v in made.cells.items() if k.startswith("warp:")}):
        blocked.append((cell, "let's go's own"))      # its board is drawn: the maker stands none over it
        zone["walked"] -= {cell}
    for ident in anchors.behind_water(place, made.cells, zone["walked"], zone["water"]):
        made.spot_of.pop(ident, None)
    hand_placed = final_rows(file, made.cells, made.spot_of)
    things = ["npc:%d" % n["local_id"] for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith(anchors.THINGS + anchors.OBSTACLES)]
    lines.near_its_person(triggers, place, made, zone["walked"])
    return Place(zone_id, anchors.events(place), made, faults + laid.faults + unmatched, triggers, laid.walks, laid.named, stands, turned, doors_made, pc and {k: list(v) for k, v in pc.items()}, [{"cell": list(c), "what": w} for c, w in blocked], tuple(fr_from), [list(c) for c in opened], part, answers[0] + holes + [a for a in acts.falls(place, made.cells) if a not in holes] + counters, answers[1], gated, shown,
                 tall + acts.grass(place, data[zone_id], zone["walked"] - {tuple(c) for c in held} - {tuple(c) for c in tall},
                                   [(tuple(e["at"]), tuple(made.cells[e["id"]])) for e in anchors.events(place) if e["id"] in made.cells]
                                   + [((n[0], n[1]), (n[2], n[3])) for n in laid.named],
                                   ways)[:max(0, place["behaviors"].count(acts.TALL_GRASS) - len(tall))],
                 land, flows,
                 still,
                 off=anchors.keepers_off(place, made.cells, made.spot_of, data[zone_id]["spots"]),
                 reach=checks.reach(place, zone, made.cells, made.spot_of, turned, walked), things=things, hand=hand_placed, lifted=gates.lifted(data[zone_id], gated), sitters=seats.sitters(place),
                 unseated=unseated(made.cells, made.spot_of, data[zone_id], seats.sitters(place), seats.seat_cells(seats.rows_of(name), None)))


LEDGE = {">": (1, 0), "<": (-1, 0), "v": (0, 1), "^": (0, -1)}


LEVEL = 100  # the heights' unit: one floor above another (a slope or stair goes by quarters)


def joins_levels(zone, cells):
    """Would the shut `cells`, walked, be a way from floor at one level to floor at another (side by side ones counted as one opening)?"""
    grid, heights = zone.get("cells", ()), zone.get("heights")
    left = {tuple(c) for c in cells}
    while heights and left:
        group, seen = [left.pop()], []
        for x, z in group:
            for dx, dz in anchors.STEPS:
                c = (x + dx, z + dz)
                if c in left:
                    left.remove(c)
                    group.append(c)
                elif 0 <= c[1] < len(grid) and 0 <= c[0] < len(grid[c[1]]) and grid[c[1]][c[0]] == ".":
                    seen.append(heights[c[1]][c[0]])
        if seen and max(seen) - min(seen) >= LEVEL:
            return True
    return False


def level_walls(zone):
    """The shut cells that alone lie between floor at two levels."""
    return {(x, z) for z, row in enumerate(zone.get("cells", ())) for x, c in enumerate(row) if c == "#" and joins_levels(zone, [(x, z)])}


def _from_doors(zone):
    """-> the zone's shut cells, its floor, and of every cell one can come to from its doors: how many shut cells that takes, and the way."""
    shut = {tuple(c) for c in zone.get("shut", ())} - level_walls(zone)
    grid = zone.get("cells", ())
    ledge = {(x, z): LEDGE[c] for z, row in enumerate(grid) for x, c in enumerate(row) if c in LEDGE}  # walked its one way
    floor = ({(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c == "."} | set(ledge)) - shut
    around = lambda c: [(c[0] + dx, c[1] + dy) for dx, dy in anchors.STEPS]
    doors = [tuple(c) for d in zone.get("doors", []) for c in d["cells"]]
    cost, back = {}, {}
    queue = collections.deque()
    for c in [n for d in doors for n in [d] + around(d) if n in floor]:
        cost[c] = 0
        queue.append(c)
    while queue:  # 0-1: a shut cell costs one, floor none
        at = queue.popleft()
        for c in around(at):
            step = 1 if c in shut else 0
            way = (c[0] - at[0], c[1] - at[1])
            if ledge.get(at, way) != way or ledge.get(c, way) != way:
                continue
            if (c in floor or c in shut) and cost[at] + step < cost.get(c, len(shut) + 1):
                cost[c], back[c] = cost[at] + step, at
                queue.append(c) if step else queue.appendleft(c)
    return shut, floor, cost, back


def needed(laid, zone):
    """The fewest of the zone's `shut` cells that bring every person, trigger, warp and door of a lay within walking of the zone's doors."""
    shut, floor, cost, back = _from_doors(zone)
    around = lambda c: [(c[0] + dx, c[1] + dy) for dx, dy in anchors.STEPS]
    doors = [tuple(c) for d in zone.get("doors", []) for c in d["cells"]]
    things = [tuple(c) for i, c in getattr(laid.anchored, "cells", {}).items() if i.startswith(("npc:", "trigger:", "warp:"))]
    out = set()
    for thing in things + doors + [tuple(d["cell"]) for d in laid.doors_made]:
        ends = [c for c in ([thing] if thing in shut or thing in floor else around(thing)) if c in cost]
        at = min(ends, key=lambda c: (cost[c], c[1], c[0]), default=None)
        while at is not None:
            if at in shut:
                out.add(at)
            at = back.get(at)
    return sorted(out)


def opened_where_needed(key, place, table, zone_id, data, firered, field, lay=None):
    """A zone's `shut` cells (a gym's free collision nobody comes to: Cerulean's is its pool) stay shut, but for the fewest that lead to a
    FireRed person, trigger, warp or door standing on or behind them (Cinnabar's quiz walls); never the whole room."""
    lay = lay or _lay
    zone = data[zone_id]
    said = rows_cut(getattr(table, "files", {}).get(zone_id, {"rows": []}))
    if said is not None:      # the rows say the cut whole
        return lay(key, place, table, zone_id, dict(data, **{zone_id: dict(zone, shut=[list(c) for c in sorted(said)])}), firered, field)
    if zone.get("shut") and zone.get("doors") and not zone.get("joins"):  # floor no door ever leads to is nobody's standing ground
        come = _from_doors(zone)[2]
        zone = dict(zone, cells=["".join("#" if c == "." and (x, z) not in come else c for x, c in enumerate(row)) for z, row in enumerate(zone["cells"])])
        data = dict(data, **{zone_id: zone})
    got = lay(key, place, table, zone_id, data, firered, field)
    if not zone.get("shut") or not isinstance(got, Place):
        return got
    rest = {k: v for k, v in zone.items() if k != "shut"}
    opened = set(needed(got, zone))
    while True:  # laid with fewer cells a person may stand elsewhere: until what he needs is open (it only grows)
        cells = [list(c) for c in sorted(opened)]
        got = lay(key, place, table, zone_id, dict(data, **{zone_id: dict(rest, shut=cells) if cells else rest}), firered, field)
        if not isinstance(got, Place) or set(needed(got, zone)) <= opened:
            return got
        opened |= set(needed(got, zone))


def wanted(only, data, zones_of, firered):
    """The FireRed places a run of the zones `only` lays: those on them and on the zones they join, and those a warp of theirs leads to or
    comes from (a way's two ends take one door: doors.agree). A zone of `only` that no row names is an added place under its FireRed name:
    the places its warps lead to are laid too, or its doors are left naming them (added/make.py retarget), and the game drops such a door."""
    near = set(only) | {j["to"] for z in only for j in data.get(z, {}).get("joins", []) if j.get("to")}
    out = {name for name, ids in zones_of.items() if near & set(ids)}
    ends = lambda name: {w["map"] for w in firered.get(name, {}).get("warps", [])}
    named = out | set(only)
    return out | {end for name in named for end in ends(name)} | {name for name in zones_of if ends(name) & named}


SIDE_BY_SIDE = 24      # places: fewer are laid here, one after another
_SHARED = []      # what every place's anchoring reads, held once in each worker


def _start(*shared):
    _SHARED[:] = shared


def _laid(job):
    """One place, or a part of one, anchored: it reads the shared files and writes nothing."""
    key, part, zone_id = job
    table, data, firered, field = _SHARED
    return opened_where_needed(key, part, table, zone_id, data, firered, field)


def run(folder, firered, rows=alias.ROWS, field=None, only=None):
    """`only`: zones; the places of these, of the zones they join and of the other ends of their ways alone are laid (`wanted`).
    `firered`: FireRed place id -> its map of world.json; `field`: field.json, for the scripts' walks."""
    table = alias.read(rows)
    data = {}
    for zone in table.files:
        path = os.path.join(folder, "zones", zone + ".json")
        if os.path.exists(path):
            with open(path, encoding="utf-8") as f:
                data[zone] = json.load(f)
    asked = {zone: [{"cell": r["ledge"], "way": r["way"]} for r in file["rows"] if "ledge" in r] for zone, file in table.files.items()}
    for zone in data:
        if asked[zone]:
            data[zone]["cells"] = ledges.marked(data[zone]["cells"], asked[zone])
    places, not_made, no_way = {}, [], []
    place_of = {zone_id: file["firered"] for zone_id, file in table.files.items()}
    some = None if only is None else wanted(only, data, table.zones_of, firered)
    jobs = []
    for name, zone_ids in table.zones_of.items():
        if some is not None and name not in some:
            continue
        if any(z not in data for z in zone_ids):
            not_made += ["%s (%s)" % (name, z) for z in zone_ids]
            continue
        cut = split.parts(firered[name], zone_ids, data, place_of) if len(zone_ids) > 1 else {zone_ids[0]: firered[name]}
        if cut is None:
            no_way.append("%s: on %d zones and no join says which end each is" % (name, len(zone_ids)))
            continue
        for zone_id in zone_ids:
            jobs.append((name if len(zone_ids) == 1 else name + "@" + zone_id, cut[zone_id], zone_id))
    import par
    n = 1 if len(jobs) < SIDE_BY_SIDE else par.workers(len(jobs), memory_each=1 << 29)
    for (key, _, zone_id), got in zip(jobs, par.run_ordered(_laid, jobs, n=n, initializer=_start, initargs=(table, data, firered, field))):
        if isinstance(got, Place):
            # a way round that no event of FireRed's names: a barrier a row stands in it until FireRed's flag
            barriers = [{"cells": r["gate"], "model": None, "make": "barrier", "opens": r["opens"], "shut": True}
                        for r in table.files[zone_id]["rows"] if "gate" in r]
            places[key] = got._replace(ledges=asked[zone_id], gates=list(got.gates) + barriers,
                                       parts=[{"part": r["part"], "by": r["by"]} for r in table.files[zone_id]["rows"] if "part" in r])
        else:
            (not_made if got[0] == "not made" else no_way).append(got[1])
    for _, one, two, cells in doors.agree([(key.split("@")[0], p.anchored.cells, p.doors_made) for key, p in places.items()], firered):
        spots = next(p.anchored.spot_of for p in places.values() if p.anchored.cells is cells)
        moved = {a: spots.pop(b) for a, b in ((one, two), (two, one)) if b in spots}
        spots.update(moved)
    return Plan(places, _door_faults(data), alias.hand_rows(table), not_made, no_way)


def write(got, folder):
    """What the game lays on each zone: layers/<zone>.json, FireRed's events by id on the zone's cells. An unplaced event is named, not guessed."""
    os.makedirs(os.path.join(folder, "layers"), exist_ok=True)
    zones = {}
    for name, p in got.places.items():
        made = {"format": 1, "zone": p.zone, "firered": name.split("@")[0], "cells": {k: list(v) for k, v in sorted(p.anchored.cells.items())},
                "spots": p.anchored.spot_of, "unplaced": p.anchored.unplaced,
                "triggers": p.triggers, "walks": p.walks, "named": p.named,
                "stands": [list(c) for c in p.stands], "trees": [list(c) for c in p.anchored.trees], "faces": p.faces, "doors_made": [dict(d, cell=list(d["cell"])) for d in p.doors_made], "pc": p.pc}
        sitting = [i for i in p.sitters if i in made["cells"]]
        if sitting:
            made["seat_sitters"] = sitting
            if seats.SITS:
                made["sits"] = [i for i in sitting if i not in p.unseated]
        if p.opened:
            made["open"] = p.opened
        if p.parts:
            made["moved"] = p.parts
        if p.acts:
            made["acts"] = p.acts
        if p.gates:
            made["gates"] = p.gates
        if p.lifted:
            made["lifted"] = p.lifted
        if p.shown:
            made["shown"] = p.shown
        if p.reach:
            made["reach"] = p.reach
        if p.grass:
            made["grass"] = p.grass
        if p.land:
            made["land"] = p.land
        if p.off:
            made["off"] = p.off
        if p.currents:
            made["currents"] = p.currents
        if p.currents_stopped:
            made["currents_stopped"] = p.currents_stopped
        if p.ledges:
            made["ledges"] = p.ledges
        if p.things:
            made["things"] = p.things
        if p.hand:
            made["hand"] = p.hand
        if p.blocked:
            made["blocked"] = p.blocked
        if p.part:
            made["part"] = p.part
        if p.zone in zones:  # the zone's second FireRed place
            zones[p.zone].setdefault("also", []).append(made)
        else:
            zones[p.zone] = made
    park = os.path.join(folder, "zones", meadow.ZONE + ".json")
    if os.path.exists(park):  # the Safari's first field: Let's Go's zone, no FireRed place of its own
        with open(park, encoding="utf-8") as f:
            zone = json.load(f)
        if zone.get("shut"):
            zones[meadow.ZONE] = meadow.lay(zone)
    for zone_id, made in zones.items():
        with open(os.path.join(folder, "layers", zone_id + ".json"), "w", encoding="utf-8") as f:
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
