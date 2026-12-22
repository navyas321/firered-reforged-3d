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
LIP = 0.12                              # tiles: the grass lip at a wall's top (a bevel in the lid's own picture); the cliff part is the rest of the donor's terrace
STRIPS = 8                              # a cell's width is cut into this many strips, so a side can bend at its knots
EDGE_FADE = 0.15                        # tiles: the relief goes to nothing over this much at a cell's side edge
JOINT_FADE = 0.2                        # of the band's height: the same at its foot and its top
VARIANTS = 3
SNAP = 0.03                             # of the band's height: a vertex this near its foot or top is on it
MAX_RELIEF = 0.35                       # tiles
LIP_TOL = 0.005                         # of the terrace: a vertex this near the lip's foot is on it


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
        # the cell is cut in strips of 1 / STRIPS (a vertex of its own at every knot of a side's path and in the middle, where the variant's own relief is): the clip
        # works on (x, z) = (w, STRIPS u + STRIPS / 2 - .5 - STRIPS k), whose cells of one unit are the strips of u
        pieces = []
        for j in range(STRIPS):
            got = tile_clip.clip_to_cells([(p[2], STRIPS * (p[0] - k) + STRIPS / 2 - 0.5) for p in t], {(cw, j) for cw in range(lo, hi + 1)})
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
            # the cliff part is the terrace without its grass lip (rebuilt by mesh_faces, step 8): every piece with a vertex above 1 - LIP of the terrace goes
            cut = 1.0 - LIP
            pieces = [pc for pc in pieces if max((q[1] - y0) / span for q in pc[1]) <= cut + LIP_TOL]
            if not pieces:
                continue
            # the band's own lean: the face's w at its foot and at the top of the cliff part (the mean of the vertices there)
            foot = [q[2] for _, p, _ in pieces for q in p if q[1] - y0 <= SNAP * span]
            top = [q[2] for _, p, _ in pieces for q in p if abs((q[1] - y0) / span - cut) <= LIP_TOL]
            if not foot or not top:
                continue
            w0, w1 = sum(foot) / len(foot), sum(top) / len(top)
            out = []
            for mat, p, uv in pieces:
                v = []
                if _outward(p) != list(p):      # the donor's winding: every piece is made to face out (+w) once it stands on a side
                    p, uv = [p[0], p[2], p[1]], [uv[0], uv[2], uv[1]]
                for (u, y, w) in p:
                    s = min(1.0, max(0.0, (y - y0) / span / cut))      # the cliff part is the whole of the band's own height
                    s = 0.0 if s <= SNAP else 1.0 if s >= 1 - SNAP else s
                    lin = w0 + (w1 - w0) * s
                    # the face's own relief out of its straight line, all of it; a joint (the band's foot and top) lies on the wall plane
                    rel = 0.0 if s in (0.0, 1.0) else max(-MAX_RELIEF, min(MAX_RELIEF, w - lin))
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
    # the outline is straight between the rows EVERY variant has a vertex on at a cell's side edge (u = +-0.5): then whichever two variants meet, each one's own vertices lie
    # on the same straight pieces and the seam has no hairline crack (a row only some variants have would be a bend the others cut across)
    common = None
    for v in every:
        seam = {round(q[1], 3) for _, p, _ in v['pieces'] for q in p if abs(abs(q[0]) - 0.5) < 1e-6}
        common = seam if common is None else common & seam
    rows = sorted({0.0, 1.0} | {r for r in (common or ()) if 0 < r < 1})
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


KNOT_U = (-0.5, -0.375, -0.125, 0.0, 0.125, 0.375, 0.5)      # where a side's path has a point: its two ends, the middle, and one pair between each
FOOT_OUT, LEAN = -0.10, 0.28                                  # tiles: the foot row's offset into the wall (negative: outside the cell), and how much more each row has per band
LID_IN = 0.30                                                 # tiles: the lid row's offset (a wall one cell thick keeps a lid 0.20 wide)
NARROW_FOOT = -0.05                                           # a way one cell wide (a wall side on each edge of the walked cell): the foot may stand this far out at most
OUTER_FOOT = -0.20                                            # the foot row at an outer corner: the rounded foot then ends 0.05 outside the cell's square


def _wander(post, g, salt, values):
    return values[_pick(2 * post['key'][0], 2 * post['key'][1], (0, 0), g + salt, 3)]


def _posts(ranges, plain, narrow=frozenset(), jambs=frozenset()):
    """{(2 cx, 2 cz): post} for each grid corner where a wall side ends. kind: 'straight' (one normal, or a side's end at the map's edge), 'outer' (two sides of one
    cell), 'inner' (two sides of two cells). A post is PLAIN (every offset 0: today's flat shape) when the sides at it differ in (first band, past the last), when one
    is a side toward a lower wall, when a side's faced cell is in `plain` (a way in), or when its sides are none of the three kinds."""
    at = {}
    for (x, z, side), _ in ranges.items():
        for sign in (-1, 1):
            cx, cz = _end(x, z, side, sign)
            at.setdefault((round(2 * cx), round(2 * cz)), []).append((x, z, side))
    out = {}
    for key, ends in at.items():
        rows = {ranges[e][:2] for e in ends}
        flat = len(rows) > 1 or any(not ranges[e][2] or e in plain for e in ends)
        sides = [e[2] for e in ends]
        if len(ends) == 1 or (len(ends) == 2 and sides[0] == sides[1]):
            kind = 'straight'
        elif len(ends) == 2 and sides[0][0] * sides[1][0] + sides[0][1] * sides[1][1] == 0:
            kind = 'outer' if ends[0][:2] == ends[1][:2] else 'inner'
        else:
            kind, flat = 'plain', True
        normals = sorted(set(sides))
        lo, up = ranges[ends[0]][:2]
        # inset: plain only for a gateway's jamb: its faces stay on the plane, and the lid steps in by the bevel so the grass edge runs on (navel-rock-exterior-133)
        inset = kind in ('straight', 'outer') and len(rows) == 1 and all(ranges[e][2] for e in ends) and any(e in jambs for e in ends) and not any(e in plain and e not in jambs for e in ends)
        out[key] = dict(key=key, C=(key[0] / 2, key[1] / 2), kind=kind, plain=flat, inset=inset, narrow=any(e in narrow for e in ends), lo=lo, up=up, dirv=(sum(n[0] for n in normals), sum(n[1] for n in normals)))
    return out


def _end(x, z, side, sign):
    """The grid corner a side ends on at u = sign * 0.5."""
    sx, sz = side
    return (x + sx * 0.5 - sz * sign * 0.5, z + sz * 0.5 + sx * sign * 0.5)


def _row_offset(post, lo, up, r):
    """The row's offset into the wall at a post (tiles; negative = outside the cell). r: a joint's number 0..m-1, 'lid' or 'lip'."""
    if post['plain']:
        return LIP if post['inset'] and r == 'lid' else 0.0
    if r in ('lid', 'lip'):
        o = LID_IN      # BUG-48d7ae15: the grass edge runs straight along the wall's top; wandering posts tore it into points
        return o - LIP if r == 'lip' else o
    if r == 0 and post['kind'] == 'outer':
        o = OUTER_FOOT
    else:
        o = FOOT_OUT + LEAN * r / (up - lo) + _wander(post, lo + r, 0, (-0.10, 0.0, 0.10))
    return max(o, NARROW_FOOT) if post['narrow'] else o      # a way one cell wide: no joint stands more than this far out


def _row_height(post, lo, up, r, bh):
    if r == 'lid':
        return up * bh
    if r == 'lip':
        return up * bh - LIP
    y = (lo + r) * bh
    if not post['plain'] and 0 < r < up - lo:
        y += _wander(post, lo + r, 1000, (-0.08, 0.0, 0.08))      # an estimate: the donor has a shelf there, not a joint
    return y


def _post_row(post, lo, up, r, bh):
    """(X, y, o, leg): X the post's row point (x, z) before any rounding, its height, its offset, and the leg of an outer corner's rounding (None: none)."""
    o = _row_offset(post, lo, up, r)
    dx, dz = post['dirv']
    cx, cz = post['C']
    return (cx - o * dx, cz - o * dz), _row_height(post, lo, up, r, bh), o, min(0.41, 0.8 * (0.5 - o)) if post['kind'] == 'outer' and not post['plain'] else None


def _end_point(post, lo, up, r, bh):
    """The point a side's path has at the post's corner (u = +-0.5) at row r: (x, y, z)."""
    (px, pz), y, o, leg = _post_row(post, lo, up, r, bh)
    if leg is not None:
        dx, dz = post['dirv']
        px, pz = px - 0.37 * leg * dx, pz - 0.37 * leg * dz
    return (px, y, pz)


def _knots(posts, ranges, cell, bh, r):
    """The 7 points (x, y, z) of the path of side `cell` = (x, z, side) at row r, at KNOT_U."""
    x, z, side = cell
    lo, up, _ = ranges[cell]
    sx, sz = side
    tx, tz = -sz, sx
    if r == 'lip':
        return _lip_knots(posts, ranges, cell, bh)
    ends = {}
    for sign in (-1, 1):
        cx, cz = _end(x, z, side, sign)
        post = posts[(round(2 * cx), round(2 * cz))]
        (px, pz), y, o, leg = _post_row(post, lo, up, r, bh)
        ends[sign] = (post, px, pz, y, o, leg)
    mid_o = (ends[-1][4] + ends[1][4]) / 2
    mid = (x + sx * 0.5 - sx * mid_o, (ends[-1][3] + ends[1][3]) / 2, z + sz * 0.5 - sz * mid_o)
    out = {0.0: mid}
    for sign in (-1, 1):
        post, px, pz, y, o, leg = ends[sign]
        if leg is not None:
            ax, az = -sign * tx, -sign * tz      # along the side, away from the corner
            dx, dz = post['dirv']
            out[sign * 0.125] = (px + leg * ax, y, pz + leg * az)
            out[sign * 0.375] = (px + 0.55 * leg * ax - 0.19 * leg * sx, y, pz + 0.55 * leg * az - 0.19 * leg * sz)
            out[sign * 0.5] = (px - 0.37 * leg * dx, y, pz - 0.37 * leg * dz)
        else:
            e = (px, y, pz)
            out[sign * 0.5] = e
            out[sign * 0.375] = tuple(mid[i] + (e[i] - mid[i]) * 0.75 for i in range(3))
            out[sign * 0.125] = tuple(mid[i] + (e[i] - mid[i]) * 0.25 for i in range(3))
    return [out[u] for u in KNOT_U]


def _lip_knots(posts, ranges, cell, bh):
    """The lip row's 7 points (x, y, z): the lid row's moved 0.12 out and 0.12 lower, so the bevel is 0.12 high and 0.12 deep (normal y 0.71). Over an outer
    corner's rounding each knot goes out along the miter of its two segments' normals, so the bevel is that deep across each of the short segments too (it was
    left out there, and the rock ran up into the grass edge: navel-rock-exterior-133). At a plain post's end the lip row IS the lid row."""
    x, z, side = cell
    lo, up, _ = ranges[cell]
    sx, sz = side
    lid = _knots(posts, ranges, cell, bh, 'lid')
    move = [(LIP * sx, LIP * sz)] * len(lid)
    flat, rounded = set(), set()
    for i, sign in ((0, -1), (len(lid) - 1, 1)):
        cx, cz = _end(x, z, side, sign)
        post = posts[(round(2 * cx), round(2 * cz))]
        if post['plain'] and not post['inset']:
            flat.add(i)
            continue
        move[i] = (LIP * post['dirv'][0], LIP * post['dirv'][1])
        if post['kind'] == 'outer' and not post['plain']:
            rounded.update((1, 2, 3) if i == 0 else (3, 4, 5))
    for k in sorted(rounded):
        ns = []
        for a, b in ((k - 1, k), (k, k + 1)):
            dx, dz = lid[b][0] - lid[a][0], lid[b][2] - lid[a][2]
            ln = math.hypot(dx, dz) or 1.0
            nx, nz = dz / ln, -dx / ln
            ns.append((nx, nz) if nx * sx + nz * sz >= 0 else (-nx, -nz))
        d = 1 + ns[0][0] * ns[1][0] + ns[0][1] * ns[1][1]
        move[k] = (LIP * (ns[0][0] + ns[1][0]) / d, LIP * (ns[0][1] + ns[1][1]) / d)
    return [(p[0] + (0.0 if k in flat else mx), up * bh - (0.0 if k in flat else LIP), p[2] + (0.0 if k in flat else mz)) for k, (p, (mx, mz)) in enumerate(zip(lid, move))]


def _along(knots, u):
    """The point of a path at u: straight lines between its knots."""
    for i in range(1, len(KNOT_U)):
        if u <= KNOT_U[i] + 1e-12:
            f = (u - KNOT_U[i - 1]) / (KNOT_U[i] - KNOT_U[i - 1])
            return tuple(knots[i - 1][c] + (knots[i][c] - knots[i - 1][c]) * f for c in range(3))
    return knots[-1]


def _slope3(a, b, c):
    ux, uy, uz, vx, vy, vz = b[0] - a[0], b[1] - a[1], b[2] - a[2], c[0] - a[0], c[1] - a[1], c[2] - a[2]
    nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
    return abs(ny) / (math.sqrt(nx * nx + ny * ny + nz * nz) or 1.0)


def _cross_y(a, b, c):
    return (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2])


LAND = 'land'      # what `outside` answers for a cell past the border that the map beside lets one walk on (mesh_faces)


JAMB_GAP = 3      # an opening this wide or less through a wall one cell thick is a gateway


def gateway_jambs(w, h, is_wall):
    """BUG-48d7ae15 (Navel Rock): the sides that stand at the two ends of a wall one cell thick, facing each other over an opening of `JAMB_GAP` cells or less: a
    gateway's jambs. With the rock's lean and rounded corner they stood beside RED as grey wedges once the camera had faded the wall; they stand plain, as a way
    in's do. {(x, z, side)}."""
    out = set()
    for z in range(h):
        for x in range(w):
            if not is_wall(x, z):
                continue
            for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                tx, tz = abs(dz), abs(dx)
                if not (0 <= x - tx and x + tx < w and 0 <= z - tz and z + tz < h) or is_wall(x - tx, z - tz) or is_wall(x + tx, z + tz):
                    continue
                for n in range(1, JAMB_GAP + 2):
                    cx, cz = x + dx * n, z + dz * n
                    if not (0 <= cx < w and 0 <= cz < h):
                        break
                    if is_wall(cx, cz):
                        if n > 1 and not is_wall(cx - tx, cz - tz) and not is_wall(cx + tx, cz + tz):
                            out.add((x, z, (dx, dz)))
                        break
    return out


def mesh_faces(fm, ground, looks, is_wall, templates, holes=(), beds=(), shafts=(), made_faces=None, wall_runs=None, grass=None, plain=(), water=None, bed=None, outside=None):
    """(made, meshes, grid): `made` = made_faces' floors with the walls' lids (`top`, or `wall` when the donor has no cliff top) and the lips on them; `meshes` =
    {material: [(three world vertices, three uvs)]}: every wall side as the templates tiled on the map's one band grid (band g stands between g * bh and
    (g + 1) * bh over the whole map, up to its lip); `grid` = dict(n, bh, steps): bands to the wall height, their height, how many sides are a step between two walls.
    A wall's lid is the grid level nearest its ground + the wall height; a side toward open ground runs from the grid level under its lower foot to the lid,
    a side toward a lower wall from that wall's lid to its own. `grass(x, z)`: whether the cell is grass (default: every cell is): only a lowest band that
    stands on grass wears the donor's first template (the grass-footed one); every other band wears the last (the soil one). `plain`: {(x, z, side)} whose faced
    cell is a way in: the side keeps its flat face. The shape (BUG-a30905d0, design SEVII-CLIFF-EDGES): each side leans back and bends at its posts, by a fixed
    offset per post and row. `water(x, z)` with `bed` (a height): a side whose faced cell is water starts at the grid level under `bed`, not at the ground's (BUG-6660a320:
    the rock stands in the sea down to its bed, no sky between its foot and the water). `outside(x, z)` (one-island-bank): a side at the map's edge whose faced cell is outside the map is a side beside
    water when it says so (the sea goes on past the border): it is made too, and stands down to `bed`; without it such a side is not made. `outside` may also answer 'land'
    (one-island-slits): a walked cell of the map beside lies past the border, so the side is made, from the lid down to the ground, and not down to the bed (the rock of this map
    over the land of that one, no gap between them for the sky to show through); True is the sea, as before."""
    made = made_faces(fm, ground, looks, is_wall, holes, beds, shafts)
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
            off = not (0 <= nx < w and 0 <= nz < h)
            beyond = outside(nx, nz) if off and outside is not None else False
            if off and (not beyond or (bed is None and beyond is not LAND)):
                continue
            if not off and is_wall(nx, nz):
                if hi[(nx, nz)] < hi[(x, z)]:
                    ranges[(x, z, (sx, sz))] = (hi[(nx, nz)], hi[(x, z)], False)
                    steps += 1
                continue
            a = (x + sx * .5 - sz * .5, z + sz * .5 + sx * .5)
            b = (x + sx * .5 + sz * .5, z + sz * .5 - sx * .5)
            lo = min(math.floor(min(ground(*a), ground(*b)) / bh + 1e-9), hi[(x, z)] - 1)
            if bed is not None and ((off and beyond is not LAND) or (not off and water is not None and water(nx, nz))):
                lo = min(lo, math.floor(bed / bh + 1e-9))      # the bed is under the ground: the side is the longer by the bands down to it
            ranges[(x, z, (sx, sz))] = (lo, hi[(x, z)], True)
    # a side whose walked cell has a wall side on its opposite edge too (a way one cell wide): the foot stands little outside and the foot band's relief is halved,
    # so the hero does not brush rock on both sides
    narrow = {(x, z, side) for (x, z, side), (_, _, grounded) in ranges.items() if grounded and 0 <= x + 2 * side[0] < w and 0 <= z + 2 * side[1] < h and is_wall(x + 2 * side[0], z + 2 * side[1])}
    jambs = gateway_jambs(w, h, is_wall)
    posts = _posts(ranges, set(plain) | jambs, narrow, jambs)
    meshes = {}
    # the lids: a cell's lid is a fan of quads round its middle over a ring of 24 points: each of its 4 edges has 6 segments, the lid row's knots on an open side, else
    # evenly spaced between the edge's two corner points (a corner is the lid row's point of the post there, else the grid corner)
    for (x, z), top in sorted(hi.items()):
        y = top * bh

        def corner(cx, cz):
            post = posts.get((round(2 * cx), round(2 * cz)))
            if post is None:
                return (cx, y, cz)
            px, _, pz = _end_point(post, post['lo'], post['up'], 'lid', bh)
            return (px, y, pz)
        ring = []
        for (a, b), side in ((((x - .5, z - .5), (x - .5, z + .5)), (-1, 0)), (((x - .5, z + .5), (x + .5, z + .5)), (0, 1)),
                             (((x + .5, z + .5), (x + .5, z - .5)), (1, 0)), (((x + .5, z - .5), (x - .5, z - .5)), (0, -1))):
            if (x, z, side) in ranges:
                kn = _knots(posts, ranges, (x, z, side), bh, 'lid')
                if _end(x, z, side, 1) == a:      # the knots run from u = -0.5 to +0.5: the ring goes from a to b
                    kn = kn[::-1]
                edge = kn
            else:
                ca, cb = corner(*a), corner(*b)
                edge = [tuple(ca[i] + (cb[i] - ca[i]) * k / 6 for i in range(3)) for k in range(7)]
            ring += edge[:-1]
        c = (x, y, z)
        for k in range(0, len(ring), 2):
            made[lidkind].append([c, ring[k], ring[k + 1], ring[(k + 2) % len(ring)]])
    for cell, (lo, up, grounded) in sorted(ranges.items()):
        lid, lip = _knots(posts, ranges, cell, bh, 'lid'), _knots(posts, ranges, cell, bh, 'lip')
        for k in range(len(KNOT_U) - 1):
            q = [lip[k], lip[k + 1], lid[k + 1], lid[k]]
            if q[0] == q[3] and q[1] == q[2]:
                continue      # the lip row is the lid row there: no bevel
            # the quad faces up, and starts at the corner whose first three points give the steepest-up normal: write_faces reads a quad by those
            best = None
            for r in range(4):
                for c in (q[r:] + q[:r], (q[r:] + q[:r])[::-1]):
                    ny = _cross_y(c[0], c[1], c[2])
                    if ny > 0:
                        n3 = _slope3(c[0], c[1], c[2])
                        if best is None or n3 > best[0]:
                            best = (n3, c)
            made[lidkind].append(best[1])
    for (x, z, side), (lo, up, grounded) in sorted(ranges.items()):
        sx, sz = side
        tx, tz = -sz, sx
        on_grass = grounded and (grass is None or grass(x + sx, z + sz))
        m = up - lo
        rows = {r: _knots(posts, ranges, (x, z, side), bh, r) for r in list(range(m)) + ['lip']}

        def variant(g):
            band = bands[0] if g == lo and on_grass else bands[-1]
            return templates[band][_pick(x, z, side, g, 1009) % len(templates[band])]

        def continues(sign, g):      # the side goes on in the same plane past this end at this band: the cell beside it shows its side there too
            if posts[tuple(round(2 * c) for c in _end(x, z, side, sign))]['plain']:
                return False      # a plain post: the face is flat there, whatever the cell beside it does
            r = ranges.get((x + sign * tx, z + sign * tz, side))
            if ((x + sign * tx, z + sign * tz, side) in narrow) != ((x, z, side) in narrow):
                return False      # a seam between a narrow side and a wide one: the relief there is different on each, so both are flat at it
            # the band must be of the same height there too: a side's top band stops at its lip, so the one beside it must be a top band as well
            return r is not None and r[0] <= g < r[1] and (g == r[1] - 1) == (g == up - 1)
        for g in range(lo, up):
            var = variant(g)
            ends = {-1: continues(-1, g), 1: continues(1, g)}
            below, above = rows[g - lo], rows[g - lo + 1 if g - lo + 1 < m else 'lip']
            for mat, p, uv in var['pieces']:
                tri = []
                for u, s, rel in p:
                    a = min(1.0, abs(u) / 0.5)
                    edge = _prof(var['edge'], s) if ends[1 if u > 0 else -1] else 0.0      # a seam between two sides in one plane: the common outline; a corner: the plane
                    pa, pb = _along(below, u), _along(above, u)
                    off = ((1 - a) * rel + a * edge) * (0.5 if (x, z, side) in narrow else 1.0)
                    tri.append(tuple(pa[i] + (pb[i] - pa[i]) * s + (off * sx if i == 0 else off * sz if i == 2 else 0.0) for i in range(3)))
                meshes.setdefault(mat, []).append((tri, list(uv)))
    return made, meshes, dict(n=n, bh=bh, steps=steps)
