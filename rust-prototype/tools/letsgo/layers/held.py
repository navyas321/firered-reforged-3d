"""The walk by what is held: at each step of the story only the moves, keys and badges held by then open their ways. FireRed's own grid is
the answer; the plan's grid is walked by the same rules. A thing reached on the plan before FireRed reaches it (a way round a gate) and a
thing FireRed reaches that the plan does not are both faults."""
import re

import anchors
import gates as gates_of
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
FLAGS = {"FLAG_HIDE_SAFFRON_ROCKETS": "silph", "FLAG_HIDE_CERULEAN_ROCKET": "ticket", "FLAG_HIDE_CERULEAN_CAVE_GUARD": "champion"}
PEOPLE = {"CeruleanCity_EventScript_Policeman": "ticket"}
BADGES = ["Boulder", "Cascade", "Thunder", "Rainbow", "Soul", "Marsh", "Volcano", "Earth"]
TRIGGERS = [(r"RoadBlocked|TutorialTrigger", "dex"), (r"GymGuideTrigger", "badge1"), (r"_EventScript_GuardTrigger", "tea"),
            (r"CheckTicket", "ticket"), (r"NeedBike", "bike"), (r"MarowakGhost", "scope")]
INTO = {"viridian_gym": "badge7", "cinnabar_gym": "secretkey"}  # doors shut by a script
GATES = [(r"^silph_co_", "cardkey"), (r"^victory_road_", "strength")]  # set-tile gates that need something; the rest open by hand
LIFTS = {"rocket_hideout_elevator": "liftkey", "silph_co_elevator": None, "celadon_dept_store_elevator": None, "trainer_tower_elevator": None}
STEPS = ((0, 1), (0, -1), (1, 0), (-1, 0))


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
        shut = {tuple(n["at"]) for n in place.get("npcs", []) if needs(n) and needs(n) not in held}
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
        grids[name] = (walked - shut, _flow(z["ledges"], by_zone.get(name, []), "waterfall" in held))
    for (place, ident), where in cell_of.items():
        events[(place, ident)] = where
    for layer in layers:  # the game fires a line's cell k with event k * events // cells (world_layer.rs lay_actors): met on its own share
        for line in layer.get("triggers", []):
            for e, ident in enumerate(line["events"]):
                mine = frozenset(tuple(c) for k, c in enumerate(line["cells"]) if k * len(line["events"]) // len(line["cells"]) == e)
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
    """The boulders of a place with a floor switch or a hole: they stand where their push way starts and no gate moves them."""
    goals = boulders.HOLE in place.get("behaviors", ()) or any("Switch" in (c.get("script") or "") for c in place.get("coords", []))
    return {"npc:%d" % n["local_id"] for n in place.get("npcs", []) if goals and n.get("graphics", "").endswith("PUSHABLE_BOULDER")}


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


def late(maps, zones, layers):
    """The whole world walked from Pallet's two doors (and every harbour once there is a ferry; Fly left out): what the layers' plan reaches
    later than FireRed, or never. -> {(place, id): (FireRed's step, the plan's step or None)}; those nobody talks to and who see nobody need no way."""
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

    _, later = walk(lambda held: fr_world({k: v for k, v in maps.items() if k in laid}, gates, held), lambda held: plan_world(maps, zones, layers, held), seeds)
    mute = {(n, "npc:%d" % p["local_id"]) for n in maps for p in maps[n].get("npcs", []) if p.get("script") == "0x0" and not int(p.get("trainer_sight") or 0)}
    return {key: step for key, step in later.items() if key not in mute}


def _walked_over(other, offset, side, theirs):
    """The edge cells that are a way over: the next map walks on the cell that faces them. A pocket of this map's edge that meets
    the next map's trees joins nothing. All of them where the next map is not read or none would be left."""
    if not other or not other.get("cells"):
        return set(theirs)
    width, height = len(other["tiles"][0]), len(other["tiles"])

    def over(x, y):
        x, y = {"north": (x - offset, height - 1), "south": (x - offset, 0), "west": (width - 1, y - offset), "east": (0, y - offset)}[side]
        return 0 <= x < width and 0 <= y < height and not (other["cells"][y * width + x] >> 10) & 3

    return {c for c in theirs if over(*c)} or set(theirs)


def _edge_ways(side, theirs, ours, walked, ledges, events):
    """A join is as many ways as FireRed's edge has parts that do not walk to one another (Cerulean's north: the cave's stretch and
    Route 9's); each of the zone's cells on it goes with the part lying as far along FireRed's edge. -> {name: (theirs, ours)}."""
    name = "the %s join" % side
    theirs, ours = sorted(theirs), sorted(ours)
    reach_of = {c: anchors.distances(walked, c, ledges) for c in theirs}
    parts = []
    for cell in theirs:
        met = [p for p in parts if any(o in reach_of[cell] or cell in reach_of[o] for o in p)]
        parts = [p for p in parts if p not in met] + [sorted([cell, *(c for p in met for c in p)])]
    named = [p for p in parts if any(anchors._met(reach_of[c], e) < anchors.FAR for c in p for e in events)]
    if named and len(named) < len(parts):  # a corner walled off with nothing in it is no way
        theirs, parts = sorted(c for p in named for c in p), named
    if len(parts) < 2 or not ours:
        return {name: (theirs, ours)}
    axis = 0 if side in ("north", "south") else 1
    stretches = []
    for cell in sorted(ours, key=lambda c: c[axis]):
        if stretches and cell[axis] - stretches[-1][-1][axis] <= 1:
            stretches[-1].append(cell)
        else:
            stretches.append([cell])
    parts = sorted(parts)
    mine = [[] for _ in parts]
    if len(stretches) < 2:  # the zone has one way over: it is the one FireRed's street is on
        mine[max(range(len(parts)), key=lambda k: len(reach_of[parts[k][0]]))] = ours
    else:  # each of the zone's stretches goes with the part lying as far along FireRed's edge
        low, span = min(c[axis] for c in theirs), max(c[axis] for c in theirs) - min(c[axis] for c in theirs)
        start, wide = min(c[axis] for c in ours), max(1, max(c[axis] for c in ours) - min(c[axis] for c in ours))
        for stretch in stretches:
            at = low + (sum(c[axis] for c in stretch) / len(stretch) - start) * span / wide
            mine[min(range(len(parts)), key=lambda k: min(abs(c[axis] - at) for c in parts[k]))] += stretch
    named = [(p, sorted(m)) for p, m in zip(parts, mine) if m]
    if len(named) == 1:
        return {name: named[0]}
    return {"%s %d" % (name, k + 1): pair for k, pair in enumerate(named)}


def leaks(maps, zones, layers, gates, cases=None):
    """Each gate of a place alone, shut with all else held: what FireRed does not reach from one of the place's ways and the plan does.
    -> {(place, need): ["<way> reaches <thing>"]}. A way is a door or a join; the plan is walked on the place's own zone."""
    everything = {a for _, adds in STAGES for a in adds}
    out = {}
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
            mine = [x for x in layers if x["zone"] == zone]
            fr_grids, _, fr_events = fr_world({name: place}, gates, have)
            grids, edges, events = plan_world(maps, {zone: zones[zone]}, mine, have)
            walked, ledges = fr_grids[name]
            ground, plan_ledges = grids[zone]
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
                    theirs = _walked_over(maps.get(c.get("map")), c.get("offset", 0), side, theirs)
                    ways.update(_edge_ways(side, theirs, ours, walked, ledges, [tuple(e["at"]) for e in anchors.events(place)]))
            # a tree, rock, boulder or guard reached from its other side opens nothing by itself: what lies behind it is the leak
            rocks = {"npc:%d" % n["local_id"] for n in place.get("npcs", []) if needs(n) == kind}
            targets = {ident: (at, events[(name, ident)][1]) for (p, ident), (_, at) in fr_events.items() if (name, ident) in events and ident not in checks.mute(place) and ident not in rocks}
            connected, reaching, found_any = {}, {ident: set() for ident in targets if ident not in ways}, False
            opened = fr_world({name: place}, gates, everything)[0][name]  # FireRed's own with everything held: what it never joins
            # the gate's own line, and a line's cell on FireRed's wall, are nothing to reach: whether a line is crossed is story_leaks'
            own_lines = {"trigger:%d,%d" % tuple(t["at"]) for t in place.get("coords", []) if line_needs(t.get("script")) == kind}
            for ident in [i for i, (at, _) in targets.items() if i in own_lines or i.startswith("trigger:") and at not in opened[0]]:
                del targets[ident]
                reaching.pop(ident, None)
            never = set()

            def got(far, cells):
                if isinstance(cells, frozenset):
                    return any(anchors._met(far, x) < anchors.FAR for x in cells)
                return any(x in far for x in cells) if isinstance(cells, list) else anchors._met(far, cells) < anchors.FAR

            for a, (theirs, ours) in sorted(ways.items()):
                fr_far, far = {}, {}
                for cell in theirs:
                    fr_far.update(reach({name: (walked, ledges)}, {}, [(name, cell)]).get(name, {}))
                for cell in ours:
                    far.update(reach({zone: (ground, plan_ledges)}, own, [(zone, cell)]).get(zone, {}))
                connected[a] = {a} | {b for b, (t, _) in ways.items() if got(fr_far, t)}
                whole = {}
                for cell in theirs:
                    whole.update(reach({name: opened}, {}, [(name, c) for c in [cell, *((cell[0] + dx, cell[1] + dy) for dx, dy in STEPS)] if c == cell or c in opened[0]]).get(name, {}))
                never |= {(a, b) for b, (t, _) in ways.items() if b != a and not any(c in whole or any((c[0] + dx, c[1] + dy) in whole for dx, dy in STEPS) for c in t)}
                for ident in reaching:
                    if got(fr_far, targets[ident][0]):
                        reaching[ident].add(a)
                found = {b: v for b, v in targets.items() if b != a}
                for b, (t, o) in ways.items():
                    if b != a and b.startswith("the "):
                        found[b] = (t, o)
                for b, (t, o) in sorted(found.items()):
                    if not got(fr_far, t) and got(far, o):
                        out.setdefault((name, kind), []).append("%s reaches %s" % (a, b))
                        found_any = True
            if cases is not None and found_any:
                rows = zones[zone]["cells"]
                cases.append({
                    "place": name, "kind": kind, "layer": layer, "floor": set(ground), "connected": connected, "never": never,
                    "ways": {a: {tuple(c) for c in ours if tuple(c) in ground} for a, (_, ours) in ways.items()},
                    "things": {ident: found for ident, found in reaching.items() if ident in layer["cells"] and ident not in puzzle_stones(place)},
                    # the zone's own doors (pads): from a cell of one, or beside it, to where it sets the player down
                    "pads": [((c[0] + dx, c[1] + dz), tuple(at)) for cells, _, at in own[zone] for c in cells for dx, dz in ((0, 0), *STEPS) if (c[0] + dx, c[1] + dz) in ground]
                    + [((c[0] - d[0], c[1] - d[1]), (c[0] + d[0], c[1] + d[1])) for c, d in plan_ledges.items()],  # a ledge hopped is a way through too
                    "walls": {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == "#"},
                    "lines": {"trigger:%d,%d" % tuple(t["at"]) for t in place.get("coords", []) if line_needs(t.get("script")) == kind},
                    "people": holders(place, kind, layer["cells"]), "mute": checks.mute(place),
                    "gate": gate_needs(name)})
    return out
