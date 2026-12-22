"""vp-ground-cut (rule D, FB\\design\\VP-GROUND-DESIGN.md section 3): ground the importer moved and the game redraws is cut EXACTLY along the outline of
the marked samples, a wall goes or stays with its top, and a blocked cell keeps its ground. Pure helpers (no model, no map): the importer
(import_letsgo_field.py) feeds them its mark (`reshaped`), its walked cells and a model's triangles.

A sample (i, j) of a map's grid (`res` samples to a tile) is the square [i/res - 0.5, (i + 1)/res - 0.5] x [j/res - 0.5, (j + 1)/res - 0.5] in tile
coordinates; its middle is ((i + 0.5)/res - 0.5, (j + 0.5)/res - 0.5) (terrain.cover)."""
from fractions import Fraction


def walk_only(mark, res, walked):
    """The mark with every sample on a cell `walked(cell_x, cell_z)` says is not walked taken out (rule D 3): a change made for the walk stops at the
    walked cell's edge and a blocked cell keeps its own ground. A sample (i, j) stands in cell (i // res, j // res)."""
    return [[bool(on) and bool(walked(i // res, j // res)) for i, on in enumerate(row)] for j, row in enumerate(mark)]


def mark_squares(mark, res, root=(0, 0, 1)):
    """The marked samples as squares (x0, x1, z0, z1) in the model's units (tile = model * s + t, root = (tx, tz, s)), exact (Fractions), a run of
    marked samples along a row being one square: the shape `gf2glb.cut_outside_squares` cuts a ground triangle by (nothing dropped by its middle)."""
    tx, tz, s = (Fraction(v) for v in root)
    out = []
    for j, row in enumerate(mark):
        i = 0
        while i < len(row):
            if not row[i]:
                i += 1
                continue
            k = i
            while k < len(row) and row[k]:
                k += 1
            x0, x1 = Fraction(i, res) - Fraction(1, 2), Fraction(k, res) - Fraction(1, 2)
            z0, z1 = Fraction(j, res) - Fraction(1, 2), Fraction(j + 1, res) - Fraction(1, 2)
            out.append(((x0 - tx) / s, (x1 - tx) / s, (z0 - tz) / s, (z1 - tz) / s))
            i = k
    return out


def holes_of_mark(mark):
    """The hole samples (where the game draws its own sheet) are the marked samples and no other (rule D 1: today every sample under a dropped
    triangle). A copy, in the shape the importer keeps its holes."""
    return [[bool(on) for on in row] for row in mark]


def keep_covered(mark, covered):
    """holes-paving: the mark with every sample `covered` (terrain.stood_on: the model's own ground surface already stands at the height the game walks on
    there) taken out: paving, stone steps and the like stay, the game draws no ground over them. A copy."""
    return [[bool(on) and not bool(cov) for on, cov in zip(row, crow)] for row, crow in zip(mark, covered)]


def one_drawer(walk_holes, covered, mark):
    """HOLE-STRIP-1221 rule 2 (one drawer a sample): rule W's walk holes (a set of samples (i, j)) are holes the game draws over, but the cut mark did not cover
    them, so the model's own ground quad stayed under the game's ground at the same place (two grounds on one place, z-fighting along their edge: Saffron
    Connection's asphalt, 62 of 68 triangles within 0.05 of the game's grid). A walk hole the model's surface already stands on at the walking height
    (`covered`, terrain.stood_on) is no hole: the model draws it (holes-paving's rule for the mark, now for walk holes too). The others stay holes and join the
    mark, so the model's ground is cut exactly there: the game is the one drawer. Returns (the walk holes left, a copy of `mark` with them in it)."""
    left = {(i, j) for i, j in walk_holes if not (j < len(covered) and i < len(covered[j]) and covered[j][i])}
    out = [row[:] for row in mark]
    for i, j in left:
        if j < len(out) and i < len(out[j]):
            out[j][i] = True
    return left, out


def leave_cells(mark, walk_holes, cells, res):
    """Sheets over stairs (BUG-028f73a1, Cerulean's steps by the water): in a cell where the model has its own stairs the model is the one drawer: none of its samples is
    cut out of the model or drawn by the game. A hole the model itself has there stays one (it is not the mark's). -> (a copy of `mark`, the walk holes left)."""
    out = [[on and (i // res, j // res) not in cells for i, on in enumerate(row)] for j, row in enumerate(mark)]
    return out, {(i, j) for i, j in walk_holes if (i // res, j // res) not in cells}


def _key(p):
    return (round(p[0], 3), round(p[1], 3), round(p[2], 3))


def _normal_y(tri):
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
    ux, uy, uz = bx - ax, by - ay, bz - az
    vx, vy, vz = cx - ax, cy - ay, cz - az
    nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
    length = (nx * nx + ny * ny + nz * nz) ** 0.5
    return abs(ny) / length if length else 0.0


def walls_that_go(tris, covered, flat=0.65):
    """Rule D 2: which of `tris` (each three (x, y, z) points, tile units) are walls that go. A wall (a triangle whose normal leans over: |ny| under
    `flat`) is never judged alone: the walls that meet along an edge are one face, and a face has the flat triangles that meet its highest edge as its
    tops. The face goes if it has a top and every top is `covered(tri)` (the mark covers it wholly: it is cut away), and stays otherwise, whatever
    the mark under the wall itself: no top is left without its wall and no wall without its top. Returns the set of indices into `tris`."""
    n = len(tris)
    steep = [_normal_y(t) < flat for t in tris]
    edges = {}
    for i, t in enumerate(tris):
        keys = [_key(p) for p in t]
        for a in range(3):
            e = tuple(sorted((keys[a], keys[(a + 1) % 3])))
            edges.setdefault(e, []).append(i)
    parent = list(range(n))

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x
    for e, who in edges.items():
        walls = [i for i in who if steep[i]]
        for other in walls[1:]:
            parent[find(other)] = find(walls[0])
    faces = {}
    for i in range(n):
        if steep[i]:
            faces.setdefault(find(i), []).append(i)
    gone = set()
    # Each face's shared edges, in ONE pass over the edges (a face was asked of every edge, `any(i in members ...)`: faces x edges).
    face_of = {i: find(i) for i in range(n) if steep[i]}
    shared_by = {root: {} for root in faces}
    for e, who in edges.items():
        roots = {face_of[i] for i in who if steep[i]}
        if not roots:
            continue
        top = max(e[0][1], e[1][1])
        for root in roots:
            shared = shared_by[root]
            for j in who:
                if not steep[j]:
                    shared.setdefault(j, []).append(top)
    for root, members in faces.items():
        shared = shared_by[root]
        if not shared:
            continue
        top_edge = max(max(v) for v in shared.values())
        tops = [j for j, v in shared.items() if max(v) >= top_edge - 1e-6]
        if tops and all(covered(tris[j]) for j in tops):
            gone.update(members)
    return gone


SEA_CLIFF = ('sand01', 'block0')      # the donor's islet pieces: its sand cliff and its block (a grass or rock cliff on a coast is no islet's)


def islet_groups_that_go(tris, names, in_water, near=0.1, top=0.9, share=0.7):
    """route21-shards (12-21): the pieces of a made map's ground that stand in the sea go whole or stay whole. `tris`: each three (x, y, z) points, tile units;
    `names`: the material name of each; `in_water(x, z)`: whether the cell under a point is FireRed water. The triangles are grouped by the vertices they share
    (the cliff's steep faces, its sloped sand and the block's sides are one piece; a flat top, a normal over `top`, is the island's ground and joins no group), and a group whose BASE (its vertices within `near` of its lowest
    height) has at least `share` of its foot beside water and is a closed ring goes, every triangle of it: nothing of a block's side or a cliff's slope is left above the sea as a wedge or a striped band. A
    group of any other material (grass, rock) stays, and a
    group with any foot on land, or whose foot is an open strip, stays. Returns the set of indices into `tris`."""
    n = len(tris)
    parent = list(range(n))

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x
    owner = {}
    side = [i for i, t in enumerate(tris) if _normal_y(t) < top]
    groups = {}
    for i in side:
        for p in tris[i]:
            k = _key(p)
            if k in owner:
                parent[find(i)] = find(owner[k])
            else:
                owner[k] = i
    for i in side:
        groups.setdefault(find(i), []).append(i)
    gone = set()
    for members in groups.values():
        if not all(any(w in names[i] for w in SEA_CLIFF) for i in members):
            continue
        low = min(p[1] for i in members for p in tris[i])
        foot = [p for i in members for p in tris[i] if p[1] <= low + near]
        if sum(1 for p in foot if in_water(p[0], p[2])) < share * len(foot):
            continue
        # an islet's piece is a ring: its foot edges (both ends at the foot) meet two by two all round; a strip of cliff along a coast has ends
        degree = {}
        for i in members:
            t = tris[i]
            for a in range(3):
                p, q = t[a], t[(a + 1) % 3]
                if p[1] <= low + near and q[1] <= low + near and _key(p) != _key(q):
                    for v, o in ((_key(p), _key(q)), (_key(q), _key(p))):
                        degree.setdefault(v, set()).add(o)
        if degree and all(len(v) == 2 for v in degree.values()):
            gone.update(members)
    return gone


class Squares:
    """Squares (x0, x1, z0, z1) held by the tile cells (of `cell` units) they touch, so a triangle asks for the few it can meet."""

    def __init__(self, squares, cell=2.0):
        self.cell = cell
        self.at = {}
        for sq in squares:
            for cx in range(int(sq[0] // cell), int(sq[1] // cell) + 1):
                for cz in range(int(sq[2] // cell), int(sq[3] // cell) + 1):
                    self.at.setdefault((cx, cz), []).append(sq)

    def near(self, xz):
        x0, x1 = min(p[0] for p in xz), max(p[0] for p in xz)
        z0, z1 = min(p[1] for p in xz), max(p[1] for p in xz)
        seen, out = set(), []
        for cx in range(int(x0 // self.cell), int(x1 // self.cell) + 1):
            for cz in range(int(z0 // self.cell), int(z1 // self.cell) + 1):
                for sq in self.at.get((cx, cz), ()):
                    if id(sq) not in seen and sq[0] < x1 and sq[1] > x0 and sq[2] < z1 and sq[3] > z0:
                        seen.add(id(sq))
                        out.append(sq)
        return out


def fully_cut(tri, squares):
    """Whether the cut leaves nothing of `tri` (three (x, y, z) points): the squares (a `Squares`) cover it whole, so the top it is goes."""
    import gf2glb
    xz = [(p[0], p[2]) for p in tri]
    near = squares.near(xz)
    if not near:
        return False
    pieces, changed = gf2glb.cut_outside_squares(xz, near)
    return bool(changed) and not pieces


def layer_past_edge_goes(mark, grid, res, width, height, x, z, y, over=0.25):
    """Rule D 4 (Route 22's north-east corner): a ground layer standing PAST the map's edge (its middle (x, z) tile units outside the map, `y` its height)
    that stood on ground taken away inside the map goes with it: the map's edge sample it stands over (the nearest sample inside) is marked, and the
    layer stands more than `over` above the height the game draws there (`grid`), so nothing carries it. A layer on the level of the ground it stands
    on, or over an edge sample that is not marked, stays."""
    if -0.5 <= x <= width - 0.5 and -0.5 <= z <= height - 0.5:
        return False
    i = min(max(int((x + 0.5) * res // 1), 0), width * res - 1)
    j = min(max(int((z + 0.5) * res // 1), 0), height * res - 1)
    return bool(mark[j][i]) and y > grid[j][i] + over


LEDGE_DROPS = {0x38: (1, 0), 0x39: (-1, 0), 0x3a: (0, -1), 0x3b: (0, 1)}      # world_fill.rs ledge_drop: the behaviour code gives the way a ledge cell drops


def ledge_runs(fm):
    """The runs of FireRed's ledge cells ('L' with a jump behaviour): cells side by side across the drop that drop the same way (world_fill.rs ledge_runs),
    as [(drop, row, first, last)]: a south or north drop runs along x in row `row` (a z), an east or west drop along z in column `row` (an x)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    drop_of = lambda x, z: LEDGE_DROPS.get(fm['behaviors'][z * w + x]) if 0 <= x < w and 0 <= z < h and fm['tiles'][z][x] == 'L' else None
    out = []
    for d in LEDGE_DROPS.values():
        across_x = d[1] != 0
        for row in range(h if across_x else w):
            i = 0
            n = w if across_x else h
            at = (lambda i, row=row: (i, row)) if across_x else (lambda i, row=row: (row, i))
            while i < n:
                if drop_of(*at(i)) == d:
                    start = i
                    while i + 1 < n and drop_of(*at(i + 1)) == d:
                        i += 1
                    out.append((d, row, start, i))
                i += 1
    return out


def close_ledge_runs(mark, res, runs, walked):
    """vp-ledge-run-one-drawer: one ledge run has one drawer. Along a ledge run, in the band of samples either side of its jump edge (the sample's middle from
    1/res before the edge to 2/res past it, in the way it drops), every unmarked sample between the first and the last marked sample of the run (over the band's
    rows together) is marked too, where `walked(cell x, cell z)` says the game draws that cell's ground. So the game's sheet is one piece along the run and
    the cut takes Let's Go's bank at the gaps (the bank's strips and the game's sheets took turns along Route 22's row). A run with no marked sample, the
    samples outside the first and last marked one, and the samples of a cell that is no part of the run are unchanged. A new mark, the input kept."""
    out = [list(r) for r in mark]
    nz, nx = len(mark), len(mark[0]) if mark else 0
    centre = lambda k: (k + 0.5) / res - 0.5
    for d, row, first, last in runs:
        edge = row + 0.5 * (d[1] if d[1] else d[0])
        across_x = d[1] != 0
        sign = d[1] if across_x else d[0]
        band = [k for k in range(nz if across_x else nx) if -1.0 / res < (centre(k) - edge) * sign < 2.0 / res]
        span = [k for k in range(nx if across_x else nz) if first - 0.5 <= centre(k) <= last + 0.5]
        cells = [(a, b) for b in band for a in span] if across_x else [(b, a) for b in band for a in span]
        marked = [(i if across_x else j) for i, j in cells if mark[j][i]]
        if not marked:
            continue
        lo, hi = min(marked), max(marked)
        for i, j in cells:
            k = i if across_x else j
            if lo < k < hi and not mark[j][i] and walked(int(centre(i) + 0.5), int(centre(j) + 0.5)):
                out[j][i] = True
    return out


RIM_UNIT = 0.01     # tiles in one step of a hole_rim character: '0' is 0.00, chr(48 + n) is n * RIM_UNIT
RIM_STEP = 0.125    # the most the drawn ground may fall from one sample to the next across a hole's rim: half of the riser easing's CENTRE_STEP, as NEAR
RIM_MOST = 0.5      # the model's ground stands over the walked height by this much at most for a rim to meet it: paving is laid from that far off (lay_paving_holes)


def rim_cap(i, j, res, walked):
    """GROUND-STEPS: the most the drawn ground may stand over the walked height at sample (i, j): where one walks (`walked((cx, cz))` true for the cell) the four middle samples of a
    cell rise at most NEAR and each sample outward from the cell's middle lines RIM_STEP more (feet, tufts and things must not sink: D-318); None (no cap) on a cell one does not walk."""
    cell = (i // res, j // res)
    if walked is None or not walked(cell):
        return None
    mid = (res - 1) / 2
    k = max(int(abs(i % res - mid)), int(abs(j % res - mid)))
    return 0.125 + RIM_STEP * k


def ring_heights(holes, over, never=(), low=-0.125, most=RIM_MOST):
    """GROUND-STEPS: the ring of kept samples round the holes: a sample that is no hole and touches one, listed with its own height over the walked height (0 when under it)
    when `low` <= over <= `most` and no sample of `never` lies within one sample of it. -> {(i, j): height}."""
    H = len(holes)
    W = len(holes[0]) if H else 0
    out = {}
    for j in range(H):
        for i in range(W):
            if holes[j][i] or over[j][i] is None or not low <= over[j][i] <= most:
                continue
            if not any(0 <= j + dj < H and 0 <= i + di < W and holes[j + dj][i + di] for dj in (-1, 0, 1) for di in (-1, 0, 1)):
                continue
            if any((i + di, j + dj) in never for dj in (-1, 0, 1) for di in (-1, 0, 1)):
                continue
            out[(i, j)] = max(0.0, over[j][i])
    return out


def hole_rim_rows(holes, over, never=(), res=None, walked=None, near=0.125, step=RIM_STEP, most=RIM_MOST):
    """pits (Viridian's west exit, Pallet): where the game draws a hole of its own ground, the walked height can lie under the model's own ground round the cut
    (`over[j][i]`: how far the model's highest ground stands over the walked height at the sample, terrain.stand_off, None where none), and the drawn ground starts a step
    below where the model's ends. A hole sample on the rim (touching a sample that is no hole) with `near` < over <= `most` is drawn at that height over the walked one
    (at most `rim_cap` where one walks); the drawn height then falls from sample to sample inward by `step` (an eased bank, never a wall), to the walked height. The ring
    samples (`ring_heights`) carry their own height too. A sample of `never` (a set of (i, j): walk holes, water, ledge and stairs cells, paving, a bridge's deck) gives
    nothing within one sample of it, and the rest of the hole is served. Nothing else changes: the walk, the cells and the collision read the walked height. Rows of
    characters, '.' where the sample is drawn at the walked height or is not listed, else chr(48 + n) for n * RIM_UNIT tiles over it; None when none is."""
    H = len(holes)
    W = len(holes[0]) if H else 0
    cap = lambda i, j: None if res is None else rim_cap(i, j, res, walked)
    off = [[0.0] * W for _ in range(H)]
    for j in range(H):
        for i in range(W):
            if not holes[j][i] or over[j][i] is None or not near < over[j][i] <= most:
                continue
            if not any(0 <= j + dj < H and 0 <= i + di < W and not holes[j + dj][i + di] for dj in (-1, 0, 1) for di in (-1, 0, 1)):
                continue
            if any((i + di, j + dj) in never for dj in (-1, 0, 1) for di in (-1, 0, 1)):
                continue
            c = cap(i, j)
            off[j][i] = over[j][i] if c is None else min(over[j][i], c)
    changed = True
    while changed:
        changed = False
        for j in range(H):
            for i in range(W):
                if not holes[j][i]:
                    continue
                best = max((off[j + dj][i + di] - step for dj in (-1, 0, 1) for di in (-1, 0, 1) if 0 <= j + dj < H and 0 <= i + di < W and holes[j + dj][i + di]), default=0.0)
                c = cap(i, j)
                if c is not None:
                    best = min(best, c)
                if best > off[j][i] + 1e-9:
                    off[j][i] = best
                    changed = True
    ring = ring_heights(holes, over, never, -near, most)
    rows = []
    for j in range(H):
        row = []
        for i in range(W):
            if (i, j) in ring:
                row.append(chr(48 + int(round(min(ring[(i, j)], 1.0) / RIM_UNIT))))
            elif off[j][i] >= RIM_UNIT / 2:
                row.append(chr(48 + int(round(off[j][i] / RIM_UNIT))))
            else:
                row.append('.')
        rows.append(''.join(row))
    return rows if any(c != '.' for r in rows for c in r) else None


def hole_soil_rows(holes, grids, res, inside):
    """hole-picture: the picture of each hole sample, from what the model's own ground showed there. `holes` (rows of booleans, the samples the game draws),
    `grids` (terrain.soil_weights of each model: 0 to 9 or None, in the order the models are read), `inside[k](x, z)` (the model k's ground counts at this
    tile point: not past its seam). A hole sample takes the first model's weight that has one; a sample no model had ground at stays '.', and the game
    draws it by FireRed's cell as before. A kept sample that touches a hole is given its model's weight too (lime-squares): the game draws that ring's quad beside
    the hole, where it rises over the model's ground beside a step and lay as a lawn lip round a hole in dirt. Returns the rows as strings of '0'..'9' and '.', or
    None when neither a hole sample nor a sample beside one has a weight."""
    def weight(i, j):
        x, z = (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5
        for g, ok in zip(grids, inside):
            if j < len(g) and i < len(g[j]) and g[j][i] is not None and ok(x, z):
                return str(g[j][i])
        return '.'

    rows = [''.join(weight(i, j) if hole else '.' for i, hole in enumerate(row)) for j, row in enumerate(holes)]
    rows = fill_hole_soil(holes, rows)      # before the ring: a kept sample's weight never seeds a hole that has none
    for j, row in enumerate(holes):
        beside = lambda i: any(0 <= y < len(holes) and 0 <= x < len(holes[y]) and holes[y][x] for y in (j - 1, j, j + 1) for x in (i - 1, i, i + 1))
        rows[j] = ''.join(rows[j][i] if hole or not beside(i) else weight(i, j) for i, hole in enumerate(row))
    rows = blend_hole_soil(holes, rows, res)
    return rows if any(ch != '.' for row in rows for ch in row) else None


def blend_hole_soil(holes, rows, res):
    """h02 173 (Route 16's x=10 join): the hole samples within a tile of kept ground take that ground's soil weight at the touch and their own a tile in, evenly
    between: the hole sheet of one of Let's Go's roads wore its sandy weight up to a straight line against the other's lawn. A sample `d` steps from the kept
    sample wears `d / res` of its own weight; `res` steps in and further it is its own."""
    grid = [list(r) for r in rows]
    H = len(grid)
    front = {(j, i): int(grid[j][i]) for j in range(H) for i in range(len(grid[j])) if not holes[j][i] and grid[j][i] != '.'}
    seen = set(front)
    for d in range(1, res):
        nxt = {}
        for (j, i), touch in sorted(front.items()):
            for dj in (-1, 0, 1):
                for di in (-1, 0, 1):
                    y, x = j + dj, i + di
                    if 0 <= y < H and 0 <= x < len(grid[y]) and holes[y][x] and rows[y][x] != '.' and (y, x) not in seen:
                        nxt.setdefault((y, x), []).append(touch)
        front = {}
        for (y, x), touches in nxt.items():
            touch = sum(touches) / len(touches)
            grid[y][x] = str(int(touch + (int(rows[y][x]) - touch) * d / res + 0.5))
            front[(y, x)] = touch
            seen.add((y, x))
    return [''.join(r) for r in grid]


def fill_hole_soil(holes, rows):
    """lime-squares: a hole sample no model had ground at, inside a hole (samples touching by an edge or a corner) where other samples have a weight, wears the weight
    of the nearest marked sample of its own hole (a flood outward from the marked ones, rows then columns on a tie), not FireRed's cell: a square of the game's lawn
    must not lie in the middle of a dirt the model's ground shows round it. A hole no sample of which has a weight is left to the cell, as before."""
    grid = [list(r) for r in rows]
    H = len(grid)
    front = [(j, i) for j in range(H) for i in range(len(grid[j])) if grid[j][i] != '.']
    while front:
        nxt = []
        for j, i in front:
            for dj in (-1, 0, 1):
                for di in (-1, 0, 1):
                    y, x = j + dj, i + di
                    if 0 <= y < H and 0 <= x < len(grid[y]) and holes[y][x] and grid[y][x] == '.':
                        grid[y][x] = grid[j][i]
                        nxt.append((y, x))
        front = sorted(nxt)
    return [''.join(r) for r in grid]


NEAR = 0.125      # ground-holes-uncut: half of the riser easing's CENTRE_STEP: a ramp laid through steps no higher than that stays this near them


def near_holes(mark, off, never, near=NEAR):
    """ground-holes-uncut (design GROUND-HOLES-1221): the samples of every hole (a group of marked samples touching by an edge or a corner) the model's own
    ground already stands near enough under: a boolean grid like `mark`, True on every sample of a hole freed. A hole is freed whole or not at all: freed
    when, under each of its samples, `off[j][i]` is `(off, over)` (terrain.stand_off) with off <= near and over <= near (no ground over the walked
    height by more than `near`), and no sample is in `never` (a set of (i, j): walk holes, samples under the model's water, ledge and stairs cells).
    `mark` is not changed."""
    h = len(mark)
    w = len(mark[0]) if h else 0
    seen = [[False] * w for _ in range(h)]
    freed = [[False] * w for _ in range(h)]
    eps = 1e-9
    for j0 in range(h):
        for i0 in range(w):
            if not mark[j0][i0] or seen[j0][i0]:
                continue
            seen[j0][i0] = True
            stack, hole = [(i0, j0)], []
            while stack:
                i, j = stack.pop()
                hole.append((i, j))
                for dj in (-1, 0, 1):
                    for di in (-1, 0, 1):
                        a, b = i + di, j + dj
                        if 0 <= b < h and 0 <= a < w and mark[b][a] and not seen[b][a]:
                            seen[b][a] = True
                            stack.append((a, b))
            ok = True
            for i, j in hole:
                v = off[j][i] if j < len(off) and i < len(off[j]) else None
                if (i, j) in never or v is None or v[0] > near + eps or v[1] > near + eps:
                    ok = False
                    break
            if ok:
                for i, j in hole:
                    freed[j][i] = True
    return freed


def without_freed(mark, freed):
    """A copy of `mark` with the freed samples taken out."""
    return [[bool(on) and not bool(fr) for on, fr in zip(row, frow)] for row, frow in zip(mark, freed)]
