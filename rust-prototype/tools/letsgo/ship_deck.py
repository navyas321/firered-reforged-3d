"""BUG-eb16ea34 (design SSANNE-DECK-1222): the plan of the S.S. Anne's deck, on FireRed's own cells; no file is read. A cell (x, z) spans x-0.5..x+0.5.
Let's Go's ship is another shape than FireRed's deck, so laying it over the cells and cutting where they differ cut at every border; the deck is built on the
cells from a few of Let's Go's parts instead."""
import math

FAR = 30.0      # cells the deck runs on past the map's edge: RED's camera sees past FireRed's last column, FireRed's never did


def walked(fm):
    """The cells reached from the map's warps over '.' tiles, four ways (cabin roofs and the pier carry no collision and are not walked)."""
    tiles = fm["tiles"]
    open_ = lambda c: 0 <= c[1] < len(tiles) and 0 <= c[0] < len(tiles[c[1]]) and tiles[c[1]][c[0]] == "."
    seen = {tuple(w["at"]) for w in fm.get("warps", []) if open_(tuple(w["at"]))}
    todo = list(seen)
    while todo:
        x, z = todo.pop()
        for c in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
            if c not in seen and open_(c):
                seen.add(c)
                todo.append(c)
    return seen


def floor_cells(fm, plan, kinds, kind_at):
    """What the planks carry: the walked cells, the cells of the plan's pieces that stand on the floor, and FireRed's plank strip south of the cabin (`railing`)."""
    pieces = {(c[0], c[1]) for row in plan or [] if (kinds or {}).get(row["kind"], {}).get("class") == "piece" for c in row["cells"]}
    w, h = len(fm["tiles"][0]), len(fm["tiles"])
    return walked(fm) | pieces | {(x, z) for z in range(h) for x in range(w) if kind_at((x, z)) == "railing"}


def cabin_cells(fm, floor, kind_at):
    """The cabin: a cell that is not floor, sea or pier with a floor cell west of it in its row and a floor cell south of it in its column."""
    w, h = len(fm["tiles"][0]), len(fm["tiles"])
    return {(x, z) for z in range(h) for x in range(w)
            if (x, z) not in floor and kind_at((x, z)) not in ("sea", "pier")
            and any((i, z) in floor for i in range(x)) and any((x, k) in floor for k in range(z + 1, h))}


def outline(cells):
    """The convex hull of the cells' squares, clockwise on the screen from the west (z runs south), no point on a straight side. FireRed's steps lie on its
    sides, so it is FireRed's own slanted bow."""
    pts = sorted({(x + dx, z + dz) for x, z in cells for dx in (-0.5, 0.5) for dz in (-0.5, 0.5)})

    def half(seq):
        out = []
        for p in seq:
            while len(out) > 1 and (out[-1][0] - out[-2][0]) * (p[1] - out[-2][1]) - (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0]) <= 1e-9:
                out.pop()
            out.append(p)
        return out[:-1]
    return half(pts) + half(pts[::-1])


def run_on(poly, w, h, far=FAR):
    """(the outline with its points on a map edge moved `far` cells further out, the numbers of the sides that lie on an edge: open, the ship runs on).
    Side i runs from point i to point i + 1."""
    n = len(poly)
    edges = [(0, -0.5, -1), (0, w - 0.5, 1), (1, -0.5, -1), (1, h - 0.5, 1)]      # (axis, the edge, outward)
    opened = [i for i in range(n) if any(abs(poly[i][a] - e) < 1e-6 and abs(poly[(i + 1) % n][a] - e) < 1e-6 for a, e, _ in edges)]
    moved = []
    for p in poly:
        q = list(p)
        for a, e, out in edges:
            if abs(p[a] - e) < 1e-6:
                q[a] = e + far * out
        moved.append(tuple(q))
    return moved, opened


def cabin_runs(cabin, poly):
    """[(x0, x1, z0, z1)]: the cabin's closed boxes. Each column's row intervals; next columns with the same interval are one run; a run on the outline's
    moved side reaches it."""
    cols = {}
    for x, z in sorted(cabin):
        runs = cols.setdefault(x, [])
        if runs and runs[-1][1] == z - 1:
            runs[-1][1] = z
        else:
            runs.append([z, z])
    out = []
    for x in sorted(cols):
        for z0, z1 in cols[x]:
            prev = next((r for r in out if r[1] == x - 0.5 and r[2] == z0 - 0.5 and r[3] == z1 + 0.5), None)
            if prev:
                prev[1] = x + 0.5
            else:
                out.append([x - 0.5, x + 0.5, z0 - 0.5, z1 + 0.5])
    lo = [min(p[a] for p in poly) for a in (0, 1)]
    hi = [max(p[a] for p in poly) for a in (0, 1)]
    for r in out:
        for i, end, sign in ((0, lo[0], -1), (1, hi[0], 1), (2, lo[1], -1), (3, hi[1], 1)):
            if abs(r[i] + sign * FAR - end) < 1e-6:
                r[i] = end
    return sorted((tuple(r) for r in out), key=lambda r: (r[0], r[2]))


def _outward(a, b):
    """The unit normal out of a clockwise-on-screen outline's side a -> b."""
    dx, dz = b[0] - a[0], b[1] - a[1]
    n = math.hypot(dx, dz)
    return dz / n, -dx / n


def rail_lines(poly, opened, cabin):
    """The rail's polylines, along the outline from the open end round the bow: every side but the open ones, sampled every half cell; a stretch half a cell
    inside which the cabin stands carries no rail (its wall is there)."""
    runs = cabin_runs(cabin, poly)
    n = len(poly)
    start = opened[0] if opened else 0
    lines, line = [], []

    def end():
        nonlocal line
        if len(line) > 1:
            lines.append(line)
        line = []
    for k in range(n):
        i = (start - 1 - k) % n        # backwards round the outline, starting at the side before the first open one
        if i in opened:
            end()
            continue
        a, b = poly[(i + 1) % n], poly[i]
        out = _outward(poly[i], poly[(i + 1) % n])
        length = math.dist(a, b)
        steps = max(1, round(length / 0.5))
        for s in range(steps):
            p = [(a[0] + (b[0] - a[0]) * t / steps, a[1] + (b[1] - a[1]) * t / steps) for t in (s, s + 1)]
            mx, mz = (p[0][0] + p[1][0]) / 2 - out[0] * 0.5, (p[0][1] + p[1][1]) / 2 - out[1] * 0.5
            if any(x0 < mx < x1 and z0 < mz < z1 for x0, x1, z0, z1 in runs):
                end()
                continue
            if not line:
                line = [p[0]]
            elif len(line) > 1 and abs((line[-1][0] - line[-2][0]) * (p[1][1] - line[-2][1]) - (line[-1][1] - line[-2][1]) * (p[1][0] - line[-2][0])) < 1e-6:
                line.pop()
            line.append(p[1])
    end()
    return [[(round(x, 4), round(z, 4)) for x, z in l] for l in lines]


def offset(poly, d):
    """The outline moved `d` cells outward: each side shifted along its normal, next sides met again."""
    n = len(poly)
    sides = []
    for i in range(n):
        a, b = poly[i], poly[(i + 1) % n]
        o = _outward(a, b)
        sides.append(((a[0] + o[0] * d, a[1] + o[1] * d), (b[0] - a[0], b[1] - a[1])))
    out = []
    for i in range(n):
        (p, u), (q, v) = sides[i - 1], sides[i]
        den = u[0] * v[1] - u[1] * v[0]
        t = ((q[0] - p[0]) * v[1] - (q[1] - p[1]) * v[0]) / den
        out.append((p[0] + u[0] * t, p[1] + u[1] * t))
    return out
