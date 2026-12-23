"""Cutting a triangle at straight lines (the maker's copy of the parts of ../tile_clip.py it needs): the pieces are given as barycentric
weights of the triangle's corners, so a new vertex is built from the corners' own position, normal, pictures and colour. No imports."""


def _clip_axis(poly, axis, bound, keep_above):
    """Sutherland-Hodgman against one line: poly is a list of (u, v, weights); the part with coordinate >= bound (keep_above) or <= bound."""
    out = []
    n = len(poly)
    for i in range(n):
        p, q = poly[i], poly[(i + 1) % n]
        dp = (p[axis] - bound) if keep_above else (bound - p[axis])
        dq = (q[axis] - bound) if keep_above else (bound - q[axis])
        if dp >= 0:
            out.append(p)
        if (dp > 0 and dq < 0) or (dp < 0 and dq > 0):
            t = dp / (dp - dq)
            out.append((p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1]), tuple(p[2][k] + t * (q[2][k] - p[2][k]) for k in range(3))))
    return out


def clip(corners, bounds):
    """The triangle `corners` ((u, v) of its three corners) cut by half-planes ((axis, bound, keep_above), ...): the weights of the corners of
    what is left, [] when nothing is."""
    poly = [(u, v, tuple(1.0 if k == i else 0.0 for k in range(3))) for i, (u, v) in enumerate(corners)]
    for axis, bound, above in bounds:
        poly = _clip_axis(poly, axis, bound, above)
        if len(poly) < 3:
            return []
    return [p[2] for p in poly]
