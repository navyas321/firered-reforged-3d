"""Step triggers (design 2.0.0, section 4, rule 3): a line of FireRed's trigger cells takes the zone's step boxes where those part the same two sides;
else the shortest straight run of walked cells that parts them; a line that parts nothing stays on the cells it was anchored to."""
import anchors
import checks


def _parted(walked, ledges, shut, start, cells):
    """Which of `cells` (by name) `shut` cuts off from `start`."""
    open_, closed = anchors.distances(walked, start, ledges), anchors.distances(walked - shut, start, ledges)
    return {name for name, c in cells.items() if anchors._met(open_, c) < anchors.FAR and anchors._met(closed, c) >= anchors.FAR}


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


def lay(place, zone, plan, fr_walked, fr_entrance, zone_entrance, fr_ledges=None):
    """Lays each line on the zone (the trigger events' cells in `plan` are set to it): [{"events", "cells"}]."""
    found = anchors.events(place)
    others = [e for e in found if e["kind"] not in ("trigger",) + checks.BLOCKS]
    ways = _ways([s for s in zone["spots"] if s["kind"] == "trigger"])
    out = []
    for line in (line for line in checks._lines(found) if line[0]["kind"] == "trigger"):
        line = sorted(line, key=lambda e: (e["at"][1], e["at"][0]))
        if not all(e["id"] in plan.cells for e in line):
            continue
        parted = _parted(fr_walked, fr_ledges, {e["at"] for e in line}, tuple(fr_entrance), {e["id"]: e["at"] for e in others if e["id"] in plan.cells})
        cells = None
        if parted:
            there = {name: plan.cells[name] for name in parted}
            for shut in ways + _runs(zone["walked"]):
                if _parted(zone["walked"], zone.get("ledges"), shut, tuple(zone_entrance), there) == parted:
                    cells = sorted(shut, key=lambda c: (c[1], c[0]))
                    break
        if cells is None:
            cells = sorted({plan.cells[e["id"]] for e in line}, key=lambda c: (c[1], c[0]))
        else:
            for i, e in enumerate(line):
                plan.cells[e["id"]] = cells[i * len(cells) // len(line)]
        out.append({"events": [e["id"] for e in line], "cells": cells})
    return out
