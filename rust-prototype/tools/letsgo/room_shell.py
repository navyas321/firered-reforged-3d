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


def bands(faces, wall, floor, top, lengths):
    """O2: the pictures beside the wall's own that run along a side (`along_the_side`), each a band of its own height: a wainscot, a cornice. Faces that
    start over the storey's `top` are another storey's. [(picture, low, high, share of the sides' faces' area)], lowest first."""
    held = {}
    for f in along_the_side([f for f in faces if f.low < top], lengths):
        a, lo, hi = held.get(f.picture, (0.0, f.low, f.high))
        held[f.picture] = (a + f.area, min(lo, f.low), max(hi, f.high))
    total = sum(a for a, _, _ in held.values())
    out = [(t, lo, hi, area / total) for t, (area, lo, hi) in held.items() if t != wall and 0 < hi - lo < 0.75 * (top - floor)]
    return sorted(out, key=lambda b: (b[1], b[0]))
