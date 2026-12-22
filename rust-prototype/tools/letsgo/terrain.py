"""Terrain helpers for fitting Let's Go field models onto FireRed tile maps.

- heightmap(): rasterise the ground surface (no trees / grass cards / props) into a
  FireRed-tile grid so the slice can stand characters and kit pieces on Let's Go terrain.
- tree_filter(): per-tree culling so Let's Go trees only stand where FireRed has a
  blocking tile (the walkable layout stays FireRed's).
"""
import math, json, heapq, statistics
import numpy as np
from gf2glb import decode_vertices
import scenery_kinds


def is_ground(name, cave=False):
    """Ground one walks on, by the one table of material kinds (letsgo_kinds.json, SF-7): ground and paving, and
    rock outside a cave (SF-10: in a cave walls and cliffs are never ground)."""
    return scenery_kinds.is_ground(name, cave)

def cover(a, b, c, res, W, H):
    """The grid samples (j, i, height) a triangle (points in tile units) covers: sample (i, j) is at tile coordinates
    ((i + 0.5)/res - 0.5, (j + 0.5)/res - 0.5)."""
    # import-hot-spots: plain floats (436,090 calls on one map's water pass, each making two numpy arrays); the same IEEE operations in the same order.
    xs = [(a[0] + 0.5) * res - 0.5, (b[0] + 0.5) * res - 0.5, (c[0] + 0.5) * res - 0.5]
    zs = [(a[2] + 0.5) * res - 0.5, (b[2] + 0.5) * res - 0.5, (c[2] + 0.5) * res - 0.5]
    x0, x1 = max(0, int(math.floor(min(xs)))), min(W - 1, int(math.ceil(max(xs))))
    z0, z1 = max(0, int(math.floor(min(zs)))), min(H - 1, int(math.ceil(max(zs))))
    if x0 > x1 or z0 > z1:
        return
    d = (zs[1] - zs[2]) * (xs[0] - xs[2]) + (xs[2] - xs[1]) * (zs[0] - zs[2])
    if abs(d) < 1e-9:
        return
    ya, yb, yc = a[1], b[1], c[1]
    A1, B1, A2, B2 = zs[1] - zs[2], xs[2] - xs[1], zs[2] - zs[0], xs[0] - xs[2]
    for j in range(z0, z1 + 1):
        for i in range(x0, x1 + 1):
            l1 = (A1 * (i - xs[2]) + B1 * (j - zs[2])) / d
            l2 = (A2 * (i - xs[2]) + B2 * (j - zs[2])) / d
            l3 = 1 - l1 - l2
            if l1 < -1e-4 or l2 < -1e-4 or l3 < -1e-4:
                continue
            yield j, i, l1 * ya + l2 * yb + l3 * yc


def _bone_path(m, i):
    bones, names, seen = m['bones'], [], set()
    while 0 <= i < len(bones) and i not in seen:
        seen.add(i)
        names.append(bones[i]['name'] or '')
        i = bones[i]['parent']
    return '/'.join(reversed(names))


def _statue(m, grp, name):
    """0.17.1: stone that stands as a statue is a prop, not the ground (scenery_kinds.is_statue_stone)."""
    return name.lower().startswith('stone') and scenery_kinds.is_statue_stone(_bone_path(m, grp['bone']), name)


def prop_fill_vertices(m, root, cave=False):
    """SF-5c: {group index: {vertex}} of the model's parts of ground that are a prop's own fill (area_rules.prop_fills: a planter's soil, as
    area_rules.model_parts finds them): the height map and the ground's footprint never read them as ground. Only the groups that hang from an
    object are read; none in a cave (model_parts leaves a cave's parts as they are)."""
    if cave:
        return {}
    import area_rules
    import world_fit
    objs = {gi for gi, grp in enumerate(m['groups']) if area_rules.object_of(world_fit.bone_path(m, grp['bone'])) is not None}
    if not objs:
        return {}
    fills = {p['key'] for p in area_rules.model_parts(m, root, False, decode_vertices, groups=objs) if p.get('fill')}
    out = {}
    for gi, first in sorted(fills):
        mesh = m['meshes'][m['groups'][gi]['mesh']]
        n, _ = decode_vertices(mesh)
        for c in world_fit._components(n, [p['faces'] for p in mesh['polys']]):
            if min(c) == first:
                out.setdefault(gi, set()).update(c)
    return out


def ground_footprint(m, root, width, height, res, where, cave=False):
    """The samples covered by the model's ground triangles whose middle (tile coordinates) `where(x, z)` accepts: the
    footprint of what the importer takes away there (a boolean grid, rows of the map's sample grid). A prop's fill is no ground (SF-5c)."""
    tx, tz, s = root
    W, H = width * res, height * res
    out = [[False] * W for _ in range(H)]
    fills = prop_fill_vertices(m, root, cave)
    for gi, grp in enumerate(m['groups']):
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        pts = np.array([(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]], dtype=np.float32)
        nrm = cols.get(1)
        fill = fills.get(gi, ())
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if not (is_ground(name, cave) or (cave and nrm and scenery_kinds.kind(name) == 'rock')) or _statue(m, grp, name):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                if f[t] in fill:
                    continue
                if cave and not is_ground(name, cave) and not scenery_kinds.is_floor_face(name, sum(nrm[v][1] for v in f[t:t + 3]) / 3, cave):
                    continue
                a, b, c = pts[f[t]], pts[f[t + 1]], pts[f[t + 2]]
                if where((a[0] + b[0] + c[0]) / 3, (a[2] + b[2] + c[2]) / 3):
                    for j, i, _ in cover(a, b, c, res, W, H):
                        out[j][i] = True
    return out


STAND_TOL = 0.05      # a tile: how far the model's own surface may stand off the height the game walks on and still be the ground there (settle_bare_grid's)
STAND_NORMAL = 0.5    # the y of a unit normal from which a face is stood on (a ramp), not a wall


def stood_on(m, root, width, height, res, grid, offset=0.0, tol=STAND_TOL, cave=False, soil=None):
    """holes-paving: the samples (a boolean grid, rows of the map's sample grid) that a model's own up-facing ground surface (what `heightmap` is made of: ground,
    paving, rock outside a cave; never a roof, a prop's top or a deck) covers at the height the game walks on there: `grid` (the game's height of each sample)
    within `tol` of the surface's height + `offset` (the model's move onto the map). Such a sample is no hole: the model's surface stays and the game lays no
    ground (no grass, no terrace face) over it. A prop's fill is no ground (SF-5c). Not for a cave (its floor is bent or levelled by its own rules).
    route4-ground: `soil(x, z)` (ground_pictures.path_weight of the map) over 0 is where the game lays a path's dirt: a lawn (scenery_kinds.is_grass) there covers
    nothing, so the sample stays the game's (FireRed's cell decides the picture, D-1007); paving and stone cover whatever the cell."""
    tx, tz, s = root
    W, H = width * res, height * res
    out = [[False] * W for _ in range(H)]
    fills = prop_fill_vertices(m, root, cave)
    for gi, grp in enumerate(m['groups']):
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        pts = np.array([(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]], dtype=np.float32)
        fill = fills.get(gi, ())
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if not is_ground(name, cave) or _statue(m, grp, name):
                continue
            lawn = soil is not None and scenery_kinds.is_grass(name.split('|')[0])
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                if f[t] in fill:
                    continue
                a, b, c = pts[f[t]], pts[f[t + 1]], pts[f[t + 2]]
                if signed_normal_y((a, b, c)) < STAND_NORMAL:
                    continue
                for j, i, y in cover(a, b, c, res, W, H):
                    if lawn and soil(((i + 0.5) / res) - 0.5, ((j + 0.5) / res) - 0.5) > 0.0:
                        continue
                    if abs(grid[j][i] - (y + offset)) <= tol:
                        out[j][i] = True
    return out


def soil_weights(m, root, width, height, res, cave=False, channel=0):
    """hole-picture: for each grid sample (rows of the map's sample grid) the soil weight of the model's own ground at the sample's middle, 0 to 9 (the vertex
    colour's `channel`, red, as gf2glb reads it for the soil layer: 0 the lawn's 0.17, 9 whole dirt), or None where the model's up-facing ground surface does not
    cover it. The topmost surface wins where two lie over each other. The same surface `stood_on` and `heightmap` read (ground, paving, outdoor rock; a prop's fill
    and a statue are no ground). The game draws the picture of a hole sample from this, so a hole wears what the model's own ground showed there."""
    tx, tz, s = root
    W, H = width * res, height * res
    top = [[None] * W for _ in range(H)]
    out = [[None] * W for _ in range(H)]
    fills = prop_fill_vertices(m, root, cave)
    for gi, grp in enumerate(m['groups']):
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        if 7 not in cols:
            continue
        pts = np.array([(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]], dtype=np.float32)
        weight = [c[channel] / 255.0 for c in cols[7]]
        fill = fills.get(gi, ())
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if not is_ground(name, cave) or _statue(m, grp, name):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                if f[t] in fill:
                    continue
                ids = f[t:t + 3]
                a, b, c = pts[ids[0]], pts[ids[1]], pts[ids[2]]
                if signed_normal_y((a, b, c)) < STAND_NORMAL:
                    continue
                # cover() gives the height; the weight is the same barycentric blend, so it is read through three covers of the corners' own values
                wa, wb, wc = (weight[v] for v in ids)
                for (j, i, y), (_, _, k) in zip(cover(a, b, c, res, W, H), cover((a[0], wa, a[2]), (b[0], wb, b[2]), (c[0], wc, c[2]), res, W, H)):
                    if top[j][i] is None or y > top[j][i]:
                        top[j][i] = y
                        out[j][i] = max(0, min(9, int(round(k * 9))))
    return out


def stair_cells(m, root, width, height, res=4):
    """The cells (x, z) a model draws stairs of its own on (a material named stair): a set."""
    tx, tz, s = root
    W, H = width * res, height * res
    out = set()
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        pts = np.array([(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]], dtype=np.float32)
        for poly in mesh['polys']:
            if 'stair' not in (m['materials'][poly['material']]['name'] or '').split('|')[0].lower():
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                for j, i, _ in cover(pts[f[t]], pts[f[t + 1]], pts[f[t + 2]], res, W, H):
                    out.add((i // res, j // res))
    return out


def rim_blockers(m, root, width, height, res, cave=False):
    """pits: the samples (i, j) a hole rim must not be drawn over: where the model has paving, or a bridge's deck, at the sample (the faces `stood_on` does not take as the ground
    one walks on, and the paving ground_cut.lay_holes lays itself). A set of (i, j)."""
    tx, tz, s = root
    W, H = width * res, height * res
    out = set()
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        pts = np.array([(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]], dtype=np.float32)
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if not (scenery_kinds.kind(name, cave) == 'paving' or scenery_kinds.is_bridge_deck(name)):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                for j, i, _ in cover(pts[f[t]], pts[f[t + 1]], pts[f[t + 2]], res, W, H):
                    out.add((i, j))
    return out


def stand_off(m, root, width, height, res, grid, offset=0.0, cave=False):
    """ground-holes-uncut: per sample (a grid of rows) `(off, over)` or None. `off`: how far the walked height `grid` stands from the nearest up-facing
    ground face of the model (the faces `stood_on` reads: ground, paving, rock outside a cave; a prop's fill, a statue, a wall and a roof are none) at
    the face's height + `offset`; `over`: how far the highest such face stands over the walked height (negative when all lie under it). None where no
    face covers the sample."""
    tx, tz, s = root
    W, H = width * res, height * res
    nearest = [[None] * W for _ in range(H)]
    highest = [[None] * W for _ in range(H)]
    fills = prop_fill_vertices(m, root, cave)
    for gi, grp in enumerate(m['groups']):
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        pts = np.array([(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]], dtype=np.float32)
        fill = fills.get(gi, ())
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if not is_ground(name, cave) or _statue(m, grp, name):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                if f[t] in fill:
                    continue
                a, b, c = pts[f[t]], pts[f[t + 1]], pts[f[t + 2]]
                if signed_normal_y((a, b, c)) < STAND_NORMAL:
                    continue
                for j, i, y in cover(a, b, c, res, W, H):
                    d = abs(grid[j][i] - (y + offset))
                    if nearest[j][i] is None or d < nearest[j][i]:
                        nearest[j][i] = d
                    o = (y + offset) - grid[j][i]
                    if highest[j][i] is None or o > highest[j][i]:
                        highest[j][i] = o
    return [[None if nearest[j][i] is None else (nearest[j][i], highest[j][i]) for i in range(W)] for j in range(H)]


def wall_keys_that_go(m, root, cave, covered):
    """Rule D 2 (vp-ground-cut): the keys (`area_rules.tri_key` of a triangle's middle x, z and top, model units: what `drop` is told) of the ground
    model's walls that go because the top they hold up is cut away whole (`covered(tri)`: three (x, y, z) points, tile units). The triangles judged are
    the ones `ground_footprint` reads (a prop's fill is no ground)."""
    import area_rules
    import ground_cut
    tx, tz, s = root
    fills = prop_fill_vertices(m, root, cave)
    tris, keys = [], []
    for gi, grp in enumerate(m['groups']):
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        raw = cols[0]
        fill = fills.get(gi, ())
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if not is_ground(name, cave) or _statue(m, grp, name):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                if f[t] in fill:
                    continue
                ids = f[t:t + 3]
                tris.append([(raw[v][0] * s + tx, raw[v][1] * s, raw[v][2] * s + tz) for v in ids])
                keys.append(area_rules.tri_key(sum(raw[v][0] for v in ids) / 3, sum(raw[v][2] for v in ids) / 3, max(raw[v][1] for v in ids)))
    return {keys[i] for i in ground_cut.walls_that_go(tris, covered)}


def seam_orphans(own, others, seam):
    """seam-gap-closed (Route 18's teeth): the keys of the ground triangles of one model (`own`: [(key, ((x, z) x 3 in tiles))]) whose middle lies past
    the model's `seam` (area_rules.beyond: left to the model on the other side) where NO triangle of the other models' ground (`others`: [((x, z) x 3)])
    covers that middle. Left to a neighbour that draws nothing there, the triangle is in no file: its part on this side of the seam is a gap the sea shows
    through. Such a triangle stays with the model that has it (the cut at the marked samples still takes what the game redraws)."""
    import area_rules
    buckets = {}
    for tri in others:
        for cx in range(int(min(p[0] for p in tri) // 1), int(max(p[0] for p in tri) // 1) + 1):
            for cz in range(int(min(p[1] for p in tri) // 1), int(max(p[1] for p in tri) // 1) + 1):
                buckets.setdefault((cx, cz), []).append(tri)

    def inside(tri, x, z):
        (ax, az), (bx, bz), (cx, cz) = tri
        d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
        if abs(d) < 1e-12:
            return False
        u = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
        v = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
        return u >= -1e-9 and v >= -1e-9 and u + v <= 1 + 1e-9
    out = set()
    for key, tri in own:
        x, z = sum(p[0] for p in tri) / 3, sum(p[1] for p in tri) / 3
        if not area_rules.beyond(seam, x, z):
            continue
        if not any(inside(o, x, z) for o in buckets.get((int(x // 1), int(z // 1)), ())):
            out.add(key)
    return out


def ground_tris_of(m, root, cave):
    """The ground triangles of a model as ([(key, ((x, z) x 3 in tiles))]) with the keys `drop` is told (`area_rules.tri_key`); the ones `wall_keys_that_go` reads."""
    import area_rules
    tx, tz, s = root
    fills = prop_fill_vertices(m, root, cave)
    out = []
    for gi, grp in enumerate(m['groups']):
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        raw = cols[0]
        fill = fills.get(gi, ())
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if not is_ground(name, cave) or _statue(m, grp, name):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                if f[t] in fill:
                    continue
                ids = f[t:t + 3]
                out.append((area_rules.tri_key(sum(raw[v][0] for v in ids) / 3, sum(raw[v][2] for v in ids) / 3, max(raw[v][1] for v in ids)),
                            tuple((raw[v][0] * s + tx, raw[v][2] * s + tz) for v in ids)))
    return out


def islet_keys_that_go(m, root, cave, in_water):
    """route21-shards: the keys (`area_rules.tri_key`, model units: what `drop` is told) of the ground model's triangles in a piece that stands on water cells only
    (`ground_cut.islet_groups_that_go`). The triangles judged are the ones `wall_keys_that_go` reads."""
    import area_rules
    import ground_cut
    tx, tz, s = root
    fills = prop_fill_vertices(m, root, cave)
    tris, keys, names = [], [], []
    for gi, grp in enumerate(m['groups']):
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        raw = cols[0]
        fill = fills.get(gi, ())
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if not is_ground(name, cave) or _statue(m, grp, name):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                if f[t] in fill:
                    continue
                ids = f[t:t + 3]
                tris.append([(raw[v][0] * s + tx, raw[v][1] * s, raw[v][2] * s + tz) for v in ids])
                keys.append(area_rules.tri_key(sum(raw[v][0] for v in ids) / 3, sum(raw[v][2] for v in ids) / 3, max(raw[v][1] for v in ids)))
                names.append(name)
    return {keys[i] for i in ground_cut.islet_groups_that_go(tris, names, in_water)}


SUNKEN = 0.25   # route23-sign-hole: the drawn ground this far under a sample's walking height, beside a sample the game draws, is a pit (a step's worth)


def sunken_samples(grid, holes, faces, res, land):
    """route23-sign-hole (a square dirt pit at a sign's seat): the samples (i, j) the game must draw too. `faces` is [(material, (a, b, c))] of the map's written
    scenes, corners (x, y, z) in tiles; `land(x, z)` is false for a cell whose ground may lie low (water, a bridge's). A sample is sunken when it is no hole, its cell
    is land, and no face but water's reaches within SUNKEN of its height `grid[j][i]`: seen from a hole beside it, drawn at the walking height, that is a square pit
    down to whatever lies below. Every run of sunken samples that touches a hole sample is returned whole; a low patch no hole touches is the model's own."""
    H, W = len(grid), len(grid[0])
    covered = set()
    for name, (a, b, c) in faces:
        if scenery_kinds.is_water((name or '').split('|')[0]):
            continue
        for j, i, y in cover(a, b, c, res, W, H):
            if y >= grid[j][i] - SUNKEN:
                covered.add((i, j))
    low = {(i, j) for j in range(H) for i in range(W) if not holes[j][i] and (i, j) not in covered and land(i // res, j // res)}
    near = lambda i, j: ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1))
    found = {(i, j) for i, j in low if any(0 <= a < W and 0 <= b < H and holes[b][a] for a, b in near(i, j))}
    queue = list(found)
    while queue:
        for n in near(*queue.pop()):
            if n in low and n not in found:
                found.add(n)
                queue.append(n)
    return found


def heightmap(m, root, width, height, res=4, holes=False, cave=False, along_rows=False, walkable=None, floor=None):
    """Return (res, grid[h*res][w*res]) of ground heights in tiles; with holes=True also the samples the model has
    no ground at (rows of booleans), whose heights are copied from the nearest ground (BL-3103: the game draws ground
    there for a map drawn by its own model). SF-5c: a prop's fill (a planter's soil, prop_fill_vertices) is not ground: the ground under it is.
    `walkable(x, z)` (a cave's FireRed cell the player can stand on): a crack in the cave's floor (crack_samples: a run of hole samples
    thinner than one sample, on cells one walks on) is no hole: each of its samples takes the highest up-facing rock face over it as its
    ground, at that face's own height (Seafoam B2F's cliff edge, BUG-34d07d06: rock faces too steep for MC-2's floor between its floor and the rock top).
    `floor` (a cave's CaveFloor, BUG-3d511dda): over a cell it has a level for, a rock triangle gives height only if it is that floor (up by winding, at most
    CAVE_TOL over the level) and a ground sample only if it is at most that high: a column's stacked plates are no ground."""
    tx, tz, s = root
    W, H = width * res, height * res
    grid = np.full((H, W), -1e9, dtype=np.float32)
    fills = prop_fill_vertices(m, root, cave)
    for gi, grp in enumerate(m['groups']):
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        pts = np.array([(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]], dtype=np.float32)
        nrm = cols.get(1)
        fill = fills.get(gi, ())
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if not (is_ground(name, cave) or (cave and nrm and scenery_kinds.kind(name) == 'rock')) or _statue(m, grp, name):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                if f[t] in fill:
                    continue
                a, b, c = pts[f[t]], pts[f[t + 1]], pts[f[t + 2]]
                level = floor.level_of((a, b, c)) if floor is not None and not is_ground(name, cave) else None
                if level is not None:
                    if not floor.is_floor((a, b, c)):
                        continue    # BUG-3d511dda: over a cell with a floor level only the floor gives height
                elif cave and not is_ground(name, cave) and not scenery_kinds.is_floor_face(name, sum(nrm[v][1] for v in f[t:t + 3]) / 3, cave):
                    continue        # MC-2: a cave's up-facing rock triangle is floor, a steep one is wall
                ground = floor is not None and is_ground(name, cave)
                for j, i, y in cover(a, b, c, res, W, H):
                    if ground and floor.level.get((i // res, j // res), 1e9) + CAVE_TOL < y:
                        continue    # a ground sample over the floor of its cell
                    if y > grid[j, i]:
                        grid[j, i] = y
    if cave and walkable is not None:
        crack = crack_samples((grid < -1e8).tolist(), res, walkable)
        up = {}
        for grp in m['groups'] if crack else ():
            mesh = m['meshes'][grp['mesh']]
            n, cols = decode_vertices(mesh)
            pts = np.array([(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]], dtype=np.float32)
            for poly in mesh['polys']:
                name = m['materials'][poly['material']]['name'] or ''
                if scenery_kinds.kind(name, cave) != 'rock' or _statue(m, grp, name):
                    continue
                f = poly['faces']
                for t in range(0, len(f) - 2, 3):
                    a, b, c = pts[f[t]], pts[f[t + 1]], pts[f[t + 2]]
                    if signed_normal_y((a, b, c)) <= 0:
                        continue
                    for j, i, y in cover(a, b, c, res, W, H):
                        if (i, j) in crack and y > up.get((i, j), -1e9):
                            up[(i, j)] = y
        for (i, j), y in up.items():
            grid[j, i] = y
    # Holes (no Let's Go ground, e.g. beyond the model edge): copy the nearest sample in the column,
    # then the row, so the map edge continues level instead of dropping to zero.
    hole = grid < -1e8
    missing = hole.copy()
    if along_rows:
        # 0.17.2 (a map that keeps the model's own long downhill): a strip the model has no ground at continues level ACROSS the slope,
        # from the nearest ground in its own row, so it follows the downhill with the road beside it instead of stepping with the
        # nearest ground up or down its column. Rows with no ground at all take the column rule below.
        for j in range(H):
            valid = np.where(~hole[j])[0]
            if len(valid):
                for i in np.where(hole[j])[0]:
                    grid[j, i] = grid[j, valid[np.argmin(np.abs(valid - i))]]
        hole = grid < -1e8
    for i in range(W):
        col = grid[:, i]
        valid = np.where(~hole[:, i])[0]
        if len(valid):
            for j in np.where(hole[:, i])[0]:
                col[j] = col[valid[np.argmin(np.abs(valid - j))]]
    hole = grid < -1e8
    for j in range(H):
        valid = np.where(~hole[j])[0]
        for i in np.where(hole[j])[0]:
            grid[j, i] = grid[j, valid[np.argmin(np.abs(valid - i))]] if len(valid) else 0.0
    out = [[round(float(v), 3) for v in row] for row in grid]
    if holes:
        return res, out, [[bool(v) for v in row] for row in missing]
    return res, out

def crack_samples(holes, res, walkable):
    """BUG-34d07d06: the samples of the cracks in a cave's floor: each connected run of hole samples (`holes`: [row][column] of booleans,
    area_rules.hole_sample_runs) that holds no square of 2 by 2 samples is thinner than one sample: a crack between faces, never an opening (a
    ladder's opening, the sea's, the map's edge are a tile and more across). Its samples on a cell one walks on (`walkable(x, z)`, by cell) as (i, j)."""
    import area_rules
    out = set()
    for run in area_rules.hole_sample_runs(holes, res):
        if not any((i + 1, j) in run and (i, j + 1) in run and (i + 1, j + 1) in run for i, j in run):
            out |= {(i, j) for i, j in run if walkable(i // res, j // res)}
    return out


def signed_normal_y(tri):
    """The y of a triangle's unit normal by its winding (points as (x, y, z)): positive when it faces up, negative when it faces down."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
    ux, uy, uz, vx, vy, vz = bx - ax, by - ay, bz - az, cx - ax, cy - ay, cz - az
    nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
    length = (nx * nx + ny * ny + nz * nz) ** 0.5
    return ny / length if length else 0.0


def tri_normal_y(tri):
    """The y of a triangle's unit normal (points as (x, y, z)), from its corners: 1 flat, 0 upright."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
    ux, uy, uz, vx, vy, vz = bx - ax, by - ay, bz - az, cx - ax, cy - ay, cz - az
    nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
    length = (nx * nx + ny * ny + nz * nz) ** 0.5
    return abs(ny) / length if length else 0.0


def floor_face_keys(m, root=None, floor=None, normal=None):
    """MC-2: the up-facing rock triangles of a model, as a cave's floor: {(centroid x, centroid z, top y)} in model units
    (rounded), the key gf2glb.convert's `drop` is called with. A cave drops no such triangle (the floor is there).
    BUG-3d511dda: with a `floor` (CaveFloor, built for `root`) a triangle is a floor key only if the floor says so: up by its winding (an underside
    never is) and not a plate standing over its cell's floor level."""
    out = set()
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        nrm = cols.get(1)
        if not nrm:
            continue
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if scenery_kinds.kind(name) != 'rock':
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                a, b, c = f[t], f[t + 1], f[t + 2]
                # The triangle's own geometry decides (as scenery_proof and MC-2's "its walls are the steep ones" read it): a cliff's rounded vertex
                # normals lean up, so by their average a steep wall over a cell one walks on was a floor key and SF-10 never dropped it.
                pa, pb, pc = (cols[0][v] for v in (a, b, c))
                if floor is not None:
                    tx, tz, s = root
                    tri = [(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in (pa, pb, pc)]
                    if floor.level_of(tri) is not None:       # over a cell with a floor level the floor decides; anywhere else the rule below, as 1.2.0
                        if floor.is_floor(tri):
                            out.add((round((pa[0] + pb[0] + pc[0]) / 3, 3), round((pa[2] + pb[2] + pc[2]) / 3, 3), round(max(pa[1], pb[1], pc[1]), 3)))
                        continue
                ex = ((pb[1] - pa[1]) * (pc[2] - pa[2]) - (pb[2] - pa[2]) * (pc[1] - pa[1]), (pb[2] - pa[2]) * (pc[0] - pa[0]) - (pb[0] - pa[0]) * (pc[2] - pa[2]), (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pb[1] - pa[1]) * (pc[0] - pa[0]))
                length = (ex[0] ** 2 + ex[1] ** 2 + ex[2] ** 2) ** 0.5
                if length and abs(ex[1]) / length > (scenery_kinds.FLOOR_NORMAL if normal is None else normal):
                    out.add((round((cols[0][a][0] + cols[0][b][0] + cols[0][c][0]) / 3, 3), round((cols[0][a][2] + cols[0][b][2] + cols[0][c][2]) / 3, 3),
                             round(max(cols[0][a][1], cols[0][b][1], cols[0][c][1]), 3)))
    return out


CAVE_GAP = 0.3     # BUG-3d511dda: two heights over a cell more than this apart are two layers (the walk proof's TERRACE_STEP)
CAVE_TOL = 0.3     # a rock triangle stands at most this much over its cell's floor level to be floor


class CaveFloor:
    """One floor for a cave, read once from the raw model: the floor level of each cell one walks on (`level`, tiles), and which rock triangle is floor
    over it. Feeds terrain.heightmap and SF-10's floor keys (floor_face_keys), so a column's stacked plates are neither walking height nor floor."""

    def __init__(self, level):
        self.level = level

    def level_of(self, tri):
        """The floor level of the cell holding the middle of `tri` (points in tile units), or None where the cell has none."""
        x = sum(p[0] for p in tri) / 3
        z = sum(p[2] for p in tri) / 3
        return self.level.get((int(math.floor(x + 0.5)), int(math.floor(z + 0.5))))

    def is_floor(self, tri):
        """A rock triangle is floor if it is up by its winding (an underside is not) and, where its cell has a level, at most CAVE_TOL over it."""
        if signed_normal_y(tri) <= scenery_kinds.FLOOR_NORMAL:
            return False
        level = self.level_of(tri)
        return level is None or sum(p[1] for p in tri) / 3 <= level + CAVE_TOL


def cave_floor(m, root, width, height, walkable, joined, res=4):
    """BUG-3d511dda: the CaveFloor of a cave model `m` at `root` on a map `width` by `height` cells. `walkable(x, z)`: a cell one stands on;
    `joined(a, b)`: two side-by-side cells FireRed lets one step between (both walkable, no ledge, not a no_step pair).
    Per walkable cell the heights of what covers its four middle samples (up-facing rock by winding, ground of the ground kind) split into layers where two
    are more than CAVE_GAP apart (a layer is its median). A one-layer cell is its level. The others are settled one at a time, the cell with the most settled
    joined neighbours first (the clearest pick among equals: the gap between its nearest layer and the next to the neighbours' median), each taking the layer
    nearest that median (the higher at a tie); a cell with no settled neighbour (an island of layers) takes its top, as 1.2.0 did."""
    tx, tz, s = root
    W, H = width * res, height * res
    over = {}
    ground = {}
    fills = prop_fill_vertices(m, root, True)
    for gi, grp in enumerate(m['groups']):
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        pts = np.array([(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]], dtype=np.float32)
        fill = fills.get(gi, ())
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            is_g = is_ground(name, True)
            if not (is_g or scenery_kinds.kind(name, True) == 'rock') or _statue(m, grp, name):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                if f[t] in fill:
                    continue
                a, b, c = pts[f[t]], pts[f[t + 1]], pts[f[t + 2]]
                if not is_g and signed_normal_y((a, b, c)) <= scenery_kinds.FLOOR_NORMAL:
                    continue
                for j, i, y in cover(a, b, c, res, W, H):
                    if i % res in (res // 2 - 1, res // 2) and j % res in (res // 2 - 1, res // 2) and walkable(i // res, j // res):
                        if is_g:
                            ground[(j, i)] = max(ground.get((j, i), -1e9), float(y))
                        else:
                            over.setdefault((i // res, j // res), []).append(float(y))
    for (j, i), y in ground.items():
        over.setdefault((i // res, j // res), []).append(y)
    layers = {}
    for cell, ys in over.items():
        out = []
        for y in sorted(ys):
            if out and y - out[-1][-1] <= CAVE_GAP:
                out[-1].append(y)
            else:
                out.append([y])
        layers[cell] = [statistics.median(o) for o in out]
    level = {c: l[0] for c, l in layers.items() if len(l) == 1}
    todo = {c for c, l in layers.items() if len(l) > 1}
    near = {c: [n for n in ((c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1)) if n in layers and joined(c, n)] for c in layers}

    def pick(c):
        known = [level[n] for n in near[c] if n in level]
        if not known:
            return 0, 0.0, None
        ref = statistics.median(known)
        d = sorted(abs(y - ref) for y in layers[c])
        return len(known), d[1] - d[0], ref

    heap, version = [], {}
    def push(c):
        k = pick(c)
        version[c] = k
        heapq.heappush(heap, (-k[0], -k[1], c[1], c[0], c))
    for c in todo:
        push(c)
    while heap:
        nk, nm, _, _, c = heapq.heappop(heap)
        if c not in todo or version[c][:2] != (-nk, -nm):
            continue
        ref = pick(c)[2]
        level[c] = max(layers[c]) if ref is None else min(layers[c], key=lambda y: (abs(y - ref), -y))
        todo.discard(c)
        for n in near[c]:
            if n in todo:
                push(n)
    return CaveFloor({c: round(float(y), 3) for c, y in level.items()})


def wall_cells(m, root, cells):
    """stills10-diglett-entrances-sealed: of `cells` (tile (x, z)), the ones a wall of the model `m` (at `root`) stands over: a rock triangle
    that is no floor (MC-2: not up-facing) whose top-down shape holds the cell's middle. A cave's way out must be open: such a cell is cut."""
    tx, tz, s = root
    want = set(cells)
    out = set()
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            if scenery_kinds.kind(name) != 'rock':
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                tri = [(cols[0][v][0] * s + tx, cols[0][v][1] * s, cols[0][v][2] * s + tz) for v in f[t:t + 3]]
                if tri_normal_y(tri) > scenery_kinds.FLOOR_NORMAL:
                    continue
                for c in want - out:
                    if _holds(tri, c[0], c[1]):
                        out.add(c)
    return out


def cliff_triangles(m, root, prefix):
    """ledge-face-seen: the triangles ((x, y, z) points, in tiles) of the model `m` (at `root`) whose material is named `prefix`... (Let's Go's cliff pieces), as the
    scene written from it will hold them: the ledge cells a piece covers are known before the ground is shaped (`ledge_rule.spanning_ledge_cells`)."""
    tx, tz, s = root
    out = []
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        for poly in mesh['polys']:
            if not (m['materials'][poly['material']]['name'] or '').startswith(prefix):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                out.append([(cols[0][v][0] * s + tx, cols[0][v][1] * s, cols[0][v][2] * s + tz) for v in f[t:t + 3]])
    return out


def _holds(tri, x, z):
    """Whether the top-down shape of a triangle ((x, y, z) points) holds the point (x, z)."""
    (ax, _, az), (bx, _, bz), (cx, _, cz) = tri
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-12:
        return False
    l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
    l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
    return l1 >= 0 and l2 >= 0 and 1 - l1 - l2 >= 0


WATER = ('sea', 'wave', 'water')

def water_mask(models, root, width, height, res=4, keep=None, bodies_only=False):
    """Samples under a water surface of the area's models (materials named sea, wave or water): a hole in the ground
    there is the water's bed, not a missing ground. `keep(a, b, c)`: only the triangles it accepts (corners (x, z) in tiles).
    `bodies_only` (SF-9h): only a water BODY, a material that is water by its name and of the water kind by its Let's Go shader: never a wave's
    foam, nor a rock named for the sea (searock02_com), which is no water under which the area's sea may be left out."""
    tx, tz, s = root
    W, H = width * res, height * res
    mask = [[False] * W for _ in range(H)]
    for m in models:
        for grp in m['groups']:
            mesh = m['meshes'][grp['mesh']]
            n, cols = decode_vertices(mesh)
            pts = [(p[0] * s + tx, p[2] * s + tz) for p in cols[0]]
            for poly in mesh['polys']:
                name = (m['materials'][poly['material']]['name'] or '').lower()
                if not scenery_kinds.is_water(name):
                    continue
                if bodies_only and not (m['materials'][poly['material']].get('shader') or '').startswith('FieldWaterShader0') or (
                        bodies_only and m['materials'][poly['material']].get('shader') == 'FieldWaterShader02'):
                    continue
                f = poly['faces']
                for t in range(0, len(f) - 2, 3):
                    a, b, c = pts[f[t]], pts[f[t + 1]], pts[f[t + 2]]
                    if keep is not None and not keep(a, b, c):
                        continue
                    xs = [(v[0] + 0.5) * res - 0.5 for v in (a, b, c)]
                    zs = [(v[1] + 0.5) * res - 0.5 for v in (a, b, c)]
                    d = (zs[1] - zs[2]) * (xs[0] - xs[2]) + (xs[2] - xs[1]) * (zs[0] - zs[2])
                    if abs(d) < 1e-9:
                        continue
                    for j in range(max(0, math.floor(min(zs))), min(H - 1, math.ceil(max(zs))) + 1):
                        for i in range(max(0, math.floor(min(xs))), min(W - 1, math.ceil(max(xs))) + 1):
                            l1 = ((zs[1] - zs[2]) * (i - xs[2]) + (xs[2] - xs[1]) * (j - zs[2])) / d
                            l2 = ((zs[2] - zs[0]) * (i - xs[2]) + (xs[0] - xs[2]) * (j - zs[2])) / d
                            if l1 >= -1e-4 and l2 >= -1e-4 and 1 - l1 - l2 >= -1e-4:
                                mask[j][i] = True
    return mask

def tree_filter(m, root, tiles, cull_walkable=True, ground=None):
    """Return drop(material_name, (x, z) model centroid) culling Let's Go trees on FireRed walkable tiles (with
    cull_walkable), and (WR-4, any map) the trees whose canopy covers more than half of a cell one can walk on, the
    worst first, until none does; `ground(x, z)` in tiles is the ground under them."""
    tx, tz, s = root
    trunks = []
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        for poly in mesh['polys']:
            if 'miki' not in (m['materials'][poly['material']]['name'] or ''):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                cx = sum(cols[0][v][0] for v in f[t:t + 3]) / 3
                cz = sum(cols[0][v][2] for v in f[t:t + 3]) / 3
                for k in trunks:
                    if math.hypot(k[0] - cx, k[1] - cz) < 60:
                        break
                else:
                    trunks.append((cx, cz))
    def blocking(x, z):
        i, j = int(round(x * s + tx)), int(round(z * s + tz))
        if j < 0 or j >= len(tiles) or i < 0 or i >= len(tiles[0]):
            return True   # outside the FireRed map: keep the Let's Go backdrop
        return tiles[j][i] == 'X'
    keep = [blocking(x, z) if cull_walkable else True for x, z in trunks]
    if ground is not None and trunks:
        import world_fit
        tx, tz, s = root
        nearest = lambda cx, cz: min(range(len(trunks)), key=lambda i: math.hypot(trunks[i][0] - cx, trunks[i][1] - cz))
        samples = [set() for _ in trunks]
        for grp in m['groups']:
            mesh = m['meshes'][grp['mesh']]
            n, cols = decode_vertices(mesh)
            for poly in mesh['polys']:
                if not any(k in (m['materials'][poly['material']]['name'] or '') for k in ('tree', 'miki')):
                    continue
                f = poly['faces']
                for t in range(0, len(f) - 2, 3):
                    vs = [cols[0][v] for v in f[t:t + 3]]
                    cx, cz = sum(v[0] for v in vs) / 3, sum(v[2] for v in vs) / 3
                    k = nearest(cx, cz)
                    if math.hypot(trunks[k][0] - cx, trunks[k][1] - cz) > 200:
                        continue
                    tri = [(v[0] * s + tx, v[1] * s, v[2] * s + tz) for v in vs]
                    g = ground(cx * s + tx, cz * s + tz)
                    lo, hi = min(v[1] for v in tri) - g, max(v[1] for v in tri) - g
                    if hi > world_fit.HIGH and lo < world_fit.OVERHEAD:
                        samples[k] |= world_fit.tri_samples(tri)
        W, H = len(tiles[0]), len(tiles)
        walkable = lambda x, z: 0 <= x < W and 0 <= z < H and tiles[z][x] not in 'XW'
        dropped = []
        while True:
            share = {}
            for k, ss in enumerate(samples):
                if keep[k]:
                    for sx, sz in ss:
                        share.setdefault((sx // world_fit.SUB, sz // world_fit.SUB), set()).add((sx, sz, k))
            worst = None
            for (x, z), hits in share.items():
                # Half or more (WR-4 allows up to half; the trees alone are kept under it, so with the ground's
                # own low parts a cell does not tip over).
                if walkable(x, z) and len({(a, b) for a, b, _ in hits}) >= world_fit.SUB * world_fit.SUB / 2:
                    by = {}
                    for _, _, k in hits:
                        by[k] = by.get(k, 0) + 1
                    k = max(by, key=by.get)
                    if worst is None or by[k] > worst[1]:
                        worst = (k, by[k])
            if worst is None:
                break
            keep[worst[0]] = False
            dropped.append(worst[0])
        if dropped:
            print('trees whose canopy covers a cell one can walk on, not drawn (WR-4):',
                  [(round(trunks[k][0] * s + tx, 1), round(trunks[k][1] * s + tz, 1)) for k in dropped])
    def drop(name, c):
        if not any(k in name for k in ('tree', 'miki', 'shadow')):
            return False
        best = min(range(len(trunks)), key=lambda i: math.hypot(trunks[i][0] - c[0], trunks[i][1] - c[1]), default=None)
        if best is None or math.hypot(trunks[best][0] - c[0], trunks[best][1] - c[1]) > 200:
            return False
        return not keep[best]
    return drop, trunks, keep


def firered_ground(tiles, base, res=4, south=None):
    """FireRed's own ground for a route (BL-3047 option B, D-184, LS-3b): every ledge row is one step of half a
    tile, higher to the north (the side you jump from). Within a ledge row a ledge cell keeps the upper height
    up to its south edge (its terrace face), and every other cell slopes the half tile from its north edge to
    its south edge, so where the ledge does not span the route you walk round it on a ramp.
    Returns (res, grid[h*res][w*res]) in tiles, from `base` at the south edge."""
    h, w = len(tiles), len(tiles[0])
    rows = sorted({z for z, row in enumerate(tiles) if 'L' in row} if south is None else set(south))   # R24 (F4): `south` names the rows of south ledges
    grid = np.zeros((h * res, w * res), dtype=np.float32)
    for j in range(h * res):
        z = (j + 0.5) / res - 0.5
        cz = min(max(int(round(z)), 0), h - 1)
        south = sum(1 for r in rows if r - 0.5 > z)
        for i in range(w * res):
            x = (i + 0.5) / res - 0.5
            cx = min(max(int(round(x)), 0), w - 1)
            level = south
            if cz in rows and r_band(cz, z):
                level += 1.0 if tiles[cz][cx] == 'L' else (cz + 0.5 - z)
            grid[j, i] = base + 0.5 * level
    return res, [[round(float(v), 3) for v in row] for row in grid]


def r_band(r, z):
    return r - 0.5 <= z < r + 0.5


def sample_lerp(res, grid, x, z):
    """R3: the bilinear height of `sample`, written a + (b - a) t: where the samples round the point are equal it is that value exactly (sample's
    a (1 - t) + b t can be a rounding off it). For a comparison with a height set on the grid (area_rules.sunk_parts), never for the ground itself."""
    H, W = len(grid), len(grid[0])
    gx = min(max((x + 0.5) * res - 0.5, 0), W - 1)
    gz = min(max((z + 0.5) * res - 0.5, 0), H - 1)
    x0, z0 = int(gx), int(gz)
    x1, z1 = min(x0 + 1, W - 1), min(z0 + 1, H - 1)
    fx, fz = gx - x0, gz - z0
    top = grid[z0][x0] + (grid[z0][x1] - grid[z0][x0]) * fx
    bottom = grid[z1][x0] + (grid[z1][x1] - grid[z1][x0]) * fx
    return top + (bottom - top) * fz


from ledge_rule import sample  # noqa: E402,F401  (the one bilinear sample of a height grid; the ledge rule reads the ground by it)


class GridGround:
    """`sample(res, grid, x, z)` as a callable of (x, z): the ground of a map that is still being made (the grid may be written between two calls, so
    this holds nothing of it). `frozen()` is the same ground for a stretch in which the grid is only read (one building's placement), holding the grid as
    an array so that `many` can ask for a whole array of places at once."""

    def __init__(self, res, grid):
        self.res, self.grid = res, grid

    def __call__(self, x, z):
        return sample(self.res, self.grid, x, z)

    def frozen(self):
        return FrozenGridGround(self.res, self.grid)


class FrozenGridGround(GridGround):
    def __init__(self, res, grid):
        super().__init__(res, grid)
        self.array = np.array(grid, dtype=float)

    def frozen(self):
        return self

    def many(self, xs, zs):
        """`sample` at every (xs[i], zs[i]) (float arrays): the same operations in the same order on each place, so every height is the very
        float `sample` gives for it."""
        H, W = self.array.shape
        gx = np.minimum(np.maximum((xs + 0.5) * self.res - 0.5, 0.0), W - 1)
        gz = np.minimum(np.maximum((zs + 0.5) * self.res - 0.5, 0.0), H - 1)
        x0, z0 = gx.astype(np.int64), gz.astype(np.int64)
        x1, z1 = np.minimum(x0 + 1, W - 1), np.minimum(z0 + 1, H - 1)
        fx, fz = gx - x0, gz - z0
        a = self.array
        top = a[z0, x0] * (1 - fx) + a[z0, x1] * fx
        bottom = a[z1, x0] * (1 - fx) + a[z1, x1] * fx
        return top * (1 - fz) + bottom * fz


def up_ground(files):
    """The ground triangles of scene files that face up (world places, tiles): a ground material's (scenery_kinds.is_ground), no tree's, hedge's
    or boulder's, whose normal's y is above scenery_kinds.FLOOR_NORMAL: a cliff's face is drawn ground but no place to stand. DrawnGround's."""
    import os
    import world_fit
    out = []
    for f in files:
        if not os.path.exists(f):
            continue
        for _, mat, tri in world_fit.glb_triangles(f, materials=True):
            own = (mat or '').split('|')[0]
            if scenery_kinds.is_ground(own) and scenery_kinds.standing_piece(own) is None and tri_normal_y(tri) > scenery_kinds.FLOOR_NORMAL:
                out.append(tri)
    return out


class DrawnGround:
    """BUG-b38add71: the ground the game draws at a place of a map that keeps its own Let's Go ground, outdoors, which a fill stands on
    (standing_glb.seat_fill; the float census reads the same). Drawn there are the map's scene files' ground that faces up (`up_ground`) and
    the height grid where the game draws its own (presentation.rs spawn_hole_ground: each hole sample and the samples round it, never on a
    FireRed water cell, `water(x, z)`). `at(x, z)` is the height of those nearest the grid's there (the ground the grid stands for: the grid
    is the highest ground at each sample, terrain.heightmap, then levelled), or the grid's own where nothing is drawn. On 0.20.5's files the
    import stood 3,915 fills on the grid alone, 0.01 tile and more off the ground drawn under them: 1,393 by 0.1 and more, up to 2.5 at
    Pewter City's west edge, where the levelling raised the grid over the model's lawn at a cliff's foot."""

    def __init__(self, triangles, res, grid, holes=(), water=lambda x, z: False):
        self.res, self.grid, self.water = res, grid, water
        self.cells = {}
        for tri in triangles:
            for cx in range(int(math.floor(min(v[0] for v in tri))), int(math.floor(max(v[0] for v in tri))) + 1):
                for cz in range(int(math.floor(min(v[2] for v in tri))), int(math.floor(max(v[2] for v in tri))) + 1):
                    self.cells.setdefault((cx, cz), []).append(tri)
        self.holes = set()
        for j, row in enumerate(holes or ()):
            for i, v in enumerate(row):
                if v is True or v == '1':
                    self.holes |= {(i + a, j + b) for a in (-1, 0, 1) for b in (-1, 0, 1)}

    def at(self, x, z):
        g = sample(self.res, self.grid, x, z)
        heights = []
        for (ax, ay, az), (bx, by, bz), (cx, cy, cz) in self.cells.get((int(math.floor(x)), int(math.floor(z))), []):
            d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
            if d == 0:
                continue
            l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
            l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
            if min(l1, l2, 1 - l1 - l2) >= 0:
                heights.append(l1 * ay + l2 * by + (1 - l1 - l2) * cy)
        i, j = round((x + 0.5) * self.res - 0.5), round((z + 0.5) * self.res - 0.5)
        if (i, j) in self.holes and not self.water(round((i + 0.5) / self.res - 0.5), round((j + 0.5) / self.res - 0.5)):
            heights.append(g)
        return min(heights, key=lambda v: abs(v - g)) if heights else g


def settle_bare_grid(grid, holes, bare, tol=0.05, skip=()):
    """BUG-65bc14c9 (lavender-slab): the grid at a sample the map's files no longer draw (`bare`: bare_samples, now marked in `holes`) holds the height of the
    piece a rule took away (Lavender's raised strips: 0.1 to 0.4 over the road), and the game draws its own ground there AT that height: a lawn
    block standing on the road. Each such sample takes the height of the nearest sample of its column that is no hole (then of its row), as the
    heightmap's own hole rule does. `skip`: samples never read as that ground (the samples under the removed strips: their grid is the strip's height too).
    Returns [(j, i, old, new)] for the samples that moved by more than `tol` (the grid is changed in place)."""
    H, W = len(grid), len(grid[0])
    out = []
    for j, i in bare:
        col = [k for k in range(H) if not holes[k][i] and (k, i) not in skip]
        if col:
            new = grid[min(col, key=lambda k: abs(k - j))][i]
        else:
            row = [k for k in range(W) if not holes[j][k] and (j, k) not in skip]
            if not row:
                continue
            new = grid[j][min(row, key=lambda k: abs(k - i))]
        if abs(new - grid[j][i]) > tol:
            out.append((j, i, grid[j][i], new))
        grid[j][i] = new
    return out


def samples_under(boxes, res, width, height):
    """The samples (row, column) of a grid (`res` per tile, `width` x `height` tiles) whose middle lies in one of `boxes` ((x0, x1, z0, z1) in tiles; sample i
    of a row stands at x = (i + 0.5) / res - 0.5), the box widened by half a sample: where a removed piece stood."""
    out = set()
    pad = 0.5 / res
    for x0, x1, z0, z1 in boxes:
        for j in range(max(0, int((z0 + 0.5 - pad) * res) - 1), min(height * res, int((z1 + 0.5 + pad) * res) + 2)):
            for i in range(max(0, int((x0 + 0.5 - pad) * res) - 1), min(width * res, int((x1 + 0.5 + pad) * res) + 2)):
                if x0 - pad <= (i + 0.5) / res - 0.5 <= x1 + pad and z0 - pad <= (j + 0.5) / res - 0.5 <= z1 + pad:
                    out.add((j, i))
    return out
