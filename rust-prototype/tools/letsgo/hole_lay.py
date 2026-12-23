"""The model's ground laid on the walked height (design family G, G2: lay by default). Pure functions: which face is the ground at a point (`ModelGround`), which
samples are laid (`lay_model`), the squares the ground is cut at (`lay_squares`, one per sample so a piece is cut at every sample line), and where a vertex lies
strictly inside the laid ground (`inside`) and so takes the walked height. A vertex on the outline of the laid ground keeps its own height, so no slit opens
against the ground beside it."""
import math
from fractions import Fraction

import gf2glb
import scenery_kinds
import terrain

ONE_LAYER = 0.05   # two faces this near are one layer (a tile and its edge strip)


LAY_FAR = 1.5        # the most the model's ground is moved onto the walk (Saffron's ramp is the largest case)
HOLE_FAR = 0.5       # and at a walk hole
RING_STEP = 0.75     # the game's (world_fill.rs): two neighbouring samples of the walk further apart than this stand as a square bank face, never a slope
# between their strongest and weakest colour; every paving's picture is within 0.16.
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
                    # by the samples its box touches, so a point is asked of the few faces over its own sample
                    for sj in range(math.floor((min(zs) + 0.5) * res), math.floor((max(zs) + 0.5) * res) + 1):
                        for si in range(math.floor((min(xs) + 0.5) * res), math.floor((max(xs) + 0.5) * res) + 1):
                            self.faces.setdefault((si, sj), []).append((tri, name))

    def wears(self, name):
        """Whether a face of material `name` is ground that is laid."""
        # a boulder's rock counts as ground by its kind: it stands on the ground and is never cut or laid (C39)
        return terrain.is_ground(name, self.cave) and name not in self.cards and scenery_kinds.standing_piece(name) is None

    def at(self, x, z):
        """(height, material) of the ground at a point, the face nearest the walked height; None where the model has none."""
        walk = terrain.sample(self.res, self.grid, x, z)
        return min(self.under(x, z), key=lambda t: abs(t[0] - walk), default=None)

    def under(self, x, z):
        """(height, material) of every face of ground over or under a point."""
        for (a, b, c), name in self.faces.get((math.floor((x + 0.5) * self.res), math.floor((z + 0.5) * self.res)), ()):
            d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
            if abs(d) < 1e-12:
                continue
            u = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d
            v = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d
            if u < -1e-6 or v < -1e-6 or u + v > 1 + 1e-6:
                continue
            yield u * a[1] + v * b[1] + (1 - u - v) * c[1], name


LEDGE_NEAR = 0.15      # a ledge's lip lies this far under the walked height at the most where the model draws the ledge itself (Route 7: 0.1)
LEDGE_SHARE = 0.95     # ... at this share of the run's samples at the least (Route 7's run: 94 of 96; a fence bumps the other two)


def keep_models_ledges(mark, walk_holes, ground, grid, res, runs):
    """Route 7's flat dark plank strip: a ledge run the model steps itself (its ground lies on the walked height, lip and all, at LEDGE_SHARE of the samples
    of the run's cells) stays the model's: its samples leave `mark` and `walk_holes`. Cut, the game drew a bare cliff-picture face for the ledge. `runs` as
    ground_cut.ledge_runs. Returns a new mark."""
    out = [list(r) for r in mark]
    for d, row, first, last in runs:
        cells = [(i, row) if d[1] else (row, i) for i in range(first, last + 1)]
        samples = [(i, j) for x, z in cells for j in range(z * res, (z + 1) * res) for i in range(x * res, (x + 1) * res)]

        def on_it(i, j):
            got = ground.at((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5)
            return got is not None and abs(got[0] - grid[j][i]) <= LEDGE_NEAR
        if sum(on_it(i, j) for i, j in samples) >= LEDGE_SHARE * len(samples):
            for i, j in samples:
                out[j][i] = False
                walk_holes.discard((i, j))
    return out


def lay_model(mark, ground, grid, never, res, walked=lambda cx, cz: True, walk_holes=()):
    """G2: the samples of `mark` that are laid, a boolean grid. Each has ground of the model's under its middle no further from the walk than LAY_FAR
    (HOLE_FAR at a walk hole, where rule W found no walk ground: what is there may be a cliff top or a terrace), is not in `never` (Let's Go's water,
    ledge and stairs cells) and has no neighbouring sample of the walk (`walked(cell_x, cell_z)`) more than RING_STEP away. Beside a sample that is not
    marked the model's ground is kept where it stands, and the laid ground's outline keeps that height: there the model's ground is within RING_STEP of
    the walk too, or the quarter tile between would be drawn as a stretched curtain."""
    H = len(mark)
    W = len(mark[0]) if H else 0
    out = [[False] * W for _ in range(H)]
    for j in range(H):
        for i in range(W):
            if not mark[j][i] or (i, j) in never:
                continue
            near = [(a, b) for a, b in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)) if 0 <= a < W and 0 <= b < H]
            if any(walked(a // res, b // res) and abs(grid[b][a] - grid[j][i]) > RING_STEP for a, b in near):
                continue
            got = ground.at((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5)
            if got is None:
                continue
            far = abs(got[0] - grid[j][i])
            meets_kept = any(not mark[b][a] for a, b in near)
            out[j][i] = far <= (HOLE_FAR if (i, j) in walk_holes else LAY_FAR) and not (meets_kept and far > RING_STEP)
    return out


STONE_OVER = 0.01      # tiles a stepping stone stands over the sheet it lies on


def stone_lay(mark, grid, res, root):
    """maps-one-by-one-ground: `lay_ground_faces`' argument for the stepping stones over ground the game redraws (`mark`): where the model is cut away
    for the game's sheet, its stones are not: they are laid on the walked height `grid`, just over the sheet. None where nothing is marked."""
    if mark is None or not any(map(any, mark)):
        return None
    tx, tz, s = root

    def y(x, z):
        wx, wz = x * s + tx, z * s + tz
        gx, gz = (wx + 0.5) * res, (wz + 0.5) * res
        on = any(0 <= j < len(mark) and 0 <= i < len(mark[0]) and mark[j][i]
                 for j in {math.floor(gz - 1e-6), math.floor(gz + 1e-6)} for i in {math.floor(gx - 1e-6), math.floor(gx + 1e-6)})
        return (terrain.sample(res, grid, wx, wz) + STONE_OVER) / s if on else None

    return dict(squares=lay_squares(mark, res, root), ground=scenery_kinds.is_stepping_stone, up=terrain.STAND_NORMAL, y=y)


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
