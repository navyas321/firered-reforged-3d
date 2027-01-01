"""Whether each Leader and story person is walked to from a building's door by FireRed's own movement rules (arrows, ice, ledges, stairs, pads,
lifts), with every gate its puzzle opens open and everything cut or pushed gone; those whom the story takes away (a flag) block nobody.
Asked of FireRed's own maps (the check of this file) and of the made world.

Run: python reach.py <world folder> <data folder> [report.md]
NOT SEEN by this reading (read them by another tool before "reached" is taken for playable): a script's walk and where it ends; a trainer's
sight stopping the player; which floor a lift is told to go to (any floor is taken); which way a STRENGTH boulder can be pushed (boulders are
simply gone: boulders.py solves them); a switch that shuts one gate as it opens another (all gates stand open at once); what the player holds
when he comes to a gate (held.py walks the story's order); ledges are walked one way, as modelled.
"""
import collections
import json
import os
import re
import sys

import anchors
import held
import walks
import things
import zone_form

PEOPLE = re.compile(r"_EventScript_(Brock|Misty|LtSurge|Erika|Koga|Sabrina|Blaine|Giovanni|Lorelei|Bruno|Agatha|Lance|MrFuji|Bill|Chairman|Warden|Captain)$")
LIFTS = ("silph_co_elevator", "rocket_hideout_elevator", "celadon_dept_store_elevator", "trainer_tower_elevator")
STEPS = anchors.STEPS
OUTDOORS = ("MAP_TYPE_TOWN", "MAP_TYPE_CITY", "MAP_TYPE_ROUTE", "MAP_TYPE_OCEAN_ROUTE")


def wanted(maps):
    """(place, local id, name) of every Leader and story person."""
    out = []
    for name, place in sorted(maps.items()):
        for n in place.get("npcs", []):
            found = PEOPLE.search(str(n.get("script", "")))
            if found:
                out.append((name, n["local_id"], found.group(1)))
            elif str(n.get("graphics", "")).endswith("GIOVANNI") and not name.endswith("gym"):
                out.append((name, n["local_id"], "Giovanni"))
            elif name == "league_champion" and n["local_id"] == 1:
                out.append((name, n["local_id"], "Champion"))
    return out



def new_game_flags(path):
    """The hide flags a new game sets (EventScript_ResetAllMapFlags in `path`, FireRed's data/event_scripts.s): those people are not there
    until a script clears it. The caller names the file: Setup stages this module and a player has no such source."""
    with open(path, encoding="utf-8") as f:
        text = f.read().split("EventScript_ResetAllMapFlags::", 1)[1].split("return", 1)[0]
    return frozenset(re.findall(r"setflag (FLAG_HIDE_\w+)", text))


def stays(n, gone=frozenset()):
    """Does he stand, the flags in `gone` being set? A person is passed only where his flag is set: a flag to be set later hides him not
    (walking past everyone who has one passed Silph Co's door with its guard on it)."""
    return n.get("flag") not in gone and not str(n.get("graphics", "")).endswith(anchors.THINGS + anchors.OBSTACLES)


def flood(floors, jumps, starts):
    """floors {area: (cells, ledges)}, jumps {(area, cell): [(area, cell)]}, starts [(area, cell)] -> every (area, cell) come to."""
    got, queue, done = set(), collections.deque(starts), set()
    while queue:
        area, cell = queue.popleft()
        if (area, cell) in done or area not in floors:
            continue
        done.add((area, cell))
        cells, ledges = floors[area]
        for c in anchors.distances(cells, cell, ledges):
            got.add((area, c))
            for way in jumps.get((area, c), ()):
                if way not in done:
                    queue.append(way)
    return got

def pockets(floors, jumps, starts, doors):
    """[[(area, cell)]] of each group of cells come to from a door from which no way leads to any door or warp (`doors`): one walked
    into over a ledge and left by none (CELADON's Gym: the strip east of its wall)."""
    ahead, back = {}, collections.defaultdict(list)
    todo = collections.deque(starts)
    while todo:
        node = todo.popleft()
        area, cell = node
        if node in ahead or area not in floors:
            continue
        cells, ledges = floors[area]
        near = [(area, c) for c, steps in anchors.distances(cells, cell, ledges, 1).items() if steps == 1]
        ahead[node] = [n for n in near + list(jumps.get(node, ())) if n[0] in floors]
        todo.extend(ahead[node])
        for n in ahead[node]:
            back[n].append(node)
    out, queue = set(d for d in doors if d in ahead), collections.deque(d for d in doors if d in ahead)
    while queue:
        for n in back[queue.popleft()]:
            if n not in out:
                out.add(n)
                queue.append(n)
    stuck, groups = set(ahead) - out, []
    while stuck:
        group, grow = [], [stuck.pop()]
        while grow:
            area, (x, y) = grow.pop()
            group.append((area, (x, y)))
            for dx, dy in STEPS:
                n = (area, (x + dx, y + dy))
                if n in stuck:
                    stuck.remove(n)
                    grow.append(n)
        groups.append(sorted(group))
    return sorted(groups)


def their_world(maps, field, targets, gone=frozenset()):
    floors, jumps, starts = {}, collections.defaultdict(list), []
    for name, place in maps.items():
        cells, ledges = zone_form.fr_grid(place)
        opened = set(walks.read(place, field).tiles) if field else set()
        blocked = {tuple(n["at"]) for n in place.get("npcs", []) if stays(n, gone) and (name, n["local_id"]) not in targets}
        doors = {tuple(w["at"]) for w in place.get("warps", [])}
        width = len(place["tiles"][0])      # by then he surfs
        water = {(i % width, i // width) for i, t in enumerate(place.get("terrains", [])) if t & 2 and not place["cells"][i] & 0x0C00}
        floors[name] = ((cells | water | opened | doors) - blocked, ledges)
    lifts = collections.defaultdict(list)
    for name, place in maps.items():
        for w in place.get("warps", []):
            other, at = w.get("map"), tuple(w["at"])
            if other in LIFTS:
                lifts[other].append((name, at))
            if other in maps and w.get("to"):
                to = (other, tuple(w["to"]))
                jumps[name, at].append(to)
                if place.get("map_type") in OUTDOORS and maps[other].get("map_type") not in OUTDOORS:
                    starts.append(to)
    ride(jumps, lifts)
    return floors, jumps, starts


def ride(jumps, lifts):
    """A lift's door on one floor comes out at its door on any other ({lift: [(area, cell)]})."""
    for doors in lifts.values():
        for way in doors:
            jumps[way] += [d for d in doors if d != way]


def our_world(maps, zones, layers, targets, gone=frozenset()):
    by_place = collections.defaultdict(list)
    for layer in layers:
        by_place[layer["firered"]].append(layer)
    floors, jumps, starts = {}, collections.defaultdict(list), []
    by_zone = collections.defaultdict(list)
    for layer in layers:
        by_zone[layer["zone"]].append(layer)
    for name, data in zones.items():
        zone = zone_form.zone(data)
        cells = set(zone["walked"] | zone["water"])
        for layer in by_zone[name]:
            cells |= {tuple(c) for key in ("open", "land") for c in layer.get(key, [])}
            cells |= {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
            cells |= {tuple(layer["cells"]["warp:%d,%d" % tuple(w["at"])]) for w in maps[layer["firered"]].get("warps", [])
                      if "warp:%d,%d" % tuple(w["at"]) in layer["cells"]}
        gated = {tuple(c) for layer in by_zone[name] for g in layer.get("gates", []) for c in g["cells"]}
        for layer in by_zone[name]:
            cells -= {tuple(b["cell"]) for b in layer.get("blocked", [])} - gated      # an open gate is walked, whatever a row walls there
            for n in maps[layer["firered"]].get("npcs", []):
                ident = "npc:%d" % n["local_id"]
                if ident in layer["cells"] and stays(n, gone) and (layer["firered"], n["local_id"]) not in targets:
                    cells.discard(tuple(layer["cells"][ident]))
        floors[name] = (cells, zone["ledges"])

    def laid(place, at):
        key = "warp:%d,%d" % at
        return next(((x["zone"], tuple(x["cells"][key])) for x in by_place.get(place, []) if key in x["cells"]), None)

    for name, data in zones.items():      # Let's Go's joined roads are walked straight across (Route 15's upper path, in from Route 14)
        rows = data["cells"]
        for join in data.get("joins", []):
            to, (ox, oz) = join["to"], join["offset"]
            for c in floors[name][0] if to in floors else ():
                for dx, dy in STEPS:
                    x, y = c[0] + dx, c[1] + dy
                    # past the grid's edge, or at a blank cell inside it where the neighbour lies over it (the game crosses both)
                    if not (0 <= y < len(rows) and 0 <= x < len(rows[y]) and rows[y][x] != " ") and (x - ox, y - oz) in floors[to][0]:
                        jumps[name, c].append((to, (x - ox, y - oz)))

    lifts = collections.defaultdict(list)
    for name, place in maps.items():
        for w in place.get("warps", []):
            here, other = laid(name, tuple(w["at"])), w.get("map")
            if not here or other not in maps:
                continue
            if other in LIFTS:
                lifts[other].append(here)
            there = w.get("to") and laid(other, tuple(w["to"]))
            if there:
                jumps[here].append(there)
                if place.get("map_type") in OUTDOORS and maps[other].get("map_type") not in OUTDOORS:
                    starts.append(there)
    ride(jumps, lifts)
    return floors, jumps, starts


def doors_shut(maps, zones, layers, field):
    """[(place, warp, "not reached" or "not laid")] of each door, stair and pad FireRed's walk comes to and the made one does not, every
    gate open and nobody standing in either (who stands in a way is another test's)."""
    empty = {name: dict(place, npcs=[]) for name, place in maps.items()}
    theirs = flood(*their_world(empty, field, set()))
    ours = flood(*our_world(empty, zones, layers, set()))
    out = []
    for name, place in sorted(maps.items()):
        # (the link rooms and the Centers' upper floors are left out of the game)
        for at in sorted({tuple(w["at"]) for w in place.get("warps", []) if not (things.LEFT_OUT.search(name) or things.LEFT_OUT.search(str(w.get("map"))))}):
            if (name, at) not in theirs:
                continue
            made = [(x["zone"], tuple(x["cells"]["warp:%d,%d" % at])) for x in layers if x["firered"] == name and "warp:%d,%d" % at in x["cells"]]
            if not made:
                out.append((name, at, "not laid"))
            elif not any(m in ours for m in made):
                out.append((name, at, "not reached"))
    return out


def pocketed(maps, zones, layers):
    """`pockets` of the made world, every gate open and nobody standing in it."""
    empty = {name: dict(place, npcs=[]) for name, place in maps.items()}
    doors = {(x["zone"], tuple(cell)) for x in layers for key, cell in x["cells"].items() if key.startswith("warp:")}
    return pockets(*our_world(empty, zones, layers, set()), doors)


def least_cuts(maps, zones, layers, place, ident):
    """The fewest cut trees cut on the way from a door of `place` to beside its person `ident`, in the made world (None: no way),
    every gate open and nobody else standing."""
    empty = {name: dict(p, npcs=[]) for name, p in maps.items()}
    floors, jumps, _ = our_world(empty, zones, layers, set())
    mine = [x for x in layers if x["firered"] == place]
    trees = {(x["zone"], tuple(x["cells"]["npc:%d" % n["local_id"]])) for x in mine for n in maps[place]["npcs"]
             if str(n.get("graphics", "")).endswith("CUT_TREE") and "npc:%d" % n["local_id"] in x["cells"]}
    trees |= {(x["zone"], tuple(c)) for x in mine for c in x.get("trees", [])}
    goal = {(x["zone"], c) for x in mine if "npc:%d" % ident in x["cells"] for c in talked_from(tuple(x["cells"]["npc:%d" % ident]))}
    cost = {(x["zone"], tuple(c)): 0 for x in mine for key, c in x["cells"].items() if key.startswith("warp:")}
    queue = collections.deque(cost)
    while queue:
        node = queue.popleft()
        area, cell = node
        if node in goal:
            return cost[node]
        cells, ledges = floors[area]
        near = [(area, c) for c, steps in anchors.distances(cells, cell, ledges, 1).items() if steps == 1]
        for n in near + list(jumps.get(node, ())):
            c = cost[node] + (n in trees)
            if n[0] in floors and c < cost.get(n, c + 1):
                cost[n] = c
                (queue.append if n in trees else queue.appendleft)(n)
    return None


def talked_from(cell, counter=()):
    out = {(cell[0] + x, cell[1] + y) for x, y in STEPS}
    out |= {(cell[0] + 2 * x, cell[1] + 2 * y) for x, y in STEPS if (cell[0] + x, cell[1] + y) in counter}
    return out


def reach(maps, zones, layers, field, gone=frozenset()):
    """-> [(name, place, FireRed reached, made reached)]; the made one None where the game does not lay him."""
    people = wanted(maps)
    targets = {(p, i) for p, i, _ in people}
    fr = flood(*their_world(maps, field, targets, gone))
    made = flood(*our_world(maps, zones, layers, targets, gone))
    out = []
    for place, local, name in people:
        n = next(n for n in maps[place]["npcs"] if n["local_id"] == local)
        width = len(maps[place]["tiles"][0])
        counter = {(i % width, i // width) for i, b in enumerate(maps[place]["behaviors"]) if b == anchors.COUNTER}
        theirs = any((place, c) in fr for c in talked_from(tuple(n["at"]), counter))
        ours = None
        for layer in layers:
            cell = layer["firered"] == place and layer["cells"].get("npc:%d" % local)
            if cell:
                # a counter is made between them: two cells off counts where FireRed's does
                two = {(cell[0] + 2 * x, cell[1] + 2 * y) for x, y in STEPS} if counter & talked_from(tuple(n["at"])) else set()
                ours = bool(ours) or any((layer["zone"], c) in made for c in talked_from(tuple(cell)) | two)
        out.append((name, place, theirs, ours))
    return out


def all_of(world, data, gone=frozenset()):
    _, maps, zones, layers = things.read(world, data)
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    return reach(maps, zones, layers, field, gone)


def unreached(maps, zones, layers, field):
    """-> [(place, local id, FireRed's cell, the made cell)] of every person and ball FireRed's walk comes to and ours does not (a straight
    wall shut Pokemon Mansion B1F and no count said so)."""
    targets = {(name, n["local_id"]) for name, place in maps.items() for n in place.get("npcs", [])}
    fr = flood(*their_world(maps, field, targets))
    made = flood(*our_world(maps, zones, layers, targets))
    out = []
    for layer in layers:
        name = layer["firered"]
        place = maps[name]
        width = len(place["tiles"][0])
        counter = {(i % width, i // width) for i, b in enumerate(place.get("behaviors", [])) if b == anchors.COUNTER}
        for n in place.get("npcs", []):
            cell = layer["cells"].get("npc:%d" % n["local_id"])
            if not cell:
                continue
            two = {(cell[0] + 2 * x, cell[1] + 2 * y) for x, y in STEPS} if counter & talked_from(tuple(n["at"])) else set()
            if any((layer["zone"], c) in made for c in talked_from(tuple(cell)) | two):
                continue
            if any((name, c) in fr for c in talked_from(tuple(n["at"]), counter)):
                out.append((name, n["local_id"], tuple(n["at"]), tuple(cell)))
    return out


def with_ours(maps, layers):
    """The layers with the game's own people standing (MASTER TRAINERS on): each cell of theirs is a wall."""
    out = []
    for layer in layers:
        theirs = {"npc:%d" % n["local_id"] for n in maps[layer["firered"]].get("npcs", [])}
        ours = [list(c) for k, c in layer["cells"].items() if k.startswith("npc:") and k not in theirs]
        out.append(dict(layer, blocked=list(layer.get("blocked", [])) + [{"cell": c} for c in ours]))
    return out


# the places whose people and balls give what opens a way (HMs, the Gold Teeth, the FLUTE, keys, tickets, passes, the Tea, the bicycle)
GIVERS = ("ssanne_captains_office", "route16_house", "safari_secret_house", "safari_zone_west", "safari_wardens_house", "route2_gate_east", "kindle_road_ember_spa",
          "lavender_volunteer_house", "silph_co_5f", "rocket_hideout_b4f", "pokemon_mansion_b1f", "route25_sea_cottage", "one_island_center", "celadon_condo_1f",
          "vermilion_fan_club", "cerulean_bike_shop", "icefall_cave_1f", "viridian_mart", "celadon_game_corner")


def giver_faults(maps, zones, layers, field):
    """-> [(place, event, FireRed's step, the made one's or None)] of each giver reached later than FireRed reaches it."""
    for place in maps.values():
        posts = walks.posted(field, "%s_OnTransition" % place.get("source")) if field else {}
        for n in place.get("npcs", []):
            if n["local_id"] in posts and held.needs(n):
                n["posted"] = list(posts[n["local_id"]])
    steps = [s[0] for s in held.STAGES]
    return [(p, i, steps[a], None if b is None else steps[b]) for (p, i), (a, b) in sorted(held.late(maps, zones, layers).items())
            if p in GIVERS and i.startswith("npc:")]


def posted_faults(maps, layers, field):
    """-> [(place, event)] of each person whose own made cell is the post a script stands him on till a flag, where FireRed's two differ."""
    out = []
    for layer in layers:
        place = maps[layer["firered"]]
        made = {(x, z): (a, b) for x, z, a, b in layer.get("named", [])}
        posts = walks.posted(field, "%s_OnTransition" % place.get("source"))
        for n in place.get("npcs", []):
            ident, post = "npc:%d" % n["local_id"], tuple(posts.get(n["local_id"], ()))
            if post and post != tuple(n["at"]) and ident in layer["cells"] and made.get(post) == tuple(layer["cells"][ident]):
                out.append((layer["firered"], ident))
    return out


def ways_closed(maps, zones, layers):
    """-> [(place, events)] where a boulder, tree or rock of the written layer closes a way FireRed's own leaves open (anchors.open_ways
    would move it): asked after every step that places a thing."""
    out = []
    for layer in layers:
        place = maps.get(layer["firered"])
        doors = [w for w in (place or {}).get("warps", []) if "warp:%d,%d" % tuple(w["at"]) in layer["cells"]]
        if not doors or layer["zone"] not in zones:
            continue
        width = len(place["tiles"][0])
        theirs = {(x, y) for y in range(len(place["tiles"])) for x in range(width) if not (place["cells"][y * width + x] >> 10) & 3}
        zone = zone_form.zone(zones[layer["zone"]])
        gated = {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
        ground = zone["walked"] | zone["water"] | gated
        ground -= {tuple(b["cell"]) for b in layer.get("blocked", [])} - gated
        cells = {k: tuple(c) for k, c in layer["cells"].items()}
        moved = anchors.open_ways(place, cells, ground, cells["warp:%d,%d" % tuple(doors[0]["at"])], theirs, tuple(doors[0]["at"]), (), layer.get("trees", []))
        if moved:
            out.append((layer["firered"], moved))
    return out


def states(maps, zones, layers):
    """Every story step walked, without our own people and with them: -> [(state, who, FireRed's step, the made one's or None)] of each
    story person and each Center FireRed reaches later or never there."""
    named = {(p, "npc:%d" % i): n for p, i, n in wanted(maps)}
    named.update({(p, "warp:%d,%d" % tuple(w["at"])): "Center of " + p for p, place in maps.items() for w in place.get("warps", []) if str(w.get("map", "")).endswith("_center")})
    steps = [s[0] for s in held.STAGES]
    out = []
    for state, mine in (("story", layers), ("with our people", with_ours(maps, layers))):
        for key, (theirs, ours) in sorted(held.late(maps, zones, mine).items()):
            if key in named:
                out.append((state, named[key], steps[theirs], None if ours is None else steps[ours]))
    return out


def report(rows):
    word = {True: "REACHED", False: "NOT", None: "not laid"}
    return ["| who | where | FireRed's maps | the made world |", "|---|---|---|---|"] + ["| %s | %s | %s | %s |" % (n, p, word[a], word[b]) for n, p, a, b in rows]


if __name__ == "__main__":
    found = report(all_of(sys.argv[1], sys.argv[2], new_game_flags(sys.argv[4]) if len(sys.argv) > 4 else frozenset()))
    print("\n".join(found))
    if len(sys.argv) > 3:
        with open(sys.argv[3], "w", encoding="utf-8", newline="\n") as f:
            f.write("\n".join(found) + "\n")
