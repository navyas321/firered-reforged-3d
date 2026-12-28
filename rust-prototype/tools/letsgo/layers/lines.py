"""Step triggers (design 2.0.0, section 4, rule 3): a line of FireRed's trigger cells takes the zone's step boxes where those part the same two sides;
else the shortest straight run of walked cells that parts them; a line that parts nothing stays on the cells it was anchored to."""
import json
import os

import anchors
import checks
import cut
import poses
import zone_form

NEAR = (2, 4, 8, 1000)  # a narrowest way is looked for this near FireRed's thing first


def _narrowest(walked, parted, there, start, here, held, ledges):
    """The fewest cells near `here` that part exactly what is in `parted` from the rest; None when there are none."""
    def beside(cell):
        return [c for c in [cell] + [(cell[0] + dx, cell[1] + dy) for dx, dy in anchors.STEPS] if c in walked][:1 if cell in walked else 4]

    near = [start] + [c for name, at in there.items() if name not in parted for c in beside(at)]
    far = [c for name in parted for one in (there[name] if isinstance(there[name], frozenset) else [there[name]]) for c in beside(one)]
    for reach in NEAR:
        out = {c for c in walked if abs(c[0] - here[0]) + abs(c[1] - here[1]) > reach}
        cells = cut.narrowest(walked, near, far, set(held) | out)
        if cells and _parted(walked, ledges, set(cells), start, there) == parted:
            return cells
    return None


def _parted(walked, ledges, shut, start, cells, open_=None):
    """Which of `cells` (by name) `shut` cuts off from `start`. `open_`: the distances with nothing shut, where the caller holds them."""
    open_ = anchors.distances(walked, start, ledges) if open_ is None else open_
    closed = anchors.distances(walked - shut, start, ledges)

    def met(far, c):  # a join is met by standing on one of its border cells, not beside it
        return min(far.get(x, anchors.FAR) for x in c) if isinstance(c, frozenset) else anchors._met(far, c)

    return {name for name, c in cells.items() if met(open_, c) < anchors.FAR and met(closed, c) >= anchors.FAR}


def _meets(walked, ledges, start, cells):
    """Whether any of `cells` (a name to a cell, or to a join's cells) is met from `start`."""
    far = anchors.distances(walked, start, ledges)
    return any(any(x in far for x in c) if isinstance(c, frozenset) else anchors._met(far, c) < anchors.FAR for c in cells.values())


def _ways(spots):
    """Step boxes side by side are the boxes of one way."""
    ways = []
    for s in spots:
        box = set(s.get("cells") or [s["cell"]])
        near = [w for w in ways if any(abs(a[0] - b[0]) + abs(a[1] - b[1]) == 1 for a in w for b in box)]
        ways = [w for w in ways if w not in near] + [box.union(*near)]
    return ways


def _runs(walked):
    """Every straight run of walked cells from wall to wall, the shortest first."""
    out = []
    for dx, dz in ((1, 0), (0, 1)):
        for x, z in walked:
            if (x - dx, z - dz) not in walked:
                run = set()
                while (x, z) in walked:
                    run.add((x, z))
                    x, z = x + dx, z + dz
                out.append(run)
    return sorted(out, key=lambda r: (len(r), min(r)))


def _shut_in_place(place, found, others, zone, plan, fr_walked, fr_entrance, zone_entrance, fr_ledges, hand=()):
    """A cut tree or a boulder shuts what it shut in FireRed: the same anchored things apart with it, joined without it. Where
    Let's Go's own spot does not, it goes to the nearest one walked cell that does; none: it stays, and the check says so.
    A cut tree first takes a cell of Let's Go's own cut tree that shuts the same: Let's Go laid its gap there (D-1743)."""
    theirs = {s["id"]: s for s in zone.get("cut_trees", ())}
    wet = {(x, y) for y, row in enumerate(place.get("tiles") or ()) for x, c in enumerate(row) if c == "W"}
    both, swum = zone, fr_walked
    for block in (e for e in found if e["kind"] in checks.BLOCKS and e["id"] in plan.cells and e["id"] not in hand):      # a row's blocker stays
        fr_walked, zone = swum, both
        ways = {e["id"]: e["at"] for e in others if e["id"] in plan.cells}
        parted = _parted(fr_walked, fr_ledges, {block["at"]}, tuple(fr_entrance), ways)
        # CUT comes before SURF: a tree that shuts nothing only for a way round by water, and a door on foot, shuts that door
        if block["kind"] == "cut_tree" and not parted and wet:
            fr_walked = swum - wet
            dry = _parted(fr_walked, fr_ledges, {block["at"]}, tuple(fr_entrance), ways)
            if any(ident.startswith("warp:") for ident in dry):
                parted = dry
                zone = dict(both, walked=both["walked"] - both.get("water", set()))
        there = {e["id"]: plan.cells[e["id"]] for e in others if e["id"] in plan.cells}
        here = plan.cells[block["id"]]

        unshut = []      # (asked for every cell that might take it, the same each time)

        def parts(cell):
            if not unshut:
                unshut.append(anchors.distances(zone["walked"], tuple(zone_entrance), zone.get("ledges")))
            return _parted(zone["walked"], zone.get("ledges"), {cell}, tuple(zone_entrance), there, unshut[0]) == parted

        doors = [tuple(zone_entrance)] + [plan.cells[e["id"]] for e in found if e["kind"] == "warp" and e["id"] in plan.cells]
        taken = set(plan.cells.values()) | set(doors) | {(x + dx, y + dy) for x, y in doors for dx, dy in anchors.STEPS}  # never on a doorstep
        if block["kind"] == "cut_tree":
            laid = _on_lets_gos(zone, theirs, parted, there, tuple(zone_entrance), here, (taken - {here}) | set(plan.trees))
            if laid:
                theirs.pop(laid[0])
                if laid[1][0] != here:
                    plan.spot_of.pop(block["id"], None)
                plan.cells[block["id"]] = laid[1][0]
                plan.trees.extend(laid[1][1:])
                continue
        if parts(here):  # a blocker that shut nothing shuts nothing here either
            continue
        def narrow(c):  # the way's own narrow place first, then the nearest
            open_sides = sum((c[0] + dx, c[1] + dy) in zone["walked"] for dx, dy in anchors.STEPS)
            return (open_sides, abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0])

        grows = zone.get("bare", set()) if block["kind"] == "cut_tree" else set()  # no tree on water or a bridge
        near = sorted(zone["walked"] - taken - grows, key=narrow)
        cells = [next((c for c in near if parts(c)), None)]
        if parted and cells[0] is None and block["kind"] == "cut_tree":  # a way wider than one: more trees across it
            cells = _narrowest(zone["walked"], parted, there, tuple(zone_entrance), here, set(doors) | grows, zone.get("ledges"))
        def beyond(cell):  # what a blocker on `cell` shuts that FireRed's did not
            return _parted(zone["walked"], zone.get("ledges"), {cell}, tuple(zone_entrance), there) - parted

        if not (cells and cells[0]) and beyond(here):  # no cell does what his did: then none may do more
            cells = [max((c for c in near if not beyond(c)), default=None, key=lambda c: len(_parted(zone["walked"], zone.get("ledges"), {c}, tuple(zone_entrance), there)))]  # of those, the one that shuts most of his
        balls = {"npc:%d" % n["local_id"] for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith("_ITEM_BALL")}
        now = _parted(zone["walked"], zone.get("ledges"), {cells[0] if cells and cells[0] else here}, tuple(zone_entrance), there)
        if parted and parted <= balls and not parted <= now:  # no cell shuts them where they lie: they go into a nook the blocker shuts
            all_of = set(anchors.distances(zone["walked"], tuple(zone_entrance), zone.get("ledges")))
            for c in near:
                nook = all_of - set(anchors.distances(zone["walked"] - {c}, tuple(zone_entrance), zone.get("ledges"))) - {c}
                if len(nook) >= len(parted) and not nook & (taken | {at for i, at in there.items() if i not in parted}):
                    cells = [c]
                    for ident, at in zip(sorted(parted), sorted(nook, key=lambda n: (abs(n[0] - there[sorted(parted)[0]][0]) + abs(n[1] - there[sorted(parted)[0]][1]), n))):
                        plan.cells[ident] = at
                        plan.spot_of.pop(ident, None)
                    break
        if cells and cells[0]:
            first = min(cells, key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0]))
            plan.cells[block["id"]] = first
            plan.spot_of.pop(block["id"], None)
            plan.trees.extend(c for c in cells if c != first)


def _on_lets_gos(zone, spots, parted, there, start, here, held):
    """(spot id, cells) where Let's Go's own cut tree shuts what FireRed's shut: its cell, else the cells under it; None: none does. One
    that shuts nothing takes such a cell only from beside it (it is then that tree's own)."""
    free = zone["walked"] - zone.get("bare", set()) - held
    near = sorted(spots.values(), key=lambda s: (abs(s["cell"][0] - here[0]) + abs(s["cell"][1] - here[1]), s["id"]))
    for s in near:
        if not parted and abs(s["cell"][0] - here[0]) + abs(s["cell"][1] - here[1]) > 1:
            continue
        under = [c for c in poses.footprint(s) if c in free]
        if under[:1] != [tuple(s["cell"])]:
            continue
        for cells in (under[:1], under):
            if _parted(zone["walked"], zone.get("ledges"), set(cells), start, there) == parted:
                return s["id"], cells
    return None


def _before_the_door(line, parted, others, plan, walked):
    """A line that is only the step before one door (Viridian's locked gym) is the steps before that door in the zone: a street that
    parts the same is another place, with other doors on it. -> the cells, or None: the line is not such a one."""
    doors = [e for e in others if e["kind"] == "warp" and all(abs(e["at"][0] - t["at"][0]) + abs(e["at"][1] - t["at"][1]) == 1 for t in line)]
    on_it = {e["id"] for e in others if len(doors) == 1 and e["at"] == doors[0]["at"]}  # the gym's sign hangs on its door
    if len(doors) != 1 or doors[0]["id"] not in parted or parted - on_it or doors[0]["id"] not in plan.cells:
        return None
    x, y = plan.cells[doors[0]["id"]]
    for ident in on_it - {doors[0]["id"]}:  # what hangs on the door in FireRed hangs on it here
        if ident in plan.cells:
            plan.cells[ident] = (x, y)
            plan.spot_of.pop(ident, None)
    # a person standing on one of them does not leave it out: the line is there when he is gone
    return sorted({(x + dx, y + dy) for dx, dy in ((0, 1), (0, -1), (1, 0), (-1, 0))} & walked, key=lambda c: (c[1], c[0])) or None


def _mouth(walked, shut, ground, mine):
    """A line as wide as the way it stands at (Nugget Bridge, with who stands on it): the zone's line is as wide as the zone's way
    there. `walked`, `shut`: FireRed's; `ground`, `mine`: the zone's walked land and the line's anchored cells. -> cells, or None."""
    def run(cells, at, along):
        out = set()
        for way in (1, -1):
            c = at
            while c in cells:
                out.add(c)
                c = (c[0] + way * along[0], c[1] + way * along[1])
        return out

    for axis, along in ((1, (1, 0)), (0, (0, 1))):
        if len({c[axis] for c in shut}) != 1 or len({c[axis] for c in mine}) != 1:
            continue
        for step in (1, -1):
            off = (step * along[1], step * along[0])
            beside = {(x + off[0], y + off[1]) for x, y in shut}
            if run(walked, min(beside), along) != beside:
                continue
            x, y = min(mine)
            way = run(ground, (x + off[0], y + off[1]), along)
            cells = {(a - off[0], b - off[1]) for a, b in way}
            if set(mine) < cells <= ground:
                return sorted(cells, key=lambda c: (c[1], c[0]))
    return None


def _afloat(water, cells, line):
    """A step FireRed fires only on a surfer (elevation 1: Seafoam's current, Route 23's badge guards) lies across the zone's water nearest
    `cells`, from shore to shore as the line runs: laid on the land beside it no surfer ever stepped on it."""
    dx = 1 if len({e["at"][1] for e in line}) == 1 else 0
    x, y = min(water, key=lambda w: (min(abs(w[0] - a) + abs(w[1] - b) for a, b in cells), w[1], w[0]))
    found = [(x, y)]
    for way in (-1, 1):
        at = (x + way * dx, y + way * (1 - dx))
        while at in water:
            found.append(at)
            at = (at[0] + way * dx, at[1] + way * (1 - dx))
    return sorted(found, key=lambda c: (c[1], c[0]))


def event_of(k, events, cells):
    """The event cell `k` of a line fires, as the game gives it out (world_layer.rs `line_event`). A line shorter than twice FireRed's gives
    each event its own row in order and the rows beyond are the last's (Pewter's aide: a road one row wider than FireRed's three)."""
    return min(k, events - 1) if events < cells < 2 * events else k * events // cells


def lay(place, zone, plan, fr_walked, fr_entrance, zone_entrance, fr_ledges=None, rows=()):
    """Lays each line on the zone (the trigger events' cells in `plan` are set to it): [{"events", "cells"}]. A row {"line": [events],
    "cells"} of the zone's rows file names the run itself."""
    water = zone.get("water", set())
    zone = dict(zone, walked=zone["walked"] | water)  # a line shuts the water beside the way too
    found = anchors.events(place)
    silent = checks.mute(place)
    others = [e for e in found if e["kind"] not in ("trigger",) + checks.BLOCKS and e["id"] not in silent]
    _shut_in_place(place, found, others, zone, plan, fr_walked, fr_entrance, zone_entrance, fr_ledges, {r.get("event") for r in rows if "cell" in r})
    ways = _ways([s for s in zone["spots"] if s["kind"] == "trigger"])
    out = []
    walk = anchors.distances(fr_walked, tuple(fr_entrance), fr_ledges)
    laid = []  # (FireRed's shut cells, the zone's) of each line laid: the nearer ones first
    trigger_lines = [line for line in checks._lines(found) if line[0]["kind"] == "trigger"]
    for line in sorted(trigger_lines, key=lambda l: min(anchors._met(walk, e["at"]) for e in l)):
        line = sorted(line, key=lambda e: (e["at"][1], e["at"][0]))
        if not all(e["id"] in plan.cells for e in line):
            continue
        ways_on = checks.joins(place, zone, fr_walked, zone["walked"], tuple(fr_entrance), fr_ledges)
        fr_shut = checks.closers(place, line)
        stand = fr_walked - checks.felled(place, line)
        parted = _parted(stand, fr_ledges, fr_shut, tuple(fr_entrance),
                         {**{e["id"]: e["at"] for e in others if e["id"] in plan.cells and e["at"] not in fr_shut}, **{n: fr for n, (fr, _) in ways_on.items()}})
        cells = next(([tuple(c) for c in r["cells"]] for r in rows if r.get("line") == [e["id"] for e in line]), None)
        before = None if cells else _before_the_door(line, parted, others, plan, zone["walked"])
        if cells:
            pass
        elif before:
            cells = before
            for i, e in enumerate(line):
                plan.cells[e["id"]] = cells[i % len(cells)]
        elif parted:
            there = {name: ways_on[name][1] if name in ways_on else plan.cells[name] for name in parted}
            starts = checks.near(place, plan, ways_on, fr_walked, fr_shut, tuple(fr_entrance), tuple(zone_entrance), fr_ledges)
            # a line FireRed has beyond another is laid beyond it: nowhere one still walks to with the nearer one shut
            short = set()
            for theirs, ours in laid:
                past = anchors.distances(fr_walked - theirs, tuple(fr_entrance), fr_ledges)
                if all(anchors._met(walk, e["at"]) < anchors.FAR and anchors._met(past, e["at"]) >= anchors.FAR for e in line):
                    for start in (s for s in starts if s not in ours):
                        short |= set(anchors.distances(zone["walked"] - ours, start, zone.get("ledges")))
                    short |= ours
            # what FireRed still walks to with the line shut stays walked to here; only where no run of cells does that is it let go
            kept = {**{e["id"]: e["at"] for e in others if e["id"] in plan.cells and e["at"] not in fr_shut and e["id"] not in parted},
                    **{n: fr for n, (fr, _) in ways_on.items() if n not in parted}}
            keep = {name: ways_on[name][1] if name in ways_on else plan.cells[name] for name, at in kept.items()
                    if _meets(stand - fr_shut, fr_ledges, tuple(fr_entrance), {name: at})}
            # who was set on the near side does not drag the line across the way in: then the ways beyond it alone are parted
            ways_beyond = {n: c for n, c in there.items() if n in ways_on or n.startswith("warp:")}
            asked = [(there, keep)] + ([(ways_beyond, keep)] if ways_beyond else []) + [(there, {})]
            road = {n: c for n, c in there.items() if n in ways_on}
            if checks.felled(place, line) and road:  # a road block where Let's Go cannot part FireRed's side: the road out, at least
                asked.append((road, keep))
            if zone.get("water"):  # on foot first: what only SURF would pass is shut by water cells after the line
                land = zone["walked"] - zone["water"]
                doors = {plan.cells[e["id"]] for e in others if e["kind"] == "warp" and e["id"] in plan.cells}
                mine = [plan.cells[e["id"]] for e in line]
                by_it = sorted(_runs(land), key=lambda r: min(abs(a - x) + abs(b - y) for a, b in r for x, y in mine))  # by where Let's Go's own step stands
                for shut, shuts, keeps in [(s, a, k) for a, k in asked for s in ways + by_it if not s & short]:
                    dry = [s for s in starts if s in land and s not in shut]
                    if any(_parted(land, zone.get("ledges"), shut, s, {**keeps, **shuts}) == set(shuts) for s in dry) and not any(_meets(land - shut, zone.get("ledges"), s, shuts) for s in dry):
                        far = [x for x in zone["walked"] - shut for c in there.values() for a, b in (c if isinstance(c, frozenset) else [c]) if abs(x[0] - a) + abs(x[1] - b) <= 1]
                        wet = cut.narrowest(zone["walked"] - shut, [s for s in starts if s not in shut], far, doors | land)
                        if wet:
                            cells = sorted(shut, key=lambda c: (c[1], c[0])) + sorted(wet, key=lambda c: (c[1], c[0]))
                            for i, e in enumerate(line):
                                plan.cells[e["id"]] = cells[i * len(cells) // len(line)]
                            break
            runs, ground = _runs(zone["walked"]), zone["walked"]
            if checks.felled(place, line):  # a road block, FireRed's cut trees standing: of the runs that do it, the nearest to where the scene was anchored
                felled = {tuple(n["at"]) for n in place.get("npcs", [])} & checks.felled(place, line)
                ground = ground - set(plan.trees) - {plan.cells["npc:%d" % n["local_id"]] for n in place["npcs"] if tuple(n["at"]) in felled and "npc:%d" % n["local_id"] in plan.cells}
                mine = [plan.cells[e["id"]] for e in line]
                runs = sorted(runs, key=lambda r: min(abs(a - x) + abs(b - y) for a, b in r for x, y in mine))
            own, his = _by_its_person(place, plan, line, zone["walked"])      # FireRed's length and distance from its person, where that parts the same
            if own and _parted(ground - {his}, zone.get("ledges"), own, tuple(zone_entrance), {**keep, **there}) == set(there):      # he stands while the line is up
                cells = sorted(own, key=lambda c: (c[1], c[0]))
            for shut, shuts, keeps in [(s, a, k) for a, k in asked for s in ways + runs if not s & short] if cells is None else ():
                if _parted(ground, zone.get("ledges"), shut, tuple(zone_entrance), {**keeps, **shuts}) == set(shuts) and not any(
                        _meets(ground - shut, zone.get("ledges"), s, shuts) for s in starts if s not in shut):
                    cells = sorted(shut, key=lambda c: (c[1], c[0]))
                    break
        if cells is None and parted:  # no straight run does it: the fewest cells that part them from every near way in
            doors = {plan.cells[e["id"]] for e in others if e["kind"] == "warp" and e["id"] in plan.cells}
            far = {x for c in there.values() for x in (c if isinstance(c, frozenset) else [c])}
            far = [x for x in zone["walked"] if any(abs(x[0] - a) + abs(x[1] - b) <= 1 for a, b in far)]
            got = cut.narrowest(zone["walked"], [s for s in starts if s in zone["walked"]], far, doors | set(starts) | short)
            if got:
                cells = sorted(got, key=lambda c: (c[1], c[0]))
                for i, e in enumerate(line):
                    plan.cells[e["id"]] = cells[i * len(cells) // len(line)]
        if cells is None and not parted:
            _together(place, zone, plan, line)
            if len(fr_shut) > 1:  # a way round leaves nothing apart: the line still spans the way it stands at
                cells = _mouth(stand, fr_shut, zone["walked"] - zone.get("water", set()), [plan.cells[e["id"]] for e in line])
        if cells is None:
            cells = sorted({plan.cells[e["id"]] for e in line}, key=lambda c: (c[1], c[0]))
        else:
            for i, e in enumerate(line):
                first = (next(k for k in range(len(cells)) if event_of(k, len(line), len(cells)) == i) if len(cells) > len(line)
                         else i * len(cells) // len(line))  # the first cell the game gives it
                plan.cells[e["id"]] = cells[first]
        if parted:
            laid.append((fr_shut, set(cells)))
        surfed = {tuple(c["at"]) for c in place.get("coords", []) if c.get("type", "trigger") == "trigger" and c.get("elevation") == 1}
        if water and all(tuple(e["at"]) in surfed for e in line):
            cells = _afloat(water, cells, line)
            for i, e in enumerate(line):
                first = next((k for k in range(len(cells)) if event_of(k, len(line), len(cells)) == i), i * len(cells) // len(line))
                plan.cells[e["id"]] = cells[first]
        out.append({"events": [e["id"] for e in line], "cells": cells})
    _apart(out, zone, plan)
    return out


def _by_its_person(place, plan, line, walked):
    """A line beside somebody in FireRed (the rival who stops the player) as it lies from him there, from where he stands here: its own
    cells, its own distance, so the walk up to the player ends where the script ends it. -> (cells, his cell), or (None, None): nobody of its
    own, or a cell of it is no floor here."""
    far = lambda a, b: abs(a[0] - b[0]) + abs(a[1] - b[1])
    near = sorted((min(far(n["at"], e["at"]) for e in line), n["local_id"], n) for n in place.get("npcs", []) if "at" in n)
    if not near or near[0][0] > 2 or "npc:%d" % near[0][1] not in plan.cells:
        return None, None
    his, mine = near[0][2]["at"], plan.cells["npc:%d" % near[0][1]]
    out = {(mine[0] + e["at"][0] - his[0], mine[1] + e["at"][1] - his[1]) for e in line}
    return (out, mine) if out <= walked else (None, None)


def near_its_person(out, place, plan, walked):
    """Once everybody stands where he will stand: a line beside somebody in FireRed that lies two cells or more farther from him here (he
    was moved after the line was laid: Pokemon Tower's rival) goes to FireRed's own cells around him. Changes `out` and `plan.cells`."""
    at = {e["id"]: e["at"] for e in anchors.events(place)}
    far = lambda a, b: abs(a[0] - b[0]) + abs(a[1] - b[1])
    for line in out:
        events = [{"id": i, "at": at[i]} for i in line["events"]]
        own, his = _by_its_person(place, plan, events, walked)
        if not own or own & {tuple(c) for other in out if other is not line for c in other["cells"]}:
            continue
        theirs = min(far(n["at"], e["at"]) for n in place.get("npcs", []) if "at" in n for e in events)
        if min(far(his, c) for c in line["cells"]) < theirs + 2:
            continue
        line["cells"] = sorted(own, key=lambda c: (c[1], c[0]))
        for i, e in enumerate(events):
            plan.cells[e["id"]] = line["cells"][i * len(line["cells"]) // len(events)]


def _together(place, zone, plan, line):
    """Steps that touch in FireRed and shut nothing lie as FireRed has them, by the one of them laid nearest a person: each anchored
    by its own landmark they lay rooms apart (Silph 7F), and who walks to the far one walked into a wall."""
    people = [plan.cells[i] for i in ("npc:%d" % n["local_id"] for n in place.get("npcs", [])) if i in plan.cells]
    far = lambda a, b: abs(a[0] - b[0]) + abs(a[1] - b[1])
    if len(line) < 2 or not people:
        return
    anchor = min(line, key=lambda e: min(far(plan.cells[e["id"]], p) for p in people))
    ax, ay = plan.cells[anchor["id"]]
    for e in line:
        want = (ax + e["at"][0] - anchor["at"][0], ay + e["at"][1] - anchor["at"][1])
        if want in zone["walked"]:
            plan.cells[e["id"]] = want


def _apart(out, zone, plan):
    """A cell carries one line's scene only (BUG-25eb9350): a later line gives up what an earlier one has, and with nothing left takes the
    free walked cell beside its own."""
    taken = set()
    for line in out:
        cells = [c for c in line["cells"] if c not in taken]
        if not cells:
            here = line["cells"][0]
            cells = sorted(zone["walked"] - taken, key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0]))[:1]
        if cells != line["cells"]:
            for i, ident in enumerate(line["events"]):
                if plan.cells[ident] not in cells:
                    plan.cells[ident] = cells[min(i, len(cells) - 1)]
            line["cells"] = cells
        taken |= set(cells)


def ahead(fr_walked, fr_ledges, walked, ledges, ways, lines, things):
    """Lines laid ahead of what they come after. `ways`: [(the cells of one of FireRed's ways in, those of the made one)]; `lines`: [(name,
    FireRed's cells, the made cells)]; `things`: [(name, FireRed's cell, the made cell)]. -> [(line, thing)]: with the line shut FireRed's
    player still meets the thing, ours no more. A line of FireRed's that parts nothing orders nothing."""
    def reach(floor, starts, ledge, shut=()):
        floor, out = floor - set(shut), {}
        for start in starts:
            if start in floor and start not in out:
                for cell, far in anchors.distances(floor, start, ledge).items():
                    out[cell] = min(far, out.get(cell, far))
        return out

    def met(far, cell):
        return anchors._met(far, cell) < anchors.FAR

    out = []
    for fr_from, made_from in ways:
        for name, theirs, ours in lines:
            free, parted = reach(fr_walked, fr_from, fr_ledges), reach(fr_walked, fr_from, fr_ledges, theirs)
            if set(fr_from) & set(theirs) or set(made_from) & set(ours) or len(parted) == len(free.keys() - set(theirs)):
                continue
            made, shut = reach(walked, made_from, ledges), reach(walked, made_from, ledges, ours)
            for thing, fr_cell, cell in things:
                if thing != name and cell not in ours and (name, thing) not in out and met(parted, fr_cell) and met(made, cell) and not met(shut, cell):
                    out.append((name, thing))
    return out


def _openings(walked, side):
    """The cells of `walked` along its outermost row or column on that side."""
    axis, pick = {"north": (1, min), "south": (1, max), "west": (0, min), "east": (0, max)}[side]
    at = pick(c[axis] for c in walked)
    return sorted(c for c in walked if c[axis] == at)


def ahead_world(world, places):
    """`ahead` over every written layer of a made world: from each of FireRed's doors and joins the place has a made one for. -> ["place:
    line ahead of thing"]."""
    out = []
    folder = os.path.join(world, "layers")
    for file in sorted(os.listdir(folder)):
        if not file.endswith(".json"):
            continue
        with open(os.path.join(folder, file), encoding="utf-8") as f:
            data = json.load(f)
        for layer in [data] + data.get("also", []):
            place = places.get(layer["firered"])
            path = os.path.join(world, "zones", "%s.json" % layer["zone"])
            if not place or not os.path.exists(path):
                continue
            with open(path, encoding="utf-8") as f:
                zone = zone_form.zone(json.load(f))
            cells = {k: tuple(v) for k, v in layer.get("cells", {}).items()}
            events = [e for e in anchors.events(place) if e["id"] in cells]
            run = {i: [tuple(c) for c in t["cells"]] for t in layer.get("triggers", []) for i in t["events"]}      # the whole made line
            stand = [tuple(e["at"]) for e in anchors.events(place) if e["id"].startswith("npc:")]      # one beside FireRed's line closes it (the Nugget Rocket)
            closed = lambda line: [tuple(e["at"]) for e in line] + [c for c in stand if any(abs(c[0] - e["at"][0]) + abs(c[1] - e["at"][1]) == 1 for e in line)]
            made_lines = [(line[0]["id"], closed(line), run.get(line[0]["id"]) or [cells[e["id"]] for e in line])
                          for line in checks._lines(events) if line[0]["kind"] == "trigger"]
            if not made_lines:
                continue
            things = [(e["id"], tuple(e["at"]), cells[e["id"]]) for e in events if e["kind"] == "trainer"]
            things += [(name, theirs[0], ours[0]) for name, theirs, ours in made_lines]
            shut = {tuple(c) for k in ("stands",) for c in layer.get(k, [])} | {tuple(b["cell"]) for b in layer.get("blocked", [])}
            walked = (zone["walked"] | {tuple(c) for c in layer.get("open", [])}) - shut      # on foot: nobody has SURF where a line first counts
            fr_walked, fr_ledges = zone_form.fr_grid(place)
            width = len(place["tiles"][0])
            fr_walked = {(x, y) for x, y in fr_walked if not place.get("terrains") or place["terrains"][y * width + x] != 2}
            ways = [([tuple(w["at"])], [cells["warp:%d,%d" % tuple(w["at"])]]) for w in place.get("warps", []) if "warp:%d,%d" % tuple(w["at"]) in cells]
            for c in place.get("connections", []):
                side = zone_form.FR_SIDES.get(c["direction"])
                if side and fr_walked and walked:
                    ways.append((_openings(fr_walked, side), _openings(walked, side)))
            out += ["%s: the line of %s lies ahead of %s" % (layer["firered"], line, thing)
                    for line, thing in ahead(fr_walked, fr_ledges, walked, zone.get("ledges"), ways, made_lines, things)]
    return out

