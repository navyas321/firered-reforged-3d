"""paving-holes-laid (design GROUND-HOLES-1221 section 2, second step): where a hole stays after ground-holes-uncut and the model has ONE layer of paving or
stone under every sample of it, within REACH of the walked height, the importer lays that paving on the walked height instead of dropping it for the game's
sheet. Pure functions: which samples are laid (`lay_holes`), the squares the paving is cut at (`lay_squares`, one per sample so a piece is cut at every sample
line), and where a vertex lies strictly inside the laid ground (`inside`) and so takes the walked height. A vertex on the outline of the laid ground keeps its
own height, so no slit opens against the ground beside it or against another laid hole."""
import math
from fractions import Fraction

import gf2glb
import scenery_kinds
import terrain

REACH = 0.5        # one FireRed level: the paving may stand this far off the walked height
ONE_LAYER = 0.05   # two faces this near are one layer (a tile and its edge strip)
ROAD_UNDER = 1.2   # a road may lie this far UNDER the walked height and still be laid on it: the walk climbs to a neighbour, the model's street does not


def paving_kind(name, cave=False):
    """A ground material that is paving or stone (never lawn or a path's soil)."""
    return scenery_kinds.is_ground(name, cave) and scenery_kinds.kind(name, cave) in ('paving', 'rock')


def road_kind(name, cave=False):
    """Paving only, never rock: the road of a street."""
    return scenery_kinds.is_ground(name, cave) and scenery_kinds.kind(name, cave) == 'paving'


def lawn_kind(name, cave=False):
    """lawn-holes-laid (D-1313's Cerulean rule): a ground material that is lawn or a path's soil (the blended grass-and-soil ground), never paving or rock."""
    return scenery_kinds.is_ground(name, cave) and scenery_kinds.kind(name, cave) == 'ground'


def either_kind(name, cave=False):
    """Paving, stone, lawn or soil: what a laid hole may lay."""
    return paving_kind(name, cave) or lawn_kind(name, cave)


def merge_lays(*lays):
    """The `lay` of gf2glb.convert for several laid kinds at once (None for none): their squares together, a face of any of their kinds, the first height that is not None."""
    lays = [l for l in lays if l]
    if not lays:
        return None
    if len(lays) == 1:
        return lays[0]
    return dict(squares=[q for l in lays for q in l['squares']], ground=lambda name: any(l['ground'](name) for l in lays), up=lays[0]['up'],
                y=lambda x, z: next((v for v in (l['y'](x, z) for l in lays) if v is not None), None))


def layers(m, root, width, height, res, offset=0.0, cave=False, kind=None):
    """Per sample (a grid of rows) None, or (lowest, highest, `kind` only, paving by default): the heights (+ `offset`) of the up-facing ground faces of the model over the
    sample (the faces `terrain.stood_on` reads) and whether every one of them is paving or stone."""
    tx, tz, s = root
    W, H = width * res, height * res
    lo = [[None] * W for _ in range(H)]
    hi = [[None] * W for _ in range(H)]
    pav = [[True] * W for _ in range(H)]
    fills = terrain.prop_fill_vertices(m, root, cave)
    for gi, grp in enumerate(m['groups']):
        mesh = m['meshes'][grp['mesh']]
        n, cols = terrain.decode_vertices(mesh)
        pts = [(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]]
        fill = fills.get(gi, ())
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if not terrain.is_ground(name, cave) or terrain._statue(m, grp, name):
                continue
            # lawn-card-is-no-ground: a cut card of grass (a tuft laid on the lawn) is never the ground a hole is laid with. The pass that writes the scene takes a
            # hung card whole (gf2glb.hung_cards): laid by it, Pewter's cell (31,26) lost the hole mark and then the card, and nothing was drawn under one.
            kind_ok = (kind or paving_kind)(name, cave) and not gf2glb.is_cut_card(m['materials'][poly['material']])
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                if f[t] in fill:
                    continue
                a, b, c = pts[f[t]], pts[f[t + 1]], pts[f[t + 2]]
                if terrain.signed_normal_y((a, b, c)) < terrain.STAND_NORMAL:
                    continue
                for j, i, y in terrain.cover(a, b, c, res, W, H):
                    y += offset
                    lo[j][i] = y if lo[j][i] is None or y < lo[j][i] else lo[j][i]
                    hi[j][i] = y if hi[j][i] is None or y > hi[j][i] else hi[j][i]
                    if not kind_ok:
                        pav[j][i] = False
    return [[None if lo[j][i] is None else (lo[j][i], hi[j][i], pav[j][i]) for i in range(W)] for j in range(H)]


def _holes(mark):
    h = len(mark)
    w = len(mark[0]) if h else 0
    seen = [[False] * w for _ in range(h)]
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
            yield hole


def lay_holes(mark, info, grid, never, reach=REACH, one=ONE_LAYER, res=None, still=None, under=None):
    """The samples of every hole of `mark` laid: a boolean grid. A hole (marked samples touching by an edge or a corner) is laid whole or not at all, when
    under each sample `info` (`layers`) has paving or stone only, one layer (highest - lowest <= `one`), within `reach` of the walked height `grid`, and no
    sample is in `never` (a set of (i, j): walk holes, water, ledge and stairs cells). `mark` is not changed.
    route14-entrance-again: with `res` (samples to a cell) a hole is laid CELL BY CELL: a cell of the hole (its samples that are marked) is laid when each of them passes, and a
    `under`: how far a face may lie under the walked height (`reach` when None).
    cell with one that does not (a ledge, a walk hole, a slab with a lawn lip over it) is left to its own rules, the game's sheet; the cells beside it that pass are still laid.
    `still`: the height map without what the seams did to it. A walk eased down to a neighbour (Route 14 to Route 15, 1.27) leaves the model's ground where it was: it is
    within reach of that height, and is laid on the walked one."""
    h = len(mark)
    w = len(mark[0]) if h else 0
    out = [[False] * w for _ in range(h)]
    eps = 1e-9
    def passes(i, j):
        v = info[j][i] if j < len(info) and i < len(info[j]) else None
        if (i, j) in never or v is None or not v[2] or v[1] - v[0] > one + eps:
            return False
        low = reach if under is None else under
        return any(g[j][i] - v[0] <= low + eps and v[1] - g[j][i] <= reach + eps for g in (grid, still) if g is not None)

    for hole in _holes(mark):
        if res:
            by_cell = {}
            for i, j in hole:
                by_cell.setdefault((i // res, j // res), []).append((i, j))
            for samples in by_cell.values():
                if all(passes(i, j) for i, j in samples):
                    for i, j in samples:
                        out[j][i] = True
        elif all(passes(i, j) for i, j in hole):
            for i, j in hole:
                out[j][i] = True
    return out


RING_STEP = 0.75     # the game's (world_fill.rs): two neighbouring samples of the walk further apart than this stand as a square bank face, never a slope
# The metatiles of primary/general FireRed draws stone paving with (the pictures of 400 to 479 read 12-22): a cell of one of them is paved whatever the
# model wears under it.
PAVED_METATILES = frozenset((440, 441, 442, 443, 444, 448, 449, 450, 451, 452, 456, 457, 458))


def paved_cells(fm):
    """The cells FireRed paves."""
    if 'primary/general' not in (fm.get('tilesets') or ()):
        return set()
    w = len(fm['tiles'][0])
    return {(k % w, k // w) for k, v in enumerate(fm.get('cells') or ()) if v & 0x3FF in PAVED_METATILES}


class ModelGround:
    """G2 (design family G): the model's up-facing ground of any kind, to be laid on the walked height. Where several faces lie over a point, the one
    nearest the walked height there is the ground; a cut card of grass and a prop's fill are none."""

    def __init__(self, m, root, res, grid, offset=0.0, cave=False):
        tx, tz, s = root
        self.res, self.grid, self.faces = res, grid, {}
        fills = terrain.prop_fill_vertices(m, root, cave)
        self.cards = {mt['name'] or '' for mt in m['materials'] if gf2glb.is_cut_card(mt)}
        self.cave = cave
        for gi, grp in enumerate(m['groups']):
            mesh = m['meshes'][grp['mesh']]
            cols = terrain.decode_vertices(mesh)[1]
            pts = [(p[0] * s + tx, p[1] * s + offset, p[2] * s + tz) for p in cols[0]]
            fill = fills.get(gi, ())
            for poly in mesh['polys']:
                name = m['materials'][poly['material']]['name'] or ''
                if not self.wears(name) or terrain._statue(m, grp, name):
                    continue
                f = poly['faces']
                for t in range(0, len(f) - 2, 3):
                    if f[t] in fill:
                        continue
                    tri = (pts[f[t]], pts[f[t + 1]], pts[f[t + 2]])
                    if terrain.signed_normal_y(tri) < terrain.STAND_NORMAL:
                        continue
                    xs, zs = [p[0] for p in tri], [p[2] for p in tri]
                    for cz in range(math.floor(min(zs) + 0.5), math.floor(max(zs) + 0.5) + 1):
                        for cx in range(math.floor(min(xs) + 0.5), math.floor(max(xs) + 0.5) + 1):
                            self.faces.setdefault((cx, cz), []).append((tri, name))

    def wears(self, name):
        """Whether a face of material `name` is ground that is laid."""
        return terrain.is_ground(name, self.cave) and name not in self.cards

    def at(self, x, z):
        """(height, material) of the ground at a point, the face nearest the walked height; None where the model has none."""
        walk, best = terrain.sample(self.res, self.grid, x, z), None
        for (a, b, c), name in self.faces.get((math.floor(x + 0.5), math.floor(z + 0.5)), ()):
            d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
            if abs(d) < 1e-12:
                continue
            u = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d
            v = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d
            if u < -1e-6 or v < -1e-6 or u + v > 1 + 1e-6:
                continue
            y = u * a[1] + v * b[1] + (1 - u - v) * c[1]
            if best is None or abs(y - walk) < abs(best[0] - walk):
                best = (y, name)
        return best


def lay_model(mark, ground, grid, never, res):
    """G2: the samples of `mark` that are laid, a boolean grid: each with ground of the model's under its middle, not in `never` (Let's Go's water,
    ledge and stairs cells), and no neighbouring sample of the walk more than RING_STEP away."""
    H = len(mark)
    W = len(mark[0]) if H else 0
    out = [[False] * W for _ in range(H)]
    for j in range(H):
        for i in range(W):
            if not mark[j][i] or (i, j) in never:
                continue
            if any(0 <= a < W and 0 <= b < H and abs(grid[b][a] - grid[j][i]) > RING_STEP for a, b in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1))):
                continue
            out[j][i] = ground.at((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5) is not None
    return out


def lay_squares(laid, res, root=(0, 0, 1)):
    """One square (x0, x1, z0, z1) in the model's units (tile = model * s + t, exact Fractions, as ground_cut.mark_squares) for each laid sample."""
    tx, tz, s = (Fraction(v) for v in root)
    out = []
    for j, row in enumerate(laid):
        for i, on in enumerate(row):
            if on:
                x0, x1 = Fraction(i, res) - Fraction(1, 2), Fraction(i + 1, res) - Fraction(1, 2)
                z0, z1 = Fraction(j, res) - Fraction(1, 2), Fraction(j + 1, res) - Fraction(1, 2)
                out.append(((x0 - tx) / s, (x1 - tx) / s, (z0 - tz) / s, (z1 - tz) / s))
    return out


def inside(laid, res, x, z, hole=None):
    """True when the point (x, z) (tiles) lies strictly inside the laid ground: every sample whose closed square holds the point is laid (a point on the
    outline, or on the edge of a sample that is not laid, is not). route14-entrance-again: with `hole` (the grid of the samples of a hole that stays, the game's sheet at the walked
    height) a sample of it beside the laid ones does not keep the vertex out: it is inside when at least one touching sample is laid and every other is laid or in `hole`, so the laid
    cell and the sheet meet flush; a touching sample of real ground still keeps it out."""
    H = len(laid)
    W = len(laid[0]) if H else 0
    gx, gz = (x + 0.5) * res, (z + 0.5) * res
    eps = 1e-6
    i0, i1 = int((gx - eps) // 1), int((gx + eps) // 1)
    j0, j1 = int((gz - eps) // 1), int((gz + eps) // 1)
    seen = False
    for j in range(min(j0, j1), max(j0, j1) + 1):
        for i in range(min(i0, i1), max(i0, i1) + 1):
            if not (0 <= i < W and 0 <= j < H):
                return False
            if laid[j][i]:
                seen = True
            elif not (hole is not None and j < len(hole) and i < len(hole[j]) and hole[j][i]):
                return False
    return seen
