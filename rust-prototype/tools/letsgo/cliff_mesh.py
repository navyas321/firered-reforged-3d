"""BUG-a30905d0: a Sevii island's outdoor walls wear the donor's own cliff pieces, not flat panels.

The donor town's hillside (town009_00_cliff_01, _02, _03) is three stacked terrace nodes of about a tile each: sloped, irregular faces in two cliff pictures,
the top one with a soil band and a grass rim. `band_templates` cuts one cell's width out of each node, along the donor's own straight run (tile_clip.clip_to_cells,
so every piece is a part of a donor triangle with its own pictures' coordinates), and `mesh_faces` tiles them along every wall side of a map:

 * ONE band grid per map: every band stands between base + g * bh and base + (g + 1) * bh, base the lowest ground a wall side stands on. A cell whose ground is
   higher has its top on the grid too (whole bands more), so bands of neighbouring sides always meet at the same height.
 * Every cell piece is the same width as the cell, and its relief fades to nothing at the cell's side edge, at the band's joints and at its foot: those lie on
   the wall's own plane, so a piece meets the next one along the side, the band above and below it, and the side round a corner (both stand on the corner's
   vertical line) with no gap and no loose end. A wall side exists only where `made_faces` makes one (`wall_runs`): each ends on a corner another side or the
   map's edge has.
 * The picture on a face is the picture the donor's piece wears, at the donor's own coordinates.
No imports but the standard library and tile_clip."""
import math
import re

import tile_clip

NODE = re.compile(r'cliff_0(\d)')
ALONG = math.cos(math.radians(25))      # a face counts for a direction when its flat normal is within 25 degrees of it
FLAT = 0.9                              # |normal y| under this: not a floor or a lid
KEEP_LEAN = 0.25                        # how much of a band's own lean back a tiled band keeps (the rest is shaved off: a wall one cell thick)
EDGE_FADE = 0.15                        # tiles: the relief goes to nothing over this much at a cell's side edge
JOINT_FADE = 0.2                        # of the band's height: the same at its foot and its top
VARIANTS = 3
SNAP = 0.03                             # of the band's height: a vertex this near its foot or top is on it
MAX_RELIEF = 0.35                       # tiles


def _normal(t):
    ax, ay, az = (t[1][i] - t[0][i] for i in range(3))
    bx, by, bz = (t[2][i] - t[0][i] for i in range(3))
    n = (ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx)
    ln = math.sqrt(sum(c * c for c in n))
    return (0.0, 0.0, 0.0) if ln == 0 else tuple(c / ln for c in n), ln / 2


def _smooth(x):
    x = min(1.0, max(0.0, x))
    return x * x * (3 - 2 * x)


def run_direction(detail):
    """The axis (dx, dz) the donor's cliff pieces face most (by area): its straight run."""
    area = {}
    for _, t, _, node in detail:
        if not NODE.search(node):
            continue
        n, a = _normal(t)
        h = math.hypot(n[0], n[2])
        if abs(n[1]) >= FLAT or h == 0:
            continue
        for d in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            if (n[0] * d[0] + n[2] * d[1]) / h >= ALONG:
                area[d] = area.get(d, 0.0) + a
    return max(sorted(area), key=area.get) if area else None


def _cell_pieces(tris, k):
    """The parts of the triangles [(mat, [(u, y, w)] * 3, [uv] * 3)] that lie in the column of cells u in [k - .5, k + .5), cut with tile_clip: [(mat, [(u, y, w)] * 3, [uv] * 3)]."""
    out = []
    for mat, t, uv in tris:
        us = [p[0] for p in t]
        if max(us) < k - 0.5 or min(us) >= k + 0.5 + 1e-9:
            continue
        ws = [p[2] for p in t]
        lo, hi = math.floor(min(ws) + 0.5), math.floor(max(ws) + 0.5)
        # the cell is cut in two halves (a vertex of its own in the middle, where the variant's own relief is): the clip works on (x, z) = (w, 2 u + .5 - 2 k), whose
        # cells of one unit are the halves of u: k - .5 to k and k to k + .5
        pieces = []
        for j in (0, 1):
            got = tile_clip.clip_to_cells([(p[2], 2 * (p[0] - k) + 0.5) for p in t], {(cw, j) for cw in range(lo, hi + 1)})
            pieces += [[(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)]] if got is None else got
        for poly in pieces:
            pts = []
            for bw in poly:
                pts.append((tuple(sum(bw[i] * t[i][c] for i in range(3)) for c in range(3)), tuple(sum(bw[i] * uv[i][c] for i in range(3)) for c in range(2))))
            for i in range(1, len(pts) - 1):
                out.append((mat, [pts[0][0], pts[i][0], pts[i + 1][0]], [pts[0][1], pts[i][1], pts[i + 1][1]]))
    return out


def band_templates(detail):
    """`detail` = stand_in.glb_faces(path, detail=True). {band: [variant]} for each of the donor's cliff nodes (band = the node's number), a variant being
    dict(pieces=[(material, [(u, y, w)] * 3, [uv] * 3)], height): u across the cell (-.5..+.5), y from the foot as a part of the band (0..1), w out of the wall
    plane (tiles, outward). {} when the donor has fewer than two cliff nodes or no straight run."""
    d = run_direction(detail)
    if d is None:
        return {}
    t = (-d[1], d[0])
    nodes = {}
    for mat, tri, uv, node in detail:
        m = NODE.search(node)
        if not m:
            continue
        n, a = _normal(tri)
        h = math.hypot(n[0], n[2])
        if abs(n[1]) >= FLAT or h == 0 or (n[0] * d[0] + n[2] * d[1]) / h < ALONG:
            continue
        # donor coordinates: u along the run, w out of it
        nodes.setdefault(int(m.group(1)), []).append((mat, [(p[0] * t[0] + p[2] * t[1], p[1], p[0] * d[0] + p[2] * d[1]) for p in tri], uv))
    if len(nodes) < 2:
        return {}
    templates = {}
    for band, tris in sorted(nodes.items()):
        by_cell = {}
        for mat, p, uv in tris:
            by_cell.setdefault(math.floor(sum(q[0] for q in p) / 3 + 0.5), []).append(1)
        counts = sorted(len(v) for v in by_cell.values())
        median = counts[len(counts) // 2]
        cands = sorted(by_cell, key=lambda k: (abs(len(by_cell[k]) - median), k))
        variants = []
        for k in cands:
            pieces = _cell_pieces(tris, k)
            if not pieces:
                continue
            ys = [q[1] for _, p, _ in pieces for q in p]
            y0, y1 = min(ys), max(ys)
            span = y1 - y0
            if span < 0.2:
                continue
            # the band's own lean: the face's w at its foot and at its top (the mean of the vertices there)
            foot = [q[2] for _, p, _ in pieces for q in p if q[1] - y0 <= SNAP * span]
            top = [q[2] for _, p, _ in pieces for q in p if y1 - q[1] <= SNAP * span]
            if not foot or not top:
                continue
            w0, w1 = sum(foot) / len(foot), sum(top) / len(top)
            out = []
            for mat, p, uv in pieces:
                v = []
                if _outward(p) != list(p):      # the donor's winding: every piece is made to face out (+w) once it stands on a side
                    p, uv = [p[0], p[2], p[1]], [uv[0], uv[2], uv[1]]
                for (u, y, w) in p:
                    s = min(1.0, max(0.0, (y - y0) / span))
                    s = 0.0 if s <= SNAP else 1.0 if s >= 1 - SNAP else s
                    lin = w0 + (w1 - w0) * s
                    # the face's own relief out of its straight line, a quarter of its lean kept; a joint (the band's foot and top) lies on the wall plane
                    rel = 0.0 if s in (0.0, 1.0) else max(-MAX_RELIEF, min(MAX_RELIEF, (w - lin) + KEEP_LEAN * (lin - w0)))
                    v.append((max(-0.5, min(0.5, u - k)), s, rel))
                out.append((mat, v, uv))
            mids = sorted({(round(q[1], 4), q[2]) for _, p, _ in out for q in p if abs(q[0]) < 1e-6} | {(0.0, 0.0), (1.0, 0.0)})
            variants.append(dict(pieces=out, height=span, middle=mids))
            if len(variants) == VARIANTS:
                break
        if not variants:
            return {}
        templates[band] = variants
    # the outline every band has where one cell's piece meets the next one in the same plane: ONE function for all bands and variants (whichever two meet, they agree)
    every = [v for vs in templates.values() for v in vs]
    rows = sorted({sv for v in every for sv, _ in v['middle']})
    edge = [(sv, sum(_prof(v['middle'], sv) for v in every) / len(every)) for sv in rows]
    for v in every:
        v['edge'] = edge
    return templates


def _world(x, z, side, u, y, w):
    sx, sz = side
    return (x + sx * (0.5 + w) - sz * u, y, z + sz * (0.5 + w) + sx * u)


def _outward(p):
    """The three vertices (u, y, w) in the order whose world normal faces out (+w) once the piece stands on a side."""
    # world: x = w * sx - u * sz, z = w * sz + u * sx: for side (1, 0): x = w, z = u
    w3 = [_world(0, 0, (1, 0), q[0], q[1], q[2]) for q in p]
    n, _ = _normal(w3)
    return list(p) if n[0] >= 0 else [p[0], p[2], p[1]]


def _prof(foot, u):
    """A sorted [(position, value)] at `u`, joined by straight lines."""
    lo = foot[0]
    for hi in foot[1:]:
        if u <= hi[0]:
            span = hi[0] - lo[0]
            return lo[1] if span <= 1e-12 else lo[1] + (hi[1] - lo[1]) * (u - lo[0]) / span
        lo = hi
    return foot[-1][1]


def _pick(x, z, side, g, n):
    return (x * 73856093 ^ z * 19349663 ^ (side[0] * 3 + side[1]) * 83492791 ^ g * 2654435761) % n


def mesh_faces(fm, ground, looks, is_wall, templates, holes=(), beds=(), made_faces=None, wall_runs=None, grass=None):
    """(made, meshes, grid): `made` = made_faces' floors with the walls' lids on the grid (`top`, or `wall` when the donor has no cliff top); `meshes` =
    {material: [(three world vertices, three uvs)]}: every wall side as the templates tiled on the map's one band grid (band g stands between g * bh and
    (g + 1) * bh over the whole map); `grid` = dict(n, bh, steps): bands to the wall height, their height, how many sides are a step between two walls.
    A wall's lid is the grid level nearest its ground + the wall height; a side toward open ground runs from the grid level under its lower foot to the lid,
    a side toward a lower wall from that wall's lid to its own. `grass(x, z)`: whether the cell is grass (default: every cell is): only a lowest band that
    stands on grass wears the donor's first template (the grass-footed one); every other band wears the last (the soil one)."""
    made = made_faces(fm, ground, looks, is_wall, holes, beds)
    made['wall'] = []
    lidkind = 'top' if 'top' in looks else 'wall'
    if lidkind == 'top':
        made['top'] = []
    height = looks['wall_height']
    heights = [v['height'] for vs in templates.values() for v in vs]
    n = max(2, round(height / (sum(heights) / len(heights))))
    bh = height / n
    bands = sorted(templates)
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    cells = [(x, z) for x, z, side in wall_runs(fm, is_wall) if side is None]
    hi = {c: round((ground(*c) + height) / bh) for c in cells}
    ranges = {}      # (x, z, side) -> (first band, past the last band, stands on the ground)
    steps = 0
    for x, z in cells:
        for sx, sz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nx, nz = x + sx, z + sz
            if not (0 <= nx < w and 0 <= nz < h):
                continue
            if is_wall(nx, nz):
                if hi[(nx, nz)] < hi[(x, z)]:
                    ranges[(x, z, (sx, sz))] = (hi[(nx, nz)], hi[(x, z)], False)
                    steps += 1
                continue
            a = (x + sx * .5 - sz * .5, z + sz * .5 + sx * .5)
            b = (x + sx * .5 + sz * .5, z + sz * .5 - sx * .5)
            lo = min(math.floor(min(ground(*a), ground(*b)) / bh + 1e-9), hi[(x, z)] - 1)
            ranges[(x, z, (sx, sz))] = (lo, hi[(x, z)], True)
    meshes = {}
    for (x, z), top in sorted(hi.items()):
        made[lidkind].append([(x + dx, top * bh, z + dz) for dx, dz in ((-.5, -.5), (-.5, .5), (.5, .5), (.5, -.5))])
    for (x, z, side), (lo, up, grounded) in sorted(ranges.items()):
        sx, sz = side
        tx, tz = -sz, sx

        on_grass = grounded and (grass is None or grass(x + sx, z + sz))

        def variant(g):
            band = bands[0] if g == lo and on_grass else bands[-1]
            return templates[band][_pick(x, z, side, g, 1009) % len(templates[band])]

        def continues(sign, g):      # the side goes on in the same plane past this end at this band: the cell beside it shows its side there too
            r = ranges.get((x + sign * tx, z + sign * tz, side))
            return r is not None and r[0] <= g < r[1]
        for g in range(lo, up):
            var = variant(g)
            ends = {-1: continues(-1, g), 1: continues(1, g)}
            for mat, p, uv in var['pieces']:
                tri = []
                for u, s, rel in p:
                    a = min(1.0, abs(u) / 0.5)
                    edge = _prof(var['edge'], s) if ends[1 if u > 0 else -1] else 0.0      # a seam between two sides in one plane: the common outline; a corner: the plane
                    tri.append(_world(x, z, side, u, (g + s) * bh, (1 - a) * rel + a * edge))
                meshes.setdefault(mat, []).append((tri, list(uv)))
    return made, meshes, dict(n=n, bh=bh, steps=steps)
