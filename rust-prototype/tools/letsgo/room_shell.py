"""The room's shell from its own model (design own rooms, O2 and O6). O2: the wall is the wall of the storey one stands in, with its wainscot or
cornice as bands. A face here is a `Face`, in the model's units."""
from collections import namedtuple

# side: "W", "E", "N" or "S" where the face lies along that edge of the floor box and faces the room, else None. run: (lowest, highest) point of the
# face along that side. part: its part's number. thing: whether its part is a thing (a candidate of some kind, by name or material word).
# wall: whether its part is called wall (by name, or by a material whose first word is wall).
Face = namedtuple("Face", "picture area low high side run part thing tri cols wall", defaults=(False,))


def wall_first(faces):
    """O2: the faces of the parts called wall; all of them where a model names none (the Marts' floor runs under their walls, so the faces at its edge
    are the fridge and the shelves)."""
    return [f for f in faces if f.wall] or list(faces)


def inner_box(box, faces):
    """O3: the floor box ((x0, x1), (z0, z1)) drawn in, on each side, to where the faces of the parts called wall stand (their middle by area)."""
    edges = {"W": box[0][0], "E": box[0][1], "N": box[1][0], "S": box[1][1]}
    for side, axis, way in (("W", 0, 1), ("E", 0, -1), ("N", 2, 1), ("S", 2, -1)):
        at = sorted((sum(f.cols[0][v][axis] for v in f.tri) / 3, f.area) for f in faces if f.wall and f.side == side)
        half = sum(a for _, a in at) / 2
        for p, a in at:
            half -= a
            if half <= 0:
                if (p - edges[side]) * way > 0:
                    edges[side] = p
                break
    return (edges["W"], edges["E"]), (edges["N"], edges["S"])


def storey(faces, floor, unit):
    """O2: (the faces that start within one cell of the floor, the top of the lowest storey): the lowest top among those at least 1.5 cells high, else
    the highest top there is. With none starting that low (a model whose floor is not where it is thought to be): all, to the highest."""
    low = [f for f in faces if f.low <= floor + unit] or list(faces)
    tops = [f.high for f in low if f.high - max(f.low, floor) >= 1.5 * unit]
    return low, (min(tops) if tops else max((f.high for f in low), default=floor))


def covered(runs):
    """The length the runs (lowest, highest) cover between them."""
    total, end = 0.0, None
    for lo, hi in sorted(runs):
        if end is None or lo > end:
            total, end = total + (hi - lo), hi
        elif hi > end:
            total, end = total + (hi - end), hi
    return total


def along_the_side(faces, lengths):
    """O2 (c): the faces on a side whose part, or whose parts of one picture joined, runs along at least half of that side. `lengths`: {side: length}."""
    groups = {}
    for f in faces:
        if f.side:
            for key in ((f.side, "part", f.part), (f.side, "picture", f.picture)):
                groups.setdefault(key, []).append(f.run)
    long = {key for key, runs in groups.items() if covered(runs) >= lengths[key[0]] / 2 - 1e-6}
    return [f for f in faces if f.side and ((f.side, "part", f.part) in long or (f.side, "picture", f.picture) in long)]


def bands(faces, wall, floor, top, lengths, unit=None):
    """O2: the pictures beside the wall's own that run along a side (`along_the_side`), each a band of its own height: a wainscot, a cornice. Faces that
    start over the storey's `top` are another storey's. [(picture, low, high, share of the sides' faces' area)], lowest first."""
    over = []      # a header standing on the wall's own picture is this wall's (the Mart's), though it starts over the storey's top
    head = max((f.high for f in along_the_side([f for f in faces if f.picture == wall and f.low < top], lengths)), default=None)
    if unit and head is not None:
        over = [f for f in faces if f.picture != wall and f.low >= top and f.low >= head - 0.15 * unit and f.high <= floor + 3.1 * unit]
    held = {}
    for f in along_the_side([f for f in faces if f.low < top] + over, lengths):
        a, lo, hi = held.get(f.picture, (0.0, f.low, f.high))
        held[f.picture] = (a + f.area, min(lo, f.low), max(hi, f.high))
    total = sum(a for a, _, _ in held.values())
    out = [(t, lo, hi, area / total) for t, (area, lo, hi) in held.items() if t != wall and 0 < hi - lo < 0.75 * (top - floor)]
    return sorted(out, key=lambda b: (b[1], b[0]))


# O6: the shell. FireRed's floor signs (and its ice, water and grates) are never covered, and a gym keeps its tiles (D-1364).
SIGNS = ("spin arrow", "stop pad", "warp pad", "ice", "water", "pool", "grate")
FLAT = 0.25      # cells: a part no deeper than this from a side's edge line is fixed to that wall


def plane(faces, side, axis, default):
    """Where the wall of `side` stands along `axis`: the middle, by area, of its faces; `default` with none."""
    at = sorted((sum(f.cols[0][v][axis] for v in f.tri) / 3, f.area) for f in faces if f.side == side)
    half = sum(a for _, a in at) / 2
    for p, a in at:
        half -= a
        if half <= 0:
            return p
    return default


# The League's rooms (the Elite Four's and the Champion's): their models' floors are the battle courts, many pictures and levels of paint on one floor, which the
# floor's one tiled picture cannot show. Such a room walks on its model's own floor whether or not the model fits FireRed's room.
COURT_MODELS = "t010champ/"
COURT_WAY_IN = 2      # FireRed's way on stands two cells in front of a court's gate (the Elite Four's rooms)


def shell_floor_allowed(room_name, kinds):
    """O6 (D-1364): a room with floor signs, and every gym, keeps its tiled floor. `kinds`: the kind names of its cells."""
    return "Gym" not in room_name and not any(k in SIGNS for k in kinds)


def bare_cells(flat, cells):
    """The cells of `cells` [(x, z)] under whose middle none of the triangles `flat` [((x, z), (x, z), (x, z))], in cells, lies, sorted. A model's floor
    with a hole in it (the Champion room's, lent to the Indigo Center) showed black there: the game lays its own floor on these."""
    todo = {(x + 0.5, z + 0.5) for x, z in cells}
    for a, b, c in flat:
        d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
        if abs(d) < 1e-9:
            continue
        lo, hi = (min(a[0], b[0], c[0]), min(a[1], b[1], c[1])), (max(a[0], b[0], c[0]), max(a[1], b[1], c[1]))
        for x, z in [p for p in todo if lo[0] <= p[0] <= hi[0] and lo[1] <= p[1] <= hi[1]]:
            u = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (z - c[1])) / d
            v = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (z - c[1])) / d
            if u >= -1e-6 and v >= -1e-6 and u + v <= 1 + 1e-6:
                todo.discard((x, z))
    return sorted((int(x), int(z)) for x, z in todo)


def side_cells(box, side):
    """The cells just beyond `side` of FireRed's floor box ((x0, x1), (z0, z1), in cells)."""
    (x0, x1), (z0, z1) = box
    x0, x1, z0, z1 = int(x0), int(x1), int(z0), int(z1)
    return {"N": [(x, z0 - 1) for x in range(x0, x1)], "W": [(x0 - 1, z) for z in range(z0, z1)], "E": [(x1, z) for z in range(z0, z1)]}[side]


def straight_side(box, side, open_cell):
    """O6: whether FireRed's wall along `side` of its floor box is one straight line: no cell beyond it is open (`open_cell(x, z)`). An open cell with no
    open cell beside it is wall ((1, 0) in every Center, the room's own tanks and pillars were lost for it)."""
    open_ = lambda x, z: open_cell(x, z) and any(open_cell(*n) for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)))
    return not any(open_(*c) for c in side_cells(box, side))


def beside_ways(length, ways):
    """O6: the stretches of a side (0..length, in cells) left when FireRed's doors and ways (`ways`: (from, to) along it) are cut out of it."""
    at, out = 0.0, []
    for lo, hi in sorted(ways):
        if lo > at:
            out.append((at, min(lo, length)))
        at = max(at, hi)
    if at < length:
        out.append((at, length))
    return out


def flat_on_wall(tris, axis, edge, floor, top, unit):
    """The faces of `tris` that lie flat on the wall of the side at `edge` along `axis` (0: x, a west or east wall; 2: z, the north wall): upright in the
    wall's own plane, within half a cell of the edge, wholly half a cell or more over the floor and under `top`. A poster painted into a larger part."""
    out = []
    for t in tris:
        p = [t[2][0][v] for v in t[1]]
        at = [q[axis] for q in p]
        if max(at) - min(at) <= 0.03 * unit and abs(at[0] - edge) <= 0.55 * unit and min(q[1] for q in p) >= floor + 0.5 * unit and max(q[1] for q in p) < top:
            out.append(t)
    return out


# The things that hang: where the own room shows one on a side, FireRed's thing there is not borrowed too.
HUNG_WORDS = {"window", "poster", "picture", "clock", "calendar"}


def hangs(words):
    """Whether a part of these words is a thing that hangs."""
    return bool(set(words) & HUNG_WORDS)


# review-1700 M1 (R15): the words a part of Let's Go's room must carry to stand for FireRed's wall thing of a kind: window for window, map for map, sign
# for sign. A kind with no row (every door and doorway, lamps, buttons) is never stood for: FireRed's own piece is kept.
STANDS_FOR = {"window": {"window"}, "window end": {"window"}, "picture": {"picture"}, "poster": {"poster", "picture"}, "town map": {"map"},
              "blackboard": {"blackboard"}, "notice": {"calendar", "pamphlet"}, "porthole": {"porthole"}, "floor sign": {"plate"}}


def joined_spans(spans, gap):
    """`spans` [(from, to, words)] with those of the same words that meet, or lie nearer than `gap`, as one; by words, then along."""
    out = []
    for a, b, words in sorted(spans, key=lambda s: (sorted(s[2]), s[0])):
        if out and out[-1][2] == words and a <= out[-1][1] + gap:
            out[-1] = (out[-1][0], max(out[-1][1], b), words)
        else:
            out.append((a, b, words))
    return out


def shown_on(kind, cells, spans, box):
    """Whether FireRed's wall thing of `kind` on `cells` is one the shell's sides already show: `spans` {side: [(from, to, words)] along the side, in
    cells} of what hangs on each, `box` FireRed's floor box. Each cell needs a part of the kind over half its width or more."""
    (fx0, fx1), (fz0, fz1) = box

    same = STANDS_FOR.get(kind, set())

    def over(side, at):
        return any(min(b, at + 1) - max(a, at) >= 0.5 and same & set(words) for a, b, words in spans.get(side, []))
    return bool(same) and all(over("N", x) if y <= fz0 else over("W", y) if x <= fx0 else x >= fx1 - 1 and over("E", y) for x, y in cells)
