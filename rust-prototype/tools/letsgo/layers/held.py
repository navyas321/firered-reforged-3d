"""The walk by what is held: at each step of the story only the moves, keys and badges held by then open their ways. FireRed's own grid is
the answer; the plan's grid is walked by the same rules. A thing reached on the plan before FireRed reaches it (a way round a gate) and a
thing FireRed reaches that the plan does not are both faults."""
import re

import anchors
import gates as gates_of
import ledges as fr_drops
import lines
import collections

import boulders
import checks
import zone_form

# the story's order: what each step adds to what is held (the beats of src/story_smoke*.rs)
STAGES = [("the start", []), ("the Pokedex", ["dex"]), ("BROCK's badge", ["badge1"]), ("MISTY's badge", ["badge2"]), ("the S.S. ticket", ["ticket"]),
          ("CUT and the bicycle", ["cut", "bike"]), ("SURGE's badge", ["badge3"]), ("the LIFT KEY", ["liftkey"]), ("the SILPH SCOPE", ["scope"]),
          ("ERIKA's badge", ["badge4"]), ("the POKE FLUTE", ["flute"]), ("KOGA's badge and SURF", ["badge5", "surf"]),
          ("STRENGTH", ["strength"]), ("the tea", ["tea"]), ("the CARD KEY", ["cardkey"]), ("Silph freed", ["silph"]),
          ("SABRINA's badge", ["badge6"]), ("the SECRET KEY", ["secretkey"]), ("BLAINE's badge", ["badge7"]),
          ("the islands and ROCK SMASH", ["ferry", "smash"]), ("GIOVANNI's badge", ["badge8"]), ("the Hall of Fame", ["champion", "waterfall"])]
THINGS = {"OBJ_EVENT_GFX_CUT_TREE": "cut", "OBJ_EVENT_GFX_ROCK_SMASH_ROCK": "smash", "OBJ_EVENT_GFX_PUSHABLE_BOULDER": "strength",
          "OBJ_EVENT_GFX_SNORLAX": "flute"}
# people who stand in a way until the story moves them: by their flag, or by their script's name
THINGS_ONLY = ("cut", "smash", "strength")  # no person: a gate is judged with these gone
FLAGS = {"FLAG_HIDE_SAFFRON_ROCKETS": "silph", "FLAG_HIDE_CERULEAN_ROCKET": "ticket", "FLAG_HIDE_CERULEAN_CAVE_GUARD": "champion"}
PEOPLE = {"CeruleanCity_EventScript_Policeman": "ticket"}
# the flag that ends a posting (walks.posted_until) -> the beat of STAGES it is set with: FLAG_RESCUED_MR_FUJI, for the Poke Flute
UNTIL = {0x23C: "flute"}
BADGES = ["Boulder", "Cascade", "Thunder", "Rainbow", "Soul", "Marsh", "Volcano", "Earth"]
TRIGGERS = [(r"RoadBlocked|TutorialTrigger", "dex"), (r"GymGuideTrigger", "badge1"), (r"_EventScript_GuardTrigger", "tea"),
            (r"CheckTicket", "ticket"), (r"NeedBike", "bike"), (r"MarowakGhost", "scope")]
INTO = {"viridian_gym": "badge7", "cinnabar_gym": "secretkey"}  # doors shut by a script
GATES = [(r"^silph_co_", "cardkey"), (r"^victory_road_", "strength")]  # set-tile gates that need something; the rest open by hand
LIFTS = {"rocket_hideout_elevator": "liftkey", "silph_co_elevator": None, "celadon_dept_store_elevator": None, "trainer_tower_elevator": None}
STEPS = ((0, 1), (0, -1), (1, 0), (-1, 0))


def stands(npc, held):
    """Where this one stands in the way: where the place's OnTransition posts him (`posted`, walks.posted) while his need is not held and
    the flag that ends the posting (`until`) is not set."""
    over = needs(npc) in held or UNTIL.get(npc.get("until")) in held
    return tuple(npc["at"] if over else npc.get("posted", npc["at"]))


def fixtures(place, layer):
    """The cells of people who stand for good (no flag takes them, no walk of theirs or of the layer's moves them): nobody walks there, so
    nothing beside is met from them."""
    walkers = {w.get("actor") for w in layer.get("walks", []) if w.get("kind") != "still"}
    out = set()
    for n in place.get("npcs", []):
        at = layer["cells"].get("npc:%d" % n["local_id"])
        moves = any(word in str(n.get("movement", "")) for word in ("WANDER", "WALK", "PACE"))
        if at and not (needs(n) or moves or n["local_id"] in walkers or str(n.get("flag", "0")) != "0" or str(n.get("graphics", "")).endswith(("_ITEM_BALL", "PUSHABLE_BOULDER"))):
            out.add(tuple(at))
    return out


def round_ways(place, maps, held=None):
    """The doors of `place` that FireRed joins through a house or gate house, outside the place (walked inside from one door to the other: a house
    of two corridors joins each corridor's own): {warp: {the others}}. A door whose step is shut by one not yet moved (`held`) leads nowhere."""
    posts = set() if held is None else {stands(n, held) for n in place.get("npcs", []) if needs(n) and needs(n) not in held}
    houses = {}
    for w in place.get("warps", []):
        x, y = w["at"]
        if w["map"] != place.get("id") and w["map"] in maps and w.get("to") is not None and not posts & {(x, y), (x, y + 1)}:
            houses.setdefault(w["map"], []).append(("warp:%d,%d" % (x, y), tuple(w["to"])))
    out = {}
    for name, doors in houses.items():
        house = maps[name]
        width = len(house["tiles"][0])
        floor = {(i % width, i // width) for i, c in enumerate(house["cells"]) if not (c >> 10) & 3} | {at for _, at in doors}
        if held is not None:      # who stands there stands in the way, as on the place itself: a floor's boulders part its ladders
            floor -= {stands(n, held) for n in house.get("npcs", []) if needs(n) and needs(n) not in held}
        for door, at in doors:
            seen, todo = {at}, [at]
            for x, y in todo:
                for dx, dy in STEPS:
                    n = (x + dx, y + dy)
                    if n in floor and n not in seen:
                        seen.add(n)
                        todo.append(n)
            joined = {other for other, there in doors if other != door and there in seen}
            if joined:
                out[door] = joined
    return out


def needs(npc):
    """What moves this person or thing out of the way, or None: it does not stand in one."""
    got = THINGS.get(npc.get("graphics")) or FLAGS.get(npc.get("flag")) or PEOPLE.get(npc.get("script"))
    return got


def line_needs(script):
    badge = re.search(r"(%s)BadgeGuard" % "|".join(BADGES), script or "")
    if badge:
        return "badge%d" % (BADGES.index(badge.group(1)) + 1)
    return next((n for pattern, n in TRIGGERS if re.search(pattern, script or "")), None)


def gate_needs(place):
    return next((n for pattern, n in GATES if re.search(pattern, place)), None)


def reach(grids, edges, seeds):
    """`grids`: area -> (walked, ledges); `edges`: area -> [(cells, to area, to cell)], a way taken by standing on or beside one of the cells;
    `seeds`: [(area, cell)]. -> area -> the cells walked to."""
    out, todo, taken = {}, list(seeds), set()
    while todo:
        area, cell = todo.pop()
        if area not in grids:
            continue
        got = out.setdefault(area, {})
        if cell in got:
            continue
        walked, ledges = grids[area]
        got.update(anchors.distances(walked, cell, ledges))
        for i, (cells, to, at) in enumerate(edges.get(area, ())):
            if (area, i) not in taken and any(anchors._met(got, c) < anchors.FAR for c in cells):
                taken.add((area, i))
                todo.append((to, at))
    return out


def met(far, area, cell):
    """`cell`: a cell, or the cells of a shut guard's line, met at any of them."""
    return any(anchors._met(far.get(area, {}), c) < anchors.FAR for c in (cell if isinstance(cell, frozenset) else (cell,)))


def fr_world(maps, gates, held):
    """FireRed's own places by what is held. `gates`: place -> its gate cells (FireRed's). -> (grids, edges, events (place, id) -> (area, cell))."""
    grids, edges, events, lift_floors = {}, {}, {}, {}
    for name, place in maps.items():
        walked, ledges = zone_form.fr_grid(place)
        width = len(place["tiles"][0])
        if "surf" not in held and "terrains" in place:
            walked = {c for c in walked if not place["terrains"][c[1] * width + c[0]] & 2}
        if gate_needs(name) in held or not gate_needs(name):
            walked = walked | gates.get(name, set())
        else:
            walked = walked - gates.get(name, set())
        shut = {stands(n, held) for n in place.get("npcs", []) if needs(n) and needs(n) not in held}
        line = {tuple(t["at"]) for t in place.get("coords", []) if line_needs(t.get("script")) and line_needs(t.get("script")) not in held}
        # who stands beside a line closes the way's last cell (checks.closers: Pewter's guide)
        shut |= line | {tuple(n["at"]) for n in place.get("npcs", []) if any(abs(n["at"][0] - x) + abs(n["at"][1] - y) == 1 for x, y in line)}
        for t in place.get("coords", []):
            if tuple(t["at"]) in line:
                shut |= checks.closers(place, [{"at": tuple(t["at"]), "kind": "trigger"}])
        grids[name] = (walked - shut, ledges)
        for e in anchors.events(place):
            events[(name, e["id"])] = (name, e["at"])
        for n in place.get("npcs", []):  # FireRed talks across its own counter
            if not str(n.get("graphics", "")).endswith(("_CLERK", "_NURSE")):
                continue
            for dx, dy in STEPS:
                x, y = n["at"][0] + dx, n["at"][1] + dy
                far = (x + dx, y + dy)
                if 0 <= x < width and 0 <= y < len(place["tiles"]) and place["behaviors"][y * width + x] == anchors.COUNTER and far in grids[name][0]:
                    events[(name, "npc:%d" % n["local_id"])] = (name, far)
        for w in place.get("warps", []):
            if INTO.get(w["map"]) and INTO[w["map"]] not in held:
                continue
            if w["map"] in LIFTS:
                lift_floors.setdefault(w["map"], []).append((name, tuple(w["at"])))
            edges.setdefault(name, []).append(([tuple(w["at"])], w["map"], tuple(w.get("to") or (0, 0))))
    for name, place in maps.items():
        for c in place.get("connections", []):
            other = maps.get(c["map"])
            if not other or c.get("direction") not in ("up", "down", "left", "right"):
                continue
            w, h = len(place["tiles"][0]), len(place["tiles"])
            ow, oh = len(other["tiles"][0]), len(other["tiles"])
            off = int(c.get("offset") or 0)
            for i in range(w if c["direction"] in ("up", "down") else h):
                here, there = {"up": ((i, 0), (i - off, oh - 1)), "down": ((i, h - 1), (i - off, 0)),
                               "left": ((0, i), (ow - 1, i - off)), "right": ((w - 1, i), (0, i - off))}[c["direction"]]
                if here in grids[name][0] and there in grids[c["map"]][0]:
                    edges.setdefault(name, []).append(([here], c["map"], there))
    _lifts(edges, lift_floors, held)
    return grids, edges, events


def _lifts(edges, floors, held):
    """A lift sets one out on any floor that has a door into it."""
    for lift, doors in floors.items():
        if LIFTS[lift] and LIFTS[lift] not in held:
            continue
        for floor, at in doors:
            edges.setdefault(lift, []).extend([([c], floor, at) for c, _, _ in edges.get(lift, [])][:1])


def _flow(ledges, layers, climbs):
    """A zone's one-way cells with its currents as the game carries them: the layers' `currents` (FireRed's own), not the zone's unconfirmed
    movers. A waterfall pushes south until it can be climbed."""
    out = anchors.Ledges(ledges)
    out.walls = getattr(ledges, "walls", set())
    for act in (a for layer in layers for a in layer.get("acts", [])):
        way = zone_form.FR_LEDGES.get(act["behavior"])
        if way:  # a ledge the layer lays (a blocked cell that answers as FireRed's)
            out[tuple(act["cell"])] = way
    out.movers = {c: v for c, v in getattr(ledges, "movers", {}).items() if v[1] != "current"}
    for x, z, way in (c for layer in layers for c in layer.get("currents", [])):
        if way != "waterfall" or not climbs:
            out.movers[(x, z)] = ({"north": (0, -1), "south": (0, 1), "east": (1, 0), "west": (-1, 0), "waterfall": (0, 1)}[way], "current")
    return out


FLAG_NEEDS = {0x234: "ticket", 0x54: "flute", 0x80: "flute"}  # a gate row on this flag stands until the beat is held (FLAG_GOT_SS_TICKET, FLAG_HIDE_ROUTE_16_SNORLAX)


def flag_shut(gates, held):
    """The cells of the gate rows that stand on a beat's flag not yet held."""
    return {tuple(c) for g in gates if any(FLAG_NEEDS.get(o.get("flag"), "") not in ("", *held) for o in g.get("opens", [])) for c in g["cells"]}


def plan_world(maps, zones, layers, held):
    """The plan's zones by what is held. `zones`: id -> made file; `layers`: [layer, its `also` among them], each with `zone` and `firered`."""
    grids, edges, events, lift_floors = {}, {}, {}, {}
    by_zone = {}
    for layer in layers:
        by_zone.setdefault(layer["zone"], []).append(layer)
    place_of = {zone: found[0]["firered"] for zone, found in by_zone.items()}
    made = {name: zone_form.zone(data) for name, data in zones.items()}
    cell_of = {}
    for layer in layers:
        for ident, cell in layer["cells"].items():
            cell_of[(layer["firered"], ident)] = (layer["zone"], tuple(cell))
    for name, z in made.items():
        walked = z["walked"] | (z["water"] if "surf" in held else set())
        shut = set()
        for layer in by_zone.get(name, []):
            place = maps.get(layer["firered"])
            walked = walked | {tuple(c) for c in layer.get("land", [])}  # FireRed's land, made in Let's Go's sea
            walked = walked | {tuple(c) for c in layer.get("open", []) if "surf" in held or tuple(c) not in z["water"]}
            shut |= {tuple(b["cell"]) for b in layer.get("blocked", [])}
            if "cut" not in held:
                shut |= {tuple(c) for c in layer.get("trees", [])}
            gate = {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
            need = gate_needs(layer["firered"])
            walked = walked | gate if need in held or not need else walked - gate
            shut |= flag_shut(layer.get("gates", []), held)
            if not place:
                continue
            for n in place.get("npcs", []):
                at = layer["cells"].get("npc:%d" % n["local_id"])
                if at and needs(n) and needs(n) not in held:
                    shut.add(tuple(at))
            scripts = {"trigger:%d,%d" % tuple(t["at"]): t.get("script") for t in place.get("coords", [])}
            for line in layer.get("triggers", []):
                wanted = [line_needs(scripts.get(e)) for e in line["events"]]
                if any(n and n not in held for n in wanted):
                    shut |= {tuple(c) for c in line["cells"]}
            for ident, script in scripts.items():
                if line_needs(script) and line_needs(script) not in held and ident in layer["cells"]:
                    shut.add(tuple(layer["cells"][ident]))
            # who stands beside a shut line closes its last cell, as in FireRed's walk (fr_world: checks.closers)
            line_cells = {tuple(t["at"]) for t in place.get("coords", []) if line_needs(t.get("script")) and line_needs(t.get("script")) not in held}
            beside = {tuple(n["at"]) for n in place.get("npcs", []) if any(abs(n["at"][0] - x) + abs(n["at"][1] - y) == 1 for x, y in line_cells)}
            for t in place.get("coords", []):
                if tuple(t["at"]) in line_cells:
                    beside |= checks.closers(place, [{"at": tuple(t["at"]), "kind": "trigger"}])
            for n in place.get("npcs", []):
                at = layer["cells"].get("npc:%d" % n["local_id"])
                if at and tuple(n["at"]) in beside:
                    shut.add(tuple(at))
        grids[name] = (walked - shut, _flow(z["ledges"], by_zone.get(name, []), "waterfall" in held))
    for (place, ident), where in cell_of.items():
        events[(place, ident)] = where
    for layer in layers:  # the game fires a line's cell k with lines.event_of's event (world_layer.rs line_event): met on its own share
        for line in layer.get("triggers", []):
            for e, ident in enumerate(line["events"]):
                mine = frozenset(tuple(c) for k, c in enumerate(line["cells"]) if lines.event_of(k, len(line["events"]), len(line["cells"])) == e)
                if mine and (layer["firered"], ident) in events:
                    events[(layer["firered"], ident)] = (layer["zone"], mine)
    for layer in layers:  # a clerk or a nurse is talked to across the counter before them (world_layer.rs `counters`)
        for n in maps.get(layer["firered"], {}).get("npcs", []):
            at = layer["cells"].get("npc:%d" % n["local_id"])
            if not at or not str(n.get("graphics", "")).endswith(("_CLERK", "_NURSE")):
                continue
            walked = grids[layer["zone"]][0]
            for dx, dz in STEPS:
                mid, far = (at[0] + dx, at[1] + dz), (at[0] + 2 * dx, at[1] + 2 * dz)
                if mid not in walked and far in walked:
                    key = (layer["firered"], "npc:%d" % n["local_id"])
                    was = events[key][1]  # beside them still counts: across the counter is one more place to stand
                    events[key] = (layer["zone"], (was if isinstance(was, frozenset) else frozenset({was})) | {far})
    for name, z in made.items():
        for door in zones[name].get("doors", []):
            to = door["to"]
            into = place_of.get(to)
            if INTO.get(into) and INTO[into] not in held:
                continue
            cells = [tuple(c) for c in door["cells"]]
            if into in LIFTS:
                lift_floors.setdefault(into, []).append((name, tuple(door.get("arrive_back") or cells[0])))
            edges.setdefault(name, []).append((cells, to, tuple(door["arrive"])))
    for layer in layers:
        place = maps.get(layer["firered"])
        # a warp one cannot walk into is taken by its script (the Rocket Warehouse's door), on the plan as in FireRed
        scripted = {e["id"] for e in anchors.events(place) if e["kind"] == "warp" and e.get("arrival")} if place else set()
        for w in place.get("warps", []) if place else ():
            ident, back = "warp:%d,%d" % tuple(w["at"]), cell_of.get((w["map"], "warp:%d,%d" % tuple(w.get("to") or (0, 0))))
            if ident in scripted and ident in layer["cells"] and back and not (INTO.get(w["map"]) and INTO[w["map"]] not in held):
                edges.setdefault(layer["zone"], []).append(([tuple(layer["cells"][ident])], back[0], back[1]))
        for door in layer.get("doors_made", []):
            to = door["to"]
            if INTO.get(to) and INTO[to] not in held:
                continue
            warp = next((w for w in place.get("warps", []) if "warp:%d,%d" % tuple(w["at"]) == door["event"]), None) if place else None
            back = warp and cell_of.get((to, "warp:%d,%d" % tuple(warp.get("to") or (0, 0))))
            if warp and not back and to in LIFTS and to in made:  # a made lift: FireRed's grid, the cell named is its own
                back = (to, tuple(warp.get("to") or (0, 0)))
            if back:
                edges.setdefault(layer["zone"], []).append(([tuple(door["cell"])], back[0], back[1]))
                if to in LIFTS:
                    lift_floors.setdefault(back[0], []).append((layer["zone"], tuple(door["cell"])))
        for join in zones[layer["zone"]].get("joins", []) if layer is by_zone[layer["zone"]][0] else []:
            other = join["to"]
            if other not in made:
                continue
            dx, dz = join["offset"]
            rows = zones[layer["zone"]]["cells"]
            for x, z in grids[layer["zone"]][0]:
                for sx, sz in STEPS:
                    nx, nz = x + sx, z + sz
                    there = (nx - dx, nz - dz)
                    inside = 0 <= nz < len(rows) and 0 <= nx < len(rows[nz]) and rows[nz][nx] != " "
                    if not inside and there in grids[other][0]:
                        edges.setdefault(layer["zone"], []).append(([(x, z)], other, there))
    lifts = {}
    for zone, found in by_zone.items():
        if found[0]["firered"] in LIFTS:
            lifts[zone] = found[0]["firered"]
    for zone, lift in lifts.items():
        if LIFTS[lift] and LIFTS[lift] not in held:
            continue
        exits = edges.get(zone, [])[:1]
        for floor, at in lift_floors.get(lift, []) + lift_floors.get(zone, []):
            edges[zone] = edges.get(zone, []) + [(cells, floor, at) for cells, _, _ in exits]
    return grids, edges, events


def walk(fr, plan, seeds_of):
    """Every stage walked in both worlds. `fr`, `plan`: held -> (grids, edges, events); `seeds_of(world, held, events)` -> [(area, cell)].
    -> (earlier, later): (place, id) -> (the step it is first reached on the plan, FireRed's step or None), and the other way round."""
    held, reached = set(), ([], [])
    for _, adds in STAGES:
        held |= set(adds)
        for i, world in enumerate((fr, plan)):
            grids, edges, events = world(held)
            far = reach(grids, edges, seeds_of(i, held, events))
            reached[i].append({key for key, (area, cell) in events.items() if met(far, area, cell)})
    first = [{}, {}]
    for i in (0, 1):
        for n, got in enumerate(reached[i]):
            for key in got:
                first[i].setdefault(key, n)
    theirs, ours = first
    earlier = {k: (n, theirs.get(k)) for k, n in ours.items() if n < theirs.get(k, len(STAGES))}
    later = {k: (n, ours.get(k)) for k, n in theirs.items() if n < ours.get(k, len(STAGES))}
    return earlier, later


def starts(maps, layers):
    """Each laid gate's state at a new game against FireRed's: ([(place, FireRed cell)] open on the plan where FireRed's stands (EARLIER),
    those the plan shuts where FireRed's is open (LATER)). A layer's gate with no `shut` stands open."""
    earlier, later = [], []
    for layer in layers:
        place = maps.get(layer["firered"])
        if not place or not layer.get("gates"):
            continue
        walked = zone_form.fr_grid(place)[0]
        back = {(x[2], x[3]): (x[0], x[1]) for x in layer.get("named", [])}
        for gate in layer["gates"]:
            theirs = [back[tuple(c)] for c in gate["cells"] if tuple(c) in back]
            if not theirs:
                continue
            fr = gates_of.starts_shut(gate.get("opens"), any(c not in walked for c in theirs))
            if fr != bool(gate.get("shut")):
                (earlier if fr else later).append((layer["firered"], theirs[0]))
    return earlier, later


def story_leaks(maps, zones, layers):
    """Each FireRed trigger line that parts two ways of its place, its scene walked round on the zone: from the one way to the other with
    the line's cells shut. -> [{"place", "line", "layer", "sources", "sinks", "floor", "shut"}], one a line."""
    out = []
    for layer in layers:
        name = layer["firered"]
        place, data = maps.get(name), zones.get(layer["zone"])
        if not place or data is None or not place.get("coords") or not place.get("warps"):
            continue
        zone = zone_form.zone(data)
        walked = (zone["walked"] | zone["water"]) - {tuple(b["cell"]) for b in layer.get("blocked", [])}
        fr, ledges = zone_form.fr_grid(place)
        cells = {k: tuple(v) for k, v in layer["cells"].items()}
        ways = {"warp:%d,%d" % tuple(w["at"]): ([tuple(w["at"])], ["warp:%d,%d" % tuple(w["at"])]) for w in place["warps"]}
        ways = {k: (theirs, [cells[k]]) for k, (theirs, _) in ways.items() if k in cells}
        for side, (theirs, ours) in checks.joins(place, zone, fr, walked, tuple(place["warps"][0]["at"]), ledges).items():
            ways[side] = (sorted(theirs), sorted(ours))
        met = lambda far, at, floor: at in far if at in floor else anchors._met(far, at) < anchors.FAR
        for line in checks._lines(anchors.events(place)):
            if line[0]["kind"] != "trigger" or not all(e["id"] in cells for e in line):
                continue
            ident = min(e["id"] for e in line)
            laid = next((t["cells"] for t in layer.get("triggers", []) if line[0]["id"] in t["events"]), None)
            shut = {tuple(c) for c in laid} if laid else {cells[e["id"]] for e in line}
            theirs_shut = checks.closers(place, line)
            theirs = fr - checks.felled(place, line)
            stood = [cells.get("npc:%d" % n["local_id"]) for n in place.get("npcs", []) if tuple(n["at"]) in theirs_shut]
            shut |= {c for c in stood if c and any(abs(c[0] - x) + abs(c[1] - y) == 1 for x, y in shut)}
            found = None
            for a, (from_fr, from_zone) in sorted(ways.items()):
                if found or from_fr[0] in theirs_shut:
                    continue
                full = anchors.distances(theirs, from_fr[0], ledges)
                cut = anchors.distances(theirs - theirs_shut, from_fr[0], ledges)
                far = {}
                for start in (c for c in from_zone if c not in shut):
                    far.update(anchors.distances(walked - shut, start, zone["ledges"]))
                for b, (to_fr, to_zone) in sorted(ways.items()):
                    if b != a and (b.startswith("the ") or not checks.felled(place, line)) and any(met(full, c, fr) for c in to_fr) and not any(met(cut, c, fr) for c in to_fr) and any(met(far, c, walked) for c in to_zone):
                        found = {"place": name, "line": ident, "layer": layer, "sources": [c for c in from_zone if c not in shut],
                                 "sinks": [c for c in to_zone], "floor": walked, "shut": shut,
                                 "jumps": [((c[0] - d[0], c[1] - d[1]), (c[0] + d[0], c[1] + d[1])) for c, d in zone["ledges"].items()]}
                        out.append(found)
                        break
    return out


def refused(zones, layers):
    """The zones the game leaves out (world_zone.rs), which show FireRed's old map that no walking edge joins to a made one: -> [(zone, why)].
    A zone with no door and no FireRed place is nobody's way."""
    opens = collections.Counter(layer["zone"] for layer in layers for _ in layer.get("open", []))
    ours = {layer["zone"] for layer in layers}
    out = []
    for name, data in zones.items():
        cells = data.get("cells", [])
        at = lambda x, y: cells[y][x] if 0 <= y < len(cells) and 0 <= x < len(cells[y]) else " "
        if any(at(*c) not in ".~" for door in data.get("doors", []) for c in door["cells"]):
            out.append((name, "a door on a cell that is neither walked nor water"))
        elif (name in ours or data.get("doors")) and not opens[name] and not any(c in "." for row in cells for c in row):
            out.append((name, "no cell of it is walked"))
    return sorted(out)


def lost_doors(zones, layers):
    """The doors that lead to no zone (the game drops one without a word) or arrive on a wall: -> [(door, why)]."""
    opened = {(layer["zone"],) + tuple(c) for layer in layers for c in layer.get("open", [])}
    out = []
    for data in zones.values():
        for door in data.get("doors", []):
            to, (x, y) = zones.get(door["to"]), door.get("arrive", (0, 0))
            if to is None:
                out.append((door["id"], "leads to no zone: %s" % door["to"]))
            elif "arrive" in door and (door["to"], x, y) not in opened and not (0 <= y < len(to["cells"]) and 0 <= x < len(to["cells"][y]) and to["cells"][y][x] in ".~^v<>"):
                out.append((door["id"], "arrives on a wall of %s" % door["to"]))
    return sorted(out)


def holders(place, kind, cells):
    """Who of the layer holds a way that `kind` opens. A puzzle's boulders hold none."""
    return sorted({"npc:%d" % n["local_id"] for n in place.get("npcs", []) if needs(n) == kind and "npc:%d" % n["local_id"] in cells} - puzzle_stones(place))


def puzzle_stones(place):
    """The boulders of a place with a floor switch or a hole: they stand where their push way starts and no gate moves them. One with a
    hide flag is not there until it is dropped from the floor above (Seafoam B4F's, moved as holders, ringed ARTICUNO in rock)."""
    goals = boulders.HOLE in place.get("behaviors", ()) or any("Switch" in (c.get("script") or "") for c in place.get("coords", []))
    return {"npc:%d" % n["local_id"] for n in place.get("npcs", []) if (goals or n.get("flag", "0") != "0") and n.get("graphics", "").endswith("PUSHABLE_BOULDER")}


def puzzles(maps, zones, layers):
    """Each STRENGTH puzzle FireRed's grid solves and the zone's floor does not, with whoever stands on it: -> [(place, FireRed's switches and
    holes reached, the zone's)]. A barrier counts as open: the switches open them."""
    out = []
    for layer in layers:
        place, data = maps.get(layer["firered"]), zones.get(layer["zone"])
        stones = [n for n in place.get("npcs", []) if n.get("graphics", "").endswith("PUSHABLE_BOULDER")] if place else []
        if not stones or data is None:
            continue
        stand = [n for n in place["npcs"] if not n.get("graphics", "").endswith(("PUSHABLE_BOULDER", "_ITEM_BALL")) and n.get("flag", "0") == "0"]
        width = len(place["tiles"][0])
        fr = zone_form.fr_grid(place)[0] - {tuple(n["at"]) for n in stand} - {(i % width, i // width) for i, t in enumerate(place.get("terrains", [])) if t & 2}
        goals = {"switch %d,%d" % tuple(c["at"]): tuple(c["at"]) for c in place.get("coords", []) if "Switch" in (c.get("script") or "")}
        goals.update({"hole %d,%d" % (i % width, i // width): (i % width, i // width) for i, b in enumerate(place["behaviors"]) if b == boulders.HOLE})
        cells = {k: tuple(v) for k, v in layer["cells"].items()}
        around = lambda found: found + [(x + dx, y + dy) for x, y in found for dx, dy in STEPS]
        theirs = boulders.solve(fr, [tuple(n["at"]) for n in stones], goals, around([tuple(w["at"]) for w in place.get("warps", [])]))
        zone = zone_form.zone(data)
        floor = (zone["walked"] | {tuple(c) for c in layer.get("open", [])}) - {tuple(b["cell"]) for b in layer.get("blocked", [])}
        floor |= {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
        floor -= {tuple(c) for c in layer.get("stands", [])} | {cells["npc:%d" % n["local_id"]] for n in stand if "npc:%d" % n["local_id"] in cells}
        mine = [cells["npc:%d" % n["local_id"]] for n in stones if "npc:%d" % n["local_id"] in cells]
        holes = {"%d" % k: tuple(a["cell"]) for k, a in enumerate(layer.get("acts", [])) if a["behavior"] in (boulders.HOLE, boulders.BUTTON)}
        got = boulders.solve(floor, mine, holes, around([cells[i] for i in ("warp:%d,%d" % tuple(w["at"]) for w in place.get("warps", [])) if i in cells]))
        if len(got) < len(theirs):
            out.append((layer["firered"], len(theirs), len(got)))
    return out


def _beat(need):
    """The step of the story's order that brings `need` (STAGES)."""
    return next(i for i, (_, adds) in enumerate(STAGES) if need in adds)


def order(maps, zones, layers):
    """The whole world walked from Pallet's two doors (and every harbour once there is a ferry; Fly left out). -> (earlier, later) as `walk`
    gives them; those nobody talks to and who see nobody need no way."""
    gates = {}
    for layer in layers:
        back = {(x[2], x[3]): (x[0], x[1]) for x in layer.get("named", [])}
        gates.setdefault(layer["firered"], set()).update(back[tuple(c)] for g in layer.get("gates", []) for c in g["cells"] if tuple(c) in back)
    laid = {layer["firered"] for layer in layers}
    cellof = {(layer["firered"], i): (layer["zone"], tuple(c)) for layer in layers for i, c in layer["cells"].items()}
    ports = [p for p in laid if p.endswith("_harbor") or (p.endswith("_island") and p.split("_")[0] in ("one", "two", "three", "four", "five", "six", "seven"))]

    def seeds(world, held, events):
        out = []
        for name in ["pallet"] + (sorted(ports) if "ferry" in held else []):
            for w in maps.get(name, {}).get("warps", [])[:2]:
                ident = "warp:%d,%d" % tuple(w["at"])
                if world == 0:
                    out.append((name, tuple(w["at"])))
                elif (name, ident) in cellof:
                    out.append(cellof[(name, ident)])
        return out

    got = walk(lambda held: fr_world({k: v for k, v in maps.items() if k in laid}, gates, held), lambda held: plan_world(maps, zones, layers, held), seeds)
    mute = {(n, "npc:%d" % p["local_id"]) for n in maps for p in maps[n].get("npcs", []) if p.get("script") == "0x0" and not int(p.get("trainer_sight") or 0)}
    return tuple({key: step for key, step in half.items() if key not in mute} for half in got)


def late(maps, zones, layers):
    """What the layers' plan reaches later than FireRed, or never. -> {(place, id): (FireRed's step, the plan's step or None)}."""
    return order(maps, zones, layers)[1]


def gate_faults(maps, zones, layers):
    """One line for each thing the plan reaches in an earlier step of the story than FireRed does: a tree, guard or line walked round. What
    FireRed's own walk never reaches (our own people, scenery) is not asked; nor is a gate that opens by hand (open in both walks)."""
    steps = [s[0] for s in STAGES]
    # a step's line is where the walk is stopped, not a thing past it; a sign laid on a card key door's cell is read from outside
    doors = {(l["firered"], "sign:%d,%d" % (x[0], x[1])) for l in layers if gate_needs(l["firered"])
             for x in l.get("named", []) if [x[2], x[3]] in [c for g in l.get("gates", []) for c in g["cells"]]}
    return ["GAME FAULT gate walked round: %s %s reached at '%s' (FireRed: '%s')" % (place, ident, steps[ours], steps[theirs])
            for (place, ident), (ours, theirs) in sorted(order(maps, zones, layers)[0].items())
            if theirs is not None and not ident.startswith("trigger:") and (place, ident) not in doors]


def switch_faults(maps, zones, layers):
    """One line for each thing a way in of a place reaches on the made world, with its switch gates as that state shuts them (every
    switch at its start, then each one pressed), that FireRed does not reach in that state: that state's gate parts nothing."""
    out, everything = [], {a for _, adds in STAGES for a in adds}
    for layer in layers:
        name, place = layer["firered"], maps.get(layer["firered"])
        flags = sorted({o["flag"] for g in layer.get("gates", []) for o in g.get("opens", []) if "flag" in o})
        if not place or not flags:
            continue
        back = {(n[2], n[3]): (n[0], n[1]) for n in layer.get("named", [])}
        for pressed in (None, *flags):
            open_now = lambda g: all((o["flag"] == pressed) == o["set"] for o in g.get("opens", []) if "flag" in o)
            ours_shut = {tuple(c) for g in layer["gates"] if g.get("opens") and not open_now(g) for c in g["cells"]}
            every = {tuple(c) for g in layer["gates"] for c in g["cells"]}
            fr_grids, fr_edges, fr_events = fr_world({name: place}, {}, everything)
            walked, ledges = fr_grids[name]
            fr_grids[name] = ((walked | {back[c] for c in every if c in back}) - {back[c] for c in ours_shut if c in back}, ledges)
            mine = [x for x in layers if x["zone"] == layer["zone"]]
            grids, edges, events = plan_world(maps, {layer["zone"]: zones[layer["zone"]]}, mine, everything)
            floor, drops = grids[layer["zone"]]
            grids[layer["zone"]] = (floor - ours_shut, drops)
            for w in place.get("warps", []):
                way = "warp:%d,%d" % tuple(w["at"])
                if way not in layer["cells"]:
                    continue
                theirs = reach(fr_grids, {name: [e for e in fr_edges.get(name, []) if e[1] == name]}, [(name, tuple(w["at"]))])
                ours = reach(grids, edges, [(layer["zone"], tuple(layer["cells"][way]))])
                early = sorted(i for (p, i), (a, c) in events.items() if p == name and met(ours, a, c)
                               and (p, i) in fr_events and not met(theirs, *fr_events[(p, i)]))
                if early:
                    state = "no switch pressed" if pressed is None else "switch %d pressed" % pressed
                    out.append("GAME FAULT gate parts nothing: %s from %s, %s: %s" % (name, way, state, " ".join(early)))
    return out


if __name__ == "__main__":  # python held.py <world folder> <data folder>
    import sys

    import things

    _, maps, zones, layers = things.read(sys.argv[1], sys.argv[2])
    found = gate_faults(maps, zones, layers)
    print("\n".join(found + ["gate walked round: %d" % len(found)]))
    parts = switch_faults(maps, zones, layers)
    print("\n".join(parts + ["gate parts nothing: %d" % len(parts)]))


def live_cells(maps, gates, held):
    """FireRed's cells walked to from some door of its world with everything held: what is not (border scenery) is no way and no ground."""
    grids, edges, _ = fr_world(maps, gates, held)
    seeds = [(name, c) for name, place in maps.items() for w in place.get("warps", [])
             for c in [(w["at"][0], w["at"][1]), *((w["at"][0] + dx, w["at"][1] + dy) for dx, dy in STEPS)] if c in grids[name][0]]
    return {name: set(far) for name, far in reach(grids, edges, seeds).items()}


def _grounds(cells, walked):
    """`cells` in groups by the ground of `walked` they lie on."""
    groups, left = [], set(cells)
    while left:
        start = min(left)
        seen, todo = {start}, [start]
        while todo:
            x, z = todo.pop()
            for dx, dz in STEPS:
                n = (x + dx, z + dz)
                if n in walked and n not in seen:
                    seen.add(n)
                    todo.append(n)
        groups.append(left & seen)
        left -= seen
    return groups


def side_ways(place, layer, side, theirs, ours, walked, live):
    """One way for each ground of FireRed's that a side's live cells lie on: {name: (FireRed's cells, the zone's)}. A zone's cell goes to the
    ground it stands for, else to the nearest live stretch along the side."""
    import close

    groups = _grounds([c for c in theirs if c in live], walked) or ([set(theirs)] if theirs else [])
    if len(groups) < 2:
        return {"the %s join" % side: (sorted(groups[0]) if groups else [], sorted(ours))}
    along = 1 if side in ("east", "west") else 0
    groups.sort(key=lambda g: min(c[along] for c in g))
    stand, mine = close.stands_for(place, layer), [[] for _ in groups]
    for cell in sorted(ours):
        fr = stand(cell)
        hit = next((i for i, g in enumerate(groups) if fr in g), None)
        if hit is None:
            at = (fr or cell)[along]
            hit = min(range(len(groups)), key=lambda i: min(abs(c[along] - at) for c in groups[i]))
        mine[hit].append(cell)
    return {"the %s join %d" % (side, min(c[along] for c in g)): (sorted(g), mine[i]) for i, g in enumerate(groups)}


def leaks(maps, zones, layers, gates, cases=None, later=False):
    """Each gate of a place alone, shut with all else held: what FireRed does not reach from one of the place's ways and the plan does.
    -> {(place, need): ["<way> reaches <thing>"]}. A way is a door or a join; the plan is walked on the place's own zone."""
    everything = {a for _, adds in STAGES for a in adds}
    out = {}
    alive = live_cells(maps, gates, everything)
    for layer in layers:
        name, zone = layer["firered"], layer["zone"]
        place = maps.get(name)
        if not place:
            continue
        kinds = {needs(n) for n in place.get("npcs", [])} | {line_needs(t.get("script")) for t in place.get("coords", [])}
        if gate_needs(name) and layer.get("gates"):
            kinds.add(gate_needs(name))
        for kind in sorted(k for k in kinds if k):
            have = everything - {kind}
            # a gate from before SURF is judged on foot: the water way round it is not there yet, in FireRed or here
            if _beat(kind) < _beat("surf"):
                have.discard("surf")
            if kind == "ticket":  # nor is CUT held yet at the S.S. ticket (the next beat): its tree still parts Cerulean's two sides
                have.discard("cut")
            mine = [x for x in layers if x["zone"] == zone]
            fr_grids, fr_edges, fr_events = fr_world({name: place}, gates, have)
            # FireRed's own pads within the place (Silph Co's) lead on there as the zone's doors to itself do here
            fr_own = {name: [e for e in fr_edges.get(name, []) if e[1] == name]}
            grids, edges, events = plan_world(maps, {zone: zones[zone]}, mine, have)
            walked, ledges = fr_grids[name]
            ground, plan_ledges = grids[zone]
            # the cell of a person who goes only with a later beat is no floor to reach from at this gate's (Route 12's Snorlax, when Cut is new)
            ground = ground - {tuple(layer["cells"]["npc:%d" % n["local_id"]]) for n in place.get("npcs", [])
                               if needs(n) and needs(n) not in THINGS_ONLY and _beat(needs(n)) > _beat(kind) and "npc:%d" % n["local_id"] in layer["cells"]}
            grids[zone] = (ground, plan_ledges)
            own = {zone: [e for e in edges.get(zone, []) if e[1] == zone]}
            ways = {}
            for w in place.get("warps", []):
                ident = "warp:%d,%d" % tuple(w["at"])
                if (name, ident) in events:
                    ways[ident] = ([tuple(w["at"])], [events[(name, ident)][1]])
            sides = {"up": "north", "down": "south", "left": "west", "right": "east"}
            joined = {j["side"] for j in zones[zone].get("joins", [])}
            width = max(len(r) for r in zones[zone]["cells"])
            for c in place.get("connections", []):
                side = sides.get(c.get("direction"))
                if side in joined:
                    theirs = checks.edge(walked, side, len(place["tiles"][0]), len(place["tiles"]))
                    ours = checks.edge(ground, side, width, len(zones[zone]["cells"]))
                    if not ours and side in ("east", "south"):  # a zone padded past its join: the border is the join's own column or row
                        dx, dz = next(j["offset"] for j in zones[zone]["joins"] if j["side"] == side)
                        axis, at = (0, dx) if side == "east" else (1, dz)
                        ours = {c for c in ground if c[axis] == at} if ground and max(c[axis] for c in ground) == at else set()
                    ways.update(side_ways(place, layer, side, theirs, ours, walked, alive.get(name, set())))
            # a tree, rock, boulder or guard reached from its other side opens nothing by itself: what lies behind it is the leak
            fixed = fixtures(place, layer) - {c for _, ours in ways.values() for c in ours if isinstance(c, tuple)}
            rocks = {"npc:%d" % n["local_id"] for n in place.get("npcs", []) if needs(n) == kind}
            targets = {ident: (at, events[(name, ident)][1]) for (p, ident), (_, at) in fr_events.items() if (name, ident) in events and ident not in checks.mute(place) and ident not in rocks}
            connected, reaching, found_any = {}, {ident: set() for ident in targets if ident not in ways}, False
            opened = fr_world({name: place}, gates, everything)[0][name]  # FireRed's own with everything held: what it never joins
            # the gate's own line, and a line's cell on FireRed's wall, are nothing to reach: whether a line is crossed is story_leaks'
            own_lines = {"trigger:%d,%d" % tuple(t["at"]) for t in place.get("coords", []) if line_needs(t.get("script")) == kind}
            for ident in [i for i, (at, _) in targets.items() if i in own_lines or i.startswith("trigger:") and at not in opened[0]]:
                del targets[ident]
                reaching.pop(ident, None)
            never, rounds = set(), round_ways(place, maps, have)
            fr_ground = {}  # FireRed's ground walked both ways from each way, no ledge hopped

            def got(far, cells):
                if isinstance(cells, frozenset):
                    return any(anchors._met(far, x) < anchors.FAR for x in cells)
                return any(x in far for x in cells) if isinstance(cells, list) else anchors._met(far, cells) < anchors.FAR

            for a, (theirs, ours) in sorted(ways.items()):
                fr_far, far = {}, {}
                todo, through = list(theirs), set()
                while todo:  # and on through a gate house, from any of its doors walked to
                    for cell in todo:
                        fr_far.update(reach({name: (walked, ledges)}, fr_own, [(name, cell)]).get(name, {}))
                    # a town's door is a shut cell, walked into from beside it
                    at_door = {d for d in rounds if d in ways and (d == a or any(anchors._met(fr_far, c) < anchors.FAR for c in ways[d][0]))}
                    on = {b for d in at_door for b in rounds[d] if b in ways} - through
                    through |= on
                    todo = [c for b in sorted(on) for c in ways[b][0]]
                for cell in ours:
                    far.update(reach({zone: (ground - fixed, plan_ledges)}, own, [(zone, cell)]).get(zone, {}))
                connected[a] = {a} | {b for b, (t, _) in ways.items() if got(fr_far, t)}
                seeds = [(name, c) for cell in [*theirs, *(c for b in sorted(through) for c in ways[b][0])]
                         for c in (cell, *((cell[0] + dx, cell[1] + dy) for dx, dy in STEPS)) if c in walked]
                fr_ground[a] = set(reach({name: (walked, {})}, fr_own, seeds).get(name, {}))
                whole = {}
                for cell in theirs:
                    whole.update(reach({name: opened}, fr_own, [(name, c) for c in [cell, *((cell[0] + dx, cell[1] + dy) for dx, dy in STEPS)] if c == cell or c in opened[0]]).get(name, {}))
                never |= {(a, b) for b, (t, _) in ways.items() if b != a and not any(c in whole or any((c[0] + dx, c[1] + dy) in whole for dx, dy in STEPS) for c in t)}
                for ident in reaching:
                    if got(fr_far, targets[ident][0]):
                        reaching[ident].add(a)
                found = {b: v for b, v in targets.items() if b != a}
                for b, (t, o) in ways.items():
                    if b != a and b.startswith("the "):
                        found[b] = (t, o)
                for b, (t, o) in sorted(found.items()):
                    if not got(fr_far, t) and got(far, o) and (not later or got(whole, t)):  # `later`: only what FireRed gets to once it holds it
                        out.setdefault((name, kind), []).append("%s reaches %s" % (a, b))
                        found_any = True
            if cases is not None and found_any:
                rows = zones[zone]["cells"]
                cases.append({
                    "place": name, "kind": kind, "layer": layer, "floor": set(ground), "connected": connected, "never": never,
                    "round": rounds, "fixed": fixed, "fr_ground": fr_ground, "ledges": {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c in "<>^v"}, "bare": zone_form.bare(zones[zone]), "water": {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == "~"}, "steps": fr_drops.doorsteps(zones[zone]) | {tuple(d["arrive"]) for z in zones.values() for d in z.get("doors", []) if d["to"] == zone and zones[zone].get("kind") in ("town", "route")},
                    "ways": {a: {tuple(c) for c in ours if tuple(c) in ground} for a, (_, ours) in ways.items()},
                    "things": {ident: found for ident, found in reaching.items() if ident in layer["cells"] and ident not in puzzle_stones(place)},
                    # the zone's own doors (pads): from a cell of one, or beside it, to where it sets the player down
                    "pads": [((c[0] + dx, c[1] + dz), tuple(at)) for cells, _, at in own[zone] for c in cells for dx, dz in ((0, 0), *STEPS) if (c[0] + dx, c[1] + dz) in ground]
                    + [((c[0] - d[0], c[1] - d[1]), (c[0] + d[0], c[1] + d[1])) for c, d in plan_ledges.items()],  # a ledge hopped is a way through too
                    "walls": {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == "#"},
                    "lines": {"trigger:%d,%d" % tuple(t["at"]) for t in place.get("coords", []) if line_needs(t.get("script")) == kind},
                    "people": holders(place, kind, layer["cells"]),
                    "gate": gate_needs(name)})
    return out
