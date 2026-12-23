"""A gate Let's Go's ground is walked round is widened to the gap (D-1546's path check, LEAKS): the fewest cells that part a way from
what FireRed keeps behind the gate, near the gate, added to what shuts there and opens with it."""
import json
import os
from collections import deque

import anchors

STEPS = ((0, 1), (0, -1), (1, 0), (-1, 0))


def cut(floor, sources, sinks, allowed):
    """The smallest set of `allowed` cells of `floor` without which no walk leads from a source to a sink: set() where none does already,
    None where no set of allowed cells parts them. A max flow; `allowed` may weigh its cells, the lightest set is taken."""
    sources, sinks = sources & floor, sinks & floor
    if not sources or not sinks:
        return set()
    big = 10 ** 9
    edges = {}

    def edge(a, b, c):
        edges.setdefault(a, {})[b] = edges.get(a, {}).get(b, 0) + c
        edges.setdefault(b, {}).setdefault(a, 0)

    for x, y in floor:
        edge(("in", (x, y)), ("out", (x, y)), (allowed[(x, y)] if isinstance(allowed, dict) else 1) if (x, y) in allowed else big)
        for dx, dy in STEPS:
            if (x + dx, y + dy) in floor:
                edge(("out", (x, y)), ("in", (x + dx, y + dy)), big)
    for c in sources:
        edge("s", ("in", c), big)
    for c in sinks:
        edge(("out", c), "t", big)
    flow = 0
    while True:
        came, todo = {"s": None}, deque(["s"])
        while todo and "t" not in came:
            at = todo.popleft()
            for to, room in edges.get(at, {}).items():
                if room > 0 and to not in came:
                    came[to] = at
                    todo.append(to)
        if "t" not in came:
            return {c for c in floor if ("in", c) in came and ("out", c) not in came}
        path, at = [], "t"
        while came[at] is not None:
            path.append((came[at], at))
            at = came[at]
        push = min(edges[a][b] for a, b in path)
        for a, b in path:
            edges[a][b] -= push
            edges[b][a] += push
        flow += push
        if flow >= big:
            return None


NEAR = 8  # cells round what shuts there now that a widened gate may reach


def _holders(layer, kind, lines, gate_kind):
    """What of the layer shuts for `kind`, and how it takes more cells: (the cells now, the taker) or None where nothing can."""
    if kind == "cut" and layer.get("trees"):
        return [tuple(c) for c in layer["trees"]], lambda more: layer["trees"].extend(list(c) for c in more)
    if gate_kind == kind and layer.get("gates"):
        now = [tuple(c) for g in layer["gates"] for c in g["cells"]]
        first = layer["gates"][0]
        more_of = {k: v for k, v in first.items() if k in ("opens", "make")}
        return now, lambda more: layer["gates"].append(dict({"cells": [list(c) for c in more], "model": None, "make": "barrier"}, **more_of))
    mine = [line for line in layer.get("triggers", []) if any(e in lines for e in line["events"])]
    if mine:
        return [tuple(c) for line in mine for c in line["cells"]], lambda more: mine[0]["cells"].extend(list(c) for c in more)
    return None


KINDS = (("tree_metatiles", "tree"), ("fence_metatiles", "fence"), ("stone_metatiles", "rock"), ("bush_metatiles", "bush"))


def stands_on(place, layer):
    """Plan cell -> what FireRed has for good on the cell it stands for (as far from the nearest named or anchored cell), None where one walks."""
    pairs = [((n[0], n[1]), (n[2], n[3])) for n in layer.get("named", [])]
    pairs += [(tuple(e["at"]), tuple(layer["cells"][e["id"]])) for e in anchors.events(place) if e["id"] in layer.get("cells", {})]
    width, height = len(place["tiles"][0]), len(place["tiles"])

    def shut(cell):
        if not pairs:
            return None
        fr, at = min(pairs, key=lambda p: (abs(p[1][0] - cell[0]) + abs(p[1][1] - cell[1]), p[1]))
        x, y = fr[0] + cell[0] - at[0], fr[1] + cell[1] - at[1]
        if not (0 <= x < width and 0 <= y < height):
            return None
        value = place["cells"][y * width + x]
        if not (value >> 10) & 3:
            return None
        return next((what for key, what in KINDS if value & 0x3FF in place.get(key, ())), "wall")

    return shut


def _stand_in(case):
    """A way only people hold (a Snorlax, a guard): they move into its narrowest cells, where FireRed's own things shut the rest."""
    layer, who = case["layer"], case["people"]
    was = [tuple(layer["cells"][i]) for i in who]
    floor = case["floor"] | set(was)
    keep = case["sources"] | case["sinks"] | case["kept"] | {tuple(c) for i, c in layer["cells"].items() if i not in who}
    weight = {c: 1000 + min(abs(c[0] - x) + abs(c[1] - y) for x, y in was) for c in floor - keep
              if any(abs(c[0] - x) <= NEAR and abs(c[1] - y) <= NEAR for x, y in was)}
    more = cut(floor, case["sources"] | case["kept"], case["sinks"], weight)
    if not more:
        return more is not None
    stood = {c: case.get("fr_shut", lambda c: None)(c) for c in more}
    gaps = sorted(c for c, what in stood.items() if not what)
    if len(gaps) > len(who):
        return False
    for ident, cell in zip(who, gaps):
        layer["cells"][ident] = list(cell)
    for c, what in sorted(stood.items()):
        if what:
            layer.setdefault("blocked", []).append({"cell": list(c), "what": what})
    return True


def widen(cases):
    """`cases`: {"place", "kind", "layer", "floor", "sources", "sinks", "kept", "lines" (the trigger events that shut for the kind),
    "gate" (the kind the place's gates open by)}. Widens each layer in place. -> [(place, kind)] left open."""
    left = []
    for case in cases:
        got = _holders(case["layer"], case["kind"], case.get("lines", ()), case.get("gate"))
        if not got and case.get("people"):
            if not _stand_in(case):
                left.append((case["place"], case["kind"]))
            continue
        if not got:
            left.append((case["place"], case["kind"]))
            continue
        now, take = got
        floor = case["floor"] - set(now)
        near = {c for c in floor if any(abs(c[0] - x) <= NEAR and abs(c[1] - y) <= NEAR for x, y in now)}
        keep = case["sources"] | case["sinks"] | case["kept"] | {tuple(c) for c in case["layer"].get("cells", {}).values()}
        weight = {c: 1000 + min(abs(c[0] - x) + abs(c[1] - y) for x, y in now) for c in near - keep}  # fewest cells, then nearest the gate
        more = cut(floor, case["sources"] | case["kept"], case["sinks"], weight)
        rest = floor - (more or set())
        reached, todo = set(case["sources"] & rest), deque(case["sources"] & rest)
        while todo:
            x, y = todo.popleft()
            for dx, dy in STEPS:
                if (x + dx, y + dy) in rest and (x + dx, y + dy) not in reached:
                    reached.add((x + dx, y + dy))
                    todo.append((x + dx, y + dy))
        if more is None or not case["kept"] <= reached:
            left.append((case["place"], case["kind"]))
        elif more:
            stood = {c: case.get("fr_shut", lambda c: None)(c) for c in more}
            for c, what in sorted(stood.items()):
                if what:  # FireRed has it there for good: it stands so, whatever the gate does
                    case["layer"].setdefault("blocked", []).append({"cell": list(c), "what": what})
            if any(not what for what in stood.values()):
                take(sorted(c for c, what in stood.items() if not what))
    return left


def lay(world, maps):
    """The written layers' leaks widened and written again (lay.py, after plan.write). -> report lines."""
    import held

    def read(folder):
        out = {}
        for name in sorted(os.listdir(folder)):
            if name.endswith(".json"):
                with open(os.path.join(folder, name), encoding="utf-8") as f:
                    out[name] = json.load(f)
        return out

    zones = {z["zone"]: z for z in read(os.path.join(world, "zones")).values()}
    files = read(os.path.join(world, "layers"))
    layers = [x for data in files.values() for x in [data] + data.get("also", []) if x["firered"] in maps]
    gates = {}
    for layer in layers:
        back = {(n[2], n[3]): (n[0], n[1]) for n in layer.get("named", [])}
        gates.setdefault(layer["firered"], set()).update(back[tuple(c)] for g in layer.get("gates", []) for c in g["cells"] if tuple(c) in back)
    cases = []
    held.leaks(maps, zones, layers, gates, cases)
    for case in cases:
        case["fr_shut"] = stands_on(maps[case["place"]], case["layer"])
    left = widen(cases)
    for name, data in files.items():
        with open(os.path.join(world, "layers", name), "w", encoding="utf-8", newline="\n") as f:
            json.dump(data, f, separators=(",", ":"))
    return ["a gate walked round: %s (%s)" % one for one in sorted(set(left))]
