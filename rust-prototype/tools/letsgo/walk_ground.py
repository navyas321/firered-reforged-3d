"""Rule W (vp-ground-walk-level, VP-GROUND-DESIGN section 3): a cell FireRed lets one walk on reads Let's Go's WALK GROUND only.

Walk ground is a triangle of ground, paving or rock kind (rock outside a cave) that faces up (normal y over FLOOR_NORMAL, the number caves already use)
and does not lie under Let's Go's own water. terrain.heightmap takes the HIGHEST ground-kind triangle over a sample: on a walked cell that is a pond's
bed, the top of a hill, a bank. A sample of a walked cell with no walk ground is a WALK HOLE: it takes the height of the nearest walk-ground sample
reached through walked cells (ring by ring, as wet_rules.plan's W1 does under water), never across a blocked or water cell and never by the column
copy, and it is a hole for the game whatever Let's Go's water mask says, so no walked cell is left with nothing drawn.

Pure Python over samples (res per tile, sample (i, j) at tile coordinates ((i + 0.5)/res - 0.5, (j + 0.5)/res - 0.5)); the model reading is `walk_tris`.
"""
import numpy as np

import scenery_kinds
import terrain

NONE = -1e9


def walk_cells(fm, skip=()):
    """The walked cells: FireRed's cells that are neither blocked nor water (area_rules.walkable), not a ledge cell (S-2 reads those as before), not a
    stairs cell (stairs_slope reads those as before) and not one of `skip` (the cells no walk reaches, area_rules.unreached: Let's Go's ground stays there)."""
    import area_rules
    import import_letsgo_field as importer
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    stairs = importer.stairs_cells(fm)
    return {(x, z) for z in range(h) for x in range(w)
            if area_rules.walkable(fm, x, z) and fm['tiles'][z][x] != 'L' and (x, z) not in stairs and (x, z) not in skip}


def sample_cell(i, j, res):
    """The cell a sample lies in (the cell is centred on its integer coordinates, so its samples are res of them each way)."""
    x, z = (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5
    return int(np.floor(x + 0.5)), int(np.floor(z + 0.5))


def walk_grid(tris, res, W, H, wanted, water):
    """The walk-ground height of each wanted sample (a grid, NONE where none): the highest up-facing triangle over it that does not lie under water.
    `tris`: [((x, y, z) x3)] of ground-kind triangles; `wanted[j][i]` / `water[j][i]`: booleans per sample."""
    grid = np.full((H, W), NONE, dtype=np.float32)
    for a, b, c in tris:
        if terrain.signed_normal_y((a, b, c)) <= scenery_kinds.FLOOR_NORMAL:
            continue
        for j, i, y in terrain.cover(a, b, c, res, W, H):
            if wanted[j][i] and not water[j][i] and y > grid[j, i]:
                grid[j, i] = y
    return grid


def level(fm, grid, res, walk, cells, own=None, keep=None):
    """Rule W on `grid` (rows of samples, changed in place). `walk`: walk_grid's result; `cells`: the walked cells; `own(i, j)`: whether the sample is the
    model's own territory (default all); `keep(i, j)`: samples left as they are (a bridge's deck).
    Returns (changed, walk_holes): two sets of (i, j): the samples whose height the rule changed by more than 0.004, and the walk holes. A walked
    cell none of whose samples has walk ground that a walk can reach from is left as it is (no donor)."""
    H, W = len(grid), len(grid[0])
    todo = set()
    for j in range(H):
        for i in range(W):
            if sample_cell(i, j, res) in cells and (own is None or own(i, j)) and not (keep is not None and keep(i, j)):
                todo.add((i, j))
    value = {s: float(walk[s[1], s[0]]) for s in todo if walk[s[1], s[0]] > NONE / 2}
    holes = {s for s in todo if s not in value}
    ring = list(value)
    ring.sort()
    seen = dict(value)
    while ring:
        nxt = []
        for (i, j) in ring:
            for d in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                n = (i + d[0], j + d[1])
                if n in holes and n not in seen:
                    seen[n] = seen[(i, j)]
                    nxt.append(n)
        nxt.sort()
        ring = nxt
    changed, left = set(), set()
    for (i, j) in sorted(todo):
        if (i, j) not in seen:
            left.add((i, j))
            continue
        v = round(seen[(i, j)], 3)
        if abs(v - grid[j][i]) > 0.004:
            changed.add((i, j))
        grid[j][i] = v
    return changed, holes - left


def walk_tris(m, root, width, height, cave=False):
    """The ground-kind triangles of a model, as ((x, y, z) x3) in tiles (the frame terrain.heightmap reads): the same ones heightmap reads, but not a prop's
    fill nor a statue; facing is asked by `walk_grid`."""
    tx, tz, s = root
    fills = terrain.prop_fill_vertices(m, root, cave)
    out = []
    for gi, grp in enumerate(m['groups']):
        mesh = m['meshes'][grp['mesh']]
        n, cols = terrain.decode_vertices(mesh)
        pts = np.array([(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]], dtype=np.float32)
        fill = fills.get(gi, ())
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if not terrain.is_ground(name, cave) or terrain._statue(m, grp, name):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                if f[t] in fill:
                    continue
                out.append((tuple(pts[f[t]]), tuple(pts[f[t + 1]]), tuple(pts[f[t + 2]])))
    return out
