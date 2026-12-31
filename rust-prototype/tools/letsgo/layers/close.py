"""A gate Let's Go's ground is walked round is widened to the gap (D-1546's path check, LEAKS): the fewest cells that part a way from
what FireRed keeps behind the gate, near the gate, added to what shuts there and opens with it."""
import json
import copy
import heapq
import itertools
import os
from collections import deque

import anchors
import boulders
import spun
import checks
import ledges
import walks
import zone_form

STEPS = ((0, 1), (0, -1), (1, 0), (-1, 0))


WATCHED = 10 ** 6  # the weight of a cell a standing trainer watches: more than any cut of cells outside every sight

def cut(floor, sources, sinks, allowed, pads=()):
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
    for a, b in pads:  # a pad inside the zone: from its cell to where it sets one down
        if a in floor and b in floor:
            edge(("out", a), ("in", b), big)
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


WALLED = 6  # the most cells of a gap a wall may take beside those who hold it
NEAR = 24  # cells round what shuts there now that a widened gate may reach


def _walled_runs(more, now, floor, left):
    """In rooms a key door's added cells are a straight run that, with the door's own cells in line, meets a wall at both ends: those of
    `more` that are; the others are left and said in `left`."""
    kept, todo = set(), set(more)
    while todo:
        run = [todo.pop()]
        for x, y in run:
            for n in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if n in todo:
                    todo.discard(n)
                    run.append(n)

        def walled(axis):
            if len({c[1 - axis] for c in run}) > 1:
                return False
            line = set(run)
            for step in (-1, 1):
                end = min(line, key=lambda c: -step * c[axis])
                nxt = lambda c: (c[0] + step, c[1]) if axis == 0 else (c[0], c[1] + step)
                while nxt(end) in now:
                    end = nxt(end)
                if nxt(end) in floor:
                    return False
            return True

        if walled(0) or walled(1):
            kept |= set(run)
        else:
            left.append("a run of %d cells at %s is not walled at both ends" % (len(run), min(run)))
    return kept


def _on_their_doors(layer, cells):
    """Each of `cells` shuts with the gate it lies nearest to, on that door's own flag."""
    doors = list(layer["gates"])
    by = {}
    for c in sorted(cells):
        n = min(range(len(doors)), key=lambda i: min(abs(c[0] - x) + abs(c[1] - y) for x, y in doors[i]["cells"]))
        by.setdefault(n, []).append(list(c))
    for n, mine in sorted(by.items()):
        more_of = {k: v for k, v in doors[n].items() if k in ("opens", "make", "shut")}
        layer["gates"].append(dict(dict({"model": None, "make": "barrier"}, **more_of), cells=mine))


def _holders(case):
    """What of the layer shuts for the case's kind: (its cells now, how it takes more, None where only people hold it)."""
    layer, kind = case["layer"], case["kind"]
    who = [tuple(layer["cells"][i]) for i in case["people"]]
    if kind == "cut" and (layer.get("trees") or who):
        return [tuple(c) for c in layer.get("trees", [])] + who, lambda more: layer.setdefault("trees", []).extend(list(c) for c in more)
    if case.get("gate") == kind and layer.get("gates"):
        now = [tuple(c) for g in layer["gates"] for c in g["cells"]]
        more_of = {k: v for k, v in layer["gates"][0].items() if k in ("opens", "make", "shut")}

        def add(more):  # a door leaf only where walls stand beside it: in the open the gate's new cells are a barrier
            made = {}
            for c in more:
                made.setdefault(more_of.get("make", "barrier") if in_a_gap(c, case["floor"]) else "barrier", []).append(list(c))
            layer["gates"].extend(dict(dict({"model": None}, **more_of), cells=cells, make=make) for make, cells in sorted(made.items()))

        return now, add
    lines = sorted(case["lines"] & set(layer["cells"]))
    if lines:
        mine = [line for line in layer.get("triggers", []) if set(line["events"]) & case["lines"]]
        now = [tuple(c) for line in mine for c in line["cells"]] + [tuple(layer["cells"][e]) for e in lines]

        def take(more):
            if not mine:
                layer.setdefault("triggers", []).append({"events": [lines[0]], "cells": []})
                mine.append(layer["triggers"][-1])
            mine[0]["cells"].extend(list(c) for c in more)

        return now, take
    return (who, None) if who else None


KINDS = (("tree_metatiles", "tree"), ("fence_metatiles", "fence"), ("stone_metatiles", "rock"), ("bush_metatiles", "bush"))


def stands_for(place, layer):
    """Plan cell -> the FireRed cell it stands for (as far from the nearest named or anchored cell), None off the map."""
    pairs = [((n[0], n[1]), (n[2], n[3])) for n in layer.get("named", [])]
    pairs += [(tuple(e["at"]), tuple(layer["cells"][e["id"]])) for e in anchors.events(place) if e["id"] in layer.get("cells", {})]
    width, height = len(place["tiles"][0]), len(place["tiles"])

    def at_fr(cell):
        if not pairs:
            return None
        fr, at = min(pairs, key=lambda p: (abs(p[1][0] - cell[0]) + abs(p[1][1] - cell[1]), p[1]))
        x, y = fr[0] + cell[0] - at[0], fr[1] + cell[1] - at[1]
        return (x, y) if 0 <= x < width and 0 <= y < height else None

    return at_fr


def stands_on(place, layer):
    """Plan cell -> what FireRed has for good on the cell it stands for, None where one walks."""
    stand, width = stands_for(place, layer), len(place["tiles"][0])

    def shut(cell):
        fr = stand(cell)
        if fr is None:
            return None
        value = place["cells"][fr[1] * width + fr[0]]
        if not (value >> 10) & 3:
            return None
        return next((what for key, what in KINDS if value & 0x3FF in place.get(key, ())), "wall")

    return shut


def _flood(floor, sources, pads=()):
    reached, todo = set(sources & floor), deque(sources & floor)
    while todo:
        x, y = todo.popleft()
        for to in [(x + dx, y + dy) for dx, dy in STEPS] + [b for a, b in pads if a == (x, y)]:
            if to in floor and to not in reached:
                reached.add(to)
                todo.append(to)
    return reached


def _touches(cell, region):
    return cell in region or any((cell[0] + dx, cell[1] + dy) in region for dx, dy in STEPS)


def _walk(floor, sources, sinks, shun, pads=()):
    """The cells of a shortest walk from `sources` to `sinks` over `floor` that touches no `shun` cell; empty where there is none."""
    beside = {(x + dx, y + dy) for x, y in shun for dx, dy in STEPS} | set(shun)
    back = {c: None for c in sorted(sources)}
    queue = list(back)
    hops = {}      # (a pad by its first cell: asking every pad at every cell was most of the walk)
    for a, b in pads:
        hops.setdefault(a, []).append(b)
    for c in queue:
        if c in sinks:
            out = set()
            while c is not None:
                out.add(c)
                c = back[c]
            return out
        for to in [(c[0] + dx, c[1] + dy) for dx, dy in STEPS] + hops.get(c, []):
            if to in floor and to not in back and (to not in beside or to in sinks):
                back[to] = c
                queue.append(to)
    return set()


def _cheapest(floor, sources, sinks, cost, pads=()):
    """The cells of the lightest walk from `sources` to `sinks` over `floor`, `cost` for each cell; empty where there is none."""
    back = {c: None for c in sources}
    best = {c: 0 for c in sources}
    todo = [(0, c) for c in sorted(sources)]
    heapq.heapify(todo)
    while todo:
        far, c = heapq.heappop(todo)
        if far > best[c]:
            continue
        if c in sinks:
            out = set()
            while c is not None:
                out.add(c)
                c = back[c]
            return out
        for to in [(c[0] + dx, c[1] + dy) for dx, dy in STEPS] + [b for a, b in pads if a == c]:
            if to in floor and far + cost(to) < best.get(to, 10 ** 12):
                best[to], back[to] = far + cost(to), c
                heapq.heappush(todo, (best[to], to))
    return set()


def fr_hops(case):
    """The plan's ledge hops FireRed has: from ground of one way to ground of another FireRed gets to and never back from.
    `own`: plan cell -> the ways whose FireRed ground it stands for. `hops`: those a case names itself."""
    own, connected, ledges = case.get("own"), case["connected"], case.get("ledges", set())
    out = {(tuple(a), tuple(b)) for a, b in case.get("hops", ())}
    if not own:
        return out
    for a, b in case.get("pads", ()):
        if abs(a[0] - b[0]) + abs(a[1] - b[1]) != 2 or ((a[0] + b[0]) // 2, (a[1] + b[1]) // 2) not in ledges:
            continue
        one, two = own.get(a, set()), own.get(b, set())
        if not one & two and any(w in connected.get(v, ()) and v not in connected.get(w, ()) for v in one for w in two):
            out.add((a, b))
    return out


def _rewalk(layer, actor, was, to, floor):
    """A walking person moved from `was` to `to`: the walks laid from his cell start at the new one (a short one takes its own steps from
    there, another still ends where it did). -> whether every one can be walked; nothing is changed where not."""
    new = []
    for walk in layer.get("walks", []):
        if walk.get("actor") != actor or walk.get("kind") == "still":
            continue
        for end in walk.get("ends", []):
            if tuple(end["from"]) != was:
                continue
            at = tuple(end["to"])
            if walk["kind"] == "short":
                at = (at[0] + to[0] - was[0], at[1] + to[1] - was[1])
            if at not in floor or (_walk(floor, {was}, {tuple(end['to'])}, ()) and not _walk(floor, {to}, {at}, ())):  # as walkable as before
                return False
            new.append((end, {"from": list(to), "to": list(at)}))
    for end, now in new:
        end.update(now)
    return bool(new)


DOORWAY = 3  # the widest straight run of floor between walls a door is made for
LOOSE = 4000  # a door's cell with no wall near beside it weighs as much as four in a doorway


def in_a_gap(cell, floor):
    """Whether walls stand at both ends of the floor's straight run through `cell`, one way or the other, a door's width apart."""
    for dx, dy in ((1, 0), (0, 1)):
        run = 1
        for way in (1, -1):
            x, y = cell[0] + way * dx, cell[1] + way * dy
            while (x, y) in floor and run <= DOORWAY:
                run, x, y = run + 1, x + way * dx, y + way * dy
        if run <= DOORWAY:
            return True
    return False


def shuts_a_way(open_, ways, cell):
    """Whether somebody standing on `cell` of `open_` (every gate open) parts two of `ways` that are walked between without him."""
    names = sorted(ways)
    return any(_walk(open_, ways[a], ways[b], ()) and not _walk(open_ - {cell}, ways[a], ways[b], ())
               for i, a in enumerate(names) for b in names[i + 1:])


def _hold(layer, people, held):
    """Each of the `held` cells gets one of the `people`, one already standing there keeping it: with fewer cells than people, two never
    come to stand on one."""
    free, left = list(held), []
    for ident in people:
        here = tuple(layer["cells"][ident])
        if here in free:
            free.remove(here)
        else:
            left.append(ident)
    for ident, cell in zip(left, free):
        layer["cells"][ident] = list(cell)


def widen_one(case):
    """One gate of one place: the ways FireRed keeps apart are parted on the plan, then each thing stands on its own side.
    -> ["why it is left"]."""
    got = _holders(case)
    got_held = bool(got)  # walls that cannot be had leave it to those who hold it
    held_by_nothing = not got  # then only what FireRed has for good can part the ways
    now, take = got or ([], None)
    layer, ways = case["layer"], case["ways"]
    # who only holds may move: his cell is ground until the parting says where he stands
    floor = case["floor"] - set(now) if take else case["floor"] | set(now)
    # the push that solves a boulder switch's gate (`lay`): its ground is the near side's in every cut, and boulders are floor,
    # since the gate is shut only while they can be pushed
    keep, rocks = case.get("keep") or set(), case.get("rocks", set())
    if keep:
        floor = floor | keep | rocks
    # one side: the ways FireRed gets between, either way round (a ledge, a door cell no walk starts from) or by way of a third
    members = [{way} for way in sorted(ways)]
    hops = fr_hops(case)  # where FireRed hops one way, a side is only what it joins both ways
    for way in sorted(ways):
        there = {b for b in case["connected"][way] if way in case["connected"].get(b, ())} if hops else set(case["connected"][way])
        linked = there | {way} | set(case.get("round", {}).get(way, ()))
        joined = [g for g in members if g & linked]
        members = [g for g in members if not g & linked] + [set().union(*joined)]
    members = sorted(sorted(g) for g in members)
    # ways FireRed never joins inside the place, whatever is held, are walled apart for good: no gate, and nobody is moved for it
    never = case.get("never", ())
    walled = bool(never) and len(members) > 1 and all(all((a, b) in never or (b, a) in never for a in one for b in other) for i, one in enumerate(members) for other in members[i + 1:])
    if walled and not held_by_nothing:
        held_by_nothing, now, take = True, [], None
        floor = case["floor"] | set(got[0])
    stood = {w: set().union(set(), *(({c} & floor) or ({(c[0] + dx, c[1] + dy) for dx, dy in STEPS} & floor) for c in ways[w])) for w in ways}  # a door cell: before it
    way_cells = stood  # (`stood` is used again below for the cells a wall takes)
    cells = [set().union(set(), *(stood[w] for w in g)) for g in members]
    apart = [set().union(*(c for j, c in enumerate(cells) if j != i), set()) for i in range(len(cells))]
    # two joins of different sides that touch on the plan: no other cell parts them, so their seam is no way's to keep
    joins = set().union(set(), *(stood[w] for w in ways if w.startswith("the ")))
    seam = {c for i, mine in enumerate(cells) for c in mine & joins if any((c[0] + dx, c[1] + dy) in apart[i] & joins for dx, dy in STEPS)}
    at_ways = (set().union(*cells) if cells else set()) - seam
    near = {c for c in floor if held_by_nothing or any(abs(c[0] - x) <= NEAR and abs(c[1] - y) <= NEAR for x, y in now)} - at_ways
    bare = case.get("bare", set()) if case["kind"] == "cut" and take else set()  # the cells taken are trees': none on water or a bridge
    near -= bare
    steps = {tuple(c) for c in case.get("steps", ())}
    # a doorstep takes no wall; one who goes with the beat may stand on it, as FireRed's guard before a door does
    stay = {tuple(c) for i, c in layer["cells"].items() if i not in case["people"]} | (steps if take or held_by_nothing else set())
    shut_for_good = case.get("fr_shut", lambda c: None)
    if held_by_nothing:
        weight = {c: 1 if shut_for_good(c) else 1000 for c in near - stay}
    else:
        weight = {c: 1000 + min(abs(c[0] - x) + abs(c[1] - y) for x, y in now) for c in near - stay}  # fewest cells, then nearest the gate
    if keep:
        stay = stay | rocks
        near = near - rocks
        weight = {c: w for c, w in weight.items() if c not in rocks}
    seen_by = case.get("watched", set())  # a trainer's sight: a cell in it is taken only where nothing else parts the ways
    weight = {c: w + (WATCHED if c in seen_by else 0) for c, w in weight.items()}
    if take and case.get("gate") == case["kind"]:  # doors: where the plan has walls beside them
        weight = {c: w + (0 if in_a_gap(c, case["floor"]) else LOOSE) for c, w in weight.items()}
    pads = case.get("pads", ())
    through = set(keep)  # walks between ways FireRed joins that the fewest cells would part: no cut takes them
    own = case.get("own", {})
    hop_ends = [set() for _ in members]  # of each side: the ledge cells its hops leave from and land on
    for hop in sorted(hops):
        sides = [next((i for i, g in enumerate(members) if own.get(c, set()) & set(g)), None) for c in hop]
        if None in sides:  # no ground of FireRed's under it: from the side that gets one way to the other
            sides = next(([i, j] for i, one in enumerate(members) for j, two in enumerate(members)
                          if i != j and any(b in case["connected"][a] for a in one for b in two)), sides)
        for i, end in zip(sides, hop):
            if i is not None:
                hop_ends[i].add(end)
    if hops:  # the hop is FireRed's own opening: no cut takes its ends, and it is no walk back
        ends = {c for hop in hops for c in hop}
        pads = [p for p in pads if tuple(p) not in hops]
        weight = {c: 1 if shut_for_good(c) else w for c, w in weight.items() if c not in ends}  # FireRed's wall first
        for i, g in enumerate(members):  # each side keeps its walks on its own ground, chosen before the cut
            cost = lambda c, g=g: 1000 if own.get(c) and not own[c] & set(g) else 1
            for a, b in itertools.permutations(g, 2):
                if b in case["connected"][a]:
                    through |= _cheapest(floor, stood[a], stood[b], cost, pads)
            for end in sorted(hop_ends[i] & floor):  # and to the hop's own end on its ground
                through |= _cheapest(floor, set().union(*(stood[w] for w in g)), {end}, cost, pads)
        cells = [one | (ends & floor) for one, ends in zip(cells, hop_ends)]
        apart = [set().union(*(c for j, c in enumerate(cells) if j != i), set()) for i in range(len(cells))]
    for _ in range(4):
        left, more = [], set()
        free = {c: w for c, w in weight.items() if c not in through}
        for i, mine in enumerate(cells):
            mine = mine | {c for c in through if any(_walk(through, stood[w], {c}, ()) for w in members[i])}
            others = apart[i] - mine
            got = cut(floor - more, mine, others, free, pads)
            if got is None and not held_by_nothing:  # they part only farther off: the gate stands where they can be
                far = {c: 1000 + min(abs(c[0] - x) + abs(c[1] - y) for x, y in now) for c in floor - at_ways - stay - through - bare}
                got = cut(floor - more, mine, others, far, pads)
            if got is None:  # only a cell a thing stands on parts them: the gate takes it, and the thing is moved to its side below
                under = {tuple(c) for i, c in layer["cells"].items() if i.startswith(("npc", "sign", "hidden")) and i not in case["people"]} - at_ways
                got = cut(floor - more, mine, others, free | {c: 5000 for c in (under & floor) - through - bare}, pads)
            if got is None:
                left.append("no cells part %s from the other ways" % ", ".join(members[i]))
                continue
            # where only people hold it the gap stays one gap, as few cells as part the ways: things are moved to it, it is not drawn round them
            moved = case["things"].items() if take or held_by_nothing else ()
            if case.get("lines", set()) & set(layer["cells"]):      # a story line rings no hidden item or sign: that thing is moved to its side
                moved = [(i, r) for i, r in moved if not i.startswith(("hidden:", "sign:"))]
            for ident, reaching in sorted(moved):  # what FireRed reaches from this side stays on it
                if not set(members[i]) & reaching or ident in case["people"] or ident in case["lines"] or ident.startswith("warp"):
                    continue
                own_side = mine | ({tuple(layer["cells"][ident])} & floor)
                x, y = layer["cells"][ident]  # no cell beside him: the gate is never built as a ring round a person
                kept = cut(floor - more, own_side, others, {c: w for c, w in free.items() if abs(c[0] - x) + abs(c[1] - y) > 1}, pads)
                if kept is not None:
                    mine, got = own_side, kept
            for ident, reaching in sorted(moved):  # what FireRed keeps from this side and Let's Go already has beyond the gap
                if set(members[i]) & reaching or ident in case["people"] or ident in case["lines"] or ident.startswith("warp"):  # another guard's line is a thing
                    continue
                x, y = layer["cells"][ident]
                stood_on = case.get("fixed", set()) - {(x, y)} - at_ways - mine  # nobody walks there or meets him from there
                beyond = others | ({(x, y), *((x + dx, y + dy) for dx, dy in STEPS)} & floor - stood_on)
                wider = cut(floor - more - stood_on, mine, beyond, {c: w for c, w in free.items() if not ident.startswith("npc") or abs(c[0] - x) + abs(c[1] - y) > 1}, pads)
                if wider is None and take and not reaching:  # behind the gate from every way, and the gate's own cells are not between
                    far = {c: 1000 + min(abs(c[0] - a) + abs(c[1] - b) for a, b in now) for c in floor - at_ways - stay - through - bare if abs(c[0] - x) + abs(c[1] - y) > 1}
                    wider = cut(floor - more - stood_on, mine, beyond, far, pads)
                if wider is not None:
                    others, got = beyond, wider
            more |= got
        off = floor - keep  # no walk is kept through the push's ground: a far way whose every walk crosses it waits for the gate
        lost = [(a, b) for g in members for a, b in itertools.permutations(g, 2) if b in case["connected"][a]
                and _walk(off, stood[a], stood[b], (), pads) - through and not _walk(floor - more, stood[a], stood[b], (), pads)]
        # a step line FireRed reaches from a way (a boulder's switch) stays walked to from it: a gate that shuts it off can never be opened
        lines = {tuple(layer["cells"][t]): reaching for t, reaching in case["things"].items() if t.startswith("trigger") and t in layer["cells"] and t not in case["lines"]}
        lost += [(a, cell) for cell, reaching in lines.items() for a in sorted(reaching & set(stood))
                 if _walk(off, stood[a], {cell}, (), pads) - through and not _walk(floor - more, stood[a], {cell}, (), pads)]
        if not lost:
            break
        for a, b in lost:
            to, shun = (stood[b], [w for w in ways if w not in (a, b) and b not in case["connected"][w]]) if b in stood else ({b}, [w for w in ways if w != a and a not in case["connected"][w]])
            through |= _walk(off, stood[a], to, set().union(set(), *(stood[w] for w in shun)), pads) or _walk(off, stood[a], to, (), pads)
    if held_by_nothing:
        # ways FireRed never joins inside the place, whatever is held, may be walled apart on open ground too
        if not more or not walled and not case.get("stops") and any(not shut_for_good(c) for c in more):
            return widen_one(dict(case, never=())) if walled and got_held else ["nothing of the layer holds it"]
    if held_by_nothing and case.get("stops"):
        layer.setdefault("gates", []).append({"cells": [list(c) for c in sorted(more)], "model": None, "make": "barrier", "opens": [{"flag": case["stops"], "set": True}], "shut": True})
        stood = {}
    elif held_by_nothing:  # walled for good
        stood = {c: shut_for_good(c) or "wall" for c in more}
    elif take is None:  # only people hold it: they move into the gap, FireRed's own things shut the rest
        stood = {c: case.get("fr_shut", lambda c: None)(c) or ("wall" if seam & {c, *((c[0] + dx, c[1] + dy) for dx, dy in STEPS)} else None) for c in more}  # a seam is nobody's to stand in
        gaps = sorted(c for c, what in stood.items() if not what)
        if len(gaps) > len(case["people"]) + WALLED:
            return left + ["a gap of %d cells and %d to stand in it" % (len(gaps), len(case["people"]))]
        was = [tuple(layer["cells"][i]) for i in case["people"]]
        cannot = left + ["a gap of %d cells and %d to stand in it" % (len(gaps), len(case["people"]))]
        gaps.sort(key=lambda c: min(abs(c[0] - x) + abs(c[1] - y) for x, y in was))  # they stand nearest where they stood
        # a wall never goes: with them gone and the gate open, every way and thing walked to from a way still is (bare ground may be lost)
        full = (case["floor"] | set(was)) - {c for c, what in stood.items() if what}
        wanted = [tuple(c) for i, c in layer["cells"].items() if i not in case["people"]] + sorted(at_ways)
        before = [_flood(full, mine, pads) for mine in cells]

        def keeps(held):
            walls = set(gaps) - set(held)
            for mine, was_ in zip(cells, before):
                after = _flood(full - walls, mine, pads)
                if any(_touches(t, was_) and not _touches(t, after) for t in wanted):
                    return False
            return True

        # what is read from both sides wants a wall of the gap that both sides stand beside: the holders take other cells of it
        sides = [_flood(full - set(gaps), mine, pads) for mine in cells]
        read = [[i for i, g in enumerate(members) if set(g) & reaching] for ident, reaching in case["things"].items() if ident.startswith(("sign:", "hidden:"))]
        both = [own for own in read if len(own) > 1]
        hangs = lambda held: all(any(all(_touches(w, sides[i]) for i in own) for w in set(gaps) - set(held)) for own in both)
        doorsteps = {c for c in gaps if c in steps}  # a person's cell, never a wall's
        fitting = [list(h) for h in itertools.combinations(gaps, min(len(case["people"]), len(gaps))) if doorsteps <= set(h) and keeps(h)]  # nearest first
        held = next((h for h in fitting if hangs(h)), fitting[0] if fitting else None)
        if held is None:
            return cannot
        gaps = held + [c for c in gaps if c not in held]
        _hold(layer, case["people"], held)
        # the rest of the gap is shut for good: FireRed's way is as wide as those who hold it, and stays open when they leave
        stood = {c: what or ("wall" if c in gaps[len(case["people"]):] else None) for c, what in stood.items()}
    elif case.get("rooms") and case.get("gate") == case["kind"]:  # key doors: the room's own shut it; no wall is made
        said = []
        more = _walled_runs(more, set(now), case["floor"], said)
        left += said
        _on_their_doors(layer, more)
        stood = {}
        if said and not more:
            return left
    else:
        stood = {c: case.get("fr_shut", lambda c: None)(c) for c in more}
        # FireRed's own stands for good only where nothing is lost by it once the gate is open: else the cell is the gate's
        full = case["floor"] | set(now)
        walls = {c for c, what in stood.items() if what}
        wanted = [tuple(c) for c in layer["cells"].values()] + sorted(at_ways)
        for mine in cells:
            before, after = _flood(full, mine, pads), _flood(full - walls, mine, pads)
            if any(_touches(t, before) and not _touches(t, after) for t in wanted):
                stood = dict.fromkeys(stood)
                break
        if any(not what for what in stood.values()):
            take(sorted(c for c, what in stood.items() if not what))
    for c, what in sorted(stood.items()):
        if what:  # FireRed has it there for good: it stands so, whatever the gate does
            layer.setdefault("blocked", []).append({"cell": list(c), "what": what})
    open_floor = floor - more
    regions = [_flood(open_floor, c, pads) for c in cells]
    passed = [_flood(open_floor - (case.get("fixed", set()) - at_ways), c, pads) for c in cells]  # a cell one stands on is no way through
    pocket = open_floor - set().union(*passed) if passed else open_floor
    ringed = set()  # the spare rocks already stood before such a thing
    walkers = {"npc:%d" % w["actor"] for w in layer.get("walks", []) if w.get("kind") != "still"}  # a walk is from his cell
    taken = {tuple(c) for c in layer["cells"].values()} | set(now) | more
    for ident, reaching in sorted(case["things"].items()):
        if ident in case["people"] or ident in case.get("under", {}) or ident.startswith(("trigger", "warp")):
            continue
        at = tuple(layer["cells"][ident])
        if not _touches(at, case["floor"]) and _touches(at, case.get("water", set())):
            continue  # out at sea, no floor beside it: taken from the water where it lies, never carried ashore
        own = [i for i, g in enumerate(members) if set(g) & reaching]
        region = set().union(*(regions[i] for i in own)) if own else pocket
        if ident.startswith(("sign:", "hidden:")) and len(own) > 1 and not all(_touches(at, regions[i]) for i in own):
            # read from both sides in FireRed (the sign beside Route 12's Snorlax): it hangs on a shut cell both sides stand beside
            walls = case["walls"] | {tuple(b["cell"]) for b in layer.get("blocked", [])}
            both = [c for c in walls - {tuple(v) for v in layer["cells"].values()} if all(_touches(c, regions[i]) for i in own)]
            if both:
                layer["cells"][ident] = list(min(both, key=lambda c: (abs(c[0] - at[0]) + abs(c[1] - at[1]), c[1], c[0])))
                taken.add(tuple(layer["cells"][ident]))
                continue
        elsewhere = set().union(*(r for i, r in enumerate(passed) if i not in own)) - region if regions else set()  # unparted ways are one side
        if _touches(at, region) and not _touches(at, elsewhere) and at not in more:
            continue
        standing = at in case["floor"]
        ledges = case.get("ledges", set())  # one who stands is not put where only ledges lie around
        fits = [c for c in (region if standing else case["walls"]) if c not in taken and _touches(c, region) and not _touches(c, elsewhere)
                and not (standing and ledges and (c in ledges or not any((c[0] + dx, c[1] + dy) in region - ledges - _shut(case, layer) for dx, dy in STEPS)))]
        if not fits and standing and ident.startswith(("sign:", "hidden:")):  # what is read hangs on a wall of its side where no floor is free
            fits = [c for c in case["walls"] if c not in taken and c not in more and _touches(c, region) and not _touches(c, elsewhere)]
        if not fits and not reaching and standing and ident.startswith(("npc:", "hidden:")) and not take and not held_by_nothing:
            # FireRed keeps it behind rocks from every way and no wall parts it here: a rock that holds no gap stands before it, rock round it
            ring = sorted(c for c in ((at[0] + dx, at[1] + dy) for dx, dy in STEPS) if c in case["floor"] and c not in more)
            spare = [r for r in case["people"][len(gaps):] if r not in ringed]  # each such thing its own
            if ring and spare and not set(ring) & (taken | at_ways):
                ringed.add(spare[0])
                layer["cells"][spare[0]] = list(ring[0])
                layer.setdefault("blocked", []).extend({"cell": list(c), "what": "rock"} for c in ring[1:])
                taken |= set(ring)
                continue
        if not fits:
            left.append("%s has no cell on its own side" % ident)
        else:
            water = case.get("water", set())  # one on land stays on land where its side has any
            beds = case.get("furnished", set()) if ident.startswith("npc:") else set()      # nobody is put into furniture while any other cell will do
            fits.sort(key=lambda c: (c in beds, (c in water) != (at in water), abs(c[0] - at[0]) + abs(c[1] - at[1]), c[1], c[0]))
            if ident.startswith("npc:"):  # one who stands never plugs a road that is walked once every gate is open
                others = {tuple(v) for k, v in layer["cells"].items() if k.startswith("npc:") and k != ident and k not in case["people"]}
                full = (case["floor"] | set(now)) - others - {tuple(b["cell"]) for b in layer.get("blocked", [])}
                free = next((n for n, c in enumerate(fits) if c not in at_ways and not shuts_a_way(full, way_cells, c)), 0)
                fits = fits[free:] + fits[:free]
            cell = next((c for c in fits if ident not in walkers or _rewalk(layer, int(ident[4:]), at, c, case["floor"] | set(now))), None)
            if cell is None:
                left.append("%s walks and stands on the wrong side" % ident)
                continue
            layer["cells"][ident] = list(cell)
            taken.add(cell)
    return left


def _shut(case, layer):
    """What of a layer is shut while the case's thing is not held."""
    cells = {tuple(c) for c in layer.get("trees", [])} if case["kind"] == "cut" else set()
    cells |= {tuple(b["cell"]) for b in layer.get("blocked", [])}
    if case.get("gate") == case["kind"]:
        cells |= {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
    cells |= {tuple(c) for line in layer.get("triggers", []) if set(line["events"]) & case["lines"] for c in line["cells"]}
    cells |= {tuple(layer["cells"][i]) for i in list(case["people"]) + [t for t in case["lines"] if t in layer.get("cells", {})]}
    return cells


def _lost(case, layer, was=()):
    """What FireRed reaches with the thing not held that the layer's plan does not: ways from ways, things from ways."""
    open_floor, pads = (case["floor"] | set(was)) - _shut(case, layer), case.get("pads", ())  # `was`: where the holders stood
    at = {}
    for way, cells in case["ways"].items():
        at[way] = set().union(set(), *(({c} & case["floor"]) or ({(c[0] + dx, c[1] + dy) for dx, dy in STEPS} & case["floor"]) for c in cells))
    out = set()
    for way, cells in at.items():
        far = _flood(open_floor, cells, pads)
        out |= {(way, b) for b in case["connected"].get(way, ()) if b != way and at.get(b) and not any(_touches(c, far) for c in at[b])}
        out |= {(way, i) for i, reaching in case["things"].items() if way in reaching and i in layer["cells"] and i not in case["people"] and i not in case["lines"] and i not in case.get("under", {}) and not _touches(tuple(layer["cells"][i]), far)}
    return out


def _orphans(case, before, after, was):
    """THE rule for every wall: with all open (the case's gate, trees, lines and holders gone), what the plan reached from a way before the
    walls is still reached after them: every way from every way FireRed joins to it, every thing from some way. -> what is not."""
    walls = [{tuple(b["cell"]) for b in layer.get("blocked", [])} for layer in (before, after)]
    if walls[1] <= walls[0]:
        return set()
    full = case["floor"] | set(was) | _shut(case, before) | _shut(case, after)
    pads, never = case.get("pads", ()), case.get("never", ())
    at = {way: set().union(set(), *(({c} & full) or ({(c[0] + dx, c[1] + dy) for dx, dy in STEPS} & full) for c in cells)) for way, cells in case["ways"].items()}
    far = [{way: _flood(full - shut, cells, pads) for way, cells in at.items()} for shut in walls]
    out = set()
    for a in at:
        for b in at:
            if a != b and "never" in case and (a, b) not in never and not ((b, a) in never and b not in case["connected"].get(a, ())) and any(_touches(c, far[0][a]) for c in at[b]) and not any(_touches(c, far[1][a]) for c in at[b]):
                out.add(b)
    for i in case["things"]:
        if i not in case["ways"] and i in before.get("cells", {}):
            reached = [any(_touches(tuple(layer["cells"][i]), region) for region in far[k].values()) for k, layer in enumerate((before, after))]
            if reached[0] and not reached[1]:
                out.add(i)
    return out


def prune(case, added):
    """A door stands only where it shuts something: of the gate cells the widening `added`, one whose opening lets no way walk anywhere
    new is no door (a lone CARD KEY leaf in open floor), and goes."""
    layer, pads = case["layer"], case.get("pads", ())
    at = [set().union(set(), *(({c} & case["floor"]) or ({(c[0] + dx, c[1] + dy) for dx, dy in STEPS} & case["floor"]) for c in cells)) for cells in case["ways"].values()]

    stands = case.get("fixed", set()) - set().union(set(), *at)  # who never leaves is a wall to the door as to the cut

    def reach():
        open_floor = case["floor"] - _shut(case, layer) - stands
        return [_flood(open_floor, cells & open_floor, pads) for cells in at]

    def met(regions):  # (way, thing) FireRed keeps apart and the way's region touches: one who never leaves is still a thing to reach
        return {(way, i) for way, region in zip(case["ways"], regions) for i, reaching in case.get("things", {}).items()
                if way not in reaching and i in layer.get("cells", {}) and i not in case["ways"] and i not in case.get("lines", ()) and _touches(tuple(layer["cells"][i]), region)}

    for cell in sorted(added):
        before, held = reach(), [list(g["cells"]) for g in layer.get("gates", [])]
        for gate in layer.get("gates", []):
            gate["cells"] = [c for c in gate["cells"] if tuple(c) != cell]
        opened = reach()
        if any(after - {cell} != was for after, was in zip(opened, before)) or met(opened) - met(before):
            for gate, cells in zip(layer["gates"], held):
                gate["cells"] = cells
    if "gates" in layer:
        layer["gates"] = [g for g in layer["gates"] if g["cells"]]


def _house_walls(case):
    """A gate house's ways FireRed walls apart (Route 16's two corridors) stay apart, whatever its gate does: the fewest cells that part
    them are shut for good, where nothing FireRed reaches is lost by it. -> the case without those cells."""
    place, never, layer, pads = case["place"], case.get("never", ()), case["layer"], case.get("pads", ())
    if not never or not ("_gate" in place or "_entrance" in place):
        return case
    groups = [{way} for way in sorted(case["ways"])]
    for way in sorted(case["ways"]):
        linked = {way} | {b for b in case["ways"] if (way, b) not in never and (b, way) not in never}
        joined = [g for g in groups if g & linked]
        groups = [g for g in groups if not g & linked] + [set().union(*joined)]
    if len(groups) < 2:
        return case
    open_floor = case["floor"] - {tuple(layer["cells"][i]) for i in case["people"]}
    stood = {w: set().union(set(), *(({c} & open_floor) or ({(c[0] + dx, c[1] + dy) for dx, dy in STEPS} & open_floor) for c in case["ways"][w])) for w in case["ways"]}
    at = [set().union(set(), *(stood[w] for w in g)) for g in groups]
    ends = list(at)
    for i, g in enumerate(groups):  # each side keeps its own walk: the cut runs between the sides, not round one side's doors
        others = set().union(set(), *(a for j, a in enumerate(ends) if j != i))
        for a, b in itertools.permutations(sorted(g), 2):
            if b in case["connected"].get(a, ()):
                at[i] = at[i] | _walk(open_floor, stood[a], stood[b], others, pads)
    stay = {tuple(c) for c in layer["cells"].values()}
    stands = case.get("fr_shut", lambda cell: None)
    shut = set()
    for i, mine in enumerate(at):
        others = set().union(set(), *(a for j, a in enumerate(at) if j != i))
        got = cut(open_floor - shut, mine, others, {c: 1 if stands(c) else 1000 for c in open_floor - shut - stay - mine - others}, pads)
        shut |= got or set()
    after = dict(case, floor=case["floor"] - shut)
    if not shut or _lost(after, layer) - _lost(case, layer):
        return case
    layer.setdefault("blocked", []).extend({"cell": list(c), "what": stands(c) or "wall"} for c in sorted(shut))
    return after


def _one_way(case):
    """A way FireRed never walks is not opened by a ledge: where the plan hops down one from a way to another FireRed does not reach from
    it, the ledge's landing is shut, whatever else joins the two the other way round. Nothing FireRed walks to is lost. -> the case without it."""
    layer, ways, pads, connected = case["layer"], case["ways"], case.get("pads", ()), case["connected"]
    ledges = case.get("ledges", set())
    floor = set(case["floor"])
    stood = lambda w: set().union(set(), *(({c} & floor) or ({(c[0] + dx, c[1] + dy) for dx, dy in STEPS} & floor) for c in ways[w]))
    stay = {tuple(c) for c in layer["cells"].values()}
    pairs = list(itertools.permutations(sorted(ways), 2))
    # A door's cell is shut and never "reached", so it is missing from the lists of a way it was never walked to and of one it was: that a way is not
    # walked to a door is known only of another door that the door itself walks to.
    door = lambda w: not w.startswith("the ")
    one_way = lambda a, b: b not in connected.get(a, ()) and (not door(b) or door(a) and a in connected.get(b, ()))
    for a, b in ((a, b) for a, b in pairs if one_way(a, b)):
        while True:
            path = _walk(floor, stood(a), stood(b), (), pads)
            doors = set().union(set(), *(stood(w) for w in ways))
            mine = {(x, z) for x, z in path}
            landings = sorted(y for x, y in pads if x in mine and y in mine and ((x[0] + y[0]) // 2, (x[1] + y[1]) // 2) in ledges
                              and y not in stay | doors and (x, y) not in fr_hops(case))
            walked = [(p, q) for p, q in pairs if q in connected.get(p, ()) and _walk(floor, stood(p), stood(q), (), pads)]
            for y in landings:
                floor.discard(y)
                if all(_walk(floor, stood(p), stood(q), (), pads) for p, q in walked):
                    layer.setdefault("blocked", []).append({"cell": list(y), "what": "wall"})
                    break
                floor.add(y)
            else:
                break
    return dict(case, floor=floor)


def _drop_gate(case):
    """A holder posted until a flag: where the plan still walks a way FireRed only goes the other way (its ledge, which Let's Go's zones
    have none of, D-1580), a barrier across the way stands until that flag. -> nothing; the gate row is added to the layer."""
    flag, layer, ways, connected = case.get("until"), case["layer"], case["ways"], case["connected"]
    if flag is None:
        return
    pads = case.get("pads", ())
    shut = _shut(case, layer) | ({tuple(c) for c in layer.get("trees", [])} if case["kind"] == "ticket" else set())
    floor = set(case["floor"]) - shut
    stay = {tuple(c) for c in layer["cells"].values()}
    on = lambda some: {x for w in some for c in ways[w] for x in ([c] if c in floor else [(c[0] + dx, c[1] + dy) for dx, dy in STEPS]) if x in floor}
    both = lambda w: {w} | {v for v in ways if v in connected.get(w, ()) and w in connected.get(v, ())}
    pairs = list(itertools.permutations(sorted(ways), 2))
    # the joins alone: a door's cell is shut and never "reached", so no door says which way a ledge goes; a join FireRed walks nowhere from says nothing
    drops = [(w, m) for w, m in pairs if w.startswith("the ") and m.startswith("the ") and connected.get(m, set()) - {m} and m in connected.get(w, ()) and w not in connected.get(m, ())]
    far = {w for w, _ in drops}
    near = {m for _, m in drops} - far
    # one open side of the zone is cut by FireRed's numbering into several joins: the rest of a far side that the town never reaches goes with it
    far |= {w for w in ways if w.startswith("the ") and not any(w in connected.get(m, ()) for m in near) and any(w.rsplit(" ", 1)[0] == f.rsplit(" ", 1)[0] for f in far)}
    if not near or not far:
        return
    reached = lambda some: set().union(set(), *(connected.get(w, set()) for w in some))
    # the town side whole: its joins, its doors and everything FireRed reaches from them; no barrier shuts any of that off
    doors = {w for w in ways if not w.startswith("the ") and not (w in reached(far) and w not in reached(near))}
    things = lambda keep: {tuple(layer["cells"][i]) for i, by in case["things"].items() if i in layer["cells"] and keep(set(by))} & floor
    # a town's thing that lies at a far way (a sign at the south exit) does not hold that way open: it waits behind the barrier with it
    at_far = {(c[0] + dx, c[1] + dy) for c in on(far) for dx, dy in ((0, 0), *STEPS, *((2 * x, 2 * y) for x, y in STEPS))}
    sources = on(near | doors) | (things(lambda by: by & near) - at_far)
    # a way beside the town's own on the zone (one open edge cut in two by FireRed's numbering) is parted from it by no barrier
    ends = [on({b}) for b in far] + [{c} for c in things(lambda by: by & far and not by & near)]
    sinks = set().union(set(), *(e for e in ends if not e & sources and _walk(floor, sources, e, (), pads) and cut(floor, sources, e, floor - stay - sources - e, pads)))
    if sources & sinks or not _walk(floor, sources, sinks, (), pads):
        return
    cells = cut(floor, sources, sinks, floor - stay - sources - sinks, pads)
    # a door of the town is not boxed by itself where that is the fewer cells (Cerulean's Mart): its way from the town joins what stays open
    for _ in range(len(doors)):
        lost = [d for d in sorted(doors) if cells and _walk(floor, on(near), on({d}), (), pads) and not _walk(floor - cells, on(near), on({d}), (), pads)]
        if not lost:
            break
        for d in lost:
            sources |= _walk(floor - sinks, on(near), on({d}), (), pads)
        cells = cut(floor, sources, sinks, floor - stay - sources - sinks, pads)
    # what FireRed walks both ways stays walked before the flag too (behind the gate nobody is before it)
    walked = [(p, q) for p, q in pairs if q in both(p) and not (p in far and q in far) and _walk(floor, on({p}), on({q}), (), pads)]
    if cells and all(_walk(floor - cells, on({p}), on({q}), (), pads) for p, q in walked):
        layer.setdefault("gates", []).append({"cells": [list(c) for c in sorted(cells)], "model": None, "make": "barrier", "opens": [{"flag": flag, "set": True}], "shut": True})


def _trees_stand(case):
    """A story line's ways are parted with every cut tree standing, as FireRed judged them: the line takes no cell to part what a tree
    already does (Vermilion's (40,29): a second ticket check far from the pier, for the Gym's yard behind its tree)."""
    if case["kind"] == "cut" or not case.get("lines"):
        return case
    trees = {tuple(c) for c in case["layer"].get("trees", [])} | case.get("cut_trees", set())
    return dict(case, floor=case["floor"] - trees)


def widen(cases):
    """held.leaks' cases, each widened in its layer. -> [(place, kind, why)] left open."""
    out = []
    for case in cases:
        if case.get("hops"):  # a named hop is a pad of the zone like any other
            case = dict(case, pads=[*case.get("pads", ()), *case["hops"]])
        case = _trees_stand(_one_way(_house_walls(case)))
        before = copy.deepcopy(case["layer"])
        was = {tuple(before["cells"][i]) for i in case["people"]}
        had = _lost(case, before, was)
        # walls first; where one would shut something for good, the gate takes every cell (it opens with its flag); else the leak stays
        first = set()
        # today's parting first; the push's ground is kept only where that leaves no boulder to be pushed onto the switch
        plain = dict(case, keep=None)
        attempts = [plain, dict(plain, never=(), fr_shut=lambda cell: None)]
        if case.get("keep"):
            attempts += [case, dict(case, never=(), fr_shut=lambda cell: None)]
        for attempt in attempts:
            why = widen_one(attempt)
            for ident, who in case.get("under", {}).items():
                case["layer"]["cells"][ident] = list(case["layer"]["cells"][who])
            orphaned = _orphans(case, before, case["layer"], was)
            lost = _lost(case, case["layer"], was) - had
            # a sign is no way: one side reads it once the gate is open (_orphans holds it to that), while another side reads it now
            read = {i for i, ways in case["things"].items() if (_holders(case) or (0, 0))[1] is None and i.startswith("sign:") and len({w for w in ways if (w, i) not in lost}) > 0}
            lost = {(w, i) for w, i in lost if i not in read}
            if attempt.get("keep"):
                lost = {(w, i) for w, i in lost if _walks_off(attempt, before, w, i)}
            if not orphaned and not lost and (not first or case["layer"] != before) and _pushed(case, case["layer"]):
                if case.get("gate") == case["kind"]:
                    old = {tuple(c) for g in before.get("gates", []) for c in g["cells"]}
                    prune(case, {tuple(c) for g in case["layer"].get("gates", []) for c in g["cells"]} - old)
                out += [(case["place"], case["kind"], one) for one in why]
                break
            first = first or set(orphaned or {i for _, i in lost})
            case["layer"].clear()
            case["layer"].update(copy.deepcopy(before))
        else:
            what = sorted(first)[:3]
            out.append((case["place"], case["kind"], "not widened: it would shut what FireRed reaches, left open (%s for good)" % ", ".join(what)))
        _drop_gate(case)
    return out


def _walks_off(case, layer, way, target):
    """Whether a way walks to `target` (a way or a thing) without crossing the ground the boulder's push keeps."""
    open_ = case["floor"] - _shut(case, layer) - case["keep"]
    at = lambda cells: set().union(set(), *(({c} & case["floor"]) or ({(c[0] + dx, c[1] + dy) for dx, dy in STEPS} & case["floor"]) for c in cells))
    goals = at(case["ways"][target]) if target in case["ways"] else {tuple(layer["cells"][target])}
    far = _flood(open_, at(case["ways"][way]), case.get("pads", ()))
    return any(_touches(c, far) for c in goals)


def _pushed(case, layer):
    """Whether, with every gate of the layer shut, a boulder is pushed onto the gate's switch from each landing it is pressed from
    (true for a case with no boulder switch)."""
    if not case.get("switch"):
        return True
    ground = (case["floor"] | case["rocks"]) - case["doors"] - _shut(case, layer)
    goal, landings = case["switch"]
    return all(any(goal in boulders.pushes(ground - case["rocks"] | {box}, box, [at]) for box in case["rocks"]) for at in landings)


def keep_push(case, place, zone, landing_of, field):
    """A gate that a boulder's floor switch opens: the switch (of the layer's first gate), the boulders, the landings it is pressed from
    and the ground their pushes go over. `landing_of`: the cells one arrives on in this zone."""
    stones = {"npc:%d" % n["local_id"] for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith("PUSHABLE_BOULDER")}
    layer = case["layer"]
    rocks = {tuple(c) for i, c in layer["cells"].items() if i in stones}
    if case.get("gate") != case["kind"] or not rocks or not layer.get("gates") or not field:
        return
    first = {tuple(c) for c in layer["gates"][0]["cells"]}
    back = {(n[0], n[1]): (n[2], n[3]) for n in layer.get("named", [])}
    height, width = len(place["tiles"]), len(place["tiles"][0])
    doors = {tuple(c) for d in zone.get("doors", []) for c in d["cells"]}
    for c in place.get("coords", []):
        ident = "trigger:%d,%d" % tuple(c["at"])
        if "Switch" not in str(c.get("script")) or c["script"] not in field["labels"] or ident not in layer["cells"]:
            continue
        tiles = {}
        walks._explore(field, field["labels"][c["script"]], tuple(c["at"]), None,
                       {n["local_id"]: tuple(n["at"]) for n in place.get("npcs", [])}, (width, height), {}, set(), set(), tiles=tiles)
        if not {back[t] for t, bits in tiles.items() if 0 in bits and t in back} & first:
            continue
        goal = tuple(layer["cells"][ident])
        near = [tuple(layer["cells"][w]) for w in case["things"].get(ident, ()) if w in layer["cells"]]
        landings = sorted(at for at in landing_of if any(abs(at[0] - x) + abs(at[1] - y) <= 1 for x, y in near))
        ground = (case["floor"] | rocks) - doors - first
        keep = set()
        for at in landings:
            trails = [t for t in (boulders.trail(ground - rocks | {box}, box, goal, at) for box in sorted(rocks)) if t]
            if not trails:
                return
            walked, lain = min(trails, key=lambda t: (len(t[1]), len(t[0]), sorted(t[1])))
            keep |= walked | lain | {at, goal}
        if keep:
            case["rocks"], case["doors"], case["switch"], case["keep"] = rocks, doors, (goal, landings), keep


def approach(layer, place, walked):
    """The FireRed cells beside each trigger line, named on the plan's cell the same side of the line: a scene starts there (the
    game finds a FireRed cell by the nearest named one, and a shut cell snaps to the nearest walked one, which may lie across the line)."""
    width, height = len(place["tiles"][0]), len(place["tiles"])
    lines = {(x, y) for x, y in (t["at"] for t in place.get("coords", []))}
    have = {(n[0], n[1]) for n in layer.get("named", [])}
    for t in place.get("coords", []):
        ident = "trigger:%d,%d" % tuple(t["at"])
        if ident not in layer.get("cells", {}):
            continue
        px, py = layer["cells"][ident]
        shut = {tuple(c) for line in layer.get("triggers", []) if ident in line["events"] for c in line["cells"]} | {(px, py)}
        for dx, dy in STEPS:
            x, y = t["at"][0] + dx, t["at"][1] + dy
            if (x, y) in lines or (x, y) in have or not (0 <= x < width and 0 <= y < height) or (place["cells"][y * width + x] >> 10) & 3:
                continue
            side = [c for c in walked - shut if (c[0] - px) * dx + (c[1] - py) * dy > 0]
            if side:
                to = min(side, key=lambda c: (abs(c[0] - px - dx) + abs(c[1] - py - dy), c[1], c[0]))
                layer.setdefault("named", []).append([x, y, to[0], to[1]])
                have.add((x, y))


CLEARED = ("CUT_TREE", "ROCK", "BOULDER", "ITEM_BALL")  # what a player takes away, or is the thing used itself
FAR = 6  # how far a standing person may be moved off the only way to a thing


def _passes(floor, starts, people, pads):
    """Cell -> the fewest people a walk from `starts` must pass through to stand on it."""
    cost = {c: int(c in people) for c in starts & floor}
    todo = deque(sorted(cost, key=cost.get))
    while todo:
        x, y = todo.popleft()
        for to in [(x + dx, y + dy) for dx, dy in STEPS] + [b for a, b in pads if a == (x, y)]:
            if to in floor and cost[(x, y)] + (to in people) < cost.get(to, len(people) + 1):
                cost[to] = cost[(x, y)] + (to in people)
                (todo.append if to in people else todo.appendleft)(to)
    return cost


def clear_used(layer, place, floor, joins=(), holders=(), walls=(), under=()):
    """R15: what a player uses (a sign, a machine, a hidden item) with a free cell beside it in FireRed keeps one that is walked to while
    everybody stands. A room's only way to it is as much a way as a road: whoever stands in it is moved, the nearest cell that shuts nothing.
    `holders`: those who hold a gate stay where they hold it. Where no floor cell will do (a corridor one wide), he stands in a niche opened in the
    wall beside him or beside where his walk takes him (from there his walk still ends where it did) (`walls`: the zone's cells that may be opened).
    `floor`: with every gate open; `joins`: the zone's open edge cells; `under`: the cells furniture stands in, where nobody is put.
    -> nothing; the layer's cells and walks are written."""
    cells = layer.get("cells", {})
    npcs = {"npc:%d" % n["local_id"]: n for n in place.get("npcs", [])}
    who = [k for k, n in npcs.items() if k in cells and k not in holders and not any(w in n.get("graphics", "") for w in CLEARED) and n.get("flag") in (None, 0, "0")]
    width, height = len(place["tiles"][0]), len(place["tiles"])
    taken = {tuple(n["at"]) for n in npcs.values()}
    free = lambda x, y: 0 <= x < width and 0 <= y < height and not (place["cells"][y * width + x] >> 10) & 3 and (x, y) not in taken
    things = [tuple(c) for k, c in cells.items() if k.startswith(("sign:", "hidden:"))
              and any(free(x + dx, y + dy) for x, y in [tuple(map(int, k.split(":")[1].split(",")))] for dx, dy in STEPS)]
    doors = {k: tuple(c) for k, c in cells.items() if k.startswith("warp:")}
    starts = set(joins) | {(x + dx, y + dy) for x, y in doors.values() for dx, dy in ((0, 0), *STEPS)}
    pads = [(tuple(a), tuple(b)) for a, b in layer.get("pads", ())]
    walkers = {"npc:%d" % w["actor"] for w in layer.get("walks", []) if w.get("kind") != "still"}

    def shut(people):
        cost = _passes(floor, starts, people, pads)
        return [min((cost[n] for n in [t] + [(t[0] + dx, t[1] + dy) for dx, dy in STEPS] if n in cost), default=None) for t in things]

    shutters = {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
    nobody = shut(set())
    while True:
        at = {k: tuple(cells[k]) for k in who}
        now = shut(set(at.values()))
        need = lambda got: sum(g for g, n in zip(got, nobody) if n is not None and g is not None)
        if not need(now):
            return
        used = {tuple(v) for v in cells.values()} | set(things) | shutters | starts | set(under)
        moves = sorted((abs(c[0] - x) + abs(c[1] - y), k, c) for k, (x, y) in at.items() for c in floor
                       if abs(c[0] - x) + abs(c[1] - y) <= FAR and c not in used)
        ends = lambda k: [tuple(e["to"]) for w in layer.get("walks", []) if "npc:%d" % w.get("actor", -1) == k and w.get("kind") != "still" for e in w.get("ends", [])]
        moves += [(1, k, c) for k in sorted(at) for x, y in ends(k) + [at[k]] for c in ((x + dx, y + dy) for dx, dy in STEPS) if c in walls and c not in floor | used]
        for _, k, c in moves:
            ground, floor = floor, floor | {c}
            got = shut(set(at.values()) - {at[k]} | {c})
            floor = ground
            if need(got) >= need(now) or any(g is not None and w is not None and g > w for g, w in zip(got, now)):
                continue
            if c in floor and shuts_a_way(floor - (set(at.values()) - {at[k]}), {w: {d} for w, d in doors.items()}, c):
                continue
            if c not in floor:
                floor = floor | {c}
                layer.setdefault("open", []).append(list(c))
                for w in layer.get("walks", []):
                    for end in w.get("ends", []) if "npc:%d" % w.get("actor", -1) == k else []:
                        if tuple(end["from"]) == at[k]:
                            end["from"] = list(c)
            elif k in walkers and not _rewalk(layer, int(k[4:]), at[k], c, floor):
                continue
            cells[k] = list(c)
            break
        else:
            return


def underfoot(place, layer, people):
    """What FireRed hides under one who holds: {its event: his}. It lies where he is laid."""
    at = {tuple(n["at"]): "npc:%d" % n["local_id"] for n in place.get("npcs", [])}
    under = {"hidden:%d,%d" % tuple(h["at"]): at.get(tuple(h["at"])) for h in place.get("hidden_items", [])}
    return {ident: who for ident, who in under.items() if who in people and ident in layer["cells"]}


def own_walls(layer, zone):
    """Out of doors a wall on open ground is the place's own tree, in water its rock."""
    if zone.get("kind") not in ("town", "route"):
        return
    for row in layer.get("blocked", []):
        if row["what"] == "wall":
            x, z = row["cell"]
            row["what"] = "rock" if zone["cells"][z][x] == "~" else "tree"


SEAL_NEAR = 4      # cells from a line's own within which land is sealed as readily as water


def seal(leak, water=()):
    """A story line walked round takes the fewest cells that part its two ways: -> them, laid onto its trigger line ([] where none do).
    Never onto a way's own cell or another event's. Land far from the line is taken only where no water will do: one surfs there late,
    and walks there at once, so a player met the guard's words with no guard in sight (Vermilion's (40,29))."""
    layer, floor = leak["layer"], leak["floor"] - leak["shut"]
    named = {tuple(c) for k, c in layer["cells"].items() if not k.startswith("trigger")}
    named |= {tuple(c) for t in layer.get("triggers", []) if leak["line"] not in t["events"] for c in t["cells"]}  # nor another line's: a cell carries one scene
    on = lambda ends: {x for c in ends for x in ([c] if c in floor else [(c[0] + dx, c[1] + dy) for dx, dy in STEPS]) if x in floor}  # a door's cell: from beside it
    sources, sinks = on(leak["sources"]), on(leak["sinks"])
    near = lambda c: min(abs(c[0] - x) + abs(c[1] - y) for x, y in leak["shut"])
    allowed = {c: 100 + near(c) + (10 ** 5 if c not in water and near(c) > SEAL_NEAR else 0) for c in floor - named - sources - sinks}  # beside the line's own cells
    more = cut(floor, sources, sinks, allowed, leak.get("jumps", ()))  # a ledge hopped is a way round too
    if not more:
        return []
    mine = next((t for t in layer.get("triggers", []) if leak["line"] in t["events"]), None)
    if mine is None:
        mine = {"events": [leak["line"]], "cells": [list(layer["cells"][leak["line"]])]}
        layer.setdefault("triggers", []).append(mine)
    mine["cells"].extend(list(c) for c in sorted(more))
    return sorted(more)


def trim_lines(maps, zones, layer, rowed=()):
    """A story line's cell the ways are parted without comes off, the farthest from the line's own first: the scene starts where FireRed's
    line lies, not far down the made ground beside it. A line FireRed parts nothing with cannot be judged and keeps its cells, and so does
    one a row lays (`rowed`: the events of each, as a tuple)."""
    import held

    for line in layer.get("triggers", []):
        own = {tuple(layer["cells"][e]) for e in line["events"] if e in layer["cells"]}
        leaks = lambda: any(g["line"] in line["events"] for g in held.story_leaks(maps, zones, [layer]))
        laid = line["cells"]
        if not own or tuple(line["events"]) in rowed or leaks():
            continue
        line["cells"] = [list(c) for c in sorted(own)]
        judged, line["cells"] = leaks(), laid
        if not judged:
            continue
        rows = zones[layer["zone"]]["cells"]      # a cell on the zone's edge stays: what lies past it is the next zone's, not judged here
        for cell in sorted((tuple(c) for c in laid if 0 < c[0] < len(rows[0]) - 1 and 0 < c[1] < len(rows) - 1), key=lambda c: (-min(abs(c[0] - x) + abs(c[1] - y) for x, y in own), c)):
            if cell in own:
                continue
            kept = line["cells"]
            line["cells"] = [c for c in kept if tuple(c) != cell]
            if leaks():
                line["cells"] = kept


def walked_round(maps, zones, layers, gates):
    """The gates the finished layers leave a way round (a tree, a boulder, a guard), judged with every wall and gate laid: what FireRed
    gets to later and the zone walks to now. -> [(place, kind, why)], one a place and kind."""
    import held

    marked = {name: dict(z, cells=ledges.marked(z["cells"], [a for x in layers if x["zone"] == name for a in x.get("ledges", ())])) for name, z in zones.items()}
    found = held.leaks(maps, marked, layers, gates, later=True)
    return [(place, kind, "%s (%d in all)" % (lines[0], len(lines))) for (place, kind), lines in found.items() if lines]


def turned_to_floor(layer, place, zone):
    """A trainer whose face looks at no floor, by every wall, stand and person the layer holds now, is turned (anchors.turns)."""
    walked = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c in ".~"} | {tuple(c) for c in layer.get("open", [])}
    held = [tuple(c) for c in layer.get("stands", []) + layer.get("trees", [])] + [tuple(b["cell"]) for b in layer.get("blocked", [])]
    held += [tuple(c) for g in layer.get("gates", []) if g.get("shut") for c in g["cells"]] + [tuple(d["cell"]) for d in layer.get("doors_made", [])]
    spots = {s["id"]: s for s in zone.get("spots", [])}
    for ident, way in anchors.turns(place, {k: tuple(v) for k, v in layer["cells"].items()}, walked - set(held),
                                    {i: layer.get("faces", {}).get(i) or spots.get(layer.get("spots", {}).get(i), {}).get("facing") for i in layer["cells"]}):
        layer.setdefault("faces", {})[ident] = way


def turned_world(world, maps):
    """turned_to_floor over every written layer, after the passes that move a person or shut a cell. -> report lines."""
    folder, out = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        path = os.path.join(folder, name)
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
        before = json.dumps(data, sort_keys=True)
        for layer in [data] + data.get("also", []):
            zone = os.path.join(world, "zones", "%s.json" % layer.get("zone"))
            if layer.get("firered") in maps and os.path.isfile(zone):
                with open(zone, encoding="utf-8") as f:
                    turned_to_floor(layer, maps[layer["firered"]], json.load(f))
        if json.dumps(data, sort_keys=True) != before:
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
            out.append("%s: a trainer who faced a wall is turned to floor" % name[:-5])
    return out


def seen_again(layer, place, zone, holders=()):
    """A trainer this step's walls and moves left looking into one of them goes to floor he sees (anchors.seeing, which the plan ran
    before them). `holders`: who holds a way stays."""
    cells = {k: tuple(v) for k, v in layer["cells"].items()}
    grid = zone["cells"]
    walked = {(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c in ".~"} | {tuple(c) for c in layer.get("open", [])}
    held = [tuple(c) for c in layer.get("stands", []) + layer.get("trees", [])] + [tuple(b["cell"]) for b in layer.get("blocked", [])]
    held += [tuple(c) for g in layer.get("gates", []) if g.get("shut") for c in g["cells"]] + [tuple(d["cell"]) for d in layer.get("doors_made", [])]
    for ident in anchors.out_of_doors(place, cells, walked, layer.get("gates", []), [c for k, c in layer["cells"].items() if k.startswith("warp:")]):
        layer["cells"][ident] = list(cells[ident])
    for ident in anchors.seeing(place, cells, walked, grid, (-1, -1), held, layer.get("triggers", []), set(holders), anchors.furnished(zone.get("furniture", []))):
        layer["cells"][ident] = list(cells[ident])
    cells = {k: tuple(v) for k, v in layer["cells"].items()}
    ways = [(c[0] + dx, c[1] + dy) for d in zone.get("doors", []) for c in d["cells"] for dx, dy in anchors.STEPS]
    for ident in anchors.off_lanes(place, cells, walked - {tuple(c) for c in held}, zone_form.movers([s for s in zone.get("spots", []) if s.get("kind") == "mover"]).movers,
                                   [c for c in ways if c in walked]):
        layer["cells"][ident] = list(cells[ident])
    # who was turned (the layer's face, or Let's Go's spot's) into one of them is turned to floor FireRed's way has
    spots = {s["id"]: s for s in zone.get("spots", [])}
    floor = {tuple(c) for c in walked} - set(held)
    cells = {k: tuple(v) for k, v in layer["cells"].items() if not k.startswith("trigger")}
    for ident in anchors.unblocked(place, cells, floor - {(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c == "~"}):
        layer["cells"][ident] = list(cells[ident])
    turned_to_floor(layer, place, zone)
    for ident in anchors.underfoot_found(place, cells, floor):
        layer["cells"][ident] = list(cells[ident])
    for ident in spun.seen_all(place, cells, walked - {tuple(c) for c in held}, zone_form.movers([s for s in zone.get("spots", []) if s.get("kind") == "mover"]).movers,
                               [c for c in ways if c in walked], {i: layer.get("faces", {}).get(i) or spots.get(layer.get("spots", {}).get(i), {}).get("facing") for i in layer["cells"]}):
        layer["cells"][ident] = list(cells[ident])
    for ident, cell, way in anchors.swimmers(place, {k: tuple(v) for k, v in layer["cells"].items()}, walked, grid,
                                             {i: layer.get("faces", {}).get(i) or spots.get(layer.get("spots", {}).get(i), {}).get("facing") for i in layer["cells"]},
                                             held, layer.get("part")):
        layer["cells"][ident] = list(cell)
        layer.setdefault("faces", {})[ident] = way
        layer.get("spots", {}).pop(ident, None)


def keep_rowed(layers, table):
    """Who a zone's row says stays does so: the widening takes a holder into its gap, and the way past him is judged without it.
    A row {"clear": [cells]} takes back what the widening laid there; {"keyed": [cells], "as": cell} opens those cells with the gate
    on that one (the widening gives every cell it grows the first gate's switch, and lays them as one gate: that gate is parted)."""
    for layer in layers:
        for row in table.files.get(layer["zone"], {}).get("rows", ()):
            if "keyed" in row:
                on = lambda g, cells: any(c in cells for c in map(list, g["cells"]))
                opens = next(g["opens"] for g in layer["gates"] if on(g, [row["as"]]))
                parted = []
                for g in layer["gates"]:
                    mine = [c for c in g["cells"] if list(c) in row["keyed"]]
                    rest = [c for c in g["cells"] if list(c) not in row["keyed"]]
                    if mine and rest:
                        parted += [dict(g, cells=rest), dict(g, cells=mine, opens=opens)]
                    else:
                        parted.append(dict(g, opens=opens) if mine else g)
                layer["gates"] = parted
            gone = [list(c) for c in row.get("clear", ())]
            if gone:
                layer["trees"] = [c for c in layer.get("trees", []) if list(c) not in gone]
                layer["blocked"] = [b for b in layer.get("blocked", []) if list(b["cell"]) not in gone]
            if row.get("stays") and row["event"] in layer["cells"]:
                layer["cells"][row["event"]] = list(row["cell"])


SLEEPER_FLAGS = {"FLAG_HIDE_ROUTE_12_SNORLAX": 0x54, "FLAG_HIDE_ROUTE_16_SNORLAX": 0x80}
SLEEPER_NEAR = 2      # how far from his FireRed cell Let's Go's own spot of him may be


def sleeper(layer, place, zone):
    """A Snorlax lies where Let's Go has him (its spot with a `sleep` pose): there he shuts the way himself, so the trees beside him and the cell
    he stood on are no walls for good but a gate with no piece, shut until his flag."""
    for n in place.get("npcs", []):
        ident, flag = "npc:%d" % n["local_id"], SLEEPER_FLAGS.get(n.get("flag"))
        here = layer.get("cells", {}).get(ident)
        if not str(n.get("graphics", "")).endswith("SNORLAX") or flag is None or here is None:
            continue
        spots = [s["cell"] for s in zone.get("spots", []) if s.get("kind") == "person" and str(s.get("pose", "")).startswith("sleep")
                 and max(abs(s["cell"][0] - here[0]), abs(s["cell"][1] - here[1])) <= SLEEPER_NEAR]
        if not spots or list(spots[0]) == list(here):
            continue
        there = list(spots[0])
        beside = [b for b in layer.get("blocked", []) if b["what"] == "tree" and max(abs(b["cell"][0] - there[0]), abs(b["cell"][1] - there[1])) <= 1]
        layer["blocked"] = [b for b in layer.get("blocked", []) if b not in beside]
        for other, cell in layer["cells"].items():
            if other == ident or other.startswith("hidden:") and cell == here:
                layer["cells"][other] = list(there)
        shut = sorted([list(b["cell"]) for b in beside] + [list(here)])
        layer.setdefault("gates", []).append({"cells": shut, "model": None, "make": "none", "opens": [{"flag": flag, "set": True}], "shut": True})


def lay(world, maps, field=None, hand=None, only=None):
    """The written layers' leaks widened and written again (lay.py, after plan.write). -> report lines.
    `only`: zones; their layers alone are closed and written, the rest read as they stand (a relay of a few places over a closed world:
    closing a closed layer again moves its people)."""
    import alias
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
    for layer in layers:  # the one-way ledges the layer asks of the maker: they are there for the checks too
        zones[layer["zone"]]["cells"] = ledges.marked(zones[layer["zone"]]["cells"], layer.get("ledges", ()))
    for place in maps.values():  # who holds a way stands where the place's OnTransition posts him until his flag
        posts = walks.posted(field, "%s_OnTransition" % place.get("source")) if field else {}
        until = walks.posted_until(field, "%s_OnTransition" % place.get("source")) if field else {}
        for n in place.get("npcs", []):
            if n["local_id"] in posts and held.needs(n):
                n["posted"], n["until"] = list(posts[n["local_id"]]), until.get(n["local_id"])
    mine = [x for x in layers if only is None or x["zone"] in only]
    cases = []
    held.leaks(maps, zones, layers, gates, cases)
    cases = [c for c in cases if only is None or c["layer"]["zone"] in only]
    for case in cases:
        stand = stands_for(maps[case["place"]], case["layer"])
        case["own"] = {c: {way for way, ground in case.get("fr_ground", {}).items() if stand(c) in ground} for c in case["floor"]}
        case["fr_shut"] = stands_on(maps[case["place"]], case["layer"])
        case["rooms"] = case["kind"] == "cardkey"      # Silph: a key door stands in a room's own doorway
        case["watched"] = checks.watched(maps[case["place"]], case["layer"]["cells"])
        case["under"] = underfoot(maps[case["place"]], case["layer"], case["people"])
        case["furnished"] = anchors.furnished(zones[case["layer"]["zone"]].get("furniture", []))
        case["cut_trees"] = {tuple(case["layer"]["cells"]["npc:%d" % n["local_id"]]) for n in maps[case["place"]].get("npcs", [])
                             if str(n.get("graphics", "")).endswith("CUT_TREE") and "npc:%d" % n["local_id"] in case["layer"]["cells"]}
        case["until"] = next((n["until"] for n in maps[case["place"]].get("npcs", []) if n.get("until") and "npc:%d" % n["local_id"] in case["people"]), None)
        # where Let's Go's water has no current FireRed's keeps apart, a gate stands until the flag that stops the current
        stops = field and case["kind"] == "strength" and case["layer"].get("currents") and walks.stops(field, "%s_OnTransition" % maps[case["place"]].get("source"))
        if stops:
            case["stops"], case["gate"] = stops, case["kind"]
        here = case["layer"]["zone"]
        keep_push(case, maps[case["place"]], zones[here], {tuple(d["arrive"]) for z in zones.values() for d in z.get("doors", []) if d["to"] == here}, field)
    left = widen(cases)
    for leak in [x for x in held.story_leaks(maps, zones, layers) if only is None or x["layer"]["zone"] in only]:
        if not seal(leak, {(x, z) for z, row in enumerate(zones[leak["layer"]["zone"]]["cells"]) for x, c in enumerate(row) if c == "~"}):
            left.append((leak["place"], "story", "%s is walked round and no cells part its ways" % leak["line"]))
    for layer in mine:
        own_walls(layer, zones[layer["zone"]])
        rows = zones[layer["zone"]]["cells"]
        shut = {tuple(c) for g in layer.get("gates", []) for c in g["cells"]} | {tuple(b["cell"]) for b in layer.get("blocked", [])}
        approach(layer, maps[layer["firered"]], {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == "."} - shut)
        ground = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
        edge = {"east": lambda x, z: x == len(rows[0]) - 1, "west": lambda x, z: x == 0, "south": lambda x, z: z == len(rows) - 1, "north": lambda x, z: z == 0}
        joins = {c for c in ground for j in zones[layer["zone"]].get("joins", []) if edge[j["side"]](*c)}
    for layer in mine:  # the door guard's own cell is not his post before the door (Silph)
        place, rows = maps[layer["firered"]], zones[layer["zone"]]["cells"]
        posts = walks.posted(field, "%s_OnTransition" % place.get("source")) if field else {}
        if posts:
            ground = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == "."} - {tuple(b["cell"]) for b in layer.get("blocked", [])}
            cells = {i: tuple(c) for i, c in layer["cells"].items()}
            for ident in anchors.aside(place, cells, posts, layer.get("named", []), ground):
                layer["cells"][ident] = list(cells[ident])
            for c in sorted(anchors.doorway(place, cells, posts, layer.get("named", []), ground)):
                layer.setdefault("blocked", []).append({"cell": list(c), "what": "tree"})
    keep_rowed(mine, alias.read(hand or alias.ROWS))
    for layer in mine:
        rows = zones[layer["zone"]]["cells"]
        ground = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
        ground -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        edge = {"east": lambda x, z: x == len(rows[0]) - 1, "west": lambda x, z: x == 0, "south": lambda x, z: z == len(rows) - 1, "north": lambda x, z: z == 0}
        joins = {c for c in ground for j in zones[layer["zone"]].get("joins", []) if edge[j["side"]](*c)}
        indoor = zones[layer["zone"]].get("kind") not in ("town", "route")
        walls = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == "#" and 0 < x < len(row) - 1 and 0 < z < len(rows) - 1} if indoor else set()
        holders = {p for case in cases if case["layer"] is layer for p in case["people"]}
        kept = copy.deepcopy(layer)
        clear_used(layer, maps[layer["firered"]], ground, joins, holders, walls, anchors.furnished(zones[layer["zone"]].get("furniture", [])))
        if layer != kept and set(walked_round(maps, zones, [layer], gates)) - set(walked_round(maps, zones, [kept], gates)):
            layer.clear()
            layer.update(kept)      # he holds something after all
        kept = copy.deepcopy(layer)
        sleeper(layer, maps[layer["firered"]], zones[layer["zone"]])
        if layer != kept and set(walked_round(maps, zones, [layer], gates)) - set(walked_round(maps, zones, [kept], gates)):
            layer.clear()
            layer.update(kept)      # a way round him stays open: he lies where he did
        kept = copy.deepcopy(layer)
        seen_again(layer, maps[layer["firered"]], zones[layer["zone"]], holders)
        if layer != kept and set(walked_round(maps, zones, [layer], gates)) - set(walked_round(maps, zones, [kept], gates)):
            layer.clear()
            layer.update(kept)      # he holds something after all
        kept = copy.deepcopy(layer)
        trim_lines(maps, zones, layer, {tuple(r["line"]) for r in alias.read(hand or alias.ROWS).files.get(layer["zone"], {}).get("rows", ()) if "line" in r})
        if layer != kept and set(walked_round(maps, zones, [layer], gates)) - set(walked_round(maps, zones, [kept], gates)):
            layer.clear()
            layer.update(kept)      # a gate's own line holds by those cells
    import parted      # (it cuts with this file's cut)

    parted.keep(maps, zones, mine)      # a cave FireRed makes the only way stays it
    import rooms

    rooms.part(maps, zones, mine)      # rooms FireRed parts are not one floor
    named = rooms.square_standing(maps, zones, mine)
    for layer in mine if field else ():  # after everyone stands where he stays: a script's seats keep clear of them
        place, rows = maps[layer["firered"]], zones[layer["zone"]]["cells"]
        seats = walks.read(place, field).seats if layer.get("named") else set()
        if seats:
            ground = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == "."} - {tuple(b["cell"]) for b in layer.get("blocked", [])}
            anchors.reseat(place, layer["cells"], layer["named"], seats, ground)
    for layer in mine:  # the passes above lay rocks, trees and room walls, and move people: the faces are read once more
        turned_to_floor(layer, maps[layer["firered"]], zones[layer["zone"]])
        place = maps[layer["firered"]]
        if field and layer.get("walks"):
            walked = {(x, z) for z, row in enumerate(zones[layer["zone"]]["cells"]) for x, c in enumerate(row) if c == "."} - {tuple(b["cell"]) for b in layer.get("blocked", [])}
            walks.restand(layer["walks"], walks.read(place, field).walks, layer["cells"], {n["local_id"]: tuple(n["at"]) for n in place.get("npcs", [])}, walked,
                          {tuple(w["at"]) for w in place.get("warps", [])})
    if only is None:      # a report of the whole world
        left += walked_round(maps, zones, layers, gates)
    for name, data in files.items():
        if only is not None and name[:-5] not in only:
            continue
        with open(os.path.join(world, "layers", name), "w", encoding="utf-8", newline="\n") as f:
            json.dump(data, f, separators=(",", ":"))
    return named + ["a gate walked round: %s (%s): %s" % one for one in sorted(set(left))]
