"""BUG-d6780992 (Celadon): a second layer of Let's Go's ground that hangs between knee and head height over a walked cell, with the ground one walks on under it,
is taken off: a flat lawn half a tile up over the paths. Read from a map's written scene files; the ground is cut at the cells' edges (wet_rules.cut_ground), so what
of it stands over other cells stays. A layer with no ground under it is left: taking it would leave a hole."""
import collections
import json
import math
import os

import area_rules
import harbour_rules
import low_over_walked
import terrain
import wet_rules
import world_fit

HANG = 0.2       # tiles over the walked height: a layer higher than this hangs
CARD_HANG = 0.1  # tiles: a rock's mask card laid on the ground (`rockmask`) already hangs from this height (Route 18's seam: 0.17 over the soil, pale wedges with shadows)
UNDER = 0.08     # tiles: the ground under it stands this near the walked height
SLOPED = 0.7   # a rounded lip leans this much and still hangs (183 walked cells kept one: the flat rule read only faces up by UP)
UP = 0.85        # a face that looks up (its normal's y): a floor, never a wall
IN_CELL = (-0.375, -0.125, 0.125, 0.375)      # walked-sheet: the places of a cell a layer is looked for at (an eighth of a tile in from its sides and more)
ROUNDED = 0.5      # walked-sheet: in a cell the layer goes from, its rounded rim goes too (a face up by this much): left, it hung as a ring round nothing


RIM = 0.2      # BUG-5b47c98b: and the steep bank under a layer that went goes down to this much (Route 3 (55,14): its lip went, its bank face hid RED's shoes)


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
            if wet_rules.GROUND(name) and terrain.tri_normal_y(tri) > SLOPED:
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


def bare_lips(files, fm, grid, res):
    """BUG-5b47c98b: {walked cell: (the height above which its ground goes, the side it leans from)}: ground hanging over only the half of a walked cell beside
    a cell nobody walks on, or beside a higher step, with nothing under it at the walked height anywhere it hangs: that cell's lip. A raised ground that
    reaches past the middle is no lip and stays."""
    faces = [tri for path in files for _, mat, tri in world_fit.glb_triangles(path, materials=True)
             if wet_rules.GROUND((mat or '').split('|')[0]) and terrain.tri_normal_y(tri) > SLOPED]
    at = collections.defaultdict(list)
    for tri in faces:
        for x in range(math.floor(min(v[0] for v in tri) + .5), math.floor(max(v[0] for v in tri) + .5) + 1):
            for z in range(math.floor(min(v[2] for v in tri) + .5), math.floor(max(v[2] for v in tri) + .5) + 1):
                if area_rules.walkable(fm, x, z):
                    at[(x, z)].append(tri)
    out = {}
    for (cx, cz), here in at.items():
        hung, held = set(), False
        for dx in IN_CELL:
            for dz in IN_CELL:
                ground = terrain.sample(res, grid, cx + dx, cz + dz)
                ys = [y for y in (_height_at(t, cx + dx, cz + dz) for t in here) if y is not None]
                if any(HANG < y - ground < world_fit.WALK_TOP for y in ys):
                    hung.add((dx, dz))
                    held = held or any(abs(y - ground) <= UNDER for y in ys)
        if not hung or held:
            continue
        for sx, sz in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            # from a cell nobody walks on, or from the higher step beside it (a rim at a level step)
            higher = not area_rules.walkable(fm, cx + sx, cz + sz) or terrain.sample(res, grid, cx + sx, cz + sz) - terrain.sample(res, grid, cx, cz) > HANG
            if higher and all(dx * sx + dz * sz > 0 for dx, dz in hung):
                out[(cx, cz)] = (terrain.sample(res, grid, cx, cz) + HANG, (sx, sz))
                break
    return out


def lips(files, fm, grid, res):
    """{(x0, x1, z0, z1): the height above which the ground goes}: the near half of a blocked cell beside a walked one, where the walk ground is still low
    there and climbs to a sheet only in the far half, and the sheet starts before it: a flat slab with air under it (Route 3, x 19.5 to 20.15). A half a
    face closes from the low ground to the sheet is a cliff and stays."""
    flat, steep = [], []
    for path in files:
        for _, mat, tri in world_fit.glb_triangles(path, materials=True):
            if wet_rules.GROUND((mat or '').split('|')[0]):
                (flat if terrain.tri_normal_y(tri) > UP else steep).append(tri)
    at = collections.defaultdict(list)
    for tri in flat:
        for x in range(math.floor(min(v[0] for v in tri) + .5), math.floor(max(v[0] for v in tri) + .5) + 1):
            for z in range(math.floor(min(v[2] for v in tri) + .5), math.floor(max(v[2] for v in tri) + .5) + 1):
                at[(x, z)].append(tri)
    by_cell = collections.defaultdict(list)      # the steep faces by the cell of their middle: a face that closes a half has its middle in that half
    for t in steep:
        x, z = sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3
        for c in {(math.floor(x + .5 + dx), math.floor(z + .5 + dz)) for dx in (-1e-6, 1e-6) for dz in (-1e-6, 1e-6)}:
            by_cell[c].append(t)
    out = {}
    for cx, cz in sorted(at):
        if area_rules.walkable(fm, cx, cz):
            continue
        for dx, dz in ((-1, 0), (1, 0), (0, -1), (0, 1)):      # toward the walked neighbour
            if not area_rules.walkable(fm, cx + dx, cz + dz):
                continue
            low = terrain.sample(res, grid, cx + dx, cz + dz)

            def heights(step, side):
                x, z = cx + dx * step + abs(dz) * side, cz + dz * step + abs(dx) * side
                return terrain.sample(res, grid, x, z), [y for t in at[(cx, cz)] for y in [_height_at(t, x, z)] if y is not None]

            sheet = None
            for step, side in ((s_, a) for s_ in (0.375, 0.125) for a in (-0.25, 0.25)):
                ground, ys = heights(step, side)
                for y in ys:
                    if HANG < y - ground < world_fit.WALK_TOP and HANG < y - low < world_fit.WALK_TOP and any(abs(h - low) <= UNDER for h in ys):
                        if any(abs(h - y) <= UNDER and g >= y - HANG for g, hs in [heights(-0.375, side)] for h in hs):      # climbed to, in the far half
                            sheet = y
            if sheet is None:
                continue
            x0, x1 = sorted((cx + 0.5 * dx, cx)) if dx else (cx - 0.5, cx + 0.5)
            z0, z1 = sorted((cz + 0.5 * dz, cz)) if dz else (cz - 0.5, cz + 0.5)
            closed = any(min(v[1] for v in t) <= low + UNDER and max(v[1] for v in t) >= sheet - UNDER
                         and x0 < sum(v[0] for v in t) / 3 < x1 and z0 < sum(v[2] for v in t) / 3 < z1 for t in by_cell.get((cx, cz), ()))
            if not closed:
                out[(x0, x1, z0, z1)] = low + HANG
    return out


def _sheet(j, b, start, p, m):
    """The primitive's corners, indices and material where it is ground, as `low_over_walked.cut_file` takes them."""
    name = j['materials'][p['material']].get('name', '') if 'material' in p else ''
    if 'indices' not in p or not wet_rules.GROUND(name.split('|')[0]):
        return None
    pos = [tuple(m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + m[r][3] for r in range(3)) for v in harbour_rules._accessor(j, b, start, p['attributes']['POSITION'])]
    return pos, [r[0] for r in harbour_rules._accessor(j, b, start, p['indices'])], name


def apply(out, mid, fm, entry, log=print):
    """The pass over one map: `entry` is its scenery.json entry, whose hashes are set for the files cut. Caves are left (their levels are their own). Returns
    whether a file changed."""
    hpath = os.path.join(out, mid + '_height.json')
    if fm.get('map_type') == 'MAP_TYPE_UNDERGROUND' or not os.path.exists(hpath):
        return False
    with open(hpath, encoding='utf-8') as fh:
        heights = json.load(fh)
    scenes = [(e, os.path.join(out, os.path.basename(e['path']))) for e in entry['scenes']]
    cut, over, levels = 0, set(), {}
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
        levels.update(cells)
    for e, f in scenes if levels else []:      # the bank left under what went (BUG-5b47c98b): upright walls stay
        n = wet_rules.cut_ground(f, levels, up=RIM)
        if n:
            cut += n
            e['sha256'] = wet_rules.hashlib.sha256(open(f, 'rb').read()).hexdigest()
    bare = bare_lips([f for _, f in scenes], fm, heights['grid'], heights['res'])
    if bare:
        taken = 0
        for e, f in scenes:
            n = wet_rules.cut_ground(f, {c: level for c, (level, _) in bare.items()}, up=ROUNDED)
            if n:
                taken += n
                e['sha256'] = wet_rules.hashlib.sha256(open(f, 'rb').read()).hexdigest()
        if taken:
            r, grid = heights['res'], heights['grid']
            holes = [list(row) for row in heights.get('holes') or []] or [['0'] * len(grid[0]) for _ in grid]
            for (cx, cz), (_, (sx, sz)) in bare.items():      # the game lays its ground on the half the lip left
                for j in range(int(cz * r), int((cz + 1) * r)):
                    for i in range(int(cx * r), int((cx + 1) * r)):
                        if ((i + 0.5) / r - 0.5 - cx) * sx + ((j + 0.5) / r - 0.5 - cz) * sz > 0:
                            holes[j][i] = '1'
            heights['holes'] = [''.join(row) for row in holes]
            with open(hpath + '.part', 'w', encoding='utf-8') as fh:
                json.dump(heights, fh)
            os.replace(hpath + '.part', hpath)
            log('%s: %d ground triangle(s) of lips with nothing under them end at %d walked cell(s); the game lays the ground there (BUG-5b47c98b)' % (mid, taken, len(bare)))
        cut += taken
    boxes = lips([f for _, f in scenes], fm, heights['grid'], heights['res'])
    if boxes:
        taken = 0
        for e, f in scenes:
            n = low_over_walked.cut_file(f, set(), None, boxes=boxes, pick=_sheet)
            if n:
                taken += n
                e['sha256'] = wet_rules.hashlib.sha256(open(f, 'rb').read()).hexdigest()
        if taken:
            log('%s: %d ground triangle(s) of a sheet standing out over lower ground cut back over %d half cell(s) (hung-lip)' % (mid, taken, len(boxes)))
        cut += taken
    if cut:
        log('%s: hung layers: %d ground triangle(s) taken off, %d walked cell(s) among their places; the ground under them stays (BUG-d6780992)' % (mid, cut, len(over)))
    return bool(cut)
