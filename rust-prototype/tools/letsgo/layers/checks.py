"""The plan checks of design 2.0.0, section 4 (test 2), for one FireRed place laid on its zone: what is wrong, one line each, or nothing.
Not checked here: the ends of scripted walks (walks.lay checks them) and a door's two ends across zones (with the zone's form)."""
import anchors

BLOCKS = ("cut_tree", "boulder")
FACES = {"MOVEMENT_TYPE_FACE_UP": (0, -1), "MOVEMENT_TYPE_FACE_DOWN": (0, 1), "MOVEMENT_TYPE_FACE_LEFT": (-1, 0), "MOVEMENT_TYPE_FACE_RIGHT": (1, 0)}


def _lines(found):
    """What can shut a way: each cut tree and boulder alone, and trigger cells side by side as one line."""
    lines = [[e] for e in found if e["kind"] in BLOCKS]
    triggers = []
    for e in (e for e in found if e["kind"] == "trigger"):
        near = [t for t in triggers if any(abs(o["at"][0] - e["at"][0]) + abs(o["at"][1] - e["at"][1]) == 1 for o in t)]
        triggers = [t for t in triggers if t not in near] + [[e] + [o for t in near for o in t]]
    return lines + triggers


def _covers(event, zone, plan):
    """The zone's cells an event fills: its cell, or the whole of its step box."""
    box = next((s.get("cells") for s in zone["spots"] if s["id"] == plan.spot_of.get(event["id"])), None)
    return set(box or [plan.cells[event["id"]]])


def _reaches(walked, ledges, shut, start, cell, pads=()):
    """`pads`: (cells, arrive) of a zone's doors to itself (warp pads): stood on, one is put down and walks on."""
    far, left = anchors.distances(walked - shut, start, ledges), list(pads)
    for _ in range(len(left)):
        for pad in [p for p in left if any(c in far for c in p[0])]:
            left.remove(pad)
            far = {**anchors.distances(walked - shut, pad[1], ledges), **far}
    return anchors._met(far, cell) < anchors.FAR


def _across(walked, ledges, start, cell):
    """Met over a counter: walked two straight cells away, the cell between not walked."""
    far = anchors.distances(walked, start, ledges)
    return any((cell[0] + dx, cell[1] + dy) not in walked and (cell[0] + 2 * dx, cell[1] + 2 * dy) in far for dx, dy in anchors.STEPS)


def _ways_in(zone):
    """The zone's cells one comes in by: every door of it, and the border cells of every side it is joined on."""
    doors = [c for s in zone["spots"] if s["kind"] == "warp" for c in s.get("cells") or [s["cell"]]]
    edges = []
    for side in {j["side"] for j in zone.get("joins", ())}:
        axis, at = {"west": (0, 0), "east": (0, zone["width"] - 1), "north": (1, 0), "south": (1, zone["height"] - 1)}[side]
        edges += [c for c in zone["walked"] | zone.get("water", set()) if c[axis] == at]
    return doors + edges


SIDE_OF = {(0, -1): "north", (0, 1): "south", (-1, 0): "west", (1, 0): "east"}


def faces(place, zone, plan, fr_walked):
    """The trainers who must be turned: {event: side} where Let's Go's facing meets a wall and FireRed's does not."""
    out = {}
    for n in place.get("npcs", []):
        ident, own = "npc:%d" % n["local_id"], FACES.get(n.get("movement"))
        if int(n.get("trainer_sight") or 0) <= 0 or ident not in plan.cells or not own or (n["at"][0] + own[0], n["at"][1] + own[1]) not in fr_walked:
            continue
        spot = next((s for s in zone["spots"] if s["id"] == plan.spot_of.get(ident)), {})
        face, (x, y) = tuple(spot.get("facing") or own), plan.cells[ident]
        if (x + face[0], y + face[1]) not in zone["walked"] and (x + own[0], y + own[1]) in zone["walked"]:
            out[ident] = SIDE_OF[own]
    return out


def check(place, zone, plan, fr_walked, fr_entrance, zone_entrance, fr_ledges=None, triggers=(), beyond=()):
    """`beyond`: the zone's cells walked to from the entrance through the dungeon's other floors (floors.py)."""
    found = anchors.events(place)
    walked, there, here = zone["walked"] | zone.get("water", set()), tuple(zone_entrance), tuple(fr_entrance)  # water is SURF's way (FireRed's own walked cells hold it)
    ledges = zone.get("ledges")
    pads = [(s["cells"], tuple(s["arrive"])) for s in zone["spots"] if s["kind"] == "warp" and s.get("to") == zone["id"]]
    mute = {"npc:%d" % n["local_id"] for n in place.get("npcs", []) if n.get("script") == "0x0" and not int(n.get("trainer_sight") or 0)}
    faults = ["%s has no cell" % ident for ident in plan.unplaced]
    placed = [e for e in found if e["id"] in plan.cells]
    stood = [e for e in placed if e["id"].startswith("npc:")]
    faults += ["%s and %s stand on one cell %s" % (a["id"], b["id"], plan.cells[a["id"]])
               for i, a in enumerate(stood) for b in stood[i + 1:] if plan.cells[a["id"]] == plan.cells[b["id"]] and a["at"] != b["at"]]
    far = dict.fromkeys(beyond, 0)
    for start in _ways_in(zone):  # one comes into a place by any of its ways, not by the first alone (a ledge lets one only down)
        if start not in far:
            far.update(anchors.distances(walked, start, ledges))
    reached = [e for e in placed if _reaches(walked, ledges, set(), there, plan.cells[e["id"]], pads) or anchors._met(far, plan.cells[e["id"]]) < anchors.FAR]
    # FireRed's own other ways in: a part of a floor walked to only by its own ladder is reached from there.
    ways = [(e["at"], plan.cells[e["id"]]) for e in placed if e["kind"] == "warp"]
    for e in (e for e in placed if e not in reached and not e.get("arrival") and e["id"] not in mute):  # where one only lands is not walked to, nor one nobody talks to
        if not _reaches(fr_walked, fr_ledges, set(), here, e["at"]) and any(
                _reaches(fr_walked, fr_ledges, set(), at, e["at"]) and _reaches(walked, ledges, set(), cell, plan.cells[e["id"]]) for at, cell in ways):
            continue
        counter = not _reaches(fr_walked, fr_ledges, set(), here, e["at"]) and _across(fr_walked, fr_ledges, here, e["at"])
        if not (counter and _across(walked, ledges, there, plan.cells[e["id"]])):
            faults.append("%s at %s cannot be reached from the entrance" % (e["id"], plan.cells[e["id"]]))
    for line in _lines(found):
        if not all(e["id"] in plan.cells for e in line):
            continue
        fr_shut = {e["at"] for e in line}
        laid = next((t["cells"] for t in triggers if line[0]["id"] in t["events"]), None)
        shut = set(laid) if laid else set().union(*(_covers(e, zone, plan) for e in line))
        if line[0]["kind"] == "cut_tree":
            shut |= set(plan.trees)
        for other in reached:
            if other["kind"] in BLOCKS + ("trigger",) or other["at"] in fr_shut:
                continue
            if _reaches(fr_walked, fr_ledges, set(), here, other["at"]) and not _reaches(fr_walked, fr_ledges, fr_shut, here, other["at"]):
                if _reaches(walked, ledges, shut, there, plan.cells[other["id"]]):
                    faults.append("%s does not shut the way to %s" % (min(e["id"] for e in line), other["id"]))
    turned = faces(place, zone, plan, fr_walked)
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        face = FACES.get(n.get("movement"))
        spot = next((s for s in zone["spots"] if s["id"] == plan.spot_of.get(ident)), {})
        ahead = face and (n["at"][0] + face[0], n["at"][1] + face[1]) in fr_walked  # FireRed's own sees something
        face = tuple(spot.get("facing") or face or ())
        if int(n.get("trainer_sight") or 0) > 0 and ahead and ident in plan.cells and ident not in turned:
            x, y = plan.cells[ident]
            if (x + face[0], y + face[1]) not in walked:
                faults.append("%s sees no walked cell" % ident)
    return faults
