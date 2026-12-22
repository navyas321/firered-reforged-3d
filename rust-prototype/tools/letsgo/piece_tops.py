"""BL-3269, BL-3277: the surface of a piece of furniture, measured from its own mesh, so a thing lying on it rests on the surface
where it lies and not on the top of the box round all of it (a desk's lamp, a healing machine's back panel).

`tops(tris)` gives the piece's top over a grid across its box, in the piece's own frame (made facing south: columns from its left to
its right as one faces it, rows from its back to its front) and `rest(tris)` the level most of the piece's top lies at. A triangle is
three (x, y, z) points in metres, y up from the floor. Pure Python: no model file is needed to test it.
"""
NX, NZ = 16, 8
BIN = 0.02     # heights within 2 cm are one level


def _top_at(tris, x, z):
    """The highest point of the piece over (x, z): the largest height any triangle has there, or None."""
    best = None
    for (x0, y0, z0), (x1, y1, z1), (x2, y2, z2) in tris:
        if x < min(x0, x1, x2) - 1e-9 or x > max(x0, x1, x2) + 1e-9 or z < min(z0, z1, z2) - 1e-9 or z > max(z0, z1, z2) + 1e-9:
            continue
        d = (z1 - z2) * (x0 - x2) + (x2 - x1) * (z0 - z2)
        if abs(d) < 1e-12:
            continue
        a = ((z1 - z2) * (x - x2) + (x2 - x1) * (z - z2)) / d
        b = ((z2 - z0) * (x - x2) + (x0 - x2) * (z - z2)) / d
        c = 1 - a - b
        if min(a, b, c) >= -1e-9:
            y = a * y0 + b * y1 + c * y2
            if best is None or y > best:
                best = y
    return best


def _samples(tris, nx, nz):
    xs = [p[0] for t in tris for p in t]
    zs = [p[2] for t in tris for p in t]
    x0, x1, z0, z1 = min(xs), max(xs), min(zs), max(zs)
    return [[_top_at(tris, x0 + (x1 - x0) * (i + 0.5) / nx, z0 + (z1 - z0) * (j + 0.5) / nz) for i in range(nx)] for j in range(nz)]


def rest(tris, samples=None):
    """The level most of the piece's top lies at (the height shared by the most samples; the lower one on a tie), or None."""
    if not tris:
        return None
    grid = samples if samples is not None else _samples(tris, NX, NZ)
    count = {}
    for row in grid:
        for h in row:
            if h is not None:
                count[round(h / BIN)] = count.get(round(h / BIN), 0) + 1
    if not count:
        return None
    best = max(count.values())
    return round(min(k for k, n in count.items() if n == best) * BIN, 3)


def stand(tris):
    """The surface one stands on over the piece's middle: the median of its top at 3 x 3 places there, or None where no triangle lies
    over any of them. Asked of the surface and not of the corners: a seat that is one flat quad has no corner over its own middle."""
    xs = [p[0] for t in tris for p in t]
    zs = [p[2] for t in tris for p in t]
    if not xs:
        return None
    mx, mz, w, d = (min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2, max(xs) - min(xs), max(zs) - min(zs)
    hits = sorted(h for h in (_top_at(tris, mx + w * i, mz + d * j) for i in (-0.15, 0.0, 0.15) for j in (-0.15, 0.0, 0.15)) if h is not None)
    return round(hits[len(hits) // 2], 3) if hits else None


def tops(tris, nx=NX, nz=NZ):
    """{"nx", "nz", "h"} (rows from the back to the front, each from the left to the right; a place no triangle covers takes the piece's
    rest), or None for a piece with no triangles."""
    if not tris:
        return None
    grid = _samples(tris, nx, nz)
    fill = rest(tris, grid)
    if fill is None:
        return None
    return {"nx": nx, "nz": nz, "h": [round(h if h is not None else fill, 3) for row in grid for h in row]}
