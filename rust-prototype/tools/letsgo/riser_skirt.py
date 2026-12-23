"""The riser skirt (BUG-566bf2ad, route4-door-sky): a wall from the open rim of a plate of ground down to its foot.

Let's Go's cliffs are a hollow shell: flat sheets of ground one over the other, with the wall between them only where Let's Go's own camera could see it. Where the
importer moves a thing that stood in front (Route 4's cave gate) a rim comes out bare, and a ray under the sheet leaves the model to the sky. This step lays the wall:
one made file a map, `<map>_skirt.glb`, named in scenery.json the way `<map>_bank.glb` is, in the cliff picture of the plate's own model.

A PLATE is the ground triangles that face up (normal y 0.9 or more) joined at their edges, one tile square or more. Its RIM is where no sheet goes on at the same
height (within CONT_TOL). The FOOT of a rim piece (a quarter tile) is the highest ground under the point 0.5 outside it. A rim piece is OPEN when it stands more than
CENTRE_STEP and at most MAX_DROP over its foot, no plate lies over its outer side within OVER_REACH, a level probe at some height between foot and rim meets no
triangle, and a walkable cell lies on its outer side. Water, a way under, a door, a ledge and the ground the game draws stop it. See design RISER-SKIRT-1221."""
import glb_stage
import collections
import hashlib
import json
import math
import os
import struct

import area_rules
import glb_merge
import harbour_rules
import scenery_kinds
import terrain
import wet_rules
import world_fit

SKIRT_FILE = '%s_skirt.glb'
CENTRE_STEP = 0.25     # a rim stands more than this over its foot (the game's own centre step)
MAX_DROP = 6.0         # and at most this
PIECE = 0.25           # a rim is judged in pieces this long
CONT_TOL = 0.12        # a sheet at the same height (within this) beyond an edge: the edge is a seam, no rim
SEAM_STEP = 0.02       # ...unless every such sheet is lower than the rim by more than this: a small step, closed by a thin skirt (vr3f-crack)
SEAM_FOOT = 0.02       # that skirt's foot goes this far under the lower sheet
OVER_REACH = 2.6       # a plate over the outer side this near: the rim is inside the hill
INSET = 0.03           # the skirt stands this far inside the rim
MIN_RUN = 0.5          # an open run shorter than this gets none
MIN_PLATE = 1.0        # a plate is at least this many tiles of ground
SEE_FAR = 12.0         # a walkable cell this near on the outer side...
SEE_SPREAD = 60        # ...within this many degrees either way
PROBE_OUT, PROBE_IN, PROBE_STEP = 0.75, 0.5, 0.2
WAY_UNDER = 1.2        # a walked cell this far under the plate on its inner side: a way under
HOLE_NEAR = 0.25
LIP_REACH = 3.0        # a cliff's lip band: its leaning pieces stand this far or nearer inside a skirted rim...
LIP_RISE = 1.5         # ...and at most this far over it
LIP_MARGIN = 1.0       # the back sheet goes on this far past a skirt's ends (a ray slants past the window's edge)
LIP_BEHIND = 0.03      # the back sheet stands this far behind the lip's top
LIP_MIN_NY, LIP_MAX_NY = 0.05, 0.9     # a leaning piece: not a wall (a wall has no crack to see through), not ground


def _key(v):
    return (round(v[0] * 100), round(v[1] * 100), round(v[2] * 100))


def _normal_y(t):
    ux, uy, uz = (t[1][i] - t[0][i] for i in range(3))
    vx, vy, vz = (t[2][i] - t[0][i] for i in range(3))
    n = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx)
    ln = math.sqrt(sum(c * c for c in n))
    return n[1] / ln if ln > 1e-12 else 0.0


def _area_xz(t):
    return abs((t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2])) / 2


def _cells(t):
    return [(cx, cz) for cx in range(int(math.floor(min(v[0] for v in t))), int(math.floor(max(v[0] for v in t))) + 1)
            for cz in range(int(math.floor(min(v[2] for v in t))), int(math.floor(max(v[2] for v in t))) + 1)]


def _height_at(t, x, z):
    """The height of triangle `t` at (x, z), or None outside it (a small margin counts as inside)."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-12:
        return None
    l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
    l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
    l3 = 1 - l1 - l2
    if min(l1, l2, l3) < -1e-6:
        return None
    return l1 * ay + l2 * by + l3 * cy


class Index:
    """Triangles by the tile cells their box touches."""

    def __init__(self, tris):
        self.tris = tris
        self.cells = {}
        for k, t in enumerate(tris):
            for c in _cells(t):
                self.cells.setdefault(c, []).append(k)

    def at(self, x, z):
        return [self.tris[k] for k in self.cells.get((int(math.floor(x)), int(math.floor(z))), ())]


def _crosses(t, h, p0, p1):
    """Whether triangle `t` meets the level segment p0 -> p1 ((x, z) points) at height h."""
    ys = [v[1] for v in t]
    if max(ys) < h or min(ys) > h or max(ys) - min(ys) < 1e-9:
        return False
    pts = []
    for a, b in ((0, 1), (1, 2), (2, 0)):
        ya, yb = t[a][1], t[b][1]
        if (ya - h) * (yb - h) < 0:
            u = (h - ya) / (yb - ya)
            pts.append((t[a][0] + u * (t[b][0] - t[a][0]), t[a][2] + u * (t[b][2] - t[a][2])))
        elif ya == h:
            pts.append((t[a][0], t[a][2]))
    if len(pts) < 2:
        return False
    q0, q1 = pts[0], pts[1] if pts[1] != pts[0] else pts[-1]
    return _seg_meet(p0, p1, q0, q1)


def _seg_meet(a, b, c, d):
    def cr(o, p, q):
        return (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0])
    d1, d2, d3, d4 = cr(a, b, c), cr(a, b, d), cr(c, d, a), cr(c, d, b)
    return ((d1 > 0) != (d2 > 0) or d1 == 0 or d2 == 0) and ((d3 > 0) != (d4 > 0) or d3 == 0 or d4 == 0) and not (d1 == d2 == 0 and not _overlap(a, b, c, d))


def _overlap(a, b, c, d):
    return max(min(a[0], b[0]), min(c[0], d[0])) <= min(max(a[0], b[0]), max(c[0], d[0])) and max(min(a[1], b[1]), min(c[1], d[1])) <= min(max(a[1], b[1]), max(c[1], d[1]))


def plates(plate_tris):
    """[(component id, tri)] of the plate triangles that belong to a plate of MIN_PLATE tiles or more (joined at shared edges); copies of one triangle once."""
    seen, tris = set(), []
    for t in plate_tris:
        k = frozenset(_key(v) for v in t)
        if len(k) < 3 or k in seen:
            continue
        seen.add(k)
        tris.append(t)
    parent = list(range(len(tris)))

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    by_edge = {}
    for i, t in enumerate(tris):
        for a, b in ((0, 1), (1, 2), (2, 0)):
            e = frozenset((_key(t[a]), _key(t[b])))
            if e in by_edge:
                parent[find(i)] = find(by_edge[e])
            else:
                by_edge[e] = i
    area = collections.Counter()
    for i, t in enumerate(tris):
        area[find(i)] += _area_xz(t)
    return [(find(i), t) for i, t in enumerate(tris) if area[find(i)] >= MIN_PLATE]


def boundary_edges(tris):
    """[(a, b, n)] the edges (xyz points) that one plate triangle alone has, oriented so the outward side (n, a unit xz vector) is on the left of a -> b."""
    count = collections.Counter()
    for t in tris:
        for a, b in ((0, 1), (1, 2), (2, 0)):
            count[frozenset((_key(t[a]), _key(t[b])))] += 1
    out = []
    for t in tris:
        c = ((t[0][0] + t[1][0] + t[2][0]) / 3, (t[0][2] + t[1][2] + t[2][2]) / 3)
        for a, b in ((0, 1), (1, 2), (2, 0)):
            if count[frozenset((_key(t[a]), _key(t[b])))] != 1:
                continue
            dx, dz = t[b][0] - t[a][0], t[b][2] - t[a][2]
            ln = math.hypot(dx, dz)
            if ln < 1e-6:
                continue
            nx, nz = -dz / ln, dx / ln          # left of a -> b
            if (c[0] - t[a][0]) * nx + (c[1] - t[a][2]) * nz > 0:   # the triangle's inside is on the left: turn the edge round
                out.append((t[b], t[a], (dz / ln * -1 * -1 and dz / ln, -dx / ln)))
            else:
                out.append((t[a], t[b], (nx, nz)))
    return out


def chains(edges):
    """Edges joined end to end where they run on (their outward sides within 30 degrees): [[edge]] in order along the rim."""
    start = collections.defaultdict(list)
    for k, (a, b, n) in enumerate(edges):
        start[_key(a)].append(k)
    used, out = set(), []
    nxt = {}
    for k, (a, b, n) in enumerate(edges):
        for j in start.get(_key(b), ()):
            if j != k and edges[j][2][0] * n[0] + edges[j][2][1] * n[1] > 0.866:
                nxt.setdefault(k, j)
    has_prev = set(nxt.values())
    for k in range(len(edges)):
        if k in used or k in has_prev:
            continue
        run, j = [], k
        while j is not None and j not in used:
            used.add(j)
            run.append(edges[j])
            j = nxt.get(j)
        out.append(run)
    for k in range(len(edges)):      # a closed outline: no first edge
        if k not in used:
            run, j = [], k
            while j is not None and j not in used:
                used.add(j)
                run.append(edges[j])
                j = nxt.get(j)
            out.append(run)
    return out


def pieces(chain):
    """[(a, b, top_a, top_b, n, s0, s1)] quarter-tile pieces along a chain: xz ends, the rim's heights at them, the outward unit vector, the arc length at each end."""
    out, s = [], 0.0
    for a, b, n in chain:
        ln = math.hypot(b[0] - a[0], b[2] - a[2])
        k = max(1, int(math.ceil(ln / PIECE - 1e-9)))
        for i in range(k):
            u0, u1 = i / k, (i + 1) / k
            pa = (a[0] + (b[0] - a[0]) * u0, a[2] + (b[2] - a[2]) * u0)
            pb = (a[0] + (b[0] - a[0]) * u1, a[2] + (b[2] - a[2]) * u1)
            out.append((pa, pb, a[1] + (b[1] - a[1]) * u0, a[1] + (b[1] - a[1]) * u1, n, s + ln * u0, s + ln * u1))
        s += ln
    return out


class Map:
    """What the rule reads of one map: its plates, what closes a probe, FireRed's tiles, the height grid and the placed buildings."""

    def __init__(self, fm, plate_tris, solid_tris, grid, res, holes=(), buildings=(), lip_tris=()):
        self.fm, self.grid, self.res = fm, grid, res
        self.tiles = fm['tiles']
        self.plate = plates(plate_tris)
        self.index = Index([t for _, t in self.plate])
        self.sheet = Index([t for t in plate_tris if abs(_normal_y(t)) >= 0.5 and _normal_y(t) > 0])
        self.solid = Index(solid_tris)
        self.lips = Index([t for t in lip_tris if LIP_MIN_NY <= _normal_y(t) < LIP_MAX_NY])
        self.buildings = buildings
        self.holes = {(i, j) for j, row in enumerate(holes or ()) for i, v in enumerate(row) if v is True or v == '1'}
        self.warps = {tuple(w['at']) for w in fm.get('warps') or [] if w.get('at')}
        self.seams_only = False       # a cave: only the small step between two floor pieces is closed (vr3f-crack), no rim is judged

    def ground(self, x, z):
        return terrain.sample(self.res, self.grid, x, z)

    def on_map(self, x, z):
        cx, cz = area_rules.cell_of(x, z)
        return 0 <= cz < len(self.tiles) and 0 <= cx < len(self.tiles[0])

    def tile(self, x, z):
        cx, cz = area_rules.cell_of(x, z)
        if 0 <= cz < len(self.tiles) and 0 <= cx < len(self.tiles[0]):
            return self.tiles[cz][cx]
        return None

    def walkable(self, x, z):
        t = self.tile(x, z)
        return t is not None and t not in 'XWL'

    def is_hole(self, x, z):
        return (int(math.floor((x + 0.5) * self.res)), int(math.floor((z + 0.5) * self.res))) in self.holes

    def foot(self, x, z, below):
        """The highest ground under (x, z) that is under `below`: a plate's, else the height grid's; None when neither is. Where a plate lies under it, the grid
        counts only over a cell the game fills itself: on a cliff the grid is the walked slope, which no sheet draws (Route 4: it stood 0.1 under a rim whose
        drawn foot is 1.5 lower, the rim read as a small step, got no skirt and the sky showed between the sheets)."""
        best = None
        for t in self.index.at(x, z):
            h = _height_at(t, x, z)
            if h is not None and h <= below and (best is None or h > best):
                best = h
        g = self.ground(x, z)
        if g <= below and (best is None or (g > best and (self.is_hole(x, z) or not self.on_map(x, z)))):
            best = g
        return best

    def sees_ground(self, p, n):
        for deg in range(-SEE_SPREAD, SEE_SPREAD + 1, 15):
            r = math.radians(deg)
            dx, dz = n[0] * math.cos(r) - n[1] * math.sin(r), n[0] * math.sin(r) + n[1] * math.cos(r)
            d = 0.75
            while d <= SEE_FAR:
                if self.walkable(p[0] + dx * d, p[1] + dz * d) and self.tile(p[0] + dx * d, p[1] + dz * d) != 'L':
                    return True
                d += 0.5
        return False

    def judge(self, pc):
        """None when the piece is open, else the reason it is not (a short word) ; the foot is returned in the second place."""
        pa, pb, ta, tb, n, _, _ = pc
        p = ((pa[0] + pb[0]) / 2, (pa[1] + pb[1]) / 2)
        y = (ta + tb) / 2
        out = (p[0] + n[0] * 0.05, p[1] + n[1] * 0.05)
        beyond = [h for t in self.sheet.at(*out) for h in [_height_at(t, *out)] if h is not None and abs(h - y) <= CONT_TOL]
        if beyond:                                          # a sheet goes on at this height: a seam
            lower = [h for h in beyond if y - h > SEAM_STEP]
            if len(lower) < len(beyond) or not self.seams_only:
                return 'seam', None      # outdoors thousands of rims differ by a few hundredths (Fuchsia, Pewter): only a cave's floor pieces are stitched
            # vr3f-crack: every sheet beyond is a little LOWER: two floor pieces that meet at a step under CONT_TOL (Victory Road 3F, 0.09). Nothing closed it, and a ray
            # under the higher piece's rim saw the dark. This rim gets a thin skirt down to the lower piece (it looks toward it, the way every skirt does).
            return None, max(lower) - SEAM_FOOT
        if self.seams_only:
            return 'cave', None
        q = (p[0] + n[0] * 0.5, p[1] + n[1] * 0.5)
        foot = self.foot(q[0], q[1], y - 0.02)
        if foot is None:
            return 'no foot', None
        if y - foot <= CENTRE_STEP:
            return 'low', foot
        if y - foot > MAX_DROP:
            return 'no foot within %g' % MAX_DROP, foot
        if any(self.tile(p[0] + n[0] * d, p[1] + n[1] * d) == 'W' for d in (0.5, 1.0, 1.5)):      # the shore's own rules (W8, rule I) own what stands this near water
            return 'water', foot
        if 'L' in (self.tile(*q), self.tile(p[0] - n[0] * 0.5, p[1] - n[1] * 0.5)):
            return 'ledge', foot
        for bx0, bx1, bz0, bz1, _ in self.buildings:
            if bx0 - 0.1 <= p[0] <= bx1 + 0.1 and bz0 - 0.1 <= p[1] <= bz1 + 0.1:
                return 'door', foot
        if self.is_hole(*p) or self.is_hole(p[0] + n[0] * HOLE_NEAR, p[1] + n[1] * HOLE_NEAR):
            # The game draws its own ground here, at the height grid. A rim a step or less over it needs no wall; one that stands more over it (Route 4's shelves
            # beside the cave gate: up to a tile) leaves a gap between rim and fill that a ray passes through under the plate, so it is open down to the fill.
            fill = self.ground(p[0] + n[0] * HOLE_NEAR, p[1] + n[1] * HOLE_NEAR)
            if y - fill <= CENTRE_STEP or y - fill > MAX_DROP:
                return 'game ground', foot
            foot = fill
        inner = (p[0] - n[0] * 0.5, p[1] - n[1] * 0.5)
        if area_rules.cell_of(*inner) in self.warps or (self.walkable(*inner) and self.ground(*inner) <= y - WAY_UNDER):
            return 'way under', foot
        d = 0.3
        while d <= OVER_REACH:
            r = (p[0] + n[0] * d, p[1] + n[1] * d)
            for t in self.sheet.at(*r):
                h = _height_at(t, *r)
                if h is not None and h > y + CONT_TOL:
                    return 'inside the hill', foot
            d += 0.3
        if not self.sees_ground(p, n):
            return 'faces nobody', foot
        p0, p1 = (p[0] + n[0] * PROBE_OUT, p[1] + n[1] * PROBE_OUT), (p[0] - n[0] * PROBE_IN, p[1] - n[1] * PROBE_IN)
        seen = {}
        for t in self._near(p0, p1):
            seen[id(t)] = t
        h = foot + PROBE_STEP / 2
        while h < y - 0.05:
            if not any(_crosses(t, h, p0, p1) for t in seen.values()):
                return None, foot
            h += PROBE_STEP
        return 'closed', foot

    def _near(self, p0, p1):
        cells = {(int(math.floor(x)), int(math.floor(z))) for x in (p0[0], p1[0], (p0[0] + p1[0]) / 2) for z in (p0[1], p1[1], (p0[1] + p1[1]) / 2)}
        out = []
        for c in cells:
            out += [self.solid.tris[k] for k in self.solid.cells.get(c, ())]
        return out


def _normal(t):
    ux, uy, uz = (t[1][i] - t[0][i] for i in range(3))
    vx, vy, vz = (t[2][i] - t[0][i] for i in range(3))
    n = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx)
    ln = math.sqrt(sum(c * c for c in n))
    return (n[0] / ln, n[1] / ln, n[2] / ln) if ln > 1e-12 else (0.0, 0.0, 0.0)


def lip_sheet(m, pc, tri):
    """The back sheet of one rim piece: the face standing behind the cliff's lip band over the piece, or None when no lip stands over it. The lip band is the leaning
    pieces of the cliff (no wall, no ground) that look the way the rim does, between the rim's height and LIP_RISE over it, LIP_REACH or nearer inside it, and over the
    piece's length. They are small pieces with cracks between them (a ray slips through at 0.002 to 0.05); a piece that is closed by its own lip counts, one stopped for another reason (water, a door, a ledge...) does not; the sheet stands LIP_BEHIND behind the deepest of the highest
    ones, from the rim's height up to the lip's top, looking outward, so a ray through a crack meets it. Same picture as the skirt's (the caller gives `tri`)."""
    pa, pb, ta, tb, n, s0, s1 = pc
    ln = math.hypot(pb[0] - pa[0], pb[1] - pa[1])
    if ln < 1e-9:
        return None
    u = ((pb[0] - pa[0]) / ln, (pb[1] - pa[1]) / ln)
    y = min(ta, tb)
    mid = ((pa[0] + pb[0]) / 2, (pa[1] + pb[1]) / 2)
    seen = {}
    for dx in range(-int(LIP_REACH) - 1, int(LIP_REACH) + 2):
        for dz in range(-int(LIP_REACH) - 1, int(LIP_REACH) + 2):
            for k in m.lips.cells.get((int(math.floor(mid[0])) + dx, int(math.floor(mid[1])) + dz), ()):
                seen[k] = m.lips.tris[k]
    found = []
    for t in seen.values():
        n3 = _normal(t)
        if n3[0] * n[0] + n3[2] * n[1] <= 0:
            continue
        along = [(v[0] - pa[0]) * u[0] + (v[2] - pa[1]) * u[1] for v in t]
        depth = [-((v[0] - pa[0]) * n[0] + (v[2] - pa[1]) * n[1]) for v in t]
        if max(along) <= 0 or min(along) >= ln or min(depth) < -0.05 or max(depth) > LIP_REACH:
            continue
        if min(v[1] for v in t) < y - 0.05 or max(v[1] for v in t) > y + LIP_RISE or max(v[1] for v in t) < y + 0.05:
            continue
        found.append((t, max(depth)))
    if not found:
        return None
    top = max(v[1] for t, _ in found for v in t)
    deep = max(d for t, d in found if max(v[1] for v in t) >= top - 0.02)
    back = deep + LIP_BEHIND
    a, b = (pa[0] - n[0] * back, pa[1] - n[1] * back), (pb[0] - n[0] * back, pb[1] - n[1] * back)
    over = [h for p in (a, b) for t in m.index.at(*p) for h in [_height_at(t, *p)] if h is not None and h >= y + 0.05]
    if len(over) < 2:                                   # no plate stands over the sheet: it would stand free in the air
        return None
    top = min(top, min(over))                           # the sheet stays inside the hill: never over the ground it stands under
    if top < y + 0.05:
        return None
    return (a, b, top, top, y, n, s0, s1, tri)


def _joint(p, n1, n2):
    """route4-gate-sky: the one point two faces share at a bend of the rim `p` whose pieces look along `n1` and `n2`: the mitre of the two insets, so the faces meet
    (each piece stood INSET inside the rim along its own normal, which left a crack between the faces at a bend: 0.012 wide on Route 4's gate, a notch at a corner). A
    bend sharper than 150 degrees (normals nearly opposed) takes the middle of the two insets."""
    k = 1.0 + n1[0] * n2[0] + n1[1] * n2[1]
    if k < 0.2:
        return (p[0] - (n1[0] + n2[0]) / 2 * INSET, p[1] - (n1[1] + n2[1]) / 2 * INSET)
    return (p[0] - (n1[0] + n2[0]) / k * INSET, p[1] - (n1[1] + n2[1]) / k * INSET)


def join_bends(faces):
    """route4-gate-sky: where two skirt faces end at the same point of the rim (within a chain or across two) and look different ways, both ends move to `_joint`'s one
    point. A rim point with ends of more than two faces, or of faces looking the same way, is left as it is. -> the faces, in the same order."""
    ends = collections.defaultdict(list)
    for i, f in enumerate(faces):
        for k in (0, 1):
            ends[(round(f[k][0] + f[5][0] * INSET, 4), round(f[k][1] + f[5][1] * INSET, 4))].append((i, k))
    out = [list(f) for f in faces]
    for p, at in ends.items():
        if len(at) != 2 or at[0][0] == at[1][0]:
            continue
        (i, ki), (j, kj) = at
        n1, n2 = faces[i][5], faces[j][5]
        if max(abs(n1[0] - n2[0]), abs(n1[1] - n2[1])) < 1e-6:
            continue
        q = _joint(p, n1, n2)
        out[i][ki], out[j][kj] = q, q
    return [tuple(f) for f in out]


def plan(m, log=lambda s: None):
    """[(a, b, top_a, top_b, bottom, n, s0, s1, plate tri)]: the skirt faces of a map; `a`, `b` the xz ends 0.03 inside the rim. Behind a skirted run, where a lip band
    stands over it (and LIP_MARGIN past its ends), the back sheet of each piece comes after the run's skirt faces (lip_sheet)."""
    faces, stopped, sheets = [], collections.Counter(), []
    for chain in chains(boundary_edges([t for _, t in m.plate])):
        run, judged = [], []

        def close():
            if sum(math.dist(f[0], f[1]) for f in run) >= MIN_RUN:
                faces.extend(run)
                judged.extend(('skirted', pc, tri) for pc, tri in pend)
            else:
                judged.extend((None, pc, tri) for pc, tri in pend)
            run.clear()
            pend.clear()
        pend = []
        for pc in pieces(chain):
            why, foot = m.judge(pc)
            pa, pb, ta, tb, n, s0, s1 = pc
            mid = ((pa[0] + pb[0]) / 2 - n[0] * 0.05, (pa[1] + pb[1]) / 2 - n[1] * 0.05)
            under = [(abs(h - (ta + tb) / 2), id(t), t) for t in m.index.at(*mid) for h in [_height_at(t, *mid)] if h is not None]
            tri = min(under)[2] if under else None
            if why is not None:
                stopped[why] += 1
                close()
                judged.append((why, pc, tri))
                continue
            run.append(((pa[0] - n[0] * INSET, pa[1] - n[1] * INSET), (pb[0] - n[0] * INSET, pb[1] - n[1] * INSET), ta, tb, foot, n, s0, s1, tri))
            pend.append((pc, tri))
        close()
        skirted = [(pc[5], pc[6]) for tag, pc, _ in judged if tag == 'skirted']
        for tag, pc, tri in judged:
            if tri is not None and tag in ('skirted', 'closed') and any(pc[6] > a - LIP_MARGIN and pc[5] < b + LIP_MARGIN for a, b in skirted):
                sh = lip_sheet(m, pc, tri)
                if sh is not None:
                    sheets.append(sh)
    if faces:
        log('%d face(s), %d back sheet(s); stopped pieces %s' % (len(faces), len(sheets), dict(stopped)))
    return join_bends(faces) + sheets


RETURN_REACH = 0.75     # a cut cliff face stands at most this far before its skirt for the two to be joined
RETURN_SIDE = 0.15      # ...and its cut edge at most this far past the skirt face's own ends
RETURN_GAP = 0.05       # nearer than this the two already meet


def cut_returns(cliffs, faces):
    """A cliff face cut on a vertical line gets a side face back to its skirt (BUG-566bf2ad, Route 4's sky slit right of the cave gate: the face ends at x 22.25,
    the skirt stands 0.5 behind it, and between the two one saw out of the model). `cliffs`: the cliff triangles of the map's files; `faces`: the skirt's (plan).
    A cut edge is an upright edge only one cliff triangle has, on a face that looks the way the skirt behind it does. Returns faces in plan's own form."""
    key = lambda v: (round(v[0] * 100), round(v[1] * 100), round(v[2] * 100))
    edges = collections.defaultdict(list)
    for t in cliffs:
        for k in range(3):
            a, b = t[k], t[(k + 1) % 3]
            if key(a) != key(b):
                edges[frozenset((key(a), key(b)))].append((a, b, t[(k + 2) % 3], t))
    out = []
    for got in edges.values():
        if len(got) != 1:
            continue
        a, b, third, t = got[0]
        if abs(b[1] - a[1]) < max(0.05, 0.5 * math.hypot(b[0] - a[0], b[2] - a[2])):
            continue
        u = [t[1][k] - t[0][k] for k in range(3)]
        v = [t[2][k] - t[0][k] for k in range(3)]
        nx, nz = u[1] * v[2] - u[2] * v[1], u[0] * v[1] - u[1] * v[0]
        size = math.hypot(nx, nz)
        if size < 1e-9:
            continue
        mid = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2)
        best = None
        for (p, q, ta, tb, bottom, n, *_) in faces:
            length = math.dist(p, q)
            if length < 1e-6 or abs(nx * n[0] + nz * n[1]) / size < 0.7 or not bottom - 0.05 <= mid[1] <= max(ta, tb) + 0.05:
                continue
            along = ((mid[0] - p[0]) * (q[0] - p[0]) + (mid[2] - p[1]) * (q[1] - p[1])) / length
            back = (p[0] - mid[0]) * n[0] + (p[1] - mid[2]) * n[1]      # < 0: the skirt is behind the face
            if -RETURN_SIDE <= along <= length + RETURN_SIDE and -RETURN_REACH <= back < -RETURN_GAP and (best is None or back > best[0]):
                best = (back, n)
        if best is None:
            continue
        back, n = best
        side = (-n[1], n[0])      # along the face; turned to look away from the face that is left, into the gap
        if (third[0] - mid[0]) * side[0] + (third[2] - mid[2]) * side[1] > 0:
            side = (-side[0], -side[1])
        low, high = (a, b) if a[1] <= b[1] else (b, a)
        start = (mid[0], mid[2])
        end = (mid[0] + back * n[0], mid[2] + back * n[1])
        out.append((start, end, high[1], high[1], low[1], side, 0.0, -back, None))
    return out


BORDER_FOOT = 0.05      # a border face's foot goes this far under the lower ground
BORDER_INTERIOR = 0.1   # a standing piece this far inside the face's height span is something that already stands there

_OUTWARD = {'up': (0.0, -1.0), 'down': (0.0, 1.0), 'left': (-1.0, 0.0), 'right': (1.0, 0.0)}


def _is_hole(holes, x, z, res):
    """Whether the sample at (x, z) (tiles) is a hole: `holes` a set of (i, j) or rows of '0'/'1' strings or booleans; None or empty: no."""
    if not holes:
        return False
    i, j = int(math.floor((x + 0.5) * res)), int(math.floor((z + 0.5) * res))
    if isinstance(holes, (set, frozenset)):
        return (i, j) in holes
    return 0 <= j < len(holes) and 0 <= i < len(holes[j]) and holes[j][i] in (True, '1', 1)


def border_faces(fm, grid, res, maps, made, standing=None, holes=()):
    """HOLE-STRIP-1221 (card saffron-strip): the face of a step where two maps meet over cells nobody walks. Along every border of `fm` with a MADE neighbour
    (`made`: {map id: its height file's res and grid}: only the maps made before `fm`, so a pair's face is written once, by the later map), for each sample
    (`seam_blend.along_samples`, 4 a cell) of a cell pair that is NOT open on both sides, neither a water or ledge cell, whose two edge heights stand more than
    CENTRE_STEP and at most MAX_DROP apart: one vertical quad on the border line from the higher height to BORDER_FOOT under the lower, looking toward the lower
    ground. A run shorter than MIN_RUN (tiles) gets none. `standing(x, z, lo, hi)`: whether something of the models already stands there between those heights
    (the face is left out then). `holes`: this map's hole samples {(i, j)}; the neighbour's are `made[id]['holes']` (rows of '0'/'1' or booleans). Where either edge
    sample is a hole the game draws the ground there and its quad reaches 0.25 past the edge down or up to the neighbour's ground (presentation::spawn_ground_rows,
    `SKIRT` and `drawn_height`'s `beyond`): the game closes the step itself, no face (design section 9, read in the game's code). Walked pairs are `blend_edges`' and `settle_borders`'. Returns faces as `plan` does (a, b, top_a, top_b, bottom, n, s0, s1, None)."""
    import seam_blend
    faces = []
    for c in fm['connections']:
        nb = made.get(c['map'])
        nm = maps.get(c['map'])
        if nb is None or nm is None:
            continue
        d = c['direction']
        horizontal = d in ('up', 'down')
        ins = 0.5 / res
        ia = {'up': (0, ins), 'down': (0, -ins), 'left': (ins, 0), 'right': (-ins, 0)}[d]
        ib = {'up': (0, -ins), 'down': (0, ins), 'left': (-ins, 0), 'right': (ins, 0)}[d]
        out = _OUTWARD[d]
        run = []

        def close():
            if len(run) / float(res) >= MIN_RUN:
                faces.extend(run)
            run.clear()
        for a, b, both in world_fit.shared_edge(fm, nm, c):
            if both or 'W' in (fm['tiles'][a[1]][a[0]], nm['tiles'][b[1]][b[0]]) or 'L' in (fm['tiles'][a[1]][a[0]], nm['tiles'][b[1]][b[0]]):
                close()
                continue
            ax, az = world_fit.edge_point(fm, a, d)
            bx, bz = world_fit.edge_point(nm, b, world_fit.OPPOSITE[d])
            for dl in seam_blend.along_samples(res):
                ux, uz = (dl, 0.0) if horizontal else (0.0, dl)
                own = terrain.sample(res, grid, ax + ia[0] + ux, az + ia[1] + uz)
                theirs = terrain.sample(nb['res'], nb['grid'], bx + ib[0] + ux, bz + ib[1] + uz)
                step = abs(own - theirs)
                x0, z0 = ax + ux, az + uz
                if not (CENTRE_STEP < step <= MAX_DROP):
                    close()
                    continue
                hi, lo = max(own, theirs), min(own, theirs)
                if _is_hole(holes, ax + ia[0] + ux, az + ia[1] + uz, res) or _is_hole(nb.get('holes'), bx + ib[0] + ux, bz + ib[1] + uz, nb['res']):
                    close()
                    continue
                if standing is not None and standing(x0, z0, lo, hi):
                    close()
                    continue
                n = out if own > theirs else (-out[0], -out[1])
                half = 0.5 / res
                ea, eb = ((x0 - half, z0), (x0 + half, z0)) if horizontal else ((x0, z0 - half), (x0, z0 + half))
                s0 = (ea[0] if horizontal else ea[1])
                run.append((ea, eb, hi, hi, lo - BORDER_FOOT, n, s0, s0 + 2 * half, None))
        close()
    return faces


def write_skirt(path, groups):
    """`<map>_skirt.glb`: one vertical quad per face, looking outward, in the material each group names. `groups`: [((src file, material name), [face], rate)] with a face
    (a, b, top_a, top_b, bottom, n, s0, s1); the picture runs along the rim (u = arc length x rate) and up the wall (v = -y x rate), at the donor's own rate."""
    out = glb_merge.Out()
    prims = []
    for (src, name), faces, rate in groups:
        j, b = glb_merge.read(src)
        names = [mt.get('name') for mt in j['materials']]
        if name not in names:
            raise KeyError('%s holds no material %r, only %s' % (os.path.basename(src), name, names))
        mi = names.index(name)
        material = wet_rules._copy_material(out, j, b, mi)
        pos, uvs, idx, normals = [], [], [], []
        for (a, c, ta, tc, bot, n, s0, s1, *_) in faces:
            base = len(pos)
            quad = [(a[0], bot, a[1]), (c[0], bot, c[1]), (c[0], tc, c[1]), (a[0], ta, a[1])]
            e1 = [quad[1][k] - quad[0][k] for k in range(3)]
            e2 = [quad[2][k] - quad[0][k] for k in range(3)]
            nrm = (e1[1] * e2[2] - e1[2] * e2[1], e1[0] * e2[1] - e1[1] * e2[0])      # the cross product x and z (cerulean-cave-1f: its y was read)
            flip = (nrm[0] * n[0] + nrm[1] * n[1]) < 0
            for (x, y, z), s in zip(quad, (s0, s1, s1, s0)):
                pos.append((x, y, z))
                uvs.append((s * rate, -y * rate))
                normals.append((float(n[0]), 0.0, float(n[1])))
            idx += ([base, base + 2, base + 1, base, base + 3, base + 2] if flip else [base, base + 1, base + 2, base, base + 2, base + 3])
        prims.append(dict(attributes=dict(POSITION=wet_rules._acc(out, pos, 'VEC3', 5126, 34962, True), NORMAL=wet_rules._acc(out, normals, 'VEC3', 5126, 34962),
                                          TEXCOORD_0=wet_rules._acc(out, uvs, 'VEC2', 5126, 34962)),
                          indices=wet_rules._acc(out, [(k,) for k in idx], 'SCALAR', 5125, 34963), material=material, mode=4))
    out.j['meshes'].append(dict(name='riser_skirt', primitives=prims))
    out.j['nodes'].append(dict(name='riser_skirt', mesh=0))
    out.j['scenes'][0]['nodes'].append(0)
    out.save(path)
    return dict(meshes=1, materials=len(out.j['materials']), images=len(out.j.get('images', [])), skipped=[])


def _steep(t):
    return abs(_normal_y(t)) < 0.3


class Looks:
    """The cliff picture a skirt wears, from the faces of the area scenes: (file, material name) and the picture's rate for each plate triangle."""

    def __init__(self, faces_of, meta):
        # faces_of: {file: [(full material, tri, uv, node)]}; meta: {id(plate tri): (file, node)}
        self.meta = meta
        self.node_mats = collections.defaultdict(collections.Counter)
        self.steep = {}
        self.rates = collections.defaultdict(list)
        for f, faces in faces_of.items():
            tris = []
            for full, t, uv, node in faces:
                own = full.split('|')[0]
                # (a ladder stands upright too and is no cliff: Diglett's Cave's skirt wore the ladder's own picture round the hole)
                if not _steep(t) or scenery_kinds.kind(own) == 'water' or scenery_kinds.standing_piece(own) is not None or own.lower().startswith(('ladder', 'hasigo')):
                    continue
                self.node_mats[(f, node)][full] += 1
                tris.append((full, t))
                for a, b in ((0, 1), (1, 2), (2, 0)):
                    d = math.dist(t[a], t[b])
                    if d > 0 and uv is not None:
                        self.rates[(f, full)].append(math.dist(uv[a], uv[b]) / d)
            self.steep[f] = Index([t for _, t in tris])
            self.steep[f].full = [full for full, _ in tris]
            self.steep[f].by_tri = {id(t): full for full, t in tris}

    def of(self, face, fallback):
        """(file, material name) for a face: the plate's own node's commonest steep material, else the nearest steep triangle's within 3 tiles, else `fallback()`."""
        tri = face[8]
        f, node = self.meta.get(id(tri), (None, None))
        if f is not None and self.node_mats.get((f, node)):
            return f, self.node_mats[(f, node)].most_common(1)[0][0]
        if f is not None:
            mx, mz = (face[0][0] + face[1][0]) / 2, (face[0][1] + face[1][1]) / 2
            idx, best = self.steep[f], None
            for cx in range(int(mx) - 3, int(mx) + 4):
                for cz in range(int(mz) - 3, int(mz) + 4):
                    for k in idx.cells.get((cx, cz), ()):
                        t = idx.tris[k]
                        d = math.hypot(sum(v[0] for v in t) / 3 - mx, sum(v[2] for v in t) / 3 - mz)
                        if d <= 3 and (best is None or d < best[0]):
                            best = (d, idx.full[k])
            if best:
                return f, best[1]
        return fallback(face)

    def rate(self, key):
        r = sorted(self.rates.get(key, ()))
        return r[len(r) // 2] if r else 1.0 / wet_rules.SIDE_UV


def bank_pick_by_level(files, bank=None):
    """`face -> wet_rules.bank_material(files, face[4])`, the answer kept for each level `face[4]`: the pick reads every triangle of every file, and a map's faces stand at a few levels
    (it was asked once for each face, Route 2's cliffs and the like). The files do not change while the faces are looked at."""
    kept = {}
    # design-banks (D-1349): where the map's shore was planned (`bank`, its <map>_bank.glb), a skirt face wears the material of the run it stands by
    runs = []
    if bank and os.path.exists(bank):
        for mat, t in ((m, t) for _, m, t in world_fit.glb_triangles(bank, materials=True, pictures=True)):      # the material's whole name: write_skirt asks the file for it
            runs.append((sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3, mat))

    def pick(face):
        if runs:
            x, z = (face[0][0] + face[1][0]) / 2, (face[0][1] + face[1][1]) / 2
            return bank, min(runs, key=lambda r: (math.hypot(r[0] - x, r[1] - z), r[2]))[2]
        level = face[4]
        if level not in kept:
            kept[level] = wet_rules.bank_material(files, level)
        return kept[level]
    return pick


SKIP_PLATE = ('_doors', '_water', '_foam', '_bed', '_bank', '_wet', '_skirt', '_fills', '_bigtrees')


def left_alone(entry, fm):
    return bool(entry.get('cave') or entry.get('ground') == 'firered' or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND')


def cave_of(entry, fm):
    """vr3f-crack: a cave on its own model's floor (not FireRed's ground) has the skirt only for the small step between two floor pieces."""
    return bool(entry.get('cave') or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND') and entry.get('ground') != 'firered'


def read_map(out, mid, entry, fm):
    """The rule's reading of one map from its files (nothing written): (faces, Looks, area files) or None when the map is left alone or has no height file."""
    import stand_in
    hpath = os.path.join(out, mid + '_height.json')
    cave = cave_of(entry, fm)
    if (left_alone(entry, fm) and not cave) or not os.path.exists(hpath):
        return None
    heights = json.load(open(hpath, encoding='utf-8'))
    faces_of, meta, plate_tris, solid, lips, cliffs = {}, {}, [], [], [], []
    for e in entry['scenes']:
        f = os.path.join(out, os.path.basename(e['path']))
        base = os.path.basename(f)
        if not os.path.exists(f) or e.get('fills') or e.get('doors') or any(base.endswith(k + '.glb') for k in ('_doors', '_water', '_foam', '_bed', '_fills', '_skirt', '_bigtrees')):
            continue
        try:
            faces = stand_in.glb_faces(f, detail=True)
        except (struct.error, ValueError, KeyError):
            continue                    # not a glb we can read (a made-up stub of a test): nothing to judge
        is_area = not e.get('building') and not any(base.endswith(k + '.glb') for k in ('_bank', '_wet'))
        for full, t, uv, node in faces:
            own = full.split('|')[0]
            if scenery_kinds.kind(own) in ('water', 'tree') or scenery_kinds.standing_piece(own) is not None:
                continue
            solid.append(t)
            if is_area and own.startswith('cliff') and _normal_y(t) < LIP_MAX_NY:
                cliffs.append(t)
            if is_area and 0 <= _normal_y(t) < LIP_MAX_NY:
                lips.append(t)
            if is_area and scenery_kinds.is_ground(own) and _normal_y(t) >= 0.9:
                plate_tris.append(t)
                meta[id(t)] = (f, node)
        if is_area:
            faces_of[f] = faces
    m = Map(fm, plate_tris, solid, heights['grid'], heights['res'], heights.get('holes'), [tuple(b[:5]) for b in heights.get('buildings', [])], lips)
    m.seams_only = cave
    m.cliffs = cliffs
    return m, Looks(faces_of, meta), list(faces_of)


def _border_faces_of(out, mid, fm, m, maps, log, beside=None):
    """`border_faces` for one map of `out`: the made neighbours are those before it in the table (`maps`' order), read from their height files.
    `beside` ({map: height file as parsed}, the water pass's): the neighbours as they stood when the wet rules began. Their own wet rules raise cells of
    those files while this map's run, so a read from disk would give whichever of the two the workers' timing left."""
    if not maps or mid not in maps or getattr(m, 'seams_only', False):      # a cave has no border faces (vr3f-crack: only the small step between floor pieces)
        return []
    order = list(maps)
    made = {}
    for c in fm.get('connections', ()):
        nid = c['map']
        path = os.path.join(out, nid + '_height.json')
        if nid in maps and order.index(nid) < order.index(mid) and nid not in made and (nid in beside if beside is not None else os.path.exists(path)):
            h = beside[nid] if beside is not None else json.load(open(path, encoding='utf-8'))
            made[nid] = dict(res=h['res'], grid=h['grid'], holes=h.get('holes'))
    if not made:
        return []

    def standing(x, z, lo, hi):
        return any(lo + BORDER_INTERIOR < h < hi - BORDER_INTERIOR for t in m.solid.at(x, z) for h in [_height_at(t, x, z)] if h is not None)
    faces = border_faces(fm, m.grid, m.res, maps, made, standing, getattr(m, 'holes', ()))
    if faces:
        log('%s: %d border face(s) over cells nobody walks' % (mid, len(faces)))
    return faces


def apply(out, mid, fm, log=print, maps=None, beside=None):
    """The step on one map of `out`: `<map>_skirt.glb` and its scenery.json entry (wet_rules.MANIFEST, the map's own file in a worker). A cave, a map on
    FireRed's own ground and a map that already names its skirt are left. True when a file was written."""
    mpath = os.path.join(out, wet_rules.MANIFEST)
    manifest = json.load(open(mpath, encoding='utf-8'))
    entry = manifest[mid]
    if any(os.path.basename(e['path']) == SKIRT_FILE % mid for e in entry['scenes']):
        return False
    read = read_map(out, mid, entry, fm)
    if read is None:
        return False
    m, looks, files = read
    got = plan(m, log=lambda s: log('%s: %s' % (mid, s)))
    returns = [] if m.seams_only else cut_returns(m.cliffs, got)
    if returns:
        log('%s: %d side face(s) from a cut cliff back to its skirt' % (mid, len(returns)))
    got = got + returns + _border_faces_of(out, mid, fm, m, maps, log, beside)
    if not got:
        return False
    fallback = bank_pick_by_level(files, os.path.join(out, wet_rules.BANK_FILE % mid))      # import clock 1.3.1: the map's bank material is read from every file once for a level, not once for every face
    groups = collections.OrderedDict()
    for face in got:
        pick = looks.of(face, fallback)
        if pick is None:
            continue
        groups.setdefault(pick, []).append(face)
    if not groups:
        return False
    dst = os.path.join(out, SKIRT_FILE % mid)
    parts = [((f, name), fs, looks.rate((f, name))) for (f, name), fs in groups.items()]
    info = write_skirt(dst, parts)
    entry['scenes'].append(dict(path='letsgo/%s' % (SKIRT_FILE % mid),
                                source='the riser skirt: a wall from the open rim of a plate of ground down to its foot, in the cliff picture of its own model',
                                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
    with open(mpath + '.part', 'w', encoding='utf-8') as fh:
        json.dump(manifest, fh, indent=1)
    glb_stage.again(os.replace, mpath + '.part', mpath)
    log('%s: riser skirt: %d face(s) in %s' % (mid, sum(len(fs) for _, fs, _ in parts), SKIRT_FILE % mid))
    return True
