"""FireRed furniture that answers by its CELL'S BEHAVIOUR (a Mart's shelves, a bookshelf, a TV, a trash can): a made zone's cells carry no
behaviour, so the layer names, for each such piece, the zone cell that takes it (D-1540). Let's Go's own answer spots first, the pieces and the
spots both in the order met from the way in; what has none stands on the nearest shut cell to where it stood in FireRed, seen from the anchored
thing nearest it. What finds no cell is named, never dropped."""
import anchors

# the behaviours FireRed's table answers (metatile_scripts.rs ROWS)
ACTS = frozenset(range(0x81, 0x84)) | frozenset(range(0x85, 0xA4)) - {0x9C, 0x9D}
FACING_NORTH = frozenset((0x86, 0x87, 0x88, 0x8D, 0x8E))  # answer only one who faces north
PC = 0x83


def _pieces(place):
    """Touching cells of one behaviour are one piece."""
    width = len(place["tiles"][0])
    cells = {(i % width, i // width): b for i, b in enumerate(place["behaviors"]) if b in ACTS}
    out = []
    while cells:
        first = min(cells)
        behavior, piece = cells.pop(first), [first]
        for x, y in piece:
            for dx, dy in anchors.STEPS:
                if cells.get((x + dx, y + dy)) == behavior:
                    del cells[(x + dx, y + dy)]
                    piece.append((x + dx, y + dy))
        out.append((behavior, sorted(piece, key=lambda c: (c[1], c[0]))))
    return out


def _beside(cell, floor, sides):
    return any((cell[0] + dx, cell[1] + dy) in floor for dx, dy in sides)


def lay(place, grid, spots, spot_of, at, fr_walked, fr_entrance, zone_entrance, pc):
    """`grid`: the zone's cell rows; `spots`: the zone's; `spot_of`, `at`: the anchored events' spots and cells. Returns
    (acts [{"cell", "behavior", "from"}], left [{"behavior", "from"}])."""
    pieces = [p for p in _pieces(place) if not (p[0] == PC and pc)]
    if not pieces:
        return [], []
    floor = {(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c == "."}
    shut = {(x, z) for z, row in enumerate(grid) for x, c in enumerate(row) if c == "#"}
    taken = {tuple(c) for c in at.values()}
    fr_far, far = anchors.distances(fr_walked, fr_entrance), anchors.distances(floor, zone_entrance)
    events = {e["id"]: e["at"] for e in anchors.events(place)}
    marks = sorted((events[i], tuple(c)) for i, c in at.items() if i in events)
    used = set(spot_of.values())
    free = sorted((tuple(s["cell"]) for s in spots if s["kind"] == "a" and s["id"] not in used), key=lambda c: (anchors._met(far, c), c[1], c[0]))
    out, left = [], []
    for behavior, piece in sorted(pieces, key=lambda p: (anchors._met(fr_far, p[1][0]), p[1][0][1], p[1][0][0])):
        stood = [s for s in anchors.STEPS if any((x + s[0], y + s[1]) in fr_walked for x, y in piece)]  # the sides it is come to from
        sides = [(0, 1)] if behavior in FACING_NORTH else stood or list(anchors.STEPS)
        cell = next((c for c in free if c not in taken and _beside(c, floor, sides)), None)
        if cell is None:
            anchor = min(marks, key=lambda m: (abs(m[0][0] - piece[0][0]) + abs(m[0][1] - piece[0][1]), m), default=(piece[0], piece[0]))
            want = (anchor[1][0] + piece[0][0] - anchor[0][0], anchor[1][1] + piece[0][1] - anchor[0][1])
            cell = min((c for c in shut - taken if _beside(c, floor, sides)), key=lambda c: (abs(c[0] - want[0]) + abs(c[1] - want[1]), c[1], c[0]), default=None)
        if cell is None:
            left += [{"behavior": behavior, "from": list(piece[0])}]
            continue
        for n, source in enumerate(piece):
            if n:  # a long piece answers along its length, as far as the zone has furniture beside the first cell
                along = [c for c in shut - taken if _beside(c, floor, sides) and any(abs(c[0] - a["cell"][0]) + abs(c[1] - a["cell"][1]) == 1 for a in out[-n:])]
                if not along:
                    break
                cell = min(along, key=lambda c: (c[1], c[0]))
            taken.add(cell)
            out.append({"cell": list(cell), "behavior": behavior, "from": list(source)})
    return out, left
