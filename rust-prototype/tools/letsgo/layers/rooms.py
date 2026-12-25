"""A floor FireRed parts into rooms joined only by warps is parted so on the made one: each thing lies in the room its own way leads to
(Silph 11F: GIOVANNI stood in the room the stairs reach, the pad's room empty, and 7F's rival was passed by)."""
import anchors

STEPS = anchors.STEPS
NEAR = ((0, 0),) + tuple(STEPS)
OUTDOORS = ("MAP_TYPE_TOWN", "MAP_TYPE_CITY", "MAP_TYPE_ROUTE", "MAP_TYPE_OCEAN_ROUTE")


def parts(floor):
    """-> [set]: the pieces of `floor` walked side by side."""
    left, out = set(floor), []
    while left:
        out.append(set(anchors.distances(left, min(left))))
        left -= out[-1]
    return out


def of(cell, pieces):
    """The pieces `cell` lies in or beside: their numbers."""
    return {n for n, p in enumerate(pieces) for dx, dy in NEAR if (cell[0] + dx, cell[1] + dy) in p}


def their_floor(place):
    width = len(place["tiles"][0])
    return {(x, y) for y in range(len(place["tiles"])) for x in range(width) if not (place["cells"][y * width + x] >> 10) & 3}


def paired(place, cells, walked):
    """-> (FireRed's rooms, the made floor's pieces, {room: piece}) of each room whose warps all lie in one made piece."""
    theirs, ours = parts(their_floor(place)), parts(walked)
    got = {}
    for w in place.get("warps", []):
        ident = "warp:%d,%d" % tuple(w["at"])
        room, piece = of(tuple(w["at"]), theirs), of(tuple(cells[ident]), ours) if ident in cells else set()
        if len(room) == 1 and len(piece) == 1:
            got.setdefault(min(room), set()).update(piece)
    return theirs, ours, {r: min(p) for r, p in got.items() if len(p) == 1}


def run_together(place, cells, walked):
    """FireRed's rooms that are one piece of the made floor: -> [[FireRed warp, ...] of each room of the piece]."""
    theirs, _, pair = paired(place, cells, walked)
    by = {}
    for room, piece in pair.items():
        by.setdefault(piece, []).append(sorted(tuple(w["at"]) for w in place["warps"] if room in of(tuple(w["at"]), theirs)))
    return [sorted(rooms) for rooms in by.values() if len(rooms) > 1]


def own(place, cells, walked, triggers=(), held=()):
    """One who lies in another room's piece goes to his own room's, as far from its way as FireRed has him, on the nearest free walked cell
    that shuts nothing off. Moves `cells` and the lines of `triggers`; -> the events moved. Out of doors nobody is parted by warps."""
    if place.get("map_type") in OUTDOORS:
        return []
    theirs, ours, pair = paired(place, cells, walked)
    wrong = {piece: room for room, piece in pair.items()}
    out = []
    warps = [(tuple(w["at"]), "warp:%d,%d" % tuple(w["at"])) for w in place.get("warps", [])]
    for e in sorted(anchors.events(place), key=lambda e: e["id"]):
        ident, at = e["id"], tuple(e["at"])
        if e["kind"] == "warp" or ident not in cells:
            continue
        room, piece = of(at, theirs), of(tuple(cells[ident]), ours)
        if len(room) != 1 or min(room) not in pair:
            continue
        room = min(room)
        if pair[room] in piece or not any(wrong.get(p, room) != room for p in piece):
            continue
        way = min((w for w in warps if w[1] in cells and room in of(w[0], theirs)), key=lambda w: abs(w[0][0] - at[0]) + abs(w[0][1] - at[1]))
        want = tuple(cells[way[1]][k] + at[k] - way[0][k] for k in (0, 1))
        floor = ours[pair[room]]
        taken = {tuple(c) for i, c in cells.items() if i != ident} | {tuple(c) for c in held}
        lines = [t for t in triggers if ident in t["events"]]
        for cell in sorted(floor - taken, key=lambda c: (abs(c[0] - want[0]) + abs(c[1] - want[1]), c[1], c[0])):
            if ident.startswith("trigger") or len(parts(floor - {cell})) <= 1:
                break
        else:
            continue
        cells[ident] = cell
        out.append(ident)
        for line in lines:
            mine = [tuple(cells[i]) for i in line["events"] if i in cells and pair[room] in of(tuple(cells[i]), ours)]
            line["cells"] = [list(c) for c in sorted(set(mine))]
    return out
