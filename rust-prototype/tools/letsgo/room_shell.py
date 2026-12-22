"""The room's shell from its own model (design own rooms, O2 and O6). O2: the wall is the wall of the storey one stands in, with its wainscot or
cornice as bands. A face here is (picture, area, low, high), in the model's units."""


def storey(faces, floor, unit):
    """O2: (the faces that start within one cell of the floor, the top of the lowest storey): the lowest top among those at least 1.5 cells high, else
    the highest top there is. With none starting that low (a model whose floor is not where it is thought to be): all, to the highest."""
    low = [f for f in faces if f[2] <= floor + unit] or list(faces)
    tops = [f[3] for f in low if f[3] - max(f[2], floor) >= 1.5 * unit]
    return low, (min(tops) if tops else max((f[3] for f in low), default=floor))


def bands(faces, wall, floor, top, sides):
    """O2: the pictures beside the wall's own that go along half the sides or more, each a band of its own height: a wainscot, a cornice. `sides`: the
    length of the room's four sides. Faces that start over the storey's `top` are another storey's. [(picture, low, high, share of the faces' area)],
    lowest first."""
    held = {}
    for t, area, low, high in faces:
        if low < top:
            a, lo, hi = held.get(t, (0.0, low, high))
            held[t] = (a + area, min(lo, low), max(hi, high))
    total = sum(a for a, _, _ in held.values())
    out = []
    for t, (area, lo, hi) in held.items():
        height = hi - lo
        if t != wall and height > 0 and height < 0.75 * (top - floor) and area / height >= sides / 2:
            out.append((t, lo, hi, area / total))
    return sorted(out, key=lambda b: (b[1], b[0]))
