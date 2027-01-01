"""Everyone and every item ball shows from play's camera at his own cell. FireRed looks straight down, so nobody is ever behind anything; this
camera looks from the south. Judged ONCE, last of all (the pieces stand by then): one who is not seen at least to his middle takes the nearest
free cell of his own spot where he is; one who cannot is left where he is and named. Writes only the layers."""
import json
import os
import sys
from collections import deque

import numpy as np

_WORLD = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "world")
if _WORLD not in sys.path:
    sys.path.append(_WORLD)      # appended: the layers' own modules come first

import anchors      # noqa: E402
import close        # noqa: E402
import walks        # noqa: E402
import hidden_feet  # noqa: E402
import unseen       # noqa: E402
import par          # noqa: E402  (tools/letsgo: the maker's own workers)
from world import room_views  # noqa: E402

SEEN, PART, CAP, GONE = "seen", "part", "cap", "gone"
JUDGE_MEMORY = 600 << 20        # what one worker may hold: the largest places' faces
BALL_TOP = 0.3                  # cells: the top of an item ball over its floor
LOW_THINGS = ("BOULDER", "CUT_TREE", "ROCK", "FOSSIL", "PAPER", "AMBER", "DEX", "MAP", "CLIPBOARD", "SS_ANNE")  # nobody to be seen
COUNTER_REASON, NO_CELL, SIGHT_REASON, WALK_REASON = ("sits or is met across a counter", "no free cell of his spot shows him",
                                                      "a trainer's sight would leave FireRed's way", "a script walks him from his cell")
TABLE_REASON = "stands on FireRed's furniture, or a walk of FireRed's ends beside him"


STEP = {"up": (0, -1), "down": (0, 1), "left": (-1, 0), "right": (1, 0)}


def grade(room, cell, view, ball=False):
    """How much of one standing on `cell` shows: `room` a hidden_feet.Room, `view` (pitch radians, boom)."""
    pitch, boom = view[0], view[1]
    free = lambda up: not room.covered(cell, pitch, boom, up)
    if ball:
        return SEEN if free(BALL_TOP) else GONE
    if free(hidden_feet.MIDDLE_LINE):
        return SEEN if free(hidden_feet.LOW) and free(hidden_feet.TOP) else PART
    return CAP if free(hidden_feet.TOP) else GONE


def shows(room, cell, view, ball=False):
    return grade(room, cell, view, ball) in (SEEN, PART)


def viewer(zone, place, room, views):
    """cell -> (pitch, boom): the zone's own camera box where one holds it, else the place's row."""
    walked = [(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."]
    if zone["kind"] in ("room", "gate"):
        row = hidden_feet.view_of(views, place)
        row = (hidden_feet.pitch_of(room, walked, row, views), row[1])
    else:
        pitch, boom = views["cave" if zone["kind"] == "cave" and not zone.get("sky") else "open"]
        row = (np.radians(pitch), boom)
    return lambda c: hidden_feet.boxed(zone.get("cameras", []), c[0] + .5, c[1] + .5) or row


def _sight(cell, way, far, over):
    out = 0
    while out < far and (cell[0] + way[0] * (out + 1), cell[1] + way[1] * (out + 1)) in over:
        out += 1
    return out


def parts(floor, cell, goals):
    """Whether somebody standing on `cell` of `floor` parts two of `goals` (each a set of cells: a way out, the ground beside a thing) that
    are walked between without him: a way, a door's approach or somebody's only side is then shut. A dead end with nothing in it is none."""
    def marked(open_):
        label = {}
        for start in open_:
            if start not in label:
                label[start], queue = start, deque([start])
                while queue:
                    c = queue.popleft()
                    for dx, dy in anchors.STEPS:
                        to = (c[0] + dx, c[1] + dy)
                        if to in open_ and to not in label:
                            label[to] = start
                            queue.append(to)
        return [{label[c] for c in goal if c in label} for goal in goals]

    before, after = marked(floor), marked(floor - {cell})
    return any(before[a] & before[b] and not after[a] & after[b] for a in range(len(goals)) for b in range(a + 1, len(goals)))


def resolved(layer, place, at):
    """The cell the game reads for FireRed's cell `at` that has none of its own: the nearest known pair's offset (FORM.md; people first, then
    the named events by their id, then `named`)."""
    known = [(tuple(n["at"]), layer["cells"]["npc:%d" % n["local_id"]]) for n in place.get("npcs", []) if "npc:%d" % n["local_id"] in layer["cells"]]
    for ident in sorted(layer["cells"]):
        name = ident.split(":")[-1].split(",")
        if len(name) == 2:
            known.append(((int(name[0]), int(name[1])), layer["cells"][ident]))
    known += [((n[0], n[1]), (n[2], n[3])) for n in layer.get("named", [])]
    if not known:
        return None
    a, b = min(known, key=lambda k: abs(k[0][0] - at[0]) + abs(k[0][1] - at[1]))
    return (b[0] + at[0] - a[0], b[1] + at[1] - a[1])


def pinned(layer, place, field):
    """{FireRed cell: the cell it reads now} of everything that has no cell of its own: signs, hidden items, triggers and the cells scripts name."""
    cells = {tuple(e["at"]) for k in ("signs", "hidden_items", "coords") for e in place.get(k, [])
             if not any("%s:%d,%d" % (kind, *e["at"]) in layer["cells"] for kind in ("sign", "hidden", "trigger"))}
    if field and "bytes" in field:
        found_ = walks.read(place, field)
        cells |= {tuple(c) for c in found_.named} | {tuple(c) for c in found_.seats}
    return {c: resolved(layer, place, c) for c in cells}


def keep(layer, place, was):
    """Writes into `named` each cell of `was` (`pinned`, read before people moved) that now reads elsewhere: a person carries nothing with him."""
    for _ in range(4):
        moved = [c for c, to in sorted(was.items()) if to is not None and resolved(layer, place, c) != to]
        if not moved:
            return
        for c in moved:
            layer["named"] = [n for n in layer.get("named", []) if (n[0], n[1]) != c] + [[c[0], c[1], *was[c]]]


def _walks_on(layer, actor, was, to, floor):
    """The walks of `actor` from `was` start at `to`. One that brings him up to the player by FireRed's own steps still ends beside the
    player (`beside`: the side he comes from), however far off he now starts. -> whether every one can be walked."""
    mine = [w for w in layer.get("walks", []) if w.get("actor") == actor and w.get("kind") != "still"
            and any(tuple(e["from"]) == was for e in w.get("ends", []))]
    if not mine:
        return True
    come = [w for w in mine if w["kind"] == "short" and "Approach" in w.get("label", "") and w.get("steps")]
    if len(come) < len(mine):
        return close._rewalk(layer, actor, was, to, floor)
    new = []
    for walk in come:
        at = to
        for step in walk["steps"]:
            at = (at[0] + STEP[step][0], at[1] + STEP[step][1])
            if at not in floor:
                return False
        new.append((walk, at))
    for walk, at in new:
        walk["beside"] = [-STEP[walk["steps"][-1]][0], -STEP[walk["steps"][-1]][1]]
        for end in walk["ends"]:
            if tuple(end["from"]) == was:
                end.update({"from": list(to), "to": list(at)})
    return True


def met_in(zone, cell):
    """The layout a person on `cell` is met in: the other one of the floor where the plain one walls him and it does not (a script moves him
    elsewhere while the wall stands), else None."""
    x, y = cell
    if not (0 <= y < len(zone["cells"]) and 0 <= x < len(zone["cells"][y])) or zone["cells"][y][x] in ".~":
        return None
    return next((name for name, form in zone.get("forms", {}).items() if form["cells"][y][x] == "."), None)


SHUTTING = ("CUT_TREE", "ROCK_SMASH_ROCK", "PUSHABLE_BOULDER", "SNORLAX")


def _shutting(npcs, cells):
    """The cells of what shuts a way until the player earns it: nobody is moved past one (Cerulean Cave 2F: balls behind a smashable rock)."""
    return {cells[k] for k, n in npcs.items() if k in cells and str(n.get("graphics", "")).endswith(SHUTTING)}


def _held(place, field, theirs):
    """The local ids who stay where the made place lays them whatever the camera sees: one on a cell FireRed shuts (a ball on a table, one
    behind furniture) and one a walk of FireRed's ends beside (Oak's lab: BLUE and the player walk up to the three balls)."""
    people = [n for n in place.get("npcs", []) if "at" in n]
    held = {n["local_id"] for n in people if theirs and tuple(n["at"]) not in theirs}
    if field and "bytes" in field:
        ends = [(w["actor"], tuple(e)) for w in walks.read(place, field).walks if w["kind"] != "still" for _, e in w["ends"]]
        held |= {n["local_id"] for n in people
                 if any(who != n["local_id"] and abs(e[0] - n["at"][0]) + abs(e[1] - n["at"][1]) == 1 for who, e in ends)}
    return held


def found(layer, place, zone, seen_at, field=None):
    """Moves in `layer` whoever `seen_at(cell, ball)` does not show to the nearest free cell of his spot that does.
    -> (the ids moved, [(id, reason)] of those left)."""
    cells = {k: tuple(v) for k, v in layer.get("cells", {}).items()}
    grid = zone["cells"]
    was_read = None
    walked = {(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    water = {(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c == "~"}
    doors = {tuple(c) for d in zone.get("doors", []) for c in d["cells"]}
    fronts = {(x - anchors.SIDE_STEPS[d["dir"]][0], y - anchors.SIDE_STEPS[d["dir"]][1])
              for d in zone.get("doors", []) if d.get("dir") in anchors.SIDE_STEPS for x, y in map(tuple, d["cells"])}
    blocked = {tuple(b["cell"]) for b in layer.get("blocked", [])}
    walked |= {tuple(c) for c in layer.get("open", [])} - blocked      # what the layers cut into Let's Go's ground
    trees = {tuple(c) for c in layer.get("trees", [])} | {tuple(b["cell"]) for b in layer.get("blocked", []) if b.get("what") == "tree"}
    stands = {tuple(c) for c in layer.get("stands", [])}
    gates = {tuple(c) for g in layer.get("gates", []) for c in g.get("cells", [])}
    lines = {tuple(c) for t in layer.get("triggers", []) if isinstance(t, dict) for c in t.get("cells", [])}
    lines |= {c for k, c in cells.items() if k.startswith("trigger:")}
    warps = {k: c for k, c in cells.items() if k.startswith("warp:")}
    open_ = (walked - blocked) | set(warps.values())
    width_, height_ = len(grid[0]), len(grid)
    edges = [{c for c in walked if c[0] == 0}, {c for c in walked if c[0] == width_ - 1},
             {c for c in walked if c[1] == 0}, {c for c in walked if c[1] == height_ - 1}]
    scene = set()
    if field and place.get("coords"):
        scene = {i for who in walks.addressed(place, field).values() for i in who}
    npcs = {"npc:%d" % n["local_id"]: n for n in place.get("npcs", [])}
    width = len(place["tiles"][0]) if place.get("tiles") else 0
    theirs = ({(x, y) for y, row in enumerate(place["tiles"]) for x in range(width) if not (place["cells"][y * width + x] >> 10) & 3}
              if place.get("cells") else set())
    moved, left = [], []
    fits = anchors.sided(place, cells)      # a Center's people keep FireRed's side of the nurse wherever they are moved
    held = _held(place, field, theirs)
    hand = set(layer.get("hand", ())) | set(layer.get("sits", ()))      # a row's cell is the last word (D-1876), and who sits keeps his seat (BUG-5e1a7c80)
    for ident in sorted((k for k in cells if k.startswith("npc:") and k not in hand), key=lambda k: int(k[4:])):
        n = npcs.get(ident, {})
        graphics = str(n.get("graphics", ""))
        if graphics.endswith("_TRAINER_TOWER_DUDE") and n.get("flag") == "FLAG_TEMP_6":
            continue      # a floor's script hides him whenever a challenge is on it: he is never in the room as it is made
        if any(word in graphics for word in LOW_THINGS):
            continue
        ball = "ITEM_BALL" in graphics
        here = cells[ident]
        if not (0 <= here[1] < len(grid) and 0 <= here[0] < len(grid[0])) or seen_at(here, ball):
            continue
        at = tuple(n["at"]) if "at" in n else None
        if at and place.get("behaviors") and (graphics.endswith(("_CLERK", "_NURSE")) or any(
                0 <= at[0] + dx < width and 0 <= at[1] + dy < len(place["tiles"])
                and place["behaviors"][(at[1] + dy) * width + at[0] + dx] == anchors.COUNTER for dx, dy in anchors.STEPS)):
            left.append((ident, COUNTER_REASON))
            continue
        if n.get("local_id") in held:
            left.append((ident, TABLE_REASON))
            continue
        if n.get("local_id") in scene:
            left.append((ident, WALK_REASON))      # (Let's Go's own place may still take him: below)
            continue
        ground = water if here in water else walked
        stop = blocked | trees | stands | gates | lines | doors | set(warps.values()) | _shutting(npcs, cells)
        far = {here: 0}
        queue = deque([here])
        while queue:
            c = queue.popleft()
            for dx, dy in anchors.STEPS:
                to = (c[0] + dx, c[1] + dy)
                if far[c] < anchors.SIGHT_WAY and to not in far and to in ground and to not in stop:
                    far[to] = far[c] + 1
                    queue.append(to)
        others = {c for k, c in cells.items() if k != ident}
        others |= {tuple(c) for c in (layer.get("things") or []) if isinstance(c, (list, tuple)) and len(c) == 2}
        nobody = others | doors | fronts | gates | lines | blocked | trees | stands
        sight = int(n.get("trainer_sight") or 0)
        want = {}
        if sight:
            at_ = tuple(n["at"])
            for way in anchors.ways(n.get("movement")):
                reach = min(_sight(at_, way, sight, theirs), _sight(here, way, sight, ground - blocked - others))
                if reach:
                    want[way] = reach
        scripted = {tuple(e[k]) for w in layer.get("walks", []) if w.get("kind") != "still" and w.get("actor") != n.get("local_id")
                    for e in w.get("ends", []) for k in ("from", "to")}      # others' walks: his own are laid again with him
        goals = [g for g in edges if g] + [{w} for w in warps.values()]
        goals += [{(x + dx, y + dy) for dx, dy in anchors.STEPS} for x, y in others if (x, y) not in warps.values()]
        why = NO_CELL
        # one who stands beside another in FireRed and near them here stays near them (the boy who hugs his Pokemon)
        beside = lambda a, b: max(abs(a[0] - b[0]), abs(a[1] - b[1])) <= 1
        company = [cells[k] for k, m in npcs.items() if k != ident and k in cells and "at" in m and "at" in n and not ball
                   and not any(w in str(m.get("graphics", "")) for w in LOW_THINGS + ("ITEM_BALL",))
                   and abs(m["at"][0] - n["at"][0]) + abs(m["at"][1] - n["at"][1]) == 1 and beside(cells[k], here)]
        for c in sorted(far, key=lambda c: (not all(beside(c, o) for o in company), far[c], c[1] != here[1], c[1], c[0])):
            if c == here or c in nobody or c in scripted or not fits(ident, c) or (c[0], c[1] + 1) in trees | (others - set(warps.values())):
                continue
            if parts(open_ - (others - set(warps.values())), c, goals):      # a ball too: until it is picked up it stands in the way
                continue
            if not seen_at(c, ball):
                continue
            if any(_sight(c, way, reach, ground - blocked - others) < reach for way, reach in want.items()):
                why = SIGHT_REASON if why == NO_CELL else why
                continue
            own = n.get("local_id")
            walks_from = [w for w in layer.get("walks", []) if w.get("actor") == own and w.get("kind") != "still"
                          and any(tuple(e["from"]) == here for e in w.get("ends", []))]
            if walks_from and not close._rewalk(layer, own, here, c, ground - blocked):
                why = WALK_REASON
                continue
            if was_read is None:
                was_read = pinned(layer, place, field)
            cells[ident] = c
            layer["cells"][ident] = list(c)
            layer.get("spots", {}).pop(ident, None)
            moved.append(ident)
            break
        else:
            left.append((ident, why))
    # one in a room cut into Let's Go's walls with no cell there that shows: the cut goes one cell on, into free floor of Let's Go's beside it
    free = {tuple(c) for c in zone.get("shut", [])} - walked - blocked
    for ident, why in list(left):
        here = cells[ident]
        if why != NO_CELL or here in {(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c == "."}:
            continue      # he stands on Let's Go's own walked floor: nothing was cut for him
        pocket, queue = {here: 0}, deque([here])
        while queue:
            c = queue.popleft()
            for dx, dy in anchors.STEPS:
                to = (c[0] + dx, c[1] + dy)
                if pocket[c] < anchors.SIGHT_WAY and to not in pocket and to in walked \
                        and to not in gates | blocked | trees | stands | _shutting(npcs, cells):
                    pocket[to] = pocket[c] + 1
                    queue.append(to)
        taken = {v for k, v in cells.items() if k != ident} | doors | gates | lines
        near = {(x + dx, y + dy): pocket[(x, y)] + 1 for x, y in sorted(pocket, key=lambda p: -pocket[p]) for dx, dy in anchors.STEPS}
        own = layer["cells"]
        for c in sorted((c for c in near if c in free and c not in taken and fits(ident, c)), key=lambda c: (near[c], c[1] != here[1], c[1], c[0])):
            joined = [(c[0] + dx, c[1] + dy) for dx, dy in anchors.STEPS if (c[0] + dx, c[1] + dy) in walked]
            if any(n not in pocket for n in joined) or not seen_at(c, False):      # a cell that would lead round a gate or a wall is none
                continue
            if not _walks_on(layer, npcs.get(ident, {}).get("local_id"), here, c, (walked | {c}) - blocked):
                continue
            if was_read is None:
                was_read = pinned(layer, place, field)
            cells[ident] = c
            own[ident] = list(c)
            layer.get("spots", {}).pop(ident, None)
            layer.setdefault("open", []).append(list(c))
            walked.add(c)
            free.discard(c)
            moved.append(ident)
            left.remove((ident, why))
            break
    # the fifth branch (D-1856): hidden by Let's Go's own pieces with no cell of his spot to take, he takes Let's Go's own place for a person
    rows = [s for s in zone.get("spots", []) if s.get("kind") in ("person", "trainer") and "sits" not in s] if zone.get("source") else []
    for ident, why in list(left):
        n = npcs.get(ident, {})
        here = cells[ident]
        if why not in (NO_CELL, WALK_REASON) or any(w.get("actor") == n.get("local_id") and w.get("kind") != "still"
                                                    and any(tuple(e["from"]) == here for e in w.get("ends", [])) for w in layer.get("walks", [])):
            continue      # a script that walks him from his cell holds him there
        ground = walked | gates
        reached, queue = set(warps.values()) | doors, deque(sorted(set(warps.values()) | doors))
        while queue:
            c = queue.popleft()
            for dx, dy in anchors.STEPS:
                to = (c[0] + dx, c[1] + dy)
                if to not in reached and to in ground and to not in blocked:
                    reached.add(to)
                    queue.append(to)
        leader = str(n.get("script", "")).upper().endswith(anchors.LEADERS)
        for spot in sorted(rows, key=lambda r: (abs(r["cell"][0] - here[0]) + abs(r["cell"][1] - here[1]), r["cell"][1], r["cell"][0])):
            c = tuple(spot["cell"])
            if c == here or c not in walked or not seen_at(c, False) or not fits(ident, c):
                continue
            if not any((c[0] + dx, c[1] + dy) in reached for dx, dy in anchors.STEPS):
                continue
            holders = [k for k, v in cells.items() if k != ident and v == c]
            aside = None
            if holders:      # only a gym's leader takes a place somebody has, and only if that one has a cell beside it that shows
                taken = set(cells.values())
                aside = leader and len(holders) == 1 and next((to for to in sorted((c[0] + dx, c[1] + dy) for dx, dy in anchors.STEPS)
                                                               if to in walked and to not in taken | gates | lines | doors and seen_at(to, False)), None)
                if not aside:
                    continue
            if was_read is None:
                was_read = pinned(layer, place, field)
            if aside:
                cells[holders[0]] = aside
                layer["cells"][holders[0]] = list(aside)
                layer.get("spots", {}).pop(holders[0], None)
                moved.append(holders[0])
            cells[ident] = c
            layer["cells"][ident] = list(c)
            layer.setdefault("spots", {})[ident] = spot["id"]
            moved.append(ident)
            left.remove((ident, why))
            break
    if was_read:
        keep(layer, place, was_read)
    return moved, left


def shut_cut(layer, zone, seen_at):
    """A cell the layers cut open that the camera cannot see is shut again as FireRed has it, unless something needs it (Cinnabar Gym: cuts
    under Let's Go's black surround covered RED). Needed: what stands or is read there, a sign's cell below it, what a walk crosses, a
    person's only seen side, and any cell without which another falls off the floor. -> the cells shut."""
    cells = {k: tuple(v) for k, v in layer.get("cells", {}).items()}
    walked = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c in ".~"}
    cut = {tuple(c) for c in layer.get("open", [])}
    floor = (walked | cut) - {tuple(b["cell"]) for b in layer.get("blocked", [])}
    needed = set(cells.values()) | {(x, y + 1) for k, (x, y) in cells.items() if k.startswith(("sign:", "hidden:"))}
    needed |= {tuple(c) for t in layer.get("triggers", []) if isinstance(t, dict) for c in t.get("cells", [])}
    needed |= {tuple(c) for g in layer.get("gates", []) for c in g.get("cells", [])}
    for walk in layer.get("walks", []):
        for end in walk.get("ends", []):
            (x, y), to = end["from"], tuple(end["to"])
            for step in walk.get("steps", []):
                needed.add((x, y))
                dx, dy = STEP.get(step, (0, 0))
                x, y = x + dx, y + dy
            needed |= {(x, y), to, tuple(end["from"])}
            needed |= {(a, to[1]) for a in range(min(x, to[0]), max(x, to[0]) + 1)} | {(to[0], b) for b in range(min(y, to[1]), max(y, to[1]) + 1)}
    people = [c for k, c in cells.items() if k.startswith("npc:")]
    out = []
    for c in sorted(cut - walked - needed):
        if c not in floor or seen_at(c, False):
            continue
        rest = floor - {c}
        lone = any(abs(c[0] - p[0]) + abs(c[1] - p[1]) == 1 and not any(
            (p[0] + dx, p[1] + dy) in rest and seen_at((p[0] + dx, p[1] + dy), False) for dx, dy in anchors.STEPS) for p in people)
        beside = [(c[0] + dx, c[1] + dy) for dx, dy in anchors.STEPS if (c[0] + dx, c[1] + dy) in rest]
        if lone or (beside and set(beside) - set(anchors.distances(rest, beside[0]))):
            continue
        floor = rest
        out.append(c)
    if out:
        layer["open"] = [o for o in layer["open"] if tuple(o) not in out]
        layer.setdefault("blocked", []).extend({"cell": list(c), "what": "hidden"} for c in out)
    return out


def shut_under(layer, place, zone):
    """An item on a cell FireRed blocks lies on a shut cell of the made floor too, so nobody walks over its place once it is taken (the
    Indigo Center's journal, the Hideout's CALCIUM); unless the floor would part. -> the cells shut."""
    if not place.get("cells"):
        return []
    width = len(place["tiles"][0])
    walked = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."}
    floor = (walked | {tuple(c) for c in layer.get("open", [])}) - {tuple(b["cell"]) for b in layer.get("blocked", [])}
    out = []
    for n in place.get("npcs", []):
        ident, graphics = "npc:%d" % n["local_id"], str(n.get("graphics", ""))
        if ident not in layer.get("cells", {}) or "at" not in n or not ("ITEM_BALL" in graphics or "PAPER" in graphics or graphics == "0"):
            continue
        cell = tuple(layer["cells"][ident])
        if cell not in floor or not (place["cells"][n["at"][1] * width + n["at"][0]] >> 10) & 3:
            continue
        rest = floor - {cell}
        beside = [(cell[0] + dx, cell[1] + dy) for dx, dy in anchors.STEPS if (cell[0] + dx, cell[1] + dy) in rest]
        lies = [tuple(layer["cells"]["npc:%d" % m["local_id"]]) for m in place["npcs"] if "npc:%d" % m["local_id"] in layer["cells"]]
        # every item that has a side now and would have none: one shut by an earlier judging of this layer as much as one shut by this one
        around = lambda c: [(c[0] + dx, c[1] + dy) for dx, dy in anchors.STEPS]
        lies += [tuple(a["cell"]) for a in layer.get("acts", [])]      # and what is read with A (S.S. Anne B1F room 5's cup)
        walled = [c for c in lies if c not in rest and any(n in floor for n in around(c)) and not any(n in rest for n in around(c))]
        if beside and not walled and not set(beside) - set(anchors.distances(rest, beside[0])):
            floor = rest
            out.append(cell)
    if out:
        layer.setdefault("blocked", []).extend({"cell": list(c), "what": "under"} for c in out)
    return out


def pair_signs(layer, place, zone):
    """Two signs side by side in FireRed lie side by side on the made wall (Cinnabar's quiz machines lay two cells apart, their trainer at
    one end): one keeps its cell, the other goes beside it, on wall with floor to read it from. -> the signs moved."""
    walked = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
    walked -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
    cells, at = layer.get("cells", {}), {tuple(s["at"]) for s in place.get("signs", [])}
    moved = []
    for x, y in sorted(at):
        left, right = "sign:%d,%d" % (x, y), "sign:%d,%d" % (x + 1, y)
        if (x + 1, y) not in at or left not in cells or right not in cells or {left, right} & set(layer.get("hand", ())):
            continue
        a, b = tuple(cells[left]), tuple(cells[right])
        if a[1] == b[1] and b[0] - a[0] == 1 or a not in walked and (a[0], a[1] + 1) not in walked:
            continue
        used = {tuple(c) for k, c in cells.items() if k not in (left, right)}
        for ident, want, kept in ((right, (a[0] + 1, a[1]), a), (left, (b[0] - 1, b[1]), b)):
            if want not in walked and (want[0], want[1] + 1) in walked and (kept[0], kept[1] + 1) in walked and want not in used:
                cells[ident] = list(want)
                layer.get("spots", {}).pop(ident, None)
                moved.append(ident)
                break
    return moved


def at_their_machines(layer, place, zone, walked_ends, seen=lambda c, ball: True):
    """Who walks up to the reader of a sign (Cinnabar's quiz trainers) stands by the made sign as he stands by FireRed's, whatever the
    camera sees of him there: his walk is the script's. But never on a cell of our cut (`open`) that the place's own wall covers (`seen`):
    Cinnabar's Ramon stood behind the studio's wall; there he stands the nearest seen cell back toward the reader (BUG-5e1a7b80's family).
    `walked_ends`: [(local id, FireRed's end of one of his walks)]. -> ids moved."""
    cells, moved = layer.get("cells", {}), []
    walked = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
    walked -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
    people = {n["local_id"]: n for n in place.get("npcs", []) if "at" in n}
    for who, end in walked_ends:
        sign, n, ident = (end[0] - 1, end[1] - 1), people.get(who), "npc:%d" % who
        made = cells.get("sign:%d,%d" % sign)
        if n is None or made is None or ident not in cells or ident in moved or ident in layer.get("hand", ()):
            continue
        want = (made[0] + n["at"][0] - sign[0], made[1] + n["at"][1] - sign[1])
        here, taken = tuple(cells[ident]), {tuple(c) for k, c in cells.items() if k.startswith("npc:") and k != ident}
        covered = lambda c: c in {tuple(o) for o in layer.get("open", [])} and not seen(c, False)
        if covered(want) and want[1] == made[1] + 1:
            near = next(((x, want[1]) for x in range(want[0] - 1, made[0], -1) if (x, want[1]) in walked - taken and not covered((x, want[1]))), None)
            if near is None:
                continue
            for walk in layer.get("walks", []):      # he stands where his walk would end: beside the reader, no step to take
                if walk.get("actor") == who and any(tuple(e["from"]) in (here, near) for e in walk.get("ends", [])):
                    walk["steps"], walk["ends"] = [], [{"from": list(near), "to": list(near)}]
            cells[ident] = list(near)
            layer.get("spots", {}).pop(ident, None)
            moved.append(ident)
            continue
        if covered(want):
            continue
        way = [(x, made[1] + 1) for x in range(made[0], want[0] + 1)]      # from the reader to him
        if want == here or want in taken or want not in walked or not way or any(c not in walked for c in way):
            continue
        if _walks_on(layer, who, here, want, walked):
            cells[ident] = list(want)
            layer.get("spots", {}).pop(ident, None)
            moved.append(ident)
    return moved


def cover(world, zone_id, cache, form=None):
    """The drawn faces of a zone in its own cells: Let's Go's model and every placed piece but a gate's (a script opens it). A place made for
    this game has a model of its own only from the second dress (world/dressed says that ran): without it a models/<zone>.glb beside the
    pieces is one left by an older run, and is not read."""
    key = "%s@%s" % (zone_id, form) if form else zone_id      # another layout of the floor has a list of pieces of its own
    if key not in cache:
        parts = []
        path = os.path.join(world, "models", "%s.glb" % zone_id)
        with open(os.path.join(world, "zones", "%s.json" % zone_id), encoding="utf-8") as f:
            copied = json.load(f).get("source")
        if (copied or os.path.exists(os.path.join(world, "dressed"))) and os.path.isfile(path):
            parts += unseen.parts(path)
        path = os.path.join(world, "models", "%s.json" % key)
        if os.path.isfile(path):
            with open(path, encoding="utf-8") as f:
                rows = json.load(f)["pieces"]
            for row in rows:
                if "gate" not in row:
                    piece = os.path.join(world, row["model"])
                    if piece not in cache:      # one piece is placed many times over: its file is read once
                        cache[piece] = unseen.parts(piece)
                    parts += [(name, unseen.stood(t, row)) for name, t in cache[piece]]
        cache[key] = [t for name, t in parts if len(t) and not any(k in name.lower() for k in hidden_feet.UNDRAWN)]
    return cache[key]


def _people(layer):
    return sum(k.startswith(("npc:", "hidden:")) for k in layer.get("cells", {}))


def judge(world, data, write=True):
    """Over every written layer of the world (`write` off: only the report), the layers side by side in the maker's own workers: each writes
    its own file and reads only zones and models. -> [report line], by layer file."""
    folder, units, most = os.path.join(world, "layers"), [], []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            written = json.load(f)
        people = sum(map(_people, [written] + written.get("also", [])))
        if people:      # a place with nobody in it loads no model
            units.append((world, data, name, write))
            most.append(people)
    asked = dict(zip((u[2] for u in units), most))
    got = par.run_ordered(_judge_file, units, n=par.workers(len(units), memory_each=JUDGE_MEMORY), longest_first=lambda u: asked[u[2]])
    return [line for lines in got for line in lines]


_GAME = {}      # a worker's own: FireRed's maps and the camera's rows, read once


def _game(data):
    if data not in _GAME:
        with open(os.path.join(_WORLD, "dress.json"), encoding="utf-8") as f:
            views = json.load(f)["views"]
        with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
            maps = {m["id"]: m for m in json.load(f)["maps"]}
        with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
            _GAME[data] = views, maps, json.load(f)
    return _GAME[data]


def seer(world, layer, zone, views, cache):
    """(cell, ball) -> whether play's camera shows the one there in `layer`'s zone; True where nothing is drawn."""
    rooms, view = {}, []
    if str(layer.get("firered", "")).endswith("_center"):      # a Center has no raised box (BUG-5e1a7cc1): none shows anyone
        raised = room_views.raised_rows(zone.get("cameras", []))
        zone = dict(zone, cameras=[row for row in zone.get("cameras", []) if row not in raised])

    def room(form):      # the layout's drawn faces, loaded when the first cell is asked of it; None where nothing is drawn
        if form not in rooms:
            faces = list(cover(world, layer["zone"], cache, form))
            for join in zone.get("joins", []) if form is None else []:
                if os.path.isfile(os.path.join(world, "zones", "%s.json" % join["to"])):
                    offset = np.array([join["offset"][0], 0, join["offset"][1]], float)
                    faces += [t + offset for t in cover(world, join["to"], cache)]
            cells = zone if form is None else dict(zone, cells=zone["forms"][form]["cells"])
            rooms[form] = hidden_feet.Room(cells, np.concatenate(faces), views["target"]) if faces else (room(None) if form else None)
        return rooms[form]

    def seen(c, ball):      # in the layout he is met in
        if room(None) is None:
            return True
        met = room(met_in(zone, c))
        if not view:
            view.append(viewer(zone, layer["firered"], room(None), views))
        return shows(met, c, view[0](c), ball)

    return seen


def _judge_file(unit):
    """One layer file judged and, where someone moved, written again. -> [report line]."""
    world, data, name, write = unit
    views, maps, field = _game(data)
    folder, out, cache = os.path.join(world, "layers"), [], {}
    with open(os.path.join(folder, name), encoding="utf-8") as f:
        written = json.load(f)
    changed = False
    for layer in [written] + written.get("also", []):
        path = os.path.join(world, "zones", "%s.json" % layer["zone"])
        place = maps.get(layer.get("firered"))
        if not os.path.isfile(path) or place is None or not _people(layer):
            continue
        with open(path, encoding="utf-8") as f:
            zone = json.load(f)
        seen = seer(world, layer, zone, views, cache)

        moved, left = found(layer, place, zone, seen, field)
        shut = shut_cut(layer, zone, seen) if zone.get("source") and layer.get("open") and not layer.get("hand") else []
        under = shut_under(layer, place, zone) if zone.get("source") else []
        paired = pair_signs(layer, place, zone) if zone.get("source") else []
        if zone.get("source") and field and "bytes" in field and place.get("signs"):
            paired += at_their_machines(layer, place, zone, [(w["actor"], tuple(e)) for w in walks.read(place, field).walks if w["kind"] != "still" for _, e in w["ends"]], seen)
        changed = changed or bool(paired)
        changed = changed or bool(moved) or bool(shut) or bool(under)
        if under:
            out.append("%s: %d cells under an item are shut as FireRed has them (%s)" % (name[:-5], len(under), ", ".join("%d,%d" % c for c in under)))
        if shut:
            out.append("%s: %d cut cells the camera cannot see are shut again (%s)" % (name[:-5], len(shut), ", ".join("%d,%d" % c for c in shut)))
        if moved:
            out.append("%s: %d moved to where the camera shows them (%s)" % (name[:-5], len(moved), ", ".join("%s %d,%d" % (i, *layer["cells"][i]) for i in moved)))
        out += ["%s: %s stays hidden at %s: %s" % (layer["firered"], ident, list(layer["cells"][ident]), why) for ident, why in left]
    if changed and write:
        with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
            json.dump(written, f, separators=(",", ":"))
    return out
