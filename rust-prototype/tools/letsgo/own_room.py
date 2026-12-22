"""A room that has its own room in Let's Go is made of that room's own things (design own rooms, O1 to O5). The rules are here; the importer's model
(`Model`: m["bones"], extent, triangles) is given in, so a made-up model can be given too."""


def up_area(model, part):
    """The upward-facing (level) area of a part and what is under it, in model units squared."""
    total = 0.0
    for mi, f, cols, nr in model.triangles([part]):
        a, b, c = (cols[0][v] for v in f)
        u, w = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        n = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        size = (n[0] ** 2 + n[1] ** 2 + n[2] ** 2) ** 0.5
        if size > 1e-6 and abs(n[1]) / size >= 0.95:
            total += size / 2
    return total


def floor_parts(model, is_floor, level, reach):
    """O1: the parts named a floor whose top lies within `reach` of the floor's `level`: the floor one walks, not a gallery over the room.
    [(part, extent)]."""
    out = []
    for i, b in enumerate(model.m["bones"]):
        if is_floor(b["name"]):
            e = model.extent([i])
            if e and abs(e[1][1] - level) <= reach:
                out.append((i, e))
    return out


def floor_part(model, parts):
    """O1: of `floor_parts`, the one with the most upward-facing area (a rim's box is larger than the tiles it goes round); None for none."""
    return max(parts, key=lambda p: up_area(model, p[0]))[0] if parts else None


def floor_box(parts):
    """O1: the room's bounds, ((x0, x1), (z0, z1)) of all the floor parts at that level; None for none."""
    if not parts:
        return None
    return ((min(e[0][0] for _, e in parts), max(e[0][1] for _, e in parts)),
            (min(e[2][0] for _, e in parts), max(e[2][1] for _, e in parts)))
