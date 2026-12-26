"""The STRENGTH puzzles on the plan: every boulder on its cell, every floor switch and hole FireRed's boulders can be pushed to, searched
push by push. FireRed's own grid says which of them a boulder reaches; the plan must reach as many."""
import heapq
from collections import deque

import anchors
import walks
import zone_form

STEPS = ((0, 1), (0, -1), (1, 0), (-1, 0))
HOLE, BUTTON = 0x66, 0x20  # MB_FALL_WARP, MB_STRENGTH_BUTTON
NEAR = 10  # cells round FireRed's place a hole or a switch may be set on


def _walk(ground, start, box):
    """The cells the player walks to from `start` with the boulder on `box`."""
    seen, queue = {start}, deque([start])
    while queue:
        x, y = queue.popleft()
        for dx, dy in STEPS:
            cell = (x + dx, y + dy)
            if cell in ground and cell != box and cell not in seen:
                seen.add(cell)
                queue.append(cell)
    return seen


def pushes(ground, box, starts):
    """Every cell the one boulder on `box` can be pushed to by a player who comes in at `starts`; `ground` holds no other boulder."""
    got, done, todo = {box}, set(), [(box, s) for s in starts if s in ground and s != box]
    while todo:
        box_at, player = todo.pop()
        region = _walk(ground, player, box_at)
        key = (box_at, min(region))
        if key in done:
            continue
        done.add(key)
        for dx, dy in STEPS:
            behind, ahead = (box_at[0] - dx, box_at[1] - dy), (box_at[0] + dx, box_at[1] + dy)
            if behind in region and ahead in ground:
                got.add(ahead)
                todo.append((ahead, box_at))
    return got


def trail(ground, box, goal, start):
    """(cells the player walks and stands on, cells the boulder lies on) of the push solution from `start` with the fewest pushes, then
    steps, that leaves the boulder on `goal`; None where there is none. `ground` holds no other boulder."""
    if start not in ground or start == box:
        return None
    came, todo = {(box, start): None}, [(0, 0, box, start)]
    best = {(box, start): (0, 0)}
    while todo:
        shoves, steps, at, me = heapq.heappop(todo)
        if at == goal:
            walked, lain, state = set(), set(), (at, me)
            while state:
                lain.add(state[0])
                walked.add(state[1])
                state = came[state]
            return walked, lain
        for dx, dy in STEPS:
            to = (me[0] + dx, me[1] + dy)
            if to not in ground:
                continue
            ahead = (at[0] + dx, at[1] + dy) if to == at else at
            if to == at and ahead not in ground:
                continue
            cost = (shoves + (to == at), steps + 1)
            if cost < best.get((ahead, to), (10 ** 9, 0)):
                best[(ahead, to)] = cost
                came[(ahead, to)] = (at, me)
                heapq.heappush(todo, (*cost, ahead, to))
    return None


def solve(ground, boulders, goals, starts, opens=None):
    """The goals some boulder is pushed to, one after the other until none more: a boulder that has done one stays on it, and a switch
    opens its cells (`opens`: goal -> cells). `boulders`: cells; `goals`: {name: cell}. -> {name: boulder's cell}."""
    done, ground, free = {}, set(ground), list(boulders)
    again = True
    while again:
        again = False
        for name, goal in sorted(goals.items()):
            if name in done:
                continue
            for box in free:
                if goal in pushes(ground - set(free) - set(done.get(n) and goals[n] for n in done) | {box}, box, starts):
                    done[name] = box
                    free.remove(box)
                    ground |= set((opens or {}).get(name, ()))
                    again = True
                    break
    return done


MOST = 4  # the most shut cells opened for one push way


def opening(ground, shut, box, goal, starts):
    """The fewest cells of `shut` that are walked so that the boulder on `box` is pushed to `goal` by a player who comes in at `starts`: [] where
    none need be, None where MOST do not do it. Both the boulder's way and the pusher's cells count."""
    todo = deque((0, box, s, frozenset()) for s in starts if s in ground and s != box)
    best = {}
    while todo:
        cost, at, me, used = todo.popleft()
        if at == goal:
            return sorted(used)
        if best.get((at, me), MOST + 1) < cost:
            continue
        for dx, dy in STEPS:
            to = (me[0] + dx, me[1] + dy)
            if to == at:
                ahead, new = (at[0] + dx, at[1] + dy), [to]
                if ahead not in ground and ahead not in shut:
                    continue
                new, box_to = [c for c in (ahead,) if c in shut and c not in used], ahead
            else:
                if to not in ground and to not in shut:
                    continue
                new, box_to = [c for c in (to,) if c in shut and c not in used], at
            now, price = used | set(new), cost + len(new)
            if price <= MOST and price < best.get((box_to, to), MOST + 1):
                best[(box_to, to)] = price
                (todo.append if new else todo.appendleft)((price, box_to, to, now))
    return None


def place_goals(ground, boulders, goals, want, near, starts, opens=None, shut=(), opened=None, blank=(), joins=None):
    """Holes and switches with no cell on the plan, or one no boulder reaches, are set on the nearest floor cell FireRed's place for
    them points at from which the puzzle still works. `goals`: {name: cell or None}; `want`: the names FireRed's boulders reach;
    `near`: {name: where FireRed's cell lies on the plan}. -> ({name: cell}, names with no solution)."""
    cells = {n: c for n, c in goals.items() if c is not None and n in want}
    left = [n for n in sorted(want) if n not in solve(ground, boulders, cells, starts, opens)]
    for name in left:
        cells.pop(name, None)
    bad = []
    for name in left:
        x, y = near[name]
        goal = goals[name] if goals[name] is not None else (x, y)
        # one a boulder reaches as the floor stands opens nothing: an opening another boulder would need is no wall to take down
        if goal in ground and set(solve(ground, boulders, dict(cells, **{name: goal}), starts, opens)) >= set(cells) | {name}:
            cells[name] = goal
            continue
        free = [b for b in boulders if b != goal]
        ways_ = []
        for openable in (set(shut), set(shut) | set(blank)):  # Let's Go's walls first; its blank beside the floor where they do not do it
            ways_ = [w for w in (opening(ground - set(boulders) | {b}, openable - set(boulders), b, goal, starts) for b in free) if w] if openable else []
            ways_ = [w for w in ways_ if not (joins and joins(set(w) | set(opened or ())))]
            if ways_:
                break
        if ways_ and goal in ground | set(shut) | set(blank):  # Let's Go's walls stand in the push way: they are walked ground here
            more = min(ways_, key=len)
            ground |= set(more) | {goal}
            opened.extend(c for c in more if c not in opened)
            cells[name] = goal
            continue
        taken = set(cells.values()) | set(boulders) | set(starts)
        candidates = sorted((c for c in ground if c not in taken and abs(c[0] - x) + abs(c[1] - y) <= NEAR),
                            key=lambda c: (abs(c[0] - x) + abs(c[1] - y), c[1], c[0]))
        for cell in candidates:
            if set(solve(ground, boulders, dict(cells, **{name: cell}), starts, opens)) >= set(cells) | {name}:
                cells[name] = cell
                break
        else:
            bad.append(name)
    return cells, bad


def onto_plates(ground, boulders, cells, plates, starts, opens=None):
    """A switch with a plate of Let's Go's model within a cell of it goes onto the plate, where a boulder can be pushed onto it there and
    the other switches still are reached: the plate is the switch. -> {name: cell}."""
    cells = dict(cells)
    for name in sorted(n for n in cells if not n.startswith("hole")):
        x, y = cells[name]
        for plate in sorted((p for p in plates if max(abs(p[0] - x), abs(p[1] - y)) == 1), key=lambda p: (abs(p[0] - x) + abs(p[1] - y), p[1], p[0])):
            if plate in ground and plate not in cells.values() and plate not in boulders and set(solve(ground, boulders, dict(cells, **{name: plate}), starts, opens)) >= set(cells):
                cells[name] = plate
                break
    return cells


def ways(ground, box, starts):
    """The directions the boulder on `box` can be pushed in by a player who comes in at `starts`."""
    region = set()
    for start in starts:
        if start in ground and start != box and start not in region:
            region |= _walk(ground, start, box)
    return {(dx, dy) for dx, dy in STEPS if (box[0] - dx, box[1] - dy) in region and (box[0] + dx, box[1] + dy) in ground}


def unstick(ground, stones, theirs, starts, taken=()):
    """A boulder no push moves here though FireRed lets one push it (`theirs`: the ways, one set each) stands on the nearest cell where all
    FireRed's ways work, else any of them: -> {index: cell}."""
    moved, now = {}, list(stones)
    for i, box in enumerate(stones):
        others = set(now) - {box}
        floor = ground - others
        if not theirs[i] or ways(floor, box, starts):
            continue
        free = sorted(floor - set(taken) - set(starts), key=lambda c: (abs(c[0] - box[0]) + abs(c[1] - box[1]), c[1], c[0]))
        cell = next((c for c in free if theirs[i] <= ways(floor, c, starts)), None) or next((c for c in free if theirs[i] & ways(floor, c, starts)), None)
        if cell:
            moved[i] = now[i] = cell
    return moved


def lay(place, ground, cells, named, field, shut=(), opened=None, blank=(), joins=None, plates=()):
    """The place's puzzle on the plan: `ground` the zone's walked cells, `cells` FireRed's events on the zone, `named` [[x, y, zone x, z]].
    -> (FireRed's goals' names, {name: the plan's cell}, names with no solution, the acts that make each a switch or a hole). The boulders'
    and FireRed's own numbers come from the place."""
    stones = [n for n in place.get("npcs", []) if n.get("graphics", "").endswith("PUSHABLE_BOULDER")]
    if not stones:
        return {}, {}, [], []
    width, height = len(place["tiles"][0]), len(place["tiles"])
    fr_ground = zone_form.fr_grid(place)[0] - {(i % width, i // width) for i, t in enumerate(place.get("terrains", [])) if t & 2}
    stand = [n for n in place.get("npcs", []) if not n["graphics"].endswith(("PUSHABLE_BOULDER", "_ITEM_BALL")) and n.get("flag", "0") == "0"]  # there from the start: no floor
    fr_ground -= {tuple(n["at"]) for n in stand}
    theirs_stand = {tuple(cells[i]) for i in ("npc:%d" % n["local_id"] for n in stand) if i in cells}
    ground, shut = ground - theirs_stand, set(shut) - theirs_stand
    opened = [] if opened is None else opened
    goals, opens = {}, {}
    for c in place.get("coords", []):
        if "Switch" in (c.get("script") or "") and field and c["script"] in field["labels"]:
            at, name = tuple(c["at"]), "trigger:%d,%d" % tuple(c["at"])
            goals[name], tiles = at, {}
            walks._explore(field, field["labels"][c["script"]], at, None, {n["local_id"]: tuple(n["at"]) for n in place.get("npcs", [])},
                           (width, height), {}, set(), set(), tiles=tiles)
            opens[name] = [t for t, bits in tiles.items() if 0 in bits]
    for i, b in enumerate(place["behaviors"]):
        if b == HOLE:
            goals["hole:%d,%d" % (i % width, i // width)] = (i % width, i // width)
    if not goals:
        return {}, {}, [], []

    def around(found):
        return found + [(x + dx, y + dy) for x, y in found for dx, dy in STEPS]

    starts = around([tuple(w["at"]) for w in place.get("warps", [])])
    theirs = solve(fr_ground, [tuple(n["at"]) for n in stones], goals, starts, opens)
    back = {(x[0], x[1]): (x[2], x[3]) for x in named}
    known = [(e["at"], tuple(cells[e["id"]])) for e in anchors.events(place) if e["id"] in cells]

    def near(at):
        if at in back:
            return back[at]
        a, c = min(known, key=lambda k: abs(k[0][0] - at[0]) + abs(k[0][1] - at[1]))
        return (c[0] + at[0] - a[0], c[1] + at[1] - a[1])

    ids = [("npc:%d" % n["local_id"], tuple(n["at"])) for n in stones if "npc:%d" % n["local_id"] in cells]
    my_starts = around([tuple(cells[i]) for i in ("warp:%d,%d" % tuple(w["at"]) for w in place.get("warps", [])) if i in cells])
    fr_ways = [ways(fr_ground - {a for _, a in ids} | {at}, at, starts) for _, at in ids]
    for i, cell in unstick(ground, [tuple(cells[n]) for n, _ in ids], fr_ways, my_starts, {tuple(c) for n, c in cells.items() if not n.startswith("trigger")}).items():
        cells[ids[i][0]] = cell
    mine = [tuple(cells[n]) for n, _ in ids]
    got, bad = place_goals(ground, mine, {n: tuple(cells[n]) if n in cells else None for n in goals}, set(theirs),
                           {n: near(at) for n, at in goals.items()}, my_starts, {n: [back[c] for c in found if c in back] for n, found in opens.items()}, shut, opened, set(blank) - theirs_stand, joins)
    got = onto_plates(ground, mine, got, set(plates), my_starts, {n: [back[c] for c in found if c in back] for n, found in opens.items()})
    # a hole FireRed fills with a boulder that names a flag is reached by one here too: one with no flag drops nothing (D-1727 step 8)
    flagged = {tuple(n["at"]) for n in stones if n.get("flag", "0") != "0"}
    theirs_ids = {tuple(n["at"]): "npc:%d" % n["local_id"] for n in stones}
    named_ones = [tuple(cells[theirs_ids[a]]) for a in flagged if theirs_ids[a] in cells]
    for n, c in sorted(got.items()):
        if n.startswith("hole") and theirs.get(n) in flagged and not any(
                tuple(c) in pushes(ground - set(mine) | {box}, box, my_starts) for box in named_ones):
            bad = bad + [n]
    made = [{"cell": list(c), "behavior": HOLE if n.startswith("hole") else BUTTON} for n, c in sorted(got.items())]
    return goals, got, bad, made
