"""A maze of warp pads (Saffron Gym) is FireRed's only while its rooms keep what they hold: the pads, people and things FireRed has in one
room are laid in one room of the zone, each about where it stands in its own."""
import json
import os

import anchors

STEPS = anchors.STEPS
KINDS = (("npc", "npcs"), ("warp", "warps"), ("sign", "signs"), ("hidden", "hidden_items"))


def _rooms(floor):
    """The separate grounds of `floor`, each a set of cells."""
    left, out = set(floor), []
    while left:
        room = {min(left)}
        todo = list(room)
        while todo:
            x, y = todo.pop()
            for dx, dy in STEPS:
                c = (x + dx, y + dy)
                if c in left and c not in room:
                    room.add(c)
                    todo.append(c)
        left -= room
        out.append(room)
    return out


def _middle(cells, width, height):
    return sum(x for x, _ in cells) / len(cells) / width, sum(y for _, y in cells) / len(cells) / height


def _within(cell, room):
    """Where `cell` stands in the room's own box, 0 to 1 each way."""
    xs, ys = [c[0] for c in room], [c[1] for c in room]
    return tuple((v - min(of)) / max(max(of) - min(of), 1) for v, of in zip(cell, (xs, ys)))


def _match(theirs, ours, cost):
    """A room of ours for each of theirs, no two the same, the whole cost the least. -> [index in ours]."""
    best = {0: (0, ())}  # ours taken, as bits -> (cost, the rooms given so far)
    for i in range(len(theirs)):
        step = {}
        for taken, (total, given) in best.items():
            for j in range(len(ours)):
                if not taken >> j & 1:
                    got = (total + cost(i, j), given + (j,))
                    if got < step.get(taken | 1 << j, (float("inf"),)):
                        step[taken | 1 << j] = got
        best = step
    return min(best.values())[1] if best else ()


def keep_rooms_world(world, maps):
    """keep_rooms over every written layer of the world. -> [report line]."""
    folder, out = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            data = json.load(f)
        moved = 0
        for layer in [data] + data.get("also", []):
            zone = os.path.join(world, "zones", "%s.json" % layer["zone"])
            if layer["firered"] in maps and os.path.exists(zone):
                with open(zone, encoding="utf-8") as f:
                    moved += keep_rooms(maps[layer["firered"]], json.load(f), layer)
        if moved:
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
            out.append("%s: %d pads, people and things back in their room of the maze" % (name[:-5], moved))
    return out


def keep_rooms(place, zone, layer):
    """Only where the place has pads that lead to itself. -> how many events moved to another room; changes layer["cells"]."""
    if not any(w.get("map") == place.get("id") for w in place.get("warps", [])):
        return 0
    width, height = len(place["tiles"][0]), len(place["tiles"])
    walked = {(i % width, i // width) for i, c in enumerate(place["cells"]) if not (c >> 10) & 3}
    rows = zone["cells"]
    floor = {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c in ".~"}
    events = {}
    doors = {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}      # a card key door's sign stays on its door (gates.signs_on_doors)
    doors |= {tuple(b["cell"]) for b in layer.get("blocked", [])}      # and a statue's on its statue, which is shut (anchors.statues)
    for kind, key in KINDS:
        for n in place.get(key, []):
            ident = "npc:%d" % n["local_id"] if kind == "npc" else "%s:%d,%d" % ((kind,) + tuple(n["at"]))
            if ident in layer["cells"] and not (kind == "sign" and tuple(layer["cells"][ident]) in doors):
                events[ident] = tuple(n["at"])
    held = []  # (FireRed room, its events)
    for room in _rooms(walked):
        # a sign hangs on a wall: it is the room's that it is read from
        mine = sorted(i for i, at in events.items() if at in room or (at not in walked and any((at[0] + dx, at[1] + dy) in room for dx, dy in STEPS)))
        if any(i.startswith("warp:") for i in mine):
            held.append((room, mine))
    ours = _rooms(floor)
    if not held or len(ours) < len(held):
        return 0
    wide, high = max(len(r) for r in rows), len(rows)

    def cost(i, j):
        (ax, ay), (bx, by) = _middle(held[i][0], width, height), _middle(ours[j], wide, high)
        there = sum(tuple(layer["cells"][e]) in ours[j] for e in held[i][1])  # what already stands there stays
        return (ax - bx) ** 2 + (ay - by) ** 2 - there  # the room holding most of it already, then the nearer one

    moved, taken = 0, set()
    beds = anchors.furnished(zone.get("furniture", []))      # nobody is put into furniture while the room has other floor
    for i, j in enumerate(_match(held, ours, cost)):
        theirs, mine = held[i]
        room = ours[j]
        for ident in mine:
            at = events[ident]
            want = _within(at, theirs)
            free = room - taken - {tuple(v) for k, v in layer["cells"].items() if k not in events}
            if not free:
                continue
            if ident.startswith("npc:"):
                free = free - beds or free
            cell = min(free, key=lambda c: (sum((a - b) ** 2 for a, b in zip(_within(c, room), want)), c[1], c[0]))
            moved += tuple(layer["cells"][ident]) not in room
            layer["cells"][ident] = list(cell)
            taken.add(cell)
    return moved
