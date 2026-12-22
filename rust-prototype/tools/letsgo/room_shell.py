"""The room's shell from its own model (design own rooms, O2 and O6). O2: the wall is the wall of the storey one stands in, with its wainscot or
cornice as bands. A face here is a `Face`, in the model's units."""
from collections import namedtuple

# side: "W", "E", "N" or "S" where the face lies along that edge of the floor box and faces the room, else None. run: (lowest, highest) point of the
# face along that side. part: its part's number. thing: whether its part is a thing (a candidate of some kind, by name or material word).
Face = namedtuple("Face", "picture area low high side run part thing tri cols")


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


def shell_floor_allowed(room_name, kinds):
    """O6 (D-1364): a room with floor signs, and every gym, keeps its tiled floor. `kinds`: the kind names of its cells."""
    return "Gym" not in room_name and not any(k in SIGNS for k in kinds)


def side_cells(box, side):
    """The cells just beyond `side` of FireRed's floor box ((x0, x1), (z0, z1), in cells)."""
    (x0, x1), (z0, z1) = box
    x0, x1, z0, z1 = int(x0), int(x1), int(z0), int(z1)
    return {"N": [(x, z0 - 1) for x in range(x0, x1)], "W": [(x0 - 1, z) for z in range(z0, z1)], "E": [(x1, z) for z in range(z0, z1)]}[side]


def straight_side(box, side, open_cell):
    """O6: whether FireRed's wall along `side` of its floor box is one straight line: no cell beyond it is open (`open_cell(x, z)`)."""
    return not any(open_cell(*c) for c in side_cells(box, side))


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


def shown_on(cells, spans, box):
    """Whether FireRed's wall thing on `cells` is one the shell's sides already show: `spans` {side: [(from, to)] along the side, in cells} of what
    hangs on each, `box` FireRed's floor box."""
    (fx0, fx1), (fz0, fz1) = box

    def over(side, at):
        return any(a < at + 1 and b > at for a, b in spans.get(side, []))
    return all(over("N", x) if y <= fz0 else over("W", y) if x <= fx0 else x >= fx1 - 1 and over("E", y) for x, y in cells)
