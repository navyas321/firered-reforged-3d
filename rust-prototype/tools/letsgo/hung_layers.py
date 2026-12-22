"""BUG-d6780992 (Celadon): a second layer of Let's Go's ground that hangs between knee and head height over a walked cell, with the ground one walks on under it,
is taken off: a flat lawn half a tile up over the paths. Read from a map's written scene files; the ground is cut at the cells' edges (wet_rules.cut_ground), so what
of it stands over other cells stays. A layer with no ground under it is left: taking it would leave a hole."""
import collections
import json
import math
import os

import area_rules
import terrain
import wet_rules
import world_fit

HANG = 0.2       # tiles over the walked height: a layer higher than this hangs
CARD_HANG = 0.1  # tiles: a rock's mask card laid on the ground (`rockmask`) already hangs from this height (Route 18's seam: 0.17 over the soil, pale wedges with shadows)
UNDER = 0.08     # tiles: the ground under it stands this near the walked height
UP = 0.85        # a face that looks up (its normal's y): a floor, never a wall
IN_CELL = (-0.375, -0.125, 0.125, 0.375)      # walked-sheet: the places of a cell a layer is looked for at (an eighth of a tile in from its sides and more)
ROUNDED = 0.5      # walked-sheet: in a cell the layer goes from, its rounded rim goes too (a face up by this much): left, it hung as a ring round nothing


def _height_at(tri, x, z):
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-9:
        return None
    u = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
    v = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
    return u * ay + v * by + (1 - u - v) * cy if u >= -1e-6 and v >= -1e-6 and u + v <= 1 + 1e-6 else None


def hung_cells(files, fm, grid, res, holes=None):
    """{cell: the height above which its ground goes} for every walked cell of `fm` under a hanging layer of the ground of `files`."""
    faces, cards = [], set()
    for path in files:
        for _, mat, tri in world_fit.glb_triangles(path, materials=True):
            name = (mat or '').split('|')[0]
            if wet_rules.GROUND(name) and terrain.tri_normal_y(tri) > UP:
                faces.append(tri)
                if 'rockmask' in name:
                    cards.add(id(tri))
    at = collections.defaultdict(list)
    for tri in faces:
        for x in range(math.floor(min(v[0] for v in tri) + .5), math.floor(max(v[0] for v in tri) + .5) + 1):
            for z in range(math.floor(min(v[2] for v in tri) + .5), math.floor(max(v[2] for v in tri) + .5) + 1):
                at[(x, z)].append(tri)
    out = {}

    def drawn_by_game(x, z):      # the height file's holes: the game lays its own ground there, so taking the layer off leaves none
        j, i = int((z + 0.5) * res), int((x + 0.5) * res)
        return bool(holes and 0 <= j < len(holes) and 0 <= i < len(holes[j]) and holes[j][i])

    for tri in faces:
        # the triangle's middle, and each cell middle it covers: a large face hangs over more cells than its middle's
        middle = tuple(sum(v[k] for v in tri) / 3 for k in (0, 2))
        points = [middle] + [(x, z) for x in range(math.ceil(min(v[0] for v in tri)), math.floor(max(v[0] for v in tri)) + 1)
                             for z in range(math.ceil(min(v[2] for v in tri)), math.floor(max(v[2] for v in tri)) + 1)]
        # walked-sheet (1.3.2): and each quarter of each walked cell it reaches: a lip over half a cell covered neither its middle nor the face's (Route 3, 4 and 9)
        (lx, hx), (lz, hz) = ((min(v[k] for v in tri), max(v[k] for v in tri)) for k in (0, 2))
        points += [(cx + dx, cz + dz) for cx in range(math.floor(lx + .5), math.floor(hx + .5) + 1) for cz in range(math.floor(lz + .5), math.floor(hz + .5) + 1)
                   for dx in IN_CELL for dz in IN_CELL if lx <= cx + dx <= hx and lz <= cz + dz <= hz]
        for x, z in points:
            cell = area_rules.cell_of(x, z)
            y = _height_at(tri, x, z)
            if y is None or cell in out or not area_rules.walkable(fm, *cell):
                continue
            ground = terrain.sample(res, grid, x, z)
            hang = CARD_HANG if id(tri) in cards else HANG
            if not hang < y - ground < world_fit.WALK_TOP:
                continue
            below = (_height_at(t, x, z) for t in at[cell])
            if drawn_by_game(x, z) or any(h is not None and abs(h - ground) <= UNDER for h in below):
                out[cell] = terrain.sample(res, grid, *cell) + hang
    return out


def apply(out, mid, fm, entry, log=print):
    """The pass over one map: `entry` is its scenery.json entry, whose hashes are set for the files cut. Caves are left (their levels are their own). Returns
    whether a file changed."""
    hpath = os.path.join(out, mid + '_height.json')
    if fm.get('map_type') == 'MAP_TYPE_UNDERGROUND' or not os.path.exists(hpath):
        return False
    with open(hpath, encoding='utf-8') as fh:
        heights = json.load(fh)
    scenes = [(e, os.path.join(out, os.path.basename(e['path']))) for e in entry['scenes']]
    cut, over = 0, set()
    for _ in range(4):      # what a cut leaves of a face that reached part way into the next cell has its middle there: read again until nothing hangs
        cells = hung_cells([f for _, f in scenes], fm, heights['grid'], heights['res'], heights.get('holes'))
        taken = 0
        for e, f in scenes:
            n = wet_rules.cut_ground(f, cells, up=ROUNDED) if cells else 0
            if n:
                taken += n
                e['sha256'] = wet_rules.hashlib.sha256(open(f, 'rb').read()).hexdigest()
        if not taken:
            break
        cut, over = cut + taken, over | set(cells)
    if cut:
        log('%s: hung layers: %d ground triangle(s) over %d walked cell(s) taken off, the ground under them stays (BUG-d6780992)' % (mid, cut, len(over)))
    return bool(cut)
