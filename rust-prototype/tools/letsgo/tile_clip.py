"""Cutting a triangle at the edges of FireRed's cells (vermilion-canal-over-land-row14).

A surface kept for the cells it covers (Let's Go's sea over FireRed's water) is a few big triangles; one that reaches over a water cell also reaches
over the land beside it. `clip_to_cells` cuts a triangle, in the plane of the map's cells, to the cells given: every piece lies inside one of them,
and the pieces are given as barycentric weights of the triangle's corners, so a caller can build each new vertex from the corners' own position,
normal, pictures and colour (gf2glb.convert's `cut`).

A cell c covers [c - 0.5, c + 0.5) on each axis (area_rules.cell_of). No imports but the standard library."""
import math

EPS = 1e-9


def area_cell(x, z):
    """The cell a point is in (area_rules.cell_of)."""
    return math.floor(x + 0.5), math.floor(z + 0.5)


def _clip_axis(poly, axis, bound, keep_above):
    """Sutherland-Hodgman against one line: poly is a list of (x, z, bary); the part with coordinate >= bound (keep_above) or <= bound is kept."""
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
            out.append((p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1]),
                        tuple(p[2][k] + t * (q[2][k] - p[2][k]) for k in range(3))))
    return out


def _area(poly):
    s = 0.0
    for i in range(len(poly)):
        p, q = poly[i], poly[(i + 1) % len(poly)]
        s += p[0] * q[1] - q[0] * p[1]
    return abs(s) / 2


def _clip_polygon(first, bounds):
    """`first` cut by half-planes ((axis, bound, keep_above), ...); [] when nothing is left."""
    poly = list(first)
    for axis, bound, above in bounds:
        poly = _clip_axis(poly, axis, bound, above)
        if len(poly) < 3:
            return []
    return poly


def clip_to_cells(corners, cells, extent=None):
    """The parts of the triangle `corners` ((x, z) of its three corners, in cells) that lie inside `cells` (a set of (cx, cz)): None when the
    whole triangle does (nothing to cut), else a list of polygons, each a list of barycentric weights (w0, w1, w2) of the corners, one polygon
    per cell the triangle overlaps inside `cells` ([] when none), so the cut follows the cell edges.
    `extent` (width, height of the map in cells): when given, everything beyond the map's cells counts as inside. It is cut at the map's edge
    into pieces that meet the cells' own pieces edge to edge: the strips west and east of the map (one per row, and one each beyond the first
    and last rows) and north and south of it (one per column), so no vertex of a piece beyond lies on the middle of a cell piece's side."""
    xs = [c[0] for c in corners]
    zs = [c[1] for c in corners]
    first = ((corners[0][0], corners[0][1], (1.0, 0.0, 0.0)), (corners[1][0], corners[1][1], (0.0, 1.0, 0.0)), (corners[2][0], corners[2][1], (0.0, 0.0, 1.0)))
    if _area(first) < EPS and max(max(xs) - min(xs), max(zs) - min(zs)) > 1.0 + 1e-6:
        # BUG-1aadb31e (Vermilion's kerb): an upright face longer than a cell is cut along its length, cell by cell; kept whole by its middle, a kerb 12 cells long stayed
        # hanging over the sea as a dark rail and lines.
        axis = 0 if max(xs) - min(xs) >= max(zs) - min(zs) else 1
        along = xs if axis == 0 else zs
        across = sum(zs if axis == 0 else xs) / 3
        pieces, outside = [], False
        for k in range(math.floor(min(along) + 0.5), math.floor(max(along) + 0.5) + 1):
            poly = _clip_polygon(first, ((axis, k - 0.5, True), (axis, k + 0.5, False)))
            if len(poly) < 3 or max(p[axis] for p in poly) - min(p[axis] for p in poly) <= 1e-6:
                continue
            cell = area_cell(k, across) if axis == 0 else area_cell(across, k)
            if cell in cells or (extent is not None and not _in_map(cell, extent)):
                pieces.append([p[2] for p in poly])
            else:
                outside = True
        return pieces if outside else None
    if _area(first) < EPS:
        # a face with no area seen from above (a vertical edge of the sea) is drawn whole when its middle is on the cells, else not at all
        mid = area_cell((xs[0] + xs[1] + xs[2]) / 3, (zs[0] + zs[1] + zs[2]) / 3)
        return None if (mid in cells or (extent is not None and not _in_map(mid, extent))) else []
    pieces = []
    outside = False
    x0, x1 = math.floor(min(xs) + 0.5), math.floor(max(xs) + 0.5)
    z0, z1 = math.floor(min(zs) + 0.5), math.floor(max(zs) + 0.5)
    if extent is not None:
        w, h = extent
        x0, x1, z0, z1 = max(x0, 0), min(x1, w - 1), max(z0, 0), min(z1, h - 1)
        # beyond the map: disjoint strips that end on the cells' lines along the map's edge (west and east of the map take the corners)
        rows = [((1, cz - 0.5, True), (1, cz + 0.5, False)) for cz in range(max(z0, 0), min(z1, h - 1) + 1)]
        columns = [((0, cx - 0.5, True), (0, cx + 0.5, False)) for cx in range(max(x0, 0), min(x1, w - 1) + 1)]
        sets = [((0, -0.5, False),) + s for s in [((1, -0.5, False),), ((1, h - 0.5, True),)] + rows]
        sets += [((0, w - 0.5, True),) + s for s in [((1, -0.5, False),), ((1, h - 0.5, True),)] + rows]
        sets += [((1, -0.5, False),) + s for s in columns] + [((1, h - 0.5, True),) + s for s in columns]
        for bounds in sets:
            poly = _clip_polygon(first, bounds)
            if len(poly) >= 3 and _area(poly) > EPS:
                pieces.append([p[2] for p in poly])
    for cx in range(x0, x1 + 1):
        for cz in range(z0, z1 + 1):
            poly = _clip_polygon(first, ((0, cx - 0.5, True), (0, cx + 0.5, False), (1, cz - 0.5, True), (1, cz + 0.5, False)))
            if len(poly) < 3 or _area(poly) <= EPS:
                continue
            if (cx, cz) in cells:
                pieces.append([p[2] for p in poly])
            else:
                outside = True
    return pieces if outside else None


def _in_map(cell, extent):
    return 0 <= cell[0] < extent[0] and 0 <= cell[1] < extent[1]
