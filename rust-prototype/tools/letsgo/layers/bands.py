"""A road with check or gate lines (Route 23's badge checks, the Cycling Road's): the lines cut the passage into bands in FireRed's order, each
line spans Let's Go's passage wall to wall, over water too, and each FireRed thing lies in the band FireRed has it in."""
import re

import anchors
import checks
import held

CHECKS = re.compile(r"BadgeGuard|NeedBike")  # a guard's check on a road or in its gate house: no story line of a town
POST = 8  # cells a line may lie from its proportional row to be at its guard's post (Route 23's last check: 7)


def _lines(place):
    """FireRed's gate lines of the place: {need: [trigger events]}."""
    out = {}
    for c in place.get("coords", []):
        need = held.line_needs(c.get("script")) if CHECKS.search(c.get("script") or "") else None
        if need and c.get("type", "trigger") == "trigger":
            out.setdefault(need, []).append(("trigger:%d,%d" % tuple(c["at"]), tuple(c["at"])))
    return out


def pedestals(place, rows, cells):
    """A check's guard FireRed has on land stands on land: where his band is all water, his own cell is made ground. -> [[x, z]]."""
    out = []
    for n in place.get("npcs", []):
        cell = cells.get("npc:%d" % n["local_id"])
        x, y = n["at"]
        if not cell or not CHECKS.search(n.get("script") or "") or place["terrains"][y * len(place["tiles"][0]) + x] == 2:
            continue
        if rows[cell[1]][cell[0]] == "~":
            out.append(list(cell))
    return out


def lay(place, zone, plan, fr_walked, fr_entrance, zone_entrance, fr_ledges=None):
    """Sets each line's events and each thing on the wrong side of one in `plan.cells`; -> [{"events", "cells"}], none where no line cuts
    FireRed's way (it is walked round there too)."""
    lines = _lines(place)
    entrance = tuple(fr_entrance)
    walk = lambda shut: set(anchors.distances(fr_walked - shut, entrance, fr_ledges))
    every = walk(set())
    things = {e["id"]: e["at"] for e in anchors.events(place) if e["kind"] != "trigger" and e["id"] in plan.cells}
    near = lambda at, far: any((at[0] + dx, at[1] + dy) in far for dx, dy in ((0, 0), *anchors.STEPS))
    # with the guard beside it (checks.closers): FireRed's grid alone leaves the last cell, which its heights close
    shut = {n: checks.closers(place, [{"at": at, "kind": "trigger"} for _, at in found]) for n, found in lines.items()}
    cuts = {n: cells for n, cells in shut.items() if every - walk(cells) - cells}
    for w in place.get("warps", []):  # a gate house's two ways through: the line stands in one, the entrance may be of the other
        ident = "warp:%d,%d" % tuple(w["at"])
        if cuts or ident not in plan.cells:
            continue
        entrance, zone_entrance = tuple(w["at"]), plan.cells[ident]
        every = walk(set())
        cuts = {n: cells for n, cells in shut.items() if every - walk(cells) - cells}
    if not cuts:
        return []
    mean = {n: tuple(sum(c[i] for c in cells) / len(cells) for i in (0, 1)) for n, cells in cuts.items()}
    if len(cuts) > 1:  # the passage runs the way the lines stand apart
        axis = max((0, 1), key=lambda i: max(m[i] for m in mean.values()) - min(m[i] for m in mean.values()))
    else:  # one line: across the way it runs
        cells = next(iter(cuts.values()))
        axis = min((0, 1), key=lambda i: max(c[i] for c in cells) - min(c[i] for c in cells))
    sign = 1 if sum(m[axis] for m in mean.values()) / len(mean) >= entrance[axis] else -1
    order = sorted(cuts, key=lambda n: sign * mean[n][axis])
    # a thing's band: how many of the lines, from the entrance on, stand before it
    band = {}
    for k in range(len(order), -1, -1):
        far = walk(set().union(set(), *(cuts[n] for n in order[k:])))
        band.update({ident: k for ident, at in things.items() if near(at, far)})
    for n in place.get("npcs", []):  # a check's guard stands before his own line, or he is met only once it is passed
        ident, need = "npc:%d" % n["local_id"], held.line_needs(n.get("script")) if CHECKS.search(n.get("script") or "") else None
        if ident in things and need in order:
            band[ident] = order.index(need)
    start = tuple(zone_entrance)
    ground = set(anchors.distances(zone["walked"] | zone.get("water", set()), start))  # the passage one comes into, no other
    here = [sign * c[axis] for c in ground]
    ends = (sign * start[axis], max(here))
    theirs = (sign * entrance[axis], max(sign * c[axis] for c in fr_walked))
    doors = {sign * plan.cells[e["id"]][axis] for e in anchors.events(place) if e["kind"] == "warp" and e["id"] in plan.cells}
    guards = {}  # FireRed's guard who stands on a row of his own line: need -> his npc
    for n in place.get("npcs", []):
        need = held.line_needs(n.get("script")) if CHECKS.search(n.get("script") or "") else None
        if need in lines and "npc:%d" % n["local_id"] in plan.cells and n["at"][axis] in {at[axis] for _, at in lines[need]}:
            guards[need] = n
    posts = [sign * s["cell"][axis] for s in zone.get("spots", []) if s["kind"] == "person"]  # where Let's Go stands its people
    rows, last = [], ends[0] + 1
    for k, need in enumerate(order):
        want = ends[0] + round((sign * mean[need][axis] - theirs[0]) * (ends[1] - ends[0]) / max(1, theirs[1] - theirs[0]))
        room = ends[1] - 2 * (len(order) - k)  # the lines after it still fit
        free = [r for r in range(last, max(last, room) + 1) if r in here and r not in doors]
        if not free:
            return []
        if need in guards:  # the line is at his post: the row of Let's Go's guard spot nearest the proportional one
            free = [r for r in posts if r in free and abs(r - want) <= POST] or free
        row = min(free, key=lambda r: (abs(r - want), r))
        rows.append(row)
        last = row + 2
    out, taken = [], set(plan.cells[i] for i in things)
    for ident, k in band.items():
        cell = plan.cells[ident]
        low, high = rows[k - 1] if k else None, rows[k] if k < len(rows) else None
        fits = lambda c: (low is None or sign * c[axis] > low) and (high is None or sign * c[axis] < high)
        # FireRed's water under it, or the water the plan has where FireRed says nothing: one on land is never left on water (acts.ashore would
        # carry it off its band)
        x, y = things[ident]
        water = place["terrains"][y * len(place["tiles"][0]) + x] == 2 if place.get("terrains") else False
        if ident.startswith("warp:") or fits(cell) and (water or cell not in zone.get("water", set())):
            continue
        free = [c for c in ground - taken if fits(c)]
        if free:
            new = min(free, key=lambda c: ((c in zone.get("water", set())) != water, abs(c[0] - cell[0]) + abs(c[1] - cell[1]), c[1], c[0]))
            plan.cells[ident] = new
            taken.add(new)
    for need, row in zip(order, rows):
        across = sorted((c for c in ground if sign * c[axis] == row), key=lambda c: (c[1], c[0]))
        ids = [ident for ident, _ in sorted(lines[need], key=lambda e: (e[1][1], e[1][0])) if ident in plan.cells]
        if not ids or not across:
            continue
        if need in guards:  # FireRed's guard stands on the line's own row: at the end of the passage, on his side of his line
            n, other = guards[need], 1 - axis
            runs = [[across[0]]]
            for c in across[1:]:
                runs.append([c]) if c[other] != runs[-1][-1][other] + 1 else runs[-1].append(c)
            run = max(runs, key=len)
            end = run[-1] if n["at"][other] > sum(at[other] for _, at in lines[need]) / len(lines[need]) else run[0]
            plan.cells["npc:%d" % n["local_id"]] = end
            across = [c for c in across if c != end]
        for i, ident in enumerate(ids):
            plan.cells[ident] = across[min(len(across) - 1, i * len(across) // len(ids))]
        if need in guards:
            beside = min((e for e in lines[need] if e[0] in ids), key=lambda e: (abs(e[1][0] - n["at"][0]) + abs(e[1][1] - n["at"][1]), e[1]))[0]
            plan.cells[beside] = min(across, key=lambda c: (abs(c[0] - end[0]) + abs(c[1] - end[1]), c[1], c[0]))  # the step beside him, as there
        out.append({"events": ids, "cells": across})
    return out
