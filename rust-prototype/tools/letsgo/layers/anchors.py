"""FireRed's events on a zone's spots (design 2.0.0, section 4, "Anchors"): every FireRed cell an event stands on gets a cell of the zone.
The rule, in turn: a hand row of the zone's rows file; a spot of the event's own kind, in the order met walking from the place's entrance (a door: the door to
the same place); what is left over stands as it stood by the nearest anchored event; what that does not place is left for a hand row."""
import centre
import itertools
import json
import math
import os
import re
from collections import deque
from dataclasses import dataclass, field

GRAPHICS = {"OBJ_EVENT_GFX_ITEM_BALL": "item", "OBJ_EVENT_GFX_CUT_TREE": "cut_tree", "OBJ_EVENT_GFX_PUSHABLE_BOULDER": "boulder"}
STEPS = ((0, -1), (-1, 0), (1, 0), (0, 1))
FAR = 1 << 30


@dataclass
class Anchored:
    cells: dict  # event id -> the zone's cell
    spot_of: dict  # event id -> the spot it stands on, where it stands on one
    unplaced: list  # event ids that need a hand row
    trees: list = field(default_factory=list)  # cells of more cut trees than FireRed has, where its one tree's way is wider (lines.py)


WARP_TILES = set(range(0x60, 0x70)) | {0x71}


def events(place):
    """The events of a FireRed place (a map of world.json): {id, kind, at, to (a warp's destination)}. A cell's second trigger is the same cell."""
    out, seen = [], set()

    def add(ident, kind, at, **more):
        if ident not in seen:
            seen.add(ident)
            out.append(dict(more, id=ident, kind=kind, at=(at[0], at[1])))

    for n in place.get("npcs", []):
        kind = GRAPHICS.get(n.get("graphics")) or ("person" if n.get("trainer_type", "TRAINER_TYPE_NONE") == "TRAINER_TYPE_NONE" else "trainer")
        add("npc:%d" % n["local_id"], kind, n["at"])
    for key, prefix, kind in (("signs", "sign", "sign"), ("hidden_items", "hidden", "item"), ("coords", "trigger", "trigger"), ("warps", "warp", "warp")):
        for e in place.get(key, []):
            if key == "warps" and str(e.get("map")).endswith("_center_2f"):  # the upper floors are left out of the game (the owner, 12-23)
                continue
            if key != "coords" or e.get("type", "trigger") == "trigger":
                more = {"on": (e.get("var"), e.get("var_value"))} if key == "coords" else {}  # what a trigger runs on
                add("%s:%d,%d" % (prefix, e["at"][0], e["at"][1]), kind, e["at"], to=e.get("map"), **more)
    # FireRed takes a player only from a warp tile (lib.rs warp_tile): a warp with no such tile at its door is only arrived at.
    if "behaviors" in place and "tiles" in place:
        width = len(place["tiles"][0])
        warps = [e for e in out if e["kind"] == "warp"]
        for door in _doors(warps):
            if not any(place["behaviors"][e["at"][1] * width + e["at"][0]] in WARP_TILES for e in door):
                for e in door:
                    e["arrival"] = True
    return out


def fires(place, warp):
    """Whether a step onto FireRed's warp takes anybody (lib.rs `fires`): a warp tile, a cell nobody walks on, or a door mat beside its warp
    tile. Any other is a landing: one only arrives there."""
    if "behaviors" not in place:
        return True
    width = len(place["tiles"][0])
    cell = lambda w: w["at"][1] * width + w["at"][0]
    tile = lambda w: place["behaviors"][cell(w)] in WARP_TILES
    return tile(warp) or bool(place["cells"][cell(warp)] & 0x400) or any(
        w.get("map") == warp.get("map") and abs(w["at"][0] - warp["at"][0]) + abs(w["at"][1] - warp["at"][1]) == 1 and tile(w)
        for w in place.get("warps", []))


class Ledges(dict):
    """A place's ledges {cell: way}, with `walls`: the (cell, way) steps a cell's one-way wall shuts (from either side), and
    `movers`: {cell: (way or None for a stop tile, "arrow" or "current"; None, "ice")}."""
    walls = frozenset()
    movers = {}


def _ride(walked, movers, walls, cell, way):
    """Where one who steps `way` onto the mover `cell` is put down. An arrow carries over plain floor to a stop tile or a wall, another arrow turns it;
    a current carries only along its own cells and lets go on the first one past them."""
    seen, kind = set(), movers[cell][1]
    while True:
        if kind == "ice":  # no way of its own: one slides on as one stepped, and off the ice is put down
            if movers.get(cell, (None, ""))[1] != "ice":
                return cell
        elif cell in movers:
            if movers[cell][0] is None:
                return cell
            way, kind = movers[cell]
        elif kind == "current":
            return cell
        ahead = (cell[0] + way[0], cell[1] + way[1])
        if ahead not in walked or (cell, way) in walls or (ahead, (-way[0], -way[1])) in walls or (cell, way) in seen:
            return cell
        seen.add((cell, way))
        cell = ahead


def distances(walked, start, ledges=None, most=None):
    """Steps walked from `start` (itself walked or not: a door's mat, an edge) to every walked cell it opens onto. A ledge is jumped its one way.
    `most`: no further than that many steps."""
    far = {start: 0}
    walls, movers = getattr(ledges, "walls", ()), getattr(ledges, "movers", None)
    queue = deque([start])
    while queue:
        x, y = queue.popleft()
        if most is not None and far[(x, y)] >= most:
            continue
        for dx, dy in STEPS:
            cell = (x + dx, y + dy)
            if walls and (((x, y), (dx, dy)) in walls or (cell, (-dx, -dy)) in walls):
                continue
            if ledges and ledges.get(cell) == (dx, dy):
                cell = (cell[0] + dx, cell[1] + dy)
            if movers and cell in movers and cell in walked:
                cell = _ride(walked, movers, walls, cell, (dx, dy))
            if cell in walked and cell not in far:
                far[cell] = far[(x, y)] + 1
                queue.append(cell)
    return far


def _met(far, cell):
    """When a thing on `cell` is met: a thing on a blocked cell (a sign, a person behind a counter) is met from the cell beside it."""
    if cell in far:
        return far[cell]
    return min((far[n] + 1 for n in ((cell[0] + dx, cell[1] + dy) for dx, dy in STEPS) if n in far), default=FAR)


def _doors(warps):
    """FireRed's warps as doors: cells touching (a corner too) that lead to one place are one (a wide mat)."""
    doors = []
    for w in warps:
        near = [d for d in doors if d[0]["to"] == w["to"] and any(max(abs(o["at"][0] - w["at"][0]), abs(o["at"][1] - w["at"][1])) == 1 for o in d)]
        joined = [w] + [o for d in near for o in d]
        doors = [d for d in doors if d not in near] + [joined]
    return doors


def _free(walked, taken, want):
    """The free walked cell nearest `want`."""
    return min(walked - taken, key=lambda c: (abs(c[0] - want[0]) + abs(c[1] - want[1]), c[1], c[0]), default=None)


def _by_place(doors, spots):
    """Which of several doors to one neighbour is which: the pairing under one move of the whole that leaves them nearest. {index of door: spot}"""
    ats = [d[0]["at"] for d in doors]
    best = None
    for a in ats:
        for s in spots:
            dx, dy = s["cell"][0] - a[0], s["cell"][1] - a[1]
            left, pairs, cost = list(spots), {}, 0
            for apart, i, n in sorted((abs(at[0] + dx - o["cell"][0]) + abs(at[1] + dy - o["cell"][1]), i, n) for i, at in enumerate(ats) for n, o in enumerate(spots)):
                if i not in pairs and spots[n] in left:
                    pairs[i] = spots[n]
                    left.remove(spots[n])
                    cost += apart
            if best is None or (cost, abs(dx) + abs(dy)) < best[0]:
                best = ((cost, abs(dx) + abs(dy)), pairs)
    return best[1] if best else {}


def sides(place_events, cells, fr_walked, fr_ledges, ground, ledges):
    """Which part of a zone a FireRed cell's thing belongs on: the cells walked to from the doors that reach it in FireRed. Returns at -> set, empty when
    no anchored door tells."""
    doors = [(distances(fr_walked, e["at"], fr_ledges), distances(ground, cells[e["id"]], ledges)) for e in place_events if e["kind"] == "warp" and e["id"] in cells]

    def side(at):
        return set().union(*[there for here, there in doors if _met(here, at) < FAR])

    return side


def door_of(place, zone, at, to, alias):
    """The zone's cell of the door that stands where FireRed's door at `at` to `to` did; None when there is none."""
    doors = [d for d in _doors([e for e in events(place) if e["kind"] == "warp"]) if d[0]["to"] == to]
    want = alias.get(to) or ()
    want = (want,) if isinstance(want, str) else want
    pairs = _by_place(doors, [s for s in zone["spots"] if s["kind"] == "warp" and s.get("to") in want]) if doors else {}
    return next((tuple(spot["cell"]) for i, spot in pairs.items() if any(tuple(e["at"]) == tuple(at) for e in doors[i])), None)


def sided(place, cells):
    """fits(event, cell) of a Center (BUG-5e1a7c9d): who stands left of the nurse in FireRed stands left of her, right of her right, and
    nobody on the counter's talking cells before her. Anywhere else, and with no nurse laid yet, every cell fits."""
    nurse = next((n for n in place.get("npcs", []) if n.get("graphics") == "OBJ_EVENT_GFX_NURSE"), None)
    ident = nurse and "npc:%d" % nurse["local_id"]
    if ident not in cells:
        return lambda event, cell: True
    x, y = cells[ident]
    before = {(x, y + 1), (x, y + 2)}
    east = {"npc:%d" % n["local_id"]: n["at"][0] - nurse["at"][0] for n in place.get("npcs", []) if n is not nurse and "at" in n}
    return lambda event, cell: event not in east or tuple(cell) not in before and (not east[event] or (cell[0] - x) * east[event] > 0)


def nearest_deal(want, floor, fits):
    """{who: cell} of `floor` for `want` = {who: cell wanted}, one cell each and only where `fits(who, cell)`: the wanted cell itself
    where it is free floor, and for the rest the deal whose LARGEST distance is smallest (then the smallest sum). {}: none."""
    deal = {}
    for who, cell in want.items():
        if cell in floor and cell not in deal.values() and fits(who, cell):
            deal[who] = cell
    rest = [w for w in want if w not in deal]
    far = lambda who, c: abs(c[0] - want[who][0]) + abs(c[1] - want[who][1])
    free = {w: sorted((c for c in floor - set(deal.values()) if fits(w, c)), key=lambda c: (far(w, c), c[1], c[0])) for w in rest}
    for most in sorted({far(w, c) for w in rest for c in free[w]}):
        best = [None, float("inf")]

        def deal_out(i, taken, total):
            if total >= best[1]:
                return
            if i == len(rest):
                best[:] = [list(taken), total]
                return
            who, tried = rest[i], 0
            for c in free[who]:
                if far(who, c) > most or tried == len(rest):      # (a nearer free cell than the others can hold is always among these)
                    break
                if c not in taken:
                    tried += 1
                    deal_out(i + 1, taken + [c], total + far(who, c))

        deal_out(0, [], 0)
        if best[0] is not None:
            return dict(deal, **dict(zip(rest, best[0])))
    return {} if rest else deal


def by_their_places(events_, nurse, cells, spot_of, spots, floor, fits):
    """A Center's people each stand where FireRed has him from the nurse (BUG-5e1a7c9d: VIRIDIAN's BOY stood in the lane to the
    counter, ROUTE 4's BALDING MAN in front of it): `nearest_deal` over `floor`, Let's Go's spots counting for nothing. One whose
    wanted cell holds a spot of his kind takes the spot with it. Moves `cells` and `spot_of`; those of `events_` given are dealt."""
    nurse_at, at = next(e["at"] for e in events_ if e["id"] == nurse), cells[nurse]
    stood = {e["id"]: e for e in events_ if e["id"] != nurse and e["kind"] in ("person", "trainer")}
    taken = {c for i, c in cells.items() if i not in stood}
    want = {i: (at[0] + e["at"][0] - nurse_at[0], at[1] + e["at"][1] - nurse_at[1]) for i, e in stood.items()}
    for ident, cell in nearest_deal(want, floor - taken, fits).items():
        cells[ident] = cell
        spot_of.pop(ident, None)
        spot = next((s for s in spots.values() if s["cell"] == cell and s["kind"] == stood[ident]["kind"]), None)
        if spot:
            spot_of[ident] = spot["id"]


def anchor(place, zone, fr_entrance, zone_entrance, fr_walked, rows=(), alias=None, fr_ledges=None):
    """`zone`: {"walked": set of cells, "spots": [{id, kind, cell, to}]}. `alias`: FireRed place -> its zone or zones. `rows`: {"event", "spot"} or {"event", "cell"}."""
    all_events = events(place)
    spots = {s["id"]: dict(s, cell=tuple(s["cell"])) for s in zone["spots"]}
    cells, spot_of, beside = {}, {}, []
    for row in (r for r in rows if "event" in r):  # a walk's row is walks.lay's
        ident = row["event"]
        if ident not in {e["id"] for e in all_events}:
            raise ValueError("%s: a row names %s, which this place does not have" % (place["id"], ident))
        if "by" in row:
            beside.append(row)
        elif "spot" in row:
            spot_of[ident] = row["spot"]
            cells[ident] = spots[row["spot"]]["cell"]
        else:
            cells[ident] = tuple(row["cell"])
    kept = centre.keeper(place, zone)      # a Center's nurse first: the others keep FireRed's side of her (sided)
    if kept and kept[0] not in cells:
        cells[kept[0]], spot_of[kept[0]] = tuple(kept[1]["cell"]), kept[1]["id"]
    fits = sided(place, cells) if kept else lambda event, cell: True
    used = set(spot_of.values())
    here = distances(fr_walked, tuple(fr_entrance), fr_ledges)
    there = distances(zone["walked"] | zone.get("water", set()), tuple(zone_entrance), zone.get("ledges"))

    def met(e):
        return (_met(here, e["at"]), e["at"][1], e["at"][0])

    held = {cells[i] for i in cells}  # one thing a cell: two of Let's Go's spots may share one
    ground = zone["walked"] | zone.get("water", set())
    used |= {s["id"] for s in spots.values() if not any((s["cell"][0] + dx, s["cell"][1] + dy) in ground for dx, dy in ((0, 0),) + STEPS)}  # off the floor
    free = sorted((s for s in spots.values() if s["id"] not in used), key=lambda s: (_met(there, s["cell"]), s["cell"][1], s["cell"][0]))
    open_events = sorted((e for e in all_events if e["id"] not in cells and e["id"] not in {r["event"] for r in beside}), key=met)
    doors = sorted(_doors([e for e in open_events if e["kind"] == "warp" and not e.get("arrival")]), key=lambda d: min(map(met, d)))
    placed = {}
    for to in dict.fromkeys(d[0]["to"] for d in doors):
        want = (alias or {}).get(to) or ()
        want = (want,) if isinstance(want, str) else want
        same = [i for i, d in enumerate(doors) if d[0]["to"] == to]
        there = [s for s in free if s["kind"] == "warp" and s["id"] not in used and s.get("to") in want]
        for n, spot in _by_place([doors[i] for i in same], there).items():
            placed[same[n]] = spot
    for i, door in enumerate(doors):
        spot = placed.get(i)
        if spot:
            used.add(spot["id"])
            for e in door:
                cells[e["id"]], spot_of[e["id"]] = spot["cell"], spot["id"]
    dist = lambda a, b: abs(a[0] - b[0]) + abs(a[1] - b[1])

    def another_door(e, cell):
        """A sign FireRed has beside a door is not read at another door's (Cinnabar's lab sign stood on the Gym's door), nor, out of doors,
        away from its own. Indoors Let's Go's own floor plate is taken wherever it lies."""
        if e["kind"] != "sign":
            return False
        made = [(d["at"], cells[d["id"]]) for d in all_events if d["kind"] == "warp" and d["id"] in cells]
        least = min((dist(at, e["at"]) for at, _ in made), default=99)
        own = [c for at, c in made if dist(at, e["at"]) == least]
        if least > 2 or min(dist(cell, c) for c in own) <= 3:
            return False
        return not place.get("indoor") or any(dist(cell, c) <= 2 and c not in own for _, c in made)

    for e in open_events:
        if e["kind"] != "warp":
            spot = next((s for s in free if s["kind"] == e["kind"] and s["id"] not in used and s["cell"] not in held and not another_door(e, s["cell"])
                         and fits(e["id"], s["cell"])), None)
            if spot:
                held.add(spot["cell"])
                used.add(spot["id"])
                cells[e["id"]], spot_of[e["id"]] = spot["cell"], spot["id"]
    if kept:
        hand = {row["event"] for row in rows if "event" in row}
        pc = centre.beside_desk(zone, kept[1])
        by_their_places([e for e in all_events if e["id"] not in hand or e["id"] == kept[0]], kept[0], cells, spot_of, spots,
                        zone["walked"] - set(pc or ()) - {cells[i] for i in hand if i in cells}, fits)
        held = set(cells.values())
    # Out of doors the pen one of FireRed's scenery Pokemon is to stand in is its own (penned_world): who took it stands by where
    # FireRed has him instead, and every other keeps the spot he took.
    if not place.get("indoor"):
        theirs = {"pm%04d_00" % number for number, _ in scenery_pokemon(place)}
        for ident in [i for i, s in spot_of.items() if spots[s].get("pokemon") in theirs]:
            del cells[ident], spot_of[ident]
    carried = any(kind == "arrow" for _, kind in getattr(zone.get("ledges"), "movers", {}).values())  # an arrow floor: no way runs along it
    if not carried:
        in_line(all_events, cells, spot_of, spots, held)
    # A hidden item is no landmark: its spots are taken in the order met, whatever place each stood for, so one far off carries all beside it
    # (Route 12's last Cut tree went 40 cells up the route, and from there onto the pier).
    landmarks = [e for e in all_events if e["id"] in cells and not e["id"].startswith("hidden:")] or [e for e in all_events if e["id"] in cells]
    taken = set(cells.values())
    unplaced = []
    side = sides(all_events, cells, fr_walked, fr_ledges, ground, zone.get("ledges"))
    for e in open_events:
        if e["id"] in cells:
            continue
        cell = None
        if cell is None and (e["kind"] != "warp" or e.get("arrival")) and landmarks:  # a door is a real door of the zone, or a hand row
            by = min(landmarks, key=lambda o: abs(o["at"][0] - e["at"][0]) + abs(o["at"][1] - e["at"][1]))
            want = (cells[by["id"]][0] + e["at"][0] - by["at"][0], cells[by["id"]][1] + e["at"][1] - by["at"][1])
            cell = _free(zone["walked"] & side(e["at"]), taken, want) or _free(zone["walked"], taken, want)
        if cell is None:
            unplaced.append(e["id"])
        else:
            cells[e["id"]] = cell
            taken.add(cell)
    for row in beside:
        if row["by"] in cells:
            cells[row["event"]] = (cells[row["by"]][0] + row["offset"][0], cells[row["by"]][1] + row["offset"][1])
        else:
            unplaced.append(row["event"])
    hand = {row["event"] for row in rows if "event" in row}
    start = tuple(zone_entrance)
    if not any((start[0] + dx, start[1] + dy) in ground for dx, dy in ((0, 0),) + STEPS):      # a stair's cell off the floor: where it puts one down
        start = _free(ground, set(), start) or start
    if not carried:
        along([e for e in all_events if e["id"] not in hand], cells, spot_of, here, distances(ground, start, zone.get("ledges")))
    return Anchored(cells, spot_of, unplaced)


RUN, ABREAST = 6, 4  # FireRed's trainers this far apart along a way and this far across it at most stand along one way


def runs(trainers):
    """FireRed's trainers ({id, at}) along one way: chains of three or more, each near the next."""
    left, out = list(trainers), []
    while left:
        run = [left.pop(0)]
        for a in run:
            for b in [b for b in left if max(abs(a["at"][0] - b["at"][0]), abs(a["at"][1] - b["at"][1])) <= RUN
                      and min(abs(a["at"][0] - b["at"][0]), abs(a["at"][1] - b["at"][1])) <= ABREAST]:
                left.remove(b)
                run.append(b)
        if len(run) > 2:
            out.append(run)
    return out


def disordered(run, at):
    """The pairs of a run that stand the other way round than FireRed has them along its way. `at`: id -> the zone's cell."""
    axis = 1 if max(e["at"][1] for e in run) - min(e["at"][1] for e in run) >= max(e["at"][0] for e in run) - min(e["at"][0] for e in run) else 0
    return [(a["id"], b["id"]) for a, b in itertools.combinations(run, 2)
            if abs(a["at"][axis] - b["at"][axis]) > 1 and (a["at"][axis] - b["at"][axis]) * (at[a["id"]][axis] - at[b["id"]][axis]) < 0]


def in_line(events_, cells, spot_of, spots, held):
    """Trainers along one way take Let's Go's trainer spots in FireRed's order along it (Nugget Bridge's five and the one in the grass): the
    order met from the entrance can run a way backwards. A run that stands out of order gets the pairing under one move of the whole that
    leaves FireRed's cells nearest their spots, where that is in order all the way (a gym's scattered people stay). Moves `cells` and `spot_of`."""
    stood = [e for e in events_ if e["kind"] == "trainer" and spots.get(spot_of.get(e["id"]), {}).get("kind") == "trainer"]
    for run in runs(stood):
        wrong = disordered(run, cells)
        if not wrong:
            continue
        theirs = {spot_of[e["id"]] for e in run}
        taken = set(spot_of.values()) - theirs
        offered = [s for s in spots.values() if s["kind"] == "trainer" and s["id"] not in taken and (s["id"] in theirs or s["cell"] not in held)]
        pairs = _by_place([[e] for e in run], offered)
        new = {e["id"]: pairs[i]["cell"] for i, e in enumerate(run) if i in pairs}
        if len(new) == len(run) and not disordered(run, new):
            held.difference_update(cells[e["id"]] for e in run)
            for i, e in enumerate(run):
                cells[e["id"]], spot_of[e["id"]] = pairs[i]["cell"], pairs[i]["id"]
                held.add(pairs[i]["cell"])


def along(events_, cells, spot_of, here, there):
    """Where FireRed's order shows on no straight line (a way that bends, a floor with fewer of Let's Go's spots than people: Pokemon Tower's
    seventh floor), it is counted as the player meets them: along the walked way from where he enters. The run's own cells are dealt again in that
    order (nobody stands on a new cell), each with its spot. `here`, `there`: the steps from the entrance to each walked cell, FireRed's and the
    zone's."""
    stood = [e for e in events_ if e["kind"] == "trainer" and e["id"] in cells]
    # those on Let's Go's spots whom in_line has in order: the walk's order does not undo it (Route 19, two more swimmers beside them)
    ordered = [r for r in runs([e for e in stood if e["id"] in spot_of]) if not disordered(r, cells)]
    for run in runs(stood):
        if not disordered(run, cells):
            continue
        theirs = {e["id"]: _met(here, e["at"]) for e in run}
        ours = {e["id"]: _met(there, cells[e["id"]]) for e in run}
        if FAR in theirs.values() or FAR in ours.values():
            continue
        order = sorted(run, key=lambda e: (theirs[e["id"]], e["at"][1], e["at"][0]))
        places = sorted(((ours[e["id"]], cells[e["id"]][1], cells[e["id"]][0], e["id"]) for e in run))
        dealt = [(cells[i], spot_of.get(i)) for *_, i in places]
        new = dict(cells, **{e["id"]: cell for e, (cell, _) in zip(order, dealt)})
        if any(disordered(r, new) for r in ordered):
            continue
        for e, (cell, spot) in zip(order, dealt):
            cells[e["id"]] = cell
            if spot:
                spot_of[e["id"]] = spot
            else:
                spot_of.pop(e["id"], None)


THINGS = ("TOWN_MAP", "ITEM_BALL", "POKEDEX")  # the graphics of what lies, not stands: on furniture where FireRed has it so
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "people-models.json"), encoding="utf-8") as _f:
    # what lies, not stands: FireRed's own object pictures the game draws as a thing of one model or flat picture (no way blocker, no ship)
    LYING = tuple(n for n, r in json.load(_f)["kinds"].items() if r["kind"] == "thing" and not {"kit", "with"} & set(r))
HOLDING = 4  # cells: how far a thing set on a part that holds nothing is taken to one that does


def _furniture(cells):
    """The zone's free-standing shut cells: a block of `#` that touches neither the grid's edge nor what is outside (a table, not a wall)."""
    shut = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == "#"}
    out, todo = set(), set(shut)
    while todo:
        piece, edge = [todo.pop()], False
        for x, z in piece:
            for dx, dz in STEPS:
                n = (x + dx, z + dz)
                edge |= not (0 <= n[1] < len(cells) and 0 <= n[0] < len(cells[n[1]])) or cells[n[1]][n[0]] == " "
                if n in todo:
                    todo.discard(n)
                    piece.append(n)
        if not edge:
            out |= set(piece)
    return out


def on_furniture(place, at, fr_walked, cells, kept=(), holders=()):
    """{event: cell}: the things FireRed has on furniture that were anchored to the floor, each on the zone's nearest free furniture cell
    that can be stood beside, a part that holds things (`holders`) first; one set on a shut cell of another part goes to a holding one
    near by. `at`: the anchored cells; `kept`: events a hand row placed."""
    floor = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == "."}
    free = [c for c in _furniture(cells) if any((c[0] + dx, c[1] + dz) in floor for dx, dz in STEPS)]
    tables = {c for c in holders if cells[c[1]][c[0]] == "#" and any((c[0] + dx, c[1] + dz) in floor for dx, dz in STEPS)}
    out = {}
    for n in place.get("npcs", []):
        ident, fr = "npc:%d" % n["local_id"], tuple(n["at"])
        here = at.get(ident)
        if ident in kept or here is None or fr in fr_walked or str(n.get("graphics", "")).split("GFX_")[-1] not in LYING:
            continue
        if here not in floor and (here in holders or not tables):
            continue
        taken = set(at.values()) | set(out.values())
        away = lambda c: abs(c[0] - here[0]) + abs(c[1] - here[1])
        pool = {c for c in tables if away(c) <= HOLDING} | (set(free) if here in floor else set())
        near = sorted((c for c in pool if c not in taken), key=lambda c: (c not in tables, away(c), c[1], c[0]))
        if near:
            out[ident] = near[0]
    return out


def under_body(floor, body, used):
    """The cells of a body of Let's Go's that one walked through and that are shut (D-1886): none that holds a person, sign, trigger, item or
    door (`used`), and after each the floor stays one piece with a cell beside every one of those."""
    around = lambda c: [(c[0] + dx, c[1] + dy) for dx, dy in STEPS]
    floor, out = set(floor), []
    for c in sorted(body, key=lambda c: (c[1], c[0])):
        if c not in floor or c in used:
            continue
        rest = floor - {c}
        beside = [n for n in around(c) if n in rest]
        if (beside and not set(beside) - set(distances(rest, beside[0]))
                and all(u in rest or any(n in rest for n in around(u)) for u in used if u in floor or any(n in floor for n in around(u)))):
            out.append(c)
            floor = rest
    return out


COUNTER = 0x80  # MB_COUNTER: the person behind it is talked to across it
SIDE_STEPS = {"south": (0, 1), "north": (0, -1), "east": (1, 0), "west": (-1, 0)}
COUNTERS = ("counter", "showcase", "acecase")  # words of Let's Go's part names that are one


def across_counters(place, cells, spots, walked, grid, furniture, fr_walked=None):
    """One FireRed puts behind a counter stands behind Let's Go's: on a cell with the counter before him and a walked cell past it, where
    the press reaches him. Its own person spot there first, then FireRed's way of facing, then nearest where he was anchored. Moves the
    anchor in `cells`. `grid`: the zone's rows; `furniture`: its named parts. -> {event: the side he faces}."""
    if "behaviors" not in place:
        return {}
    width, height = len(place["tiles"][0]), len(place["tiles"])
    counter = {tuple(c) for f in furniture if any(w in f["name"].lower() for w in COUNTERS) for c in f["cells"]}
    # (a seated man's place of Let's Go's is nobody's who stands: SILPH 1F's receptionist stood sunk in his bench, BUG-5e1a7c3d)
    seated = {tuple(s["cell"]) for s in spots if s["kind"] == "person" and str(s.get("pose", "")).startswith("chair")}
    own = {tuple(s["cell"]) for s in spots if s["kind"] == "person"} - seated
    stood = {tuple(c) for f in furniture if not any(w in f["name"].lower() for w in COUNTERS + ("floor",)) for c in f["cells"]} - own  # a shop's stand on it

    def at(c):
        return grid[c[1]][c[0]] if 0 <= c[1] < len(grid) and 0 <= c[0] < len(grid[c[1]]) else " "

    def serves(c, side):
        dx, dy = SIDE_STEPS[side]
        front = (c[0] + dx, c[1] + dy)
        return at(c) != " " and c not in seated and at(front) == "#" and (c[0] + 2 * dx, c[1] + 2 * dy) in walked and (front in counter or c in own)

    out = {}
    for n in place.get("npcs", []):
        ident, (x, y) = "npc:%d" % n["local_id"], n["at"]
        serving = str(n.get("graphics", "OBJ_EVENT_GFX_CLERK")).endswith(("_CLERK", "_NURSE"))
        if not serving and (fr_walked is None or (x, y) in fr_walked or str(n.get("graphics", "")).endswith(THINGS + OBSTACLES)):
            continue  # another is behind a counter only where FireRed lets nobody walk up to him
        ways = [s for s, (dx, dy) in SIDE_STEPS.items() if 0 <= x + dx < width and 0 <= y + dy < height and place["behaviors"][(y + dy) * width + x + dx] == COUNTER]
        here = cells.get(ident)
        if not ways or here is None:
            continue
        taken = {c for i, c in cells.items() if i != ident}
        found = [((c, s), (c not in own, c in stood, c in counter, s not in ways, abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0]))
                 for c in ((x2, y2) for y2 in range(len(grid)) for x2 in range(len(grid[y2]))) if c not in taken for s in SIDE_STEPS if serves(c, s)]
        walked_up_to = here in own and any((here[0] + dx, here[1] + dy) in walked for dx, dy in SIDE_STEPS.values())
        if found and not (walked_up_to and all(f[0][0] in stood for f in found)):  # his own seller's spot, rather than stood on a shop's stand
            best = next(((here, s) for s in ways + list(SIDE_STEPS) if here not in stood and serves(here, s)), None) or min(found, key=lambda f: f[1])[0]
            cells[ident], out[ident] = best
    return out


TALL = ("shelf", "rack", "locker", "cabinet")  # words of a part that stands higher than the player


def unhidden(place, cells, walked, furniture, movers):
    """One a script walks (a story person) stands where the player who talks to him from the south is seen: not on a cell whose south
    neighbour has a tall thing behind it, the camera looking north over it (BUG-794da801). Moves `cells`; -> the events moved."""
    tall = {tuple(c) for f in furniture if any(w in f["name"].lower().split("/")[-1] for w in TALL) for c in f["cells"]}
    hidden = lambda c: (c[0], c[1] + 1) in walked and (c[0], c[1] + 2) in tall
    out = []
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        here = cells.get(ident)
        if n["local_id"] not in movers or here is None or not hidden(here):
            continue
        taken = {tuple(c) for i, c in cells.items() if i != ident}
        near = [(here[0] + d, here[1]) for d in (-1, 1, -2, 2)]
        spot = next((c for c in near if c in walked and c not in taken and (c[0], c[1] + 1) in walked and not hidden(c)), None)
        if spot is not None:
            cells[ident] = spot
            out.append(ident)
    return out


def keepers_off(place, cells, spot_of, spots):
    """-> {event: [dx, dz]}: how far from his cell's middle a nurse or a clerk on Let's Go's own spot is drawn, where the spot is not in it
    (BUG-966780a2: a counter's middle lies on the line between two cells)."""
    at = {s["id"]: s for s in spots}
    out = {}
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        spot = at.get(spot_of.get(ident))
        if spot is None or "at" not in spot or not str(n.get("graphics", "")).endswith(("_CLERK", "_NURSE")) or tuple(cells.get(ident, ())) != tuple(spot["cell"]):
            continue
        off = [round(spot["at"][i * 2] - cells[ident][i] - 0.5, 2) for i in (0, 1)]
        if any(off) and max(map(abs, off)) <= 0.5:
            out[ident] = off
    return out


OBSTACLES = ("CUT_TREE", "PUSHABLE_BOULDER", "ROCK_SMASH_ROCK", "SS_ANNE")
def workable(place, cells, walked, entrance, held=(), keep=()):
    """A boulder stands where it is pushed every way FireRed's is (ground behind and ahead), a cut tree and a smash rock on ground (D-1579)
    with the two sides FireRed walks walked here too, in a narrow way of ours where one is near (BUG-5e1a7c96: a tree under a bank):
    the nearest free walked cell that serves and shuts nothing off. Moves `cells`; -> the events moved."""
    tiles = place.get("tiles") or []
    width, height = len(tiles[0]) if tiles else 0, len(tiles)
    solid = place.get("cells")
    things = {tuple(n["at"]) for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith(THINGS + OBSTACLES)}
    free_there = lambda x, y: 0 <= x < width and 0 <= y < height and bool(solid) and not (solid[y * width + x] >> 10) & 3
    out = []
    for n in place.get("npcs", []):
        ident, look = "npc:%d" % n["local_id"], str(n.get("graphics", ""))
        here = cells.get(ident)
        if here is None or ident in keep or not look.endswith(("CUT_TREE", "PUSHABLE_BOULDER", "ROCK_SMASH_ROCK")):
            continue
        x, y = n["at"]
        ways = [(dx, dy) for dx, dy in ((0, 1), (0, -1), (1, 0), (-1, 0))
                if free_there(x - dx, y - dy) and free_there(x + dx, y + dy) and (x + dx, y + dy) not in things]
        through = lambda c, a: (c[0] - a[0], c[1] - a[1]) in walked and (c[0] + a[0], c[1] + a[1]) in walked
        boulder = look.endswith("BOULDER")
        # indoors a tree stays by the walls FireRed set it in: what is narrow of ours there is a strip behind a wall, and one moved
        # into it kept that strip open and shut CELADON's Gym at ERIKA
        room = not boulder and place.get("map_type") == "MAP_TYPE_INDOOR"
        axes = [a for a in ((0, 1), (1, 0)) if a in ways and not room]      # a boulder is pushed every way; a tree or a rock is walked through one
        serves = lambda c: c in walked and ((all if boulder or not axes else any)(through(c, a) for a in axes))
        if serves(tuple(here)):
            continue
        taken = {tuple(c) for i, c in cells.items() if i != ident} | {tuple(c) for c in held} | {tuple(entrance)}
        others = [tuple(c) for i, c in cells.items() if i != ident]

        def parted(c):  # what cannot be walked to with it there
            far = set(distances(walked - {c}, entrance))
            return {t for t in others if not any(n in far for n in [t] + [(t[0] + dx, t[1] + dy) for dx, dy in STEPS])}

        was = parted(tuple(here)) - parted(None)  # one that parts something off stays parting it
        reached = set(distances(walked - taken, entrance))
        # a tree or a rock in the open is walked round: a way one cell wide, both sides of it shut, is worth eight cells further; and one
        # that walks two cells on each side worth sixteen (cut down under a bank, the next step was the bank all the same)
        clear = lambda c: boulder or room or any(through(c, a) and through(c, (2 * a[0], 2 * a[1])) for a in axes)
        narrow = lambda c: not boulder and not room and any(through(c, (dx, dy)) and (c[0] - dy, c[1] - dx) not in walked and (c[0] + dy, c[1] + dx) not in walked
                                               for dx, dy in axes)
        near = sorted((c for c in walked - taken if serves(c)),
                      key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]) - 8 * narrow(c) + 16 * (not clear(c)), c[1], c[0]))
        cell = next((c for c in near if (parted(c) - parted(None) == was if was else len(set(distances(walked - taken - {c}, entrance))) >= len(reached) - 1)), None)
        if cell is not None:
            cells[ident] = cell
            out.append(ident)
    return out


def open_ways(place, cells, walked, entrance, fr_walked, fr_from, held=(), trees=()):
    """A boulder, a cut tree or a smash rock closes no way FireRed leaves open with its own standing (the Safari Warden's boulder plugged
    the way to him, and STRENGTH is his gift): the one that does goes to the nearest free walked cell that opens more. Moves `cells`;
    -> the events moved."""
    if not fr_walked or not fr_from:
        return []
    obstacles = {"npc:%d" % n["local_id"]: tuple(n["at"]) for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith(OBSTACLES)}
    moving = [i for i in obstacles if i in cells and not i.endswith(":0")]
    theirs = set(distances(fr_walked - set(obstacles.values()), tuple(fr_from)))
    asked = [("npc:%d" % n["local_id"], tuple(n["at"])) for n in place.get("npcs", []) if "npc:%d" % n["local_id"] not in obstacles]
    asked += [("warp:%d,%d" % tuple(w["at"]), tuple(w["at"])) for w in place.get("warps", [])]
    near = [(0, 0)] + [(a * k, b * k) for a, b in STEPS for k in (1, 2)]  # beside, or across a counter
    # across a counter only where FireRed has one: else a person two cells off counts as talked to (Three Island's biker past the CUT tree)
    width = len(place["tiles"][0]) if place.get("tiles") else 0
    counters = {(i % width, i // width) for i, b in enumerate(place.get("behaviors", [])) if b == COUNTER}
    across = {"npc:%d" % n["local_id"] for n in place.get("npcs", []) if any((n["at"][0] + dx, n["at"][1] + dy) in counters for dx, dy in STEPS)}
    reach = lambda i: near if i in across else [(0, 0), *STEPS]
    with_none = set(distances(fr_walked, tuple(fr_from)))
    beside = lambda i, at, where: any((at[0] + dx, at[1] + dy) in where for dx, dy in reach(i))
    by_it = lambda at, where: any((at[0] + dx, at[1] + dy) in where for dx, dy in ((0, 0), *STEPS))
    # both ways: what FireRed shuts until the obstacle is gone stays shut here
    closed = [i for i, at in asked if i in cells and by_it(at, with_none) and not by_it(at, theirs)]
    asked = [i for i, at in asked if i in cells and beside(i, at, theirs)]
    fixed = {tuple(c) for c in trees}

    def lost():
        shut = {tuple(cells[i]) for i in moving} | fixed
        far = set(distances(walked - shut, entrance))
        free = set(distances(walked, entrance))
        met = lambda i, where: any((cells[i][0] + dx, cells[i][1] + dy) in where for dx, dy in reach(i))
        return [i for i in asked if met(i, free) and not met(i, far)]

    def opened():
        far = set(distances(walked - {tuple(cells[i]) for i in moving} - fixed, entrance))
        return {i for i in closed if by_it(tuple(cells[i]), far)}

    out = []
    was = opened()
    left = len(lost())
    while left:
        best = None
        for ident in moving:
            here = tuple(cells[ident])
            taken = {tuple(c) for i, c in cells.items() if i != ident} | {tuple(c) for c in held} | {tuple(entrance)} | fixed
            for c in sorted(walked - taken - {here}, key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0])):
                cells[ident] = c
                n = len(lost())
                wider = not opened() <= was
                cells[ident] = here
                if n < left and not wider and (best is None or n < best[0]):
                    best = (n, ident, c)
                if n == 0 and not wider:
                    break
            if best and best[0] == 0:
                break
        if not best:
            break
        left, cells[best[1]] = best[0], best[2]
        out.append(best[1])
    return out


def sealed_things(place, cells, walked, entrance, fr_walked, fr_from, held=(), trees=()):
    """What FireRed's boulder (tree, rock) seals off behind it lies behind the made one: the thing in a one-way nook, the obstacle at its
    mouth, nothing else parted (the Warden's Rare Candy). Moves `cells`; -> the events moved."""
    if not fr_walked or not fr_from:
        return []
    width = len(place["tiles"][0])
    npcs = place.get("npcs", [])
    stood = {tuple(n["at"]): "npc:%d" % n["local_id"] for n in npcs if str(n.get("graphics", "")).endswith(OBSTACLES)}
    theirs, without = (set(distances(fr_walked - shut, tuple(fr_from))) for shut in (set(stood), set()))
    near = lambda c, where: any((c[0] + dx, c[1] + dy) in where for dx, dy in STEPS)
    out = []
    for n in npcs:
        item, at = "npc:%d" % n["local_id"], tuple(n["at"])
        if not str(n.get("graphics", "")).endswith("ITEM_BALL") or item not in cells or near(at, theirs) or not near(at, without):
            continue
        mouth = next((stood[c] for c in ((at[0] + dx, at[1] + dy) for dx, dy in STEPS) if c in stood and stood[c] in cells), None)
        if mouth is None:
            continue
        taken = {tuple(c) for i, c in cells.items() if i not in (item, mouth)} | {tuple(c) for c in held} | {tuple(c) for c in trees} | {tuple(entrance)}
        shut = taken - {tuple(entrance)} - {tuple(c) for i, c in cells.items() if i.startswith(("warp:", "trigger:", "sign:", "hidden:"))}
        here, found = tuple(cells[item]), None
        for p in sorted(walked - taken, key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0])):
            ways = [(p[0] + dx, p[1] + dy) for dx, dy in STEPS if (p[0] + dx, p[1] + dy) in walked]
            if len(ways) != 1 or ways[0] in taken:
                continue
            q = ways[0]
            along = (q[1] - p[1], q[0] - p[0])   # pushed across the nook's way, as FireRed's is
            if not ((q[0] - along[0], q[1] - along[1]) in walked and (q[0] + along[0], q[1] + along[1]) in walked):
                continue
            free = set(distances(walked - shut, entrance))
            if len(free - set(distances(walked - shut - {q}, entrance))) == len(free & {p, q}):
                found = (p, q)
                break
        if found:
            for ident, cell in zip((item, mouth), found):
                if tuple(cells[ident]) != cell:
                    cells[ident] = cell
                    out.append(ident)
    return out


def aside(place, cells, posts, named, walked, held=()):
    """One whom the place's on-load script stands elsewhere until a flag keeps his own cell apart from that post where FireRed does
    (Saffron's door guard: before Silph's door till Mr. Fuji is rescued, beside it after; made, both were before the door, and nobody
    got in). `posts`: {local id: FireRed cell}; `named`: [FireRed x, z, made x, z]. Moves `cells`; -> the events moved."""
    made_of = {(x, z): (a, b) for x, z, a, b in named}
    doors = {tuple(c) for i, c in cells.items() if i.startswith("warp:")}
    before = {(x + dx, y + dy) for x, y in doors for dx, dy in STEPS}
    out = []
    for n in place.get("npcs", []):
        ident, post = "npc:%d" % n["local_id"], tuple(posts.get(n["local_id"], ()))
        own = tuple(n["at"])
        if not post or post == own or ident not in cells or made_of.get(post) != tuple(cells[ident]):
            continue
        at = made_of[post]
        want = (at[0] + own[0] - post[0], at[1] + own[1] - post[1])
        taken = {tuple(c) for i, c in cells.items()} | {tuple(c) for c in held} | before
        free = sorted(walked - taken, key=lambda c: (abs(c[0] - want[0]) + abs(c[1] - want[1]), c[1], c[0]))
        if free:
            cells[ident] = free[0]
            out.append(ident)
    return out


def doorway(place, cells, posts, named, walked):
    """One whom the on-load script posts in a door's only step (Saffron's door guard till Mr. Fuji is rescued) shuts the whole doorway:
    where the made door has steps beside his that FireRed's door has not, nothing walks in past him there. -> the made cells to shut."""
    made_of = {(x, z): (a, b) for x, z, a, b in named}
    width, height = len(place["tiles"][0]), len(place["tiles"])
    open_at = lambda x, y: 0 <= x < width and 0 <= y < height and not (place["cells"][y * width + x] >> 10) & 3
    out = set()
    for w in place.get("warps", []):
        x, y = w["at"]
        theirs = [(x + dx, y + dy) for dx, dy in STEPS if open_at(x + dx, y + dy)]
        door = cells.get("warp:%d,%d" % (x, y))
        for n in place.get("npcs", []):
            post = tuple(posts.get(n["local_id"], ()))
            if door and theirs == [post] and post in made_of:
                at = made_of[post]
                out |= {(door[0] + dx, door[1] + dy) for dx, dy in STEPS} & walked - {at}
    return out


def reseat(place, cells, named, seats, walked):
    """A seat a script sets a person on never answers to a made cell that another person's own place or another seat holds: two FireRed
    cells, two made cells (two would stand in one). `seats`: FireRed cells; `named`: [FireRed x, z, made x, z]. Moves `named`; -> the seats moved."""
    own = {tuple(cells["npc:%d" % n["local_id"]]): tuple(n["at"]) for n in place.get("npcs", []) if "npc:%d" % n["local_id"] in cells}
    doors = {tuple(c) for i, c in cells.items() if i.startswith("warp:")}
    before = {(x + dx, y + dy) for x, y in doors for dx, dy in STEPS}
    taken, out = {}, []
    for row in sorted(named, key=lambda n: (n[0], n[1])):
        seat, at = (row[0], row[1]), (row[2], row[3])
        if seat not in seats:
            continue
        if own.get(at, seat) != seat or taken.get(at, seat) != seat:
            held = set(own) | set(taken) | {(n[2], n[3]) for n in named} | {tuple(c) for c in cells.values()} | before
            free = sorted(walked - held, key=lambda c: (abs(c[0] - at[0]) + abs(c[1] - at[1]), c[1], c[0]))
            if free:
                at = free[0]
                row[2], row[3] = at
                out.append(seat)
        taken[at] = seat
    return out


BOX, SLACK = 4, 3  # cells: a step box this near one in FireRed is his scene's; he is left where he is only this much farther from it


def by_boxes(place, cells, walked, grid, furniture, entrance, held=(), keep=(), scenes=None, lines=()):
    """One whose scene a step box starts stands by that box, the offset FireRed gives him, on a walked cell (BUG-4496652c: Pewter's gym
    guide spoke from 50 cells away); Let's Go's own person spots are for the others. Moves `cells`; -> the events moved."""
    boxes = [tuple(c["at"]) for c in place.get("coords", []) if "trigger:%d,%d" % tuple(c["at"]) in cells]
    pillars = {tuple(c) for f in furniture if "/pillar/" in f["name"] or "/wall/" in f["name"] for c in f["cells"]}  # a shut cell the zone opens may hold one, or a wall's piece
    under = furnished(furniture)
    floor = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "." and (x, y) in walked}
    steps = lambda a, b: abs(a[0] - b[0]) + abs(a[1] - b[1])
    out, settled = [], set()  # `settled`: the steps whose cell someone already stands by
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        here, at = cells.get(ident), tuple(n["at"])
        if here is None or ident in keep or not boxes or str(n.get("graphics", "")).endswith(THINGS + OBSTACLES):
            continue
        mine = [b for b in boxes if n["local_id"] in (scenes or {}).get(b, ())]  # the boxes whose script walks him, else those beside him
        mine = mine or [b for b in boxes if steps(b, at) <= BOX]
        if not mine:
            continue
        box = min(mine, key=lambda b: (steps(b, at), b))
        ours = tuple(cells["trigger:%d,%d" % box])
        if steps(ours, here) <= steps(box, at) + SLACK:
            continue
        want = (ours[0] + at[0] - box[0], ours[1] + at[1] - box[1])
        taken = {tuple(c) for i, c in cells.items() if i != ident} | {tuple(c) for c in held} | {tuple(entrance)}
        walls = taken - {tuple(c) for l in lines for c in l["cells"]} - {tuple(cells["trigger:%d,%d" % b]) for b in boxes}      # a step is walked on
        reached = set(distances(floor - walls, entrance))
        free = sorted(floor - under - taken, key=lambda c: (steps(c, want), steps(c, ours), c[1], c[0]))
        stands = lambda c: c in reached and len(set(distances(floor - walls - {c}, entrance))) >= len(reached) - 1  # never in a shut yard: he walks to the player
        name = "trigger:%d,%d" % box
        run = next((l["cells"] for l in lines if list(l["events"]) == [name]), ())  # a step's line: any of its cells may be the step's own
        for step in sorted(map(tuple, run), key=lambda c: (steps(c, ours), c[1], c[0])) if name not in settled else ():
            fit = (step[0] + at[0] - box[0], step[1] + at[1] - box[1])
            if fit in free and stands(fit):
                cells[name], ours, free = step, step, [fit]
                break
        settled.add(name)
        cell = next((c for c in free if stands(c)), None)
        if cell is not None and steps(ours, cell) < steps(ours, here):
            cells[ident] = cell
            out.append(ident)
    return out


def off_lines(place, cells, walked, grid, triggers, entrance, held=(), trees=()):
    """Nobody is laid on a step trigger's cell unless FireRed has him on one (BUG-e85fd384: that cell cannot be stepped on): who is, goes to the
    nearest free floor off the lines that leaves the rest walked to. Nor behind a made tree, which hides him from the camera (BUG-a0bc4907).
    Moves `cells`; -> the ids moved."""
    lines = {tuple(c) for t in triggers for c in t["cells"]}
    hidden = {(x, z - 1) for x, z in trees}
    theirs = {tuple(c["at"]) for c in place.get("coords", [])}
    floor = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "." and (x, y) in walked}
    moved = []
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        here = cells.get(ident)
        if here is None or str(n.get("graphics", "")).endswith(THINGS + OBSTACLES) or not (tuple(here) in hidden or tuple(here) in lines and tuple(n["at"]) not in theirs):
            continue
        taken = {tuple(c) for i, c in cells.items() if i != ident and not i.startswith("trigger:")} | {tuple(c) for c in held} | {tuple(entrance)}
        reached = set(distances(floor - taken, entrance))
        for c in sorted(floor - lines - hidden - taken, key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0])):
            if c in reached and len(set(distances(floor - taken - {c}, entrance))) >= len(reached) - 1:
                cells[ident] = c
                moved.append(ident)
                break
    return moved


# words of Let's Go's part names that are furniture one cannot stand in; a room's floor, carpet, walls and hung things are not
SIGHT_WAY = 8  # steps: how far one is moved to see as he does in FireRed, never to another part of the room
LOOKS = {"UP": (0, -1), "DOWN": (0, 1), "LEFT": (-1, 0), "RIGHT": (1, 0)}


def ways(movement):
    """The ways a trainer of `movement` looks along: the sides its name says (FACE_DOWN_AND_LEFT, WALK_UP_AND_DOWN), all four where he
    looks or walks round."""
    name = str(movement)
    if "AROUND" in name or "ROTATE" in name:
        return list(LOOKS.values())
    words = name.split("_")
    return [side for word, side in LOOKS.items() if word in words] if any(w in words for w in ("FACE", "WALK", "WANDER")) else []


def turns(place, cells, floor, faced):
    """(event, side) of each trainer whose face (`faced` {event: side}: the layer's, or his spot's; else FireRed's one way) looks at no
    floor: a way FireRed's looks that does, else the side with the longest floor before him, for his sight's length."""
    sides = {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0)}
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        face, here, sight = sides.get(faced.get(ident)), cells.get(ident), int(n.get("trainer_sight") or 0)
        looks = ways(n.get("movement"))
        face = face or (looks[0] if len(looks) == 1 else None)
        if face is None or here is None or sight <= 0:
            continue
        free = floor - {tuple(c) for i, c in cells.items() if i != ident and not i.startswith(("trigger:", "hidden:"))}   # one who sees somebody's back sees no floor (a hidden item is no body)

        def run(way):
            k = 0
            while k < sight and (here[0] + way[0] * (k + 1), here[1] + way[1] * (k + 1)) in free:
                k += 1
            return k

        if run(face):
            continue
        found = next((way for way in looks if run(way)), None)
        rows, at = place.get("tiles"), n.get("at")
        if not found and (not rows or any(0 <= at[1] + w[1] < len(rows) and 0 <= at[0] + w[0] < len(rows[0]) and rows[at[1] + w[1]][at[0] + w[0]] != "X" for w in looks)):
            found = max((way for way in sides.values() if run(way)), key=run, default=None)      # FireRed's looks at floor: his does too
        if found:
            yield ident, next(name for name, way in sides.items() if way == found)


def unblocked(place, cells, floor):
    """An item ball on the only floor before a trainer (no way FireRed's looks has a free cell) rolls to the nearest free cell that parts no
    floor and lies before no other trainer. `floor`: the walked cells nothing else holds. Moves `cells`; -> the ids moved."""
    balls = {"npc:%d" % n["local_id"] for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith("ITEM_BALL")}
    trainers = [(cells["npc:%d" % n["local_id"]], ways(n.get("movement"))) for n in place.get("npcs", [])
                if int(n.get("trainer_sight") or 0) > 0 and "npc:%d" % n["local_id"] in cells]
    before = {(c[0] + w[0], c[1] + w[1]) for c, looks in trainers for w in looks}
    moved = []
    for here, looks in trainers:
        taken = {tuple(c) for c in cells.values()}
        ahead = [(here[0] + w[0], here[1] + w[1]) for w in looks]
        if any(c in floor - taken for c in ahead):
            continue
        ball = next((i for c in ahead if c in floor for i in sorted(balls) if i in cells and tuple(cells[i]) == c), None)
        if ball is None:
            continue
        start = tuple(here)
        reached = set(distances(floor - taken, start))
        near = distances(floor, tuple(cells[ball]))
        free = [c for c in floor - taken - before if c in near and len(set(distances(floor - taken - {c} | {tuple(cells[ball])}, start))) >= len(reached)]
        if free:
            cells[ball] = min(free, key=lambda c: (near[c], c[1], c[0]))
            moved.append(ball)
    return moved


def swimmers(place, cells, walked, grid, faced, held=(), part=None):
    """A trainer FireRed has in water whom the zone has on land, or in water with no water before him, is put on the nearest water with water
    before him and floor beside him (to talk from), turned to that water: Let's Go's pools are channels, and FireRed's own facing may look
    at their side. One FireRed has with water on every side is reached by SURF alone: he takes water with no floor beside it, where the
    zone has any. `faced` {event: side}. -> [(event, cell, side)]."""
    rows, sides = place.get("tiles") or [], {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0)}
    water = {(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c == "~"}
    land = {tuple(c) for c in walked} - water
    if part:      # a zone of two places: each keeps its swimmers in its own part
        x0, z0, x1, z1 = part
        water, land = ({(x, z) for x, z in cells_ if x0 <= x < x1 and z0 <= z < z1} for cells_ in (water, land))
    out, cells = [], dict(cells)
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        here = cells.get(ident)
        if here is None or int(n.get("trainer_sight") or 0) <= 0 or not place.get("terrains") or not place["terrains"][n["at"][1] * len(rows[0]) + n["at"][0]] & 2:
            continue
        taken = {tuple(c) for i, c in cells.items() if i != ident and not i.startswith("trigger:")} | {tuple(c) for c in held}
        open_water, here = water - taken, tuple(here)
        step = lambda c, w: (c[0] + w[0], c[1] + w[1])
        face = sides.get(faced.get(ident))
        wide, high = len(rows[0]), len(rows)
        alone = all(place["terrains"][b * wide + a] & 2 for a, b in (step(n["at"], d) for d in sides.values()) if 0 <= a < wide and 0 <= b < high)
        beached = lambda c: any(step(c, d) in land for d in sides.values())
        if here in water and face and step(here, face) in open_water and not (alone and beached(here)):
            continue
        looks = list(ways(n.get("movement"))) + [w for w in sides.values() if w not in ways(n.get("movement"))]
        best = [(abs(c[0] - here[0]) + abs(c[1] - here[1]), looks.index(w), c[1], c[0], w) for c in open_water for w in looks
                if step(c, w) in open_water and any(step(c, d) in land - taken for d in sides.values())]
        if alone:
            far = [(abs(c[0] - here[0]) + abs(c[1] - here[1]), looks.index(w), c[1], c[0], w) for c in open_water for w in looks
                   if step(c, w) in open_water and not beached(c)]
            if not far and here in water and face and step(here, face) in open_water:
                continue
            best = far or best
        if best:
            _, _, z, x, way = min(best)
            out.append((ident, (x, z), next(name for name, w in sides.items() if w == way)))
            cells[ident] = (x, z)      # the next swimmer goes elsewhere
    return out


def out_of_doors(place, cells, walked, gates, starts):
    """Nobody stands in a shut door's own cells (a shutter drawn over him, never reached): he goes to the nearest free floor outside every
    shut gate that is walked to from a way in (`starts`). Moves `cells`; -> the ids moved."""
    shut = {tuple(c) for g in gates if g.get("shut") for c in g["cells"]}
    doors = {tuple(c) for g in gates if g.get("shut") and g.get("make") == "shutter" for c in g["cells"]}
    floor = {tuple(c) for c in walked} - shut
    reached = set()
    for start in starts:
        reached.update(set(distances(floor, tuple(start))) & floor)      # a door's cell need not be walked: from its mat
    moved = []
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        here = cells.get(ident)
        if here is None or tuple(here) not in doors or str(n.get("graphics", "")).endswith(THINGS + OBSTACLES):
            continue
        free = reached - {tuple(c) for c in cells.values()} - {tuple(s) for s in starts}
        if free:
            cells[ident] = min(free, key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0]))
            moved.append(ident)
    return moved


def seeing(place, cells, walked, grid, entrance, held=(), lines=(), keep=(), under=()):
    """A trainer who sees no floor on any way he looks, where FireRed has floor on one, goes to the nearest free cell of his part of the
    room that sees as far as FireRed's on one of those ways (else the nearest that sees any floor). A swimmer stays on water. Where
    FireRed's ways are all shut too he stays. `under`: the cells furniture stands in, where nobody is put. Moves `cells`; -> the ids moved."""
    rows = place.get("tiles") or []
    if not rows or not place.get("cells"):
        return []
    width = len(rows[0])
    theirs = {(x, y) for y in range(len(rows)) for x in range(width) if not (place["cells"][y * width + x] >> 10) & 3}
    water = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "~"}
    land = {tuple(c) for c in walked} - water      # a shut cell the zone opens is floor too
    shut = {tuple(c) for c in held}
    stepped = {tuple(c) for t in lines for c in t["cells"]}
    moved = []
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        sight, here = int(n.get("trainer_sight") or 0), cells.get(ident)
        if here is None or sight <= 0 or ident in keep:
            continue

        def run(c, way, far, over):
            out = 0
            while out < far and (c[0] + way[0] * (out + 1), c[1] + way[1] * (out + 1)) in over:
                out += 1
            return out

        want = {way: run(tuple(n["at"]), way, sight, theirs) for way in ways(n.get("movement"))}
        want = {way: far for way, far in want.items() if far}
        if not want:
            continue
        ground = water if tuple(here) in water else land      # a swimmer looks over water and stays in it
        taken = {tuple(c) for i, c in cells.items() if i != ident and not i.startswith("trigger:")} | {tuple(entrance)}
        floor = ground - shut - taken
        if any(run(tuple(here), way, 1, floor) for way in want):
            continue
        near = distances(ground, tuple(here))
        start = tuple(here)      # his own part of the room: a ladder's landing need not be walked to from the way in
        reached = set(distances(ground - shut - taken, start))
        sees = lambda c: max(min(run(c, way, far, floor), far) for way, far in want.items())
        full = lambda c: any(run(c, way, far, floor) >= far for way, far in want.items())
        free = [c for c in floor - stepped - set(under) if c in reached and near.get(c, FAR) <= SIGHT_WAY and sees(c)
                and (ground is water or len(set(distances(ground - shut - taken - {c}, start))) >= len(reached) - 1)]  # never in a way's one cell
        if free:
            cells[ident] = min(free, key=lambda c: (not full(c), near[c], -sees(c), c[1], c[0]))
            moved.append(ident)
    return moved


FURNITURE = frozenset("counter showcase acecase table desk bed chair sofa stool bench shelf bookshelf woodshelf kitchen kitchenset cupboard icebox machine planter plant dustbox".split())


def furnished(furniture):
    """The cells Let's Go's furniture stands on."""
    return {tuple(c) for f in furniture if FURNITURE & set(re.findall("[a-z]+", f["name"].lower().split("/", 1)[-1].replace("_room", ""))) for c in f["cells"]}


def console(cells, furniture, walked, start, thing):
    """FireRed's new game starts beside its console (`start`, one step from the console's sign at `thing`): the sign goes onto Let's Go's
    own console and the start to the walked cell on FireRed's side of it. Moves `cells`; -> the `named` row of the start, or None."""
    sign = "sign:%d,%d" % thing
    side = (start[0] - thing[0], start[1] - thing[1])
    on = sorted({tuple(c) for f in furniture if "switch" in f["name"].split("/")[-1] for c in f["cells"]}, key=lambda c: (-c[1], c[0]))
    found = next((c for c in on if (c[0] + side[0], c[1] + side[1]) in walked), None)
    if found is None or sign not in cells:
        return None
    for other, at in list(cells.items()):
        if tuple(at) == found and other != sign:
            cells[other] = cells[sign]
    cells[sign] = found
    return [start[0], start[1], found[0] + side[0], found[1] + side[1]]


def fossils(place, cells, spots, walked):
    """FireRed's two fossils lie on Let's Go's two fossil pieces (west on the first) and its Old Amber on Let's Go's amber, and who stood on
    one of those pieces stands off them as FireRed has him. `spots`: the zone's own. Moves `cells`; -> the events moved."""
    moved = []
    for graphics, word in (("_FOSSIL", "fossil"), ("_OLD_AMBER", "amber")):
        theirs = sorted((n for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith(graphics) and "npc:%d" % n["local_id"] in cells),
                        key=lambda n: tuple(n["at"]))
        pieces = [tuple(s["cell"]) for s in sorted((s for s in spots if s.get("kind") == "object" and word in str(s.get("model"))), key=lambda s: s["model"])]
        if not theirs or len(pieces) < len(theirs):
            continue
        for n, at in zip(theirs, pieces):
            cells["npc:%d" % n["local_id"]] = at
            moved.append("npc:%d" % n["local_id"])
        for n in place.get("npcs", []):
            ident = "npc:%d" % n["local_id"]
            if ident in moved or cells.get(ident) is None or tuple(cells[ident]) not in pieces:
                continue
            want = tuple(pieces[0][i] + n["at"][i] - theirs[0]["at"][i] for i in (0, 1))
            taken = {tuple(c) for c in cells.values()}
            cells[ident] = min(walked - taken, key=lambda c: (abs(c[0] - want[0]) + abs(c[1] - want[1]), c[1], c[0]))
            moved.append(ident)
    return moved


LEADERS = ("_BROCK", "_MISTY", "_LT_SURGE", "_ERIKA", "_KOGA", "_SABRINA", "_BLAINE", "_GIOVANNI")


def leaders(place, cells, spots, walked):
    """A gym's leader stands on Let's Go's leader spot: a standing one that faces south, the northmost, where he is not on one already.
    Moves `cells`; -> {event: spot id}."""
    own = sorted((s for s in spots if s["kind"] == "person" and not s.get("pose") and s.get("facing") == "south"
                  and {tuple(s["cell"]), (s["cell"][0], s["cell"][1] + 1)} & walked),  # his cell, or the one he is pressed from
                 key=lambda s: (s["cell"][1], s["cell"][0]))
    out = {}
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        # already at the back: on a leader spot no more than two rows below the northmost (Celadon's second one is by the door)
        if own and ident in cells and str(n.get("graphics", "")).endswith(LEADERS) and not any(tuple(s["cell"]) == tuple(cells[ident]) and s["cell"][1] <= own[0]["cell"][1] + 2 for s in own):
            free = [s for s in own if tuple(s["cell"]) not in {tuple(c) for i, c in cells.items() if i != ident}]
            if free:
                cells[ident], out[ident] = tuple(free[0]["cell"]), free[0]["id"]
    return out


def underfoot_found(place, cells, floor):
    """What FireRed hides underfoot is found by standing on it: it lies on floor, the nearest free. Moves `cells`; -> the events moved."""
    out = []
    for h in place.get("hidden_items", []):
        ident = "hidden:%d,%d" % tuple(h["at"])
        here = cells.get(ident)
        if not h.get("underfoot") or here is None or tuple(here) in floor:
            continue
        free = floor - {tuple(c) for i, c in cells.items() if i != ident}
        if free:
            cells[ident] = min(free, key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0]))
            out.append(ident)
    return out


def off_lanes(place, cells, walked, movers, starts):
    """No person stands on a mover (FireRed has nobody on one), nor where he cuts off what the arrow floors carry one to (Viridian Gym's Leader
    could not be reached: three trainers on the lanes). Such a one goes to the nearest floor that is no mover and cuts nothing. `movers`: the
    zone's; `starts`: where one comes in. Moves `cells`; -> the events moved."""
    if not any(kind == "arrow" for _, kind in movers.values()):
        return []
    ledges = Ledges()
    ledges.movers = movers
    people = ["npc:%d" % n["local_id"] for n in place.get("npcs", [])
              if "npc:%d" % n["local_id"] in cells and not str(n.get("graphics", "")).endswith(THINGS + OBSTACLES)]

    def reach(taken):
        floor, got = walked - taken, set()
        for s in starts:
            if s in floor and s not in got:
                got |= set(distances(floor, s, ledges))
        return got

    out = []
    for _ in people:
        taken = {tuple(cells[p]) for p in people}
        here = len(reach(taken))
        gain, who = max(((len(reach(taken - {tuple(cells[p])})) - here, p) for p in people), default=(0, None))
        if gain <= 2:
            who = next((p for p in people if tuple(cells[p]) in movers and p not in out), None)
            if who is None:
                break
        was = tuple(cells[who])
        rest = taken - {was}
        open_ = len(reach(rest))
        used = {tuple(c) for c in cells.values()} | set(starts)
        free = sorted(walked - used - set(movers), key=lambda c: (abs(c[0] - was[0]) + abs(c[1] - was[1]), c[1], c[0]))
        cell = next((c for c in free if len(reach(rest | {c})) >= open_ - 1), None)
        if cell is None:
            break
        cells[who] = cell
        out.append(who)
    return out


def off_furniture(place, cells, walked, grid, furniture, entrance, held=(), keep=(), spots=()):
    """No person stands in Let's Go's furniture (BUG-8b3af8da): he goes to the nearest free walked cell, of two as near the one on FireRed's
    side of the room. `walked`: the zone's; `held`: cells that hold something no event names; `keep`: events placed by a hand row or behind a counter.
    Moves `cells`; -> the events moved."""
    pillars = {tuple(c) for f in furniture if any(part in f["name"] for part in ("/pillar/", "/wall/", "/wall_")) for c in f["cells"]}  # a shut cell the zone opens may hold one, or a wall's piece
    under = furnished(furniture) | {tuple(s["cell"]) for s in spots if str(s.get("pose", "")).startswith("chair")}  # a seat is for one who sits
    floor = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == "." and (x, y) in walked}
    if not floor:
        return []
    middle = [(min(c[i] for c in floor) + max(c[i] for c in floor)) / 2 for i in (0, 1)]
    fr_middle = [(len(place["tiles"][0]) - 1) / 2, (len(place["tiles"]) - 1) / 2]
    out = []
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        here = cells.get(ident)
        if here is None or ident in keep or str(n.get("graphics", "")).endswith(THINGS + OBSTACLES):
            continue
        x, y = n["at"]  # one FireRed has on walked ground never stands on a shut cell, whatever stands there
        theirs = place.get("cells")
        shut = bool(theirs) and not (theirs[y * len(place["tiles"][0]) + x] >> 10) & 3 and grid[here[1]][here[0]] == "#" and tuple(here) not in walked
        if tuple(here) not in under and not shut and not (grid[here[1]][here[0]] == "#" and tuple(here) in pillars):
            continue
        side = [n["at"][i] - fr_middle[i] for i in (0, 1)]
        taken = {tuple(c) for c in cells.values()} | {tuple(c) for c in held} | {tuple(entrance)}
        reached = set(distances(floor - taken, entrance))
        free = [c for c in floor - under - taken if len(set(distances(floor - taken - {c}, entrance))) >= len(reached) - 1]
        if free:
            cells[ident] = min(free, key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), -sum((c[i] - middle[i]) * side[i] for i in (0, 1)), c[1], c[0]))
            out.append(ident)
    return out


LIE = 1.2  # cells above the floor: the highest thing something is laid on


ON_FLOOR = 0.3  # cells: a lower stand is the floor's


def papers(place, cells, spots):
    """A clipboard nobody presses, on FireRed's cell of a sign (the letter on a table), is the paper Let's Go's room lays there: it is drawn
    on that paper, not on the floor beside it. Moves `cells`; -> {event: [x, y, z]} where it is drawn."""
    signs = {tuple(s["at"]) for s in place.get("signs", [])}
    lying = [s for s in spots if str(s.get("model", "")).startswith("obj_paper") and "at" in s]
    out = {}
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        if lying and ident in cells and str(n.get("graphics", "")).endswith("CLIPBOARD") and n.get("script", "0x0") == "0x0" and tuple(n["at"]) in signs:
            cells[ident], out[ident] = tuple(lying[0]["cell"]), list(lying[0]["at"])
    return out


TABLE = "table|desk|stand|shelf"      # the names of the pieces a thing lies on top of
BALL = 0.15      # cells: half a ball and a little: how far inside a part's edge a thing lies


def _table_tops(furniture, cell):
    """The heights of the tables, desks and stands of `furniture` on `cell`."""
    return [f["at"][1] for f in furniture if "at" in f and re.search(TABLE, f.get("name", "").split("/")[-1])
            and list(cell) in [list(c) for c in f["cells"]] and ON_FLOOR <= f["at"][1] <= LIE]


def _held(things, cells, holders, faults, furniture=()):
    """FireRed's rows on the pieces that have stand points: min(things, points) matched in both rows' order, the summed way from each
    thing's cell middle to its point least (a tie: the lower point first). A point more than 1.5 cells off is not given."""
    out = {}
    # a stand as low as the floor is the floor's own relief, not a place a thing lies on
    holders = [dict(f, points=high) for f in holders for high in [[p for p in f["points"] if p[1] >= ON_FLOOR]] if high]
    for x, y in sorted(things, key=lambda c: (c[1], c[0])):
        if (x - 1, y) in things:
            continue
        row = []
        while (x, y) in things:
            row.append(things[(x, y)])
            x += 1
        row = sorted((i for i in row if i in cells), key=lambda i: cells[i])
        near = lambda i, p: max(abs(cells[i][0] + 0.5 - p[0]), abs(cells[i][1] + 0.5 - p[2])) <= 1.5      # a point this far is never given
        on = [(sum(list(cells[i]) in [list(c) for c in f["cells"]] for i in row), f) for f in holders
              if any(near(i, p) for i in row for p in f["points"])]      # a piece with no point near the row holds none of it
        most, piece = max(on, key=lambda one: (one[0], -len(one[1]["cells"])), default=(0, None))  # of two that hold the row, the smaller piece
        if not most:
            continue
        points = piece["points"]
        if not re.search(TABLE, piece["name"].split("/")[-1]) and all(any(y <= min(p[1] for p in points) - 0.05 for y in _table_tops(furniture, cells[i])) for i in row):
            continue      # what stands on a table has points of its own (a frame on Oak's desk): the thing lies on the table (`on_tables`)
        many = min(len(row), len(points))

        def way(i, p):
            return ((cells[i][0] + 0.5 - p[0]) ** 2 + (cells[i][1] + 0.5 - p[2]) ** 2) ** 0.5

        pairs = min((list(zip(a, b)) for a in itertools.combinations(row, many) for b in itertools.combinations(points, many)),
                    key=lambda some: round(sum(way(i, p) for i, p in some), 6))
        name = piece["name"].split("/")[-1]
        if len(row) > len(points):
            faults.append("%s: %d things, %d points" % (name, len(row), len(points)))
        for i, p in pairs:
            if max(abs(cells[i][0] + 0.5 - p[0]), abs(cells[i][1] + 0.5 - p[2])) > 1.5:
                faults.append("%s: its point for %s lies too far off" % (name, i))
            else:
                out[i] = list(p)
        if all(i in out for i in row):
            _own_places(row, cells, out)
    return out


def on_tables(place, cells, furniture, shown):
    """A lone thing FireRed has on something (its cell is shut there) that no row of stand points or paper took: drawn at the height of
    the table, desk or stand on its cell. -> {event: [x, y, z]} of those not in `shown`."""
    width = len(place["tiles"][0])
    out = {}
    for n in place.get("npcs", []):
        ident, (x, y) = "npc:%d" % n["local_id"], n["at"]
        if ident in shown or ident not in cells or not str(n.get("graphics", "")).endswith(THINGS) or not (place["cells"][y * width + x] >> 10) & 3:
            continue
        tops = _table_tops(furniture, cells[ident])
        if tops:
            x, z = _free_spot(furniture, cells[ident], max(tops))
            out[ident] = [x, max(tops), z]
    return out


def _free_spot(furniture, cell, top):
    """Where a thing lies on `cell`'s table top: the middle; where something stands near that, the spot before it or to a side that is
    farthest from all that stands on the table."""
    x, z = cell[0] + 0.5, cell[1] + 0.5
    # the part's faces may end short of a cell it is listed on (S.S. Anne's desk): the thing lies on the part as drawn
    on = [f["box"] for f in furniture if "box" in f and f.get("at", [0, 0, 0])[1] == top and re.search(TABLE, f.get("name", "").split("/")[-1])
          and list(cell) in [list(c) for c in f["cells"]]]

    def inside(x, z):
        if not on:
            return x, z
        x0, z0, x1, z1 = min(on, key=lambda b: max(b[0] - x, x - b[2], 0) + max(b[1] - z, z - b[3], 0))
        keep = lambda v, low, high: (low + high) / 2 if high - low < 2 * BALL else min(max(v, low + BALL), high - BALL)
        return round(keep(x, x0, x1), 2), round(keep(z, z0, z1), 2)

    x, z = inside(x, z)
    stands = [f["at"] for f in furniture if "at" in f and top < f["at"][1] <= top + 0.9]
    away = lambda p: min((max(abs(a[0] - p[0]), abs(a[2] - p[1])) for a in stands), default=9)
    clear = lambda p: (away(p), min((math.hypot(a[0] - p[0], a[2] - p[1]) for a in stands), default=9))      # a tie: the farther off
    if away((x, z)) > 0.25:
        return x, z
    return max((inside(*p) for p in ((x, z + 0.2), (x - 0.35, z + 0.2), (x + 0.35, z + 0.2))), key=clear)


def on_points(place, cells, furniture, faults=None):
    """Things FireRed sets in a row on one piece of furniture go onto that piece's own stand points, in the row's order, as many as it has:
    the points are its parts of one name (`ball_DUP`, `ball_DUP1`), each no more than two cells. They are still pressed from their own
    cells. -> {event: [x, y, z] of the zone, where it is drawn}."""
    things = {tuple(n["at"]): "npc:%d" % n["local_id"] for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith(THINGS)}
    holders = [f for f in furniture if f.get("points")]
    if holders:
        return _held(things, cells, holders, [] if faults is None else faults, furniture)
    points = {}
    for f in furniture:
        if "at" in f and len(f["cells"]) <= 2 and f["at"][1] <= LIE:
            found = points.setdefault(re.sub(r"(_DUP\d*|_\d+)+$", "", f["name"].split("/")[-1]), [])
            if all(abs(o["at"][0] - f["at"][0]) + abs(o["at"][2] - f["at"][2]) >= 0.3 for o in found):
                found.append(f)
    out = {}
    for x, y in sorted(things, key=lambda c: (c[1], c[0])):
        if (x - 1, y) in things:
            continue
        row = []
        while (x, y) in things:
            row.append(things[(x, y)])
            x += 1
        row = [i for i in row if i in cells]
        if len(row) < 2:
            continue

        def near(f):
            return min(abs(f["at"][0] - 0.5 - cells[i][0]) + abs(f["at"][2] - 0.5 - cells[i][1]) for i in row) <= 1

        fits = [sorted(found, key=lambda f: (f["at"][0], f["at"][2])) for found in points.values() if len(found) > 1 and all(near(f) for f in found)]
        if fits:
            best = max(fits, key=len)
            row = sorted(row, key=lambda i: cells[i])
            out.update({ident: list(f["at"]) for ident, f in zip(row, best)})
            if len(best) >= len(row):
                _own_places(row, cells, out)
    return out


def _own_places(row, cells, out):
    """Each of a row chooses its own thing from the cell before it: where a cell's middle lies as near another thing as its own (points
    closer than a cell, as Oak's table has them), the row's cells move one along if every cell is then nearest its own. The things stay
    on their points. Moves `cells`; nothing where neither neighbour row does it."""
    def own(moved):
        return all(abs(x + 0.5 - out[i][0]) < abs(x + 0.5 - out[j][0]) for i, (x, _) in zip(row, moved) for j in row if i != j)

    if own([cells[i] for i in row]):
        return
    others = {tuple(c) for i, c in cells.items() if i not in row}
    for step in (-1, 1):
        moved = [(cells[i][0] + step, cells[i][1]) for i in row]
        if not others & set(moved) and own(moved):
            cells.update(zip(row, moved))
            return


def statues(place, cells, spot_of, spots, furniture=(), shut=None):
    """A statue one presses (FireRed's `EventScript_Statue`, the Mansion's switch; `EventScript_GymStatue`) is read where the zone draws its
    statue: on the statue's own cell, its front one, which is shut (FireRed reads it so; read on the floor before the statue, the player
    walked through it and, standing under it, pressed nothing), whatever Let's Go's sign spot the order gave it (2F's switch was read 24 cells from its statue). The zone draws
    one as an object's spot or as a piece of the room (`furniture`: each block of its cells a statue); a sign already on a piece's cell stays.
    `shut` (a list) gets the signs' cells, which the layer shuts. What held the cell takes the old one. Nearest pairing; nothing where the zone draws fewer statues than FireRed has. Moves `cells`;
    -> the events moved."""
    ids = sorted({"sign:%d,%d" % tuple(s["at"]) for s in place.get("signs", []) if str(s.get("script", "")).endswith(("EventScript_Statue", "EventScript_GymStatue"))} & set(cells))
    drawn = [({tuple(s["cell"])}, False) for s in spots if s.get("kind") == "object" and "statue" in str(s.get("model"))]
    if not drawn:
        left = {tuple(c) for f in furniture if "statue" in f["name"].lower() for c in f["cells"]}
        while left:
            block = [left.pop()]
            for x, z in block:
                for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                    if n in left:
                        left.remove(n)
                        block.append(n)
            drawn.append((set(block), True))
        drawn.sort(key=lambda d: min(d[0]))
    if not ids or len(drawn) < len(ids):
        return []

    def best(ident, statue):
        block, piece = statue
        was = tuple(cells[ident])
        front = [(x, max(z for a, z in block if a == x)) for x in {x for x, _ in block}]
        to = was if piece and was in block else min(front, key=lambda c: (abs(c[0] - was[0]) + abs(c[1] - was[1]), c))
        return abs(to[0] - was[0]) + abs(to[1] - was[1]), to

    pick = min(itertools.permutations(drawn, len(ids)), key=lambda pick: sum(best(i, d)[0] for i, d in zip(ids, pick)))
    out, left_behind = [], []
    near_statue = {(x + dx, z + dz) for block, _ in drawn for x, z in block for dx, dz in ((0, 0),) + STEPS}
    for ident, to in [(i, best(i, d)[1]) for i, d in zip(ids, pick)]:
        if shut is not None:
            shut.append(to)
        was = tuple(cells[ident])
        if to == was:
            continue
        for other in [k for k, c in cells.items() if tuple(c) == to and k != ident]:
            cells[other] = was
            spot_of.pop(other, None)
        cells[ident] = to
        spot = spot_of.pop(ident, None)
        if spot and was not in near_statue and any(s.get("id") == spot and s["kind"] in ("sign", "a") for s in spots):
            left_behind.append((was, spot))
        out.append(ident)
    # the piece the statue's sign leaves is read by nobody: a sign FireRed has on a piece, and which got none of its own, takes it
    # (Vermilion Gym's fifth can lay on open floor beside its bin once a person stood on the statue's spot)
    width = len(place["tiles"][0]) if place.get("tiles") else 0
    for was, spot in left_behind:
        bare = ["sign:%d,%d" % tuple(s["at"]) for s in place.get("signs", [])
                if "sign:%d,%d" % tuple(s["at"]) in cells and "sign:%d,%d" % tuple(s["at"]) not in ids and "sign:%d,%d" % tuple(s["at"]) not in spot_of
                and width and (place["cells"][s["at"][1] * width + s["at"][0]] >> 10) & 3]
        if bare and was not in {tuple(c) for c in cells.values()}:
            ident = min(bare, key=lambda i: (abs(cells[i][0] - was[0]) + abs(cells[i][1] - was[1]), i))
            cells[ident], spot_of[ident] = was, spot
            out.append(ident)
    return out


def on_pieces(place, cells, walked, walled, kept=()):
    """In a room, a sign FireRed puts on a shut cell lies on the cell of the thing it belongs to: one laid on the floor goes onto the shut
    cell beside it (`walled`: the made shut cells), the one north, else the only one there is. Out of doors (the post is the cell's own),
    read only from the side, across a counter, a hand row's (`kept`) and a piece something else holds: as they are. Moves `cells`;
    -> the events moved."""
    width = len(place["tiles"][0]) if place.get("tiles") else 0
    out = []
    for s in place.get("signs", []):
        ident, (x, y) = "sign:%d,%d" % tuple(s["at"]), s["at"]
        here, i = cells.get(ident), y * width + x
        if here is None or ident in kept or not width or not place.get("indoor") or s.get("facing", "north") != "north":
            continue
        if not (place["cells"][i] >> 10) & 3 or place["behaviors"][i] == COUNTER:
            continue
        taken = {tuple(c) for c in cells.values()}
        beside = [c for c in ((here[0] + dx, here[1] + dz) for dx, dz in ((0, -1), (0, 1), (-1, 0), (1, 0))) if c in walled and c not in taken]
        if tuple(here) in walked and beside and ((here[0], here[1] - 1) == beside[0] or len(beside) == 1 and "facing" not in s):
            cells[ident] = beside[0]
            out.append(ident)
    return out


def posts_shut(place, cells, walked, talk, held=()):
    """Out of doors Let's Go draws a sign's board and marks the cell it is read at (`talk`): where FireRed shuts the sign's own cell, ours
    stays on it and is shut too, read from the cell before it. A door's or a gate's cell (`held`), a cell with no floor to read it from
    and one whose loss would part the floor round it are left walked. -> the cells to shut, in the signs' order."""
    width = len(place["tiles"][0]) if place.get("tiles") else 0
    out, floor = [], set(walked)
    for s in place.get("signs", []):
        here, (x, y) = cells.get("sign:%d,%d" % tuple(s["at"])), s["at"]
        if here is None or not width or place.get("indoor"):
            continue
        here, i = tuple(here), y * width + x
        if not (place["cells"][i] >> 10) & 3 or place["behaviors"][i] == COUNTER or here not in talk or here in held or here not in floor:
            continue
        near = [c for c in ((here[0] + dx, here[1] + dz) for dx, dz in ((0, -1), (0, 1), (-1, 0), (1, 0))) if c in floor]
        front = (here[0], here[1] + 1)
        if not near or s.get("facing") == "north" and front not in near:
            continue
        rest = floor - {here}
        reached = distances(rest, near[0])
        if all(c in reached for c in near):
            out.append(here)
            floor = rest
    return out


def behind_water(place, cells, walked, water):
    """A hidden item whose ground FireRed reaches by water alone (no door and no map edge on it) lies on the made water nearest its cell where
    Let's Go's ground brings a walker from a door to it. Moves `cells`; -> the events moved."""
    if not place.get("tiles") or not place.get("terrains"):
        return []
    width, height = len(place["tiles"][0]), len(place["tiles"])
    dry = {(x, y) for y in range(height) for x in range(width) if not (place["cells"][y * width + x] >> 10) & 3 and not place["terrains"][y * width + x] & 2}
    doors = [tuple(w["at"]) for w in place.get("warps", [])]
    made = [tuple(cells["warp:%d,%d" % d]) for d in doors if "warp:%d,%d" % d in cells]
    steps = ((0, -1), (0, 1), (-1, 0), (1, 0))
    out = []
    for h in place.get("hidden_items", []):
        ident, at = "hidden:%d,%d" % tuple(h["at"]), tuple(h["at"])
        if ident not in cells or not water or at not in dry:
            continue
        theirs = distances(dry, at)
        if any(d in theirs or any((d[0] + a, d[1] + b) in theirs for a, b in steps) for d in doors) or any(x in (0, width - 1) or y in (0, height - 1) for x, y in theirs):
            continue
        here = tuple(cells[ident])
        ours = distances(set(walked), here) if here in walked else {}
        if not any(d in ours or any((d[0] + a, d[1] + b) in ours for a, b in steps) for d in made):
            continue
        taken = {tuple(c) for c in cells.values()}
        free = sorted(water - taken, key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0]))
        if free:
            cells[ident] = free[0]
            out.append(ident)
    return out


def computers(place, cells, spot_of, furniture):
    """A computer one reads with no piece of the room at it or beside it is read before the nearest computer the zone draws (`bm_pc`), a free
    cell. Moves `cells`; -> the events moved."""
    drawn = {tuple(c) for f in furniture for c in f["cells"]}
    pcs = {tuple(c) for f in furniture if "bm_pc" in f["name"] for c in f["cells"]}
    out = []
    for s in place.get("signs", []):
        ident = "sign:%d,%d" % tuple(s["at"])
        if "EventScript_Computer" not in str(s.get("script", "")) or ident not in cells or not pcs:
            continue
        x, z = was = tuple(cells[ident])
        if drawn & {was, (x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)}:
            continue
        free = {(a, b + 1) for a, b in pcs} - drawn - {tuple(c) for c in cells.values()}
        if free:
            cells[ident] = min(free, key=lambda c: (abs(c[0] - x) + abs(c[1] - z), c))
            spot_of.pop(ident, None)
            out.append(ident)
    return out


def off_rocks(cells, water, rocks, held=(), things=()):
    """Nobody who stands in water, FireRed's or ours, stands on a sea rock of the model or beside one: he takes the nearest water cell
    clear of them, nobody's and nothing's. `things` (balls, rocks) are nobody. Moves `cells`; -> the events moved."""
    near = lambda c: {(c[0] + dx, c[1] + dz) for dx in (-1, 0, 1) for dz in (-1, 0, 1)}
    rocks = {tuple(c) for c in rocks}
    taken = {tuple(c) for c in cells.values()} | {tuple(c) for c in held}
    out = []
    for ident in sorted(k for k in cells if k.startswith("npc:") and k not in things):
        here = tuple(cells[ident])
        if here not in water or not near(here) & rocks:
            continue
        clear = [c for c in water if c not in taken and not near(c) & rocks]
        if clear:
            cells[ident] = min(clear, key=lambda c: ((c[0] - here[0]) ** 2 + (c[1] - here[1]) ** 2, c[1], c[0]))
            taken.add(cells[ident])
            out.append(ident)
    return out


def off_rocks_world(world):
    """off_rocks over every written layer of the world: the last word, since the passes after the plan place people too. -> [report line]."""
    folder, out = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            data = json.load(f)
        moved = 0
        for layer in [data] + data.get("also", []):
            path = os.path.join(world, "zones", "%s.json" % layer["zone"])
            if not os.path.exists(path):
                continue
            with open(path, encoding="utf-8") as f:
                zone = json.load(f)
            water = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "~"}
            cells = {k: tuple(v) for k, v in layer.get("cells", {}).items()}
            held = [c for k in ("stands", "trees") for c in layer.get(k, [])] + [b["cell"] for b in layer.get("blocked", [])]
            for ident in off_rocks(cells, water, zone.get("rocks", ()), held, layer.get("things", ())):
                layer["cells"][ident] = list(cells[ident])
                layer.get("spots", {}).pop(ident, None)
                moved += 1
        if moved:
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
            out.append("%s: %d swimmers moved clear of the sea's rocks" % (name[:-5], moved))
    return out


def at_the_players_side(place, cells, walked, found, held=()):
    """Where a scene walks the player up to somebody (his last step faces him) and another stands at the player's side there, the other stands
    by the first as FireRed has him: the game's first scene had BLUE behind a shelf, out of the picture (BUG-5e1a7b80). `found`: walks.read's.
    -> the events moved."""
    ahead = {"up": (0, -1), "down": (0, 1), "left": (-1, 0), "right": (1, 0)}
    people = {tuple(n["at"]): "npc:%d" % n["local_id"] for n in place.get("npcs", []) if "at" in n}
    out = []
    for walk in found.walks:
        steps = walk.get("steps") or []
        if walk["actor"] != 255 or len(steps) < 3 or steps[-1] not in ahead:
            continue
        for _, end in walk["ends"]:
            first = (end[0] + ahead[steps[-1]][0], end[1] + ahead[steps[-1]][1])
            if people.get(first) not in cells:
                continue
            for dx, dy in STEPS:
                at = (end[0] + dx, end[1] + dy)
                ident = people.get(at)
                if at == first or ident not in cells or ident in out:
                    continue
                anchor = cells[people[first]]
                want = (anchor[0] + at[0] - first[0], anchor[1] + at[1] - first[1])
                taken = {tuple(c) for i, c in cells.items() if i != ident} | {tuple(c) for c in held}
                if want != tuple(cells[ident]) and want in walked and want not in taken:
                    cells[ident] = want
                    out.append(ident)
    return out


def _flanked(place, cells, walked, ident, held, laid, placed=()):
    """The one-cell triggers on two opposite sides of `ident` in FireRed, laid on the same sides of his made cell (the Dojo's master turns
    to the side its script names). Nothing moves unless every one of them has floor there. -> the events moved."""
    at = next(tuple(n["at"]) for n in place["npcs"] if "npc:%d" % n["local_id"] == ident)
    mine = {}
    for c in place.get("coords", []):
        trig = tuple(c["at"])
        name = "trigger:%d,%d" % trig
        if name in cells and abs(trig[0] - at[0]) + abs(trig[1] - at[1]) == 1:
            mine[name] = (trig[0] - at[0], trig[1] - at[1])
    if set(mine) & set(placed):     # a row's cell is where its event lies: the flank is not laid over it (Cerulean's grunt stood on his)
        return []
    sides = set(mine.values())
    lines = [t for t in laid if set(t["events"]) & set(mine)]
    if not any((-x, -y) in sides for x, y in sides) or any(len(t["events"]) > 1 or len(t["cells"]) > 1 for t in lines):
        return []
    goes = {name: (cells[ident][0] + x, cells[ident][1] + y) for name, (x, y) in mine.items()}
    taken = {tuple(c) for i, c in cells.items() if i not in mine} | {tuple(c) for c in held} | {tuple(c) for t in laid if t not in lines for c in t["cells"]}
    if any(c not in walked or c in taken for c in goes.values()):
        return []
    out = sorted(name for name, c in goes.items() if c != tuple(cells[name]))
    for name in out:
        cells[name] = goes[name]
    for t in lines:
        t["cells"] = [list(goes[t["events"][0]])]
    return out


def flanked_world(world, maps, rows=None):
    """_flanked over every written layer of the world, after the passes that move a person: whoever FireRed flanks with two one-cell triggers
    is flanked by them where he ended up. `rows`: the rows' table (alias.read): a cell a row places stays. -> [report line]."""
    folder, out = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            data = json.load(f)
        said = len(out)
        for layer in [data] + data.get("also", []):
            path = os.path.join(world, "zones", "%s.json" % layer["zone"])
            place = maps.get(layer.get("firered"))
            if not place or not place.get("coords") or not os.path.exists(path):
                continue
            with open(path, encoding="utf-8") as f:
                zone = json.load(f)
            held = {tuple(c) for k in ("stands", "trees") for c in layer.get(k, [])} | {tuple(b["cell"]) for b in layer.get("blocked", [])}
            walked = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} - held
            walks_ = layer.get("walks", [])
            turned = {w["actor"] for w in walks_ if not w.get("steps")} - {w["actor"] for w in walks_ if w.get("steps")}
            cells = {k: tuple(v) for k, v in layer.get("cells", {}).items()}
            for n in place.get("npcs", []):
                ident = "npc:%d" % n["local_id"]
                if n["local_id"] not in turned or ident not in cells or "at" not in n:
                    continue
                file = rows.files.get(layer["zone"], {}) if rows else {}
                moved = _flanked(place, cells, walked, ident, held, layer.get("triggers", []), {r.get("event") for r in file.get("rows", ()) if "cell" in r})
                if moved:
                    for m in moved:
                        layer["cells"][m] = list(cells[m])
                    out.append("%s: %s laid at the two sides of %s" % (layer["firered"], ", ".join(moved), ident))
        if len(out) > said:
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
    return out


def where_firered_has_them(place, cells, walked, found, held=(), laid=(), placed=()):
    """One FireRed stands beside a trigger's cell, and a script only turns, stands on that side of the made trigger cell where every such
    cell says the same (the Dojo's master stood a row north of both cells that start his battle). Never onto a line laid across the floor: the player walks into that (Route 23's
    guards). -> the events moved."""
    out = []
    turned = {w["actor"] for w in found.walks if not w.get("steps")} - {w["actor"] for w in found.walks if w.get("steps")}      # one who walks has his walks
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        if ident not in cells or "at" not in n:
            continue
        if n["local_id"] in turned:
            at, wants = tuple(n["at"]), set()
            for c in place.get("coords", []):
                trig = tuple(c["at"])
                made = cells.get("trigger:%d,%d" % trig)
                if made is not None and abs(trig[0] - at[0]) + abs(trig[1] - at[1]) == 1:
                    wants.add((made[0] + at[0] - trig[0], made[1] + at[1] - trig[1]))
            if len(wants) > 1:      # no one side holds them all: where FireRed's cells flank him, the cells come to him
                out += _flanked(place, cells, walked, ident, held, laid, placed)
            want = wants.pop() if len(wants) == 1 else None
            taken = {tuple(c) for i, c in cells.items() if i != ident} | {tuple(c) for c in held} | {tuple(c) for t in laid for c in t["cells"]}
            if want in walked and want not in taken and want != tuple(cells[ident]):
                cells[ident] = want
                out.append(ident)
    return out


def off_walk_ends(place, layer, floor, theirs):
    """Nobody is left on a cell a step trigger's script walks the player to, unless FireRed has him there: he cannot walk onto a person, so
    the scene stands still (Vermilion's sailor east of the ticket line: water on the made pier, and he was laid where the refusal walks RED).
    He goes to the nearest free floor that is no such end and no trigger line, and cuts nothing off. `floor`: the made zone's walked cells;
    `theirs`: the scripts' walks, FireRed's cells (walks.read). Changes `layer`. -> the events moved."""
    cells = {k: tuple(v) for k, v in layer.get("cells", {}).items()}
    starts = {tuple(c["at"]) for c in place.get("coords", [])}
    triggers = {v for k, v in cells.items() if k.startswith("trigger:")}
    walked_to = {tuple(e["to"]): tuple(e["from"]) for w in layer.get("walks", []) if w["actor"] == 255
                 for e in w.get("ends", ()) if tuple(e["from"]) in triggers}
    stands = {tuple(e) for w in theirs if w["actor"] == 255 for s, e in w["ends"] if tuple(s) in starts}
    lines = triggers | {tuple(c) for t in layer.get("triggers", []) for c in t["cells"]}
    moved = []
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        here = cells.get(ident)
        if here not in walked_to or tuple(n.get("at", ())) in stands:
            continue
        taken = {c for k, c in cells.items() if k != ident and not k.startswith("trigger:")}
        start = walked_to[here]
        reached = len(distances(floor - taken, start))
        for c in sorted(floor - taken - lines - set(walked_to), key=lambda c: (abs(c[0] - here[0]) + abs(c[1] - here[1]), c[1], c[0])):
            if len(distances(floor - taken - {c}, start)) >= reached - 1:
                cells[ident] = c
                layer["cells"][ident] = list(c)
                moved.append(ident)
                break
    return moved


def walk_ends_world(world, maps, theirs_of):
    """off_walk_ends over every written layer of the world, after the passes that move a person. `theirs_of(place)`: walks.read's walks.
    -> [report line]."""
    folder, out = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            data = json.load(f)
        said = len(out)
        for layer in [data] + data.get("also", []):
            path = os.path.join(world, "zones", "%s.json" % layer["zone"])
            place = maps.get(layer.get("firered"))
            if not place or not layer.get("walks") or not place.get("coords") or not os.path.exists(path):
                continue
            with open(path, encoding="utf-8") as f:
                zone = json.load(f)
            held = {tuple(c) for k in ("stands", "trees") for c in layer.get(k, [])} | {tuple(b["cell"]) for b in layer.get("blocked", [])}
            floor = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} - held
            theirs = theirs_of(place)
            moved = off_walk_ends(place, layer, floor, theirs)
            if moved:
                walks_ = [n["local_id"] for n in place.get("npcs", []) if "npc:%d" % n["local_id"] in moved]
                out.append("%s: %s moved off a cell a script walks the player to" % (layer["firered"], ", ".join(moved)))
                import walks       # walks imports this module
                walks.restand([w for w in layer["walks"] if w["actor"] in walks_], theirs, layer["cells"],
                              {n["local_id"]: tuple(n["at"]) for n in place.get("npcs", []) if "at" in n}, floor,
                              {tuple(w["at"]) for w in place.get("warps", [])})
        if len(out) > said:
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
    return out


# FireRed's Pokemon that only stand about (no script), by their graphics' names, with their numbers.
PENNED = {"SLOWPOKE": 79, "VOLTORB": 100, "CHANSEY": 113, "KANGASKHAN": 115, "LAPRAS": 131}


# FireRed's creatures by their graphics' names, with their numbers (stood.py lays no copy of Let's Go's beside one in a room).
CREATURES = dict(PENNED, PIDGEY=16, PIDGEOT=18, SPEAROW=21, FEAROW=22, PIKACHU=25, NIDORAN_F=29, NIDORAN_M=32, NIDORINO=33, CLEFAIRY=35,
                 JIGGLYPUFF=39, WIGGLYTUFF=40, MEOWTH=52, PSYDUCK=54, POLIWRATH=62, MACHOP=66, MACHOKE=67, SLOWBRO=80, DODUO=84, SEEL=86,
                 CUBONE=104, SNORLAX=143)


def creatures_world(world, maps):
    """Each layer of `world` names the numbers of the creatures FireRed has in its place (`creatures`), for stood.py."""
    folder = os.path.join(world, "layers")
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            data = json.load(f)
        changed = False
        for layer in [data] + data.get("also", []):
            npcs = (maps.get(layer.get("firered")) or {}).get("npcs", [])
            here = sorted({CREATURES[g] for g in (str(n.get("graphics", "")).replace("OBJ_EVENT_GFX_", "") for n in npcs) if g in CREATURES})
            if here:
                layer["creatures"], changed = here, True
        if changed:
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))


def scenery_pokemon(place):
    """[(number, "npc:<id>")] of FireRed's Pokemon of this place that only stand about."""
    found = [(PENNED.get(str(n.get("graphics", "")).replace("OBJ_EVENT_GFX_", "")), n) for n in place.get("npcs", [])]
    return [(number, "npc:%d" % n["local_id"]) for number, n in found if number and n.get("script") == "0x0"]


def penned_world(world, maps):
    """Out of doors, where Let's Go has a pen of its kind, FireRed's scenery Pokemon stands in it, and Let's Go's own is not drawn there as
    well (stood.py leaves a spot FireRed's is laid on; one the maker has stood already is taken out of the zone). -> [report line]."""
    folder, out = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            data = json.load(f)
        moved = 0
        for layer in [data] + data.get("also", []):
            place = maps.get(layer.get("firered"))
            path = os.path.join(world, "zones", "%s.json" % layer["zone"])
            if not place or place.get("indoor") or not os.path.exists(path):
                continue
            with open(path, encoding="utf-8") as f:
                zone = json.load(f)
            gone = []
            for number, ident in scenery_pokemon(place):
                if ident not in layer.get("cells", {}):
                    continue
                here = layer["cells"][ident]
                pens = [s for s in zone.get("spots", []) if s not in gone
                        and (s.get("pokemon") or s["kind"] == "helper" and s.get("model")) == "pm%04d_00" % number]
                if not pens:
                    continue
                pen = min(pens, key=lambda s: abs(s["cell"][0] - here[0]) + abs(s["cell"][1] - here[1]))
                layer["cells"][ident] = list(pen["cell"])
                if pen["kind"] == "helper":
                    gone.append(pen)
                    layer.get("spots", {}).pop(ident, None)
                else:
                    layer.setdefault("spots", {})[ident] = pen["id"]
                moved += 1
            if gone:
                zone["spots"] = [s for s in zone["spots"] if s not in gone]
                with open(path, "w", encoding="utf-8", newline="\n") as f:
                    json.dump(zone, f, separators=(",", ":"))
        if moved:
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
            out.append("%s: %d of FireRed's Pokemon stand in Let's Go's pens" % (name[:-5], moved))
    return out
