"""A building fits FireRed's block (design-no-plan-1222, rule B; D-1363; BUG-23a37e5d, BUG-437c91de, BUG-dbd6831c).

The import fitted each building to a door point, so a FireRed building drawn as one block got two Let's Go houses that stopped short of its ways in, a row of
houses was hung over the next one with a pillar in front of the door, and a house cut out of a Let's Go row stood open at its end. Here a building is fitted to
the block: the model's own where it already fits, else the whole block's buildings are scaled onto it, rows cut to whole bays, open ends closed with the
building's own end wall, and the doorway is cut at each entry's cells.

Tiles throughout; a placed building's file carries them through its `letsgo_root` node (translation and one scale)."""
import math
import os
import struct

import doorless_houses
import scene_fit
import scene_ground
import world_fit

SIDE = 0.5            # rule b (1): the model's walls stand this near the block's outline on every side
DOOR_NEAR = 0.3       # rule b (3): and a doorway of its own this near each entry's face
SCALE_MIN, SCALE_MAX = 0.7, 1.4       # rule c, x and z apart: no house is squeezed or stretched past these, in any direction
DOOR_HIGH = 1.85      # rule d
DOOR_THROUGH = 0.6    # the box goes this far into the building, through the wall
DOOR_FRONT = 2.0      # and this far in front of it: no pillar or canopy post stands before a door
POCKET_DEEP = 0.8
WALL_LOW = 1.0        # a wall starts this low over the floor (an eave does not)
UPRIGHT = 0.35        # |normal y| under this: a wall's triangle
END_SLAB = 0.2        # an end wall lies this near the walls' end
END_SHARE = 0.5       # an end with less than this share of its cross-section walled is open
BAY_SAME = 0.15       # two pillar spacings this near are equal
PROUD = 0.02          # a pillar stands this far out of the front


NEAR_SHARE = 0.6      # a metatile is a building's when this share of its blocked places on all maps lie by a way in or in a doorless house


def _tile(fm, x, z):
    t = doorless_houses._meta(fm, x, z)
    return (str((fm.get('tilesets') or ['', ''])[0 if t < 640 else 1]), t)


def building_metatiles(maps):
    """Rule a's building metatiles, read from FireRed's own maps: a metatile drawn blocked mostly beside a way into a building (6 cells to either side, 7 rows up, 4
    down) or in a doorless house is a building's; a cliff's, a rock's or a wall's lies anywhere."""
    near, total, drawn = {}, {}, set()
    for m in maps.values():
        if m.get('indoor'):
            continue
        entries = [e for e in world_fit.entries(m, maps) if e['kind'] != 'cave']
        housed = {(x, z) for x0, x1, z0, z1 in doorless_houses.blocks(m, entries) for x in range(x0, x1 + 1) for z in range(z0, z1 + 1)}
        skip = doorless_houses._skip(m)
        # FireRed's town house, four wide and four high with its door in the second column, and every doorless house: what they are drawn with is a building's
        rects = [(x - 1, x + 2, z - 3, z) for e in entries if e['kind'] == 'house' for x, z in e['cells'][:1]] + doorless_houses.blocks(m, entries)
        drawn |= {_tile(m, x, z) for x0, x1, z0, z1 in rects for x in range(x0, x1 + 1) for z in range(z0, z1 + 1) if doorless_houses._solid(m, x, z, skip)}
        for z, row in enumerate(m['tiles']):
            for x in range(len(row)):
                if not doorless_houses._solid(m, x, z, skip):
                    continue
                key = _tile(m, x, z)
                total[key] = total.get(key, 0) + 1
                if (x, z) in housed or any(abs(x - a) <= 6 and -7 <= z - b <= 4 for e in entries for a, b in e['cells']):
                    near[key] = near.get(key, 0) + 1
    return drawn | {k for k, n in total.items() if near.get(k, 0) >= n * NEAR_SHARE}


def building_block(fm, entry, others=(), ours=None):
    """Rule a: FireRed's building round an entry: the joined blocked cells drawn with building metatiles (not tree, bush, fence or door), less the doorless houses
    beside it, plus the cells inside it no walk reaches from outside (`others`: every entry of the map, whose face cells are on a block)."""
    skip = doorless_houses._skip(fm)
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    solid = lambda x, z: doorless_houses._solid(fm, x, z, skip) and (ours is None or _tile(fm, x, z) in ours)
    spared = {(x, z) for x0, x1, z0, z1 in doorless_houses.blocks(fm, [entry, *others]) for x in range(x0, x1 + 1) for z in range(z0, z1 + 1)} if fm.get('map_type') else set()
    start = []
    for x, z in entry['cells']:
        dx, dz = way_in(fm, entry, (x, z))
        start += [c for c in ((x, z), (x + dx, z + dz)) if solid(*c)]
    block, todo = set(), [c for c in start if c not in spared]
    while todo:
        x, z = todo.pop()
        if (x, z) in block or (x, z) in spared or not solid(x, z):
            continue
        block.add((x, z))
        todo += [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
    if not block:
        return set()
    # walked cells no walk from outside the block reaches are the block's too (Route 16's passage inside the gate building)
    x0, x1 = min(c[0] for c in block) - 1, max(c[0] for c in block) + 1
    z0, z1 = min(c[1] for c in block) - 1, max(c[1] for c in block) + 1
    outside, todo = set(), [(x0, z0)]
    while todo:
        x, z = todo.pop()
        if (x, z) in outside or (x, z) in block or not (x0 <= x <= x1 and z0 <= z <= z1):
            continue
        outside.add((x, z))
        todo += [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
    block |= {(x, z) for x in range(x0 + 1, x1) for z in range(z0 + 1, z1) if (x, z) not in outside and 0 <= x < w and 0 <= z < h}
    return block


def cells_kept(fm, entries, covers, ours=None):
    """The cells the placed buildings (`covers`: {the entry's cell: the cells its model covers}) keep once `run` has fitted them: a building that will be fitted
    keeps what it covers of its own block only. A wide model reached over the doorless house FireRed joins to it, so none was built there and the fit left a gap."""
    kept = set()
    by_at = {tuple(e['at']): e for e in entries}
    for at, cover in covers.items():
        e = by_at.get(at)
        block = building_block(fm, e, entries, ours) if e and e['kind'] != 'cave' else set()
        kept |= set(cover) & block if block and target_box(block, [faces(fm, e)]) else set(cover)
    return kept


def way_in(fm, entry, cell):
    """The step that takes one from the walked side into the building: an arrow warp's arrow, else north (a door is walked into from below)."""
    behaviours = fm.get('behaviors') or []
    x, z = cell
    b = behaviours[z * len(fm['tiles'][0]) + x] if behaviours else None
    return world_fit.ARROW_WARP_STEP.get(b, (0, -1))


def faces(fm, entry):
    """Each entry's face: ((x, z) of its middle on the wall, the step into the building, its width in cells). A door's cell is in the block: its face is its
    south edge; an arrow warp's cell is walked: the face is between it and the block."""
    dx, dz = way_in(fm, entry, entry['cells'][0])
    x = sum(c[0] for c in entry['cells']) / len(entry['cells'])
    z = sum(c[1] for c in entry['cells']) / len(entry['cells'])
    cx, cz = entry['cells'][0]
    in_block = fm['tiles'][cz][cx] == 'X'
    edge = -0.5 if in_block else 0.5
    return ((x + dx * edge, z + dz * edge), (dx, dz), len(entry['cells']))


def outline(block):
    """The block's box (x0, x1, z0, z1): a row or column held by under half of the other side's cells is an eave's cell, not the wall's."""
    xs, zs = sorted({c[0] for c in block}), sorted({c[1] for c in block})
    keep_x = [x for x in xs if sum((x, z) in block for z in zs) * 2 >= len(zs)]
    keep_z = [z for z in zs if sum((x, z) in block for x in xs) * 2 >= len(xs)]
    return (keep_x[0] - 0.5, keep_x[-1] + 0.5, keep_z[0] - 0.5, keep_z[-1] + 0.5)


def largest_rect(block, cell):
    """The largest rectangle (x0, x1, z0, z1, in cells) of `block`'s cells that holds `cell`; None when the cell is not of the block."""
    if cell not in block:
        return None
    x, z = cell
    best = None
    z0 = z
    while (x, z0 - 1) in block:
        z0 -= 1
    z1 = z
    while (x, z1 + 1) in block:
        z1 += 1
    for a in range(z0, z + 1):
        for b in range(z, z1 + 1):
            rows = range(a, b + 1)
            x0, x1 = x, x
            while all((x0 - 1, r) in block for r in rows):
                x0 -= 1
            while all((x1 + 1, r) in block for r in rows):
                x1 += 1
            area = (x1 - x0 + 1) * len(rows)
            if best is None or area > best[0]:
                best = (area, (x0, x1, a, b))
    return best[1]


def _on_edge(box, face, side):
    """Whether the way in `face` (stepped into by `side`) lies on the edge of `box` (x0, x1, z0, z1) it is entered by, within half a cell."""
    (fx, fz), (sx, sz) = face, side
    x0, x1, z0, z1 = box
    if sz:
        return abs(fz - (z0 if sz > 0 else z1)) <= 0.5 and x0 - 0.5 <= fx <= x1 + 0.5
    return abs(fx - (x0 if sx > 0 else x1)) <= 0.5 and z0 - 0.5 <= fz <= z1 + 0.5


def target_box(block, ways):
    """Rule c: the box a building with the ways in `ways` (faces) takes on `block`. The block's outline where every cell of it is the block's and every way in is on
    its edge; else (a block that is no rectangle: a house against a cliff, two houses joined, a recessed door) the largest rectangle of block cells behind one of its
    ways in, the one that has most ways in on its edge. None when a way in would not lie on it: the building is then left as it is placed."""
    o = outline(block)
    cells_of = lambda b: {(x, z) for x in range(int(b[0] + 0.5), int(b[1] + 0.5)) for z in range(int(b[2] + 0.5), int(b[3] + 0.5))}
    if cells_of(o) <= block and all(_on_edge(o, f, s) for f, s, _ in ways):
        return o
    size = lambda r: (r[1] - r[0] + 1) * (r[3] - r[2] + 1)
    found = []
    for (fx, fz), (sx, sz), _ in ways:
        cell = (int(math.floor(fx + sx * 0.5 + 0.5)), int(math.floor(fz + sz * 0.5 + 0.5)))
        r = largest_rect(block, cell)
        if r is None:
            continue
        deeper = largest_rect(block, (cell[0] + sx, cell[1] + sz))
        along = 0 if sz else 2
        if deeper and size(deeper) > size(r) and deeper[along + 1] - deeper[along] > r[along + 1] - r[along]:
            r = deeper      # a door in a recess: the house is the wider rows behind it, and its way in is then off their edge
        found.append((r[0] - 0.5, r[1] + 0.5, r[2] - 0.5, r[3] + 0.5))
    if not found:
        return None
    best = max(found, key=lambda b: (sum(_on_edge(b, f, s) for f, s, _ in ways), (b[1] - b[0]) * (b[3] - b[2])))
    if all(_on_edge(best, f, s) for f, s, _ in ways):
        return best
    return between_doors(block, ways)


def between_doors(block, ways):
    """A house one walks through north to south, a door of it standing a row in (Route 12's gate): the box takes the rows from the one door to the
    other, one at each end, and the width of the rows behind them, so the house stands in the middle. None for any other house."""
    north = [f[1] for f, s, _ in ways if s == (0, 1)]
    south = [f[1] for f, s, _ in ways if s == (0, -1)]
    if not north or not south:
        return None
    z0, z1 = min(north), max(south)
    rows = [sorted(x for x, z in block if z == row) for row in range(int(z0 + 0.5), int(z1 + 0.5))]
    if len(rows) < 2 or not all(rows):
        return None
    xs = max(rows, key=len)
    box = (xs[0] - 0.5, xs[-1] + 0.5, z0, z1)
    return box if all(_on_edge(box, f, s) for f, s, _ in ways) else None


OVER_BOX = 0.25      # a wall this far past its box stands on the walked cell beside it


def too_wide(path, box):
    """Whether no fit keeps the walls of the building of `path` inside `box`: at the narrowest the rule allows (SCALE_MIN) they still pass it. A row of bays is cut
    to the box by `fit` and is not one."""
    tris = read_tris(path)
    x0, x1, z0, z1 = walls_box(tris)
    over_x = (x1 - x0) * SCALE_MIN - (box[1] - box[0])
    over_z = (z1 - z0) * SCALE_MIN - (box[3] - box[2])
    return (over_x > OVER_BOX and not bay_of(tris)) or over_z > OVER_BOX


KEEP_END = 1.0       # what a split house keeps at each end along x, and behind its back wall and before its front along z (half of it)


SLICED = ('house', 'hut', 'gate')      # the buildings a slice may come out of
SIGN_SHEETS = ('sign', 'kanban')


def split(path, axis, much, doors=()):
    """A house no other fits takes its box by losing a slice out of its middle, along x (axis 0) or z (2): both outer walls stay, so it has its four sides, and what
    lay past the slice moves up against what lay before it. The slice never takes a doorway of the model's (`doors`: (x, z)) or a sign: where no place
    in the house is clear of them, nothing is cut."""
    x0, x1, z0, z1 = walls_box(read_tris(path))
    lo, hi = (x0 + KEEP_END, x1 - KEEP_END) if axis == 0 else (z0 + KEEP_END / 2, z1 - KEEP_END)
    much = min(much, hi - lo)
    if much <= 0:
        return 0.0
    ats = [d[0 if axis == 0 else 1] for d in doors]
    ats += [sum(v[axis] for v in tri) / 3 for _, mat, tri in world_fit.glb_triangles(path, materials=True) if any(k in mat.lower() for k in SIGN_SHEETS)]
    steps = [lo + i * 0.25 for i in range(int((hi - lo - much) / 0.25) + 1)]
    a = min(steps, key=lambda s: (sum(s - 0.6 < d < s + much + 0.6 for d in ats), abs(s + much / 2 - (lo + hi) / 2)))
    if any(a - 0.6 < d < a + much + 0.6 for d in ats):
        return 0.0
    b = a + much

    def cut(tri):
        out = []
        before, rest = scene_fit._split(tri, axis, a)
        if before:
            out.append(before)
        if rest:
            _, after = scene_fit._split(rest, axis, b)
            if after:
                for v in after:
                    v[axis] -= much
                out.append(after)
        return out
    rewrite(path, cut)
    return much


def _normal(t):
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = [v[:3] for v in t]
    n = ((by - ay) * (cz - az) - (bz - az) * (cy - ay), (bz - az) * (cx - ax) - (bx - ax) * (cz - az), (bx - ax) * (cy - ay) - (by - ay) * (cx - ax))
    size = math.sqrt(sum(c * c for c in n))
    return tuple(c / size for c in n) if size > 1e-12 else None


def walls_box(tris):
    """(x0, x1, z0, z1) of a building's walls: its upright triangles that start near the floor (eaves and roofs left out)."""
    floor = min(v[1] for t in tris for v in t)
    pts = [v for t in tris for n in [_normal(t)] if n and abs(n[1]) < UPRIGHT and min(v[1] for v in t) < floor + WALL_LOW for v in t]
    return (min(p[0] for p in pts), max(p[0] for p in pts), min(p[2] for p in pts), max(p[2] for p in pts))


# ---- the files -----------------------------------------------------------------------------------------------------------------------------------------

def _root(j, path):
    root = next((n for n in j['nodes'] if n.get('name') == 'letsgo_root'), None)
    if root is None:
        raise SystemExit(f'block_fit: {path} has no letsgo_root node: the building is not fitted')
    tx, _, tz = root.get('translation', [0.0, 0.0, 0.0])
    return tx, tz, root.get('scale', [1.0])[0]


def read_tris(path):
    """The placed building's triangles in tiles."""
    return scene_ground.world_tris(path)


def rewrite(path, pieces_of, normal_of=None):
    """Every triangle of the building's file through `pieces_of(polygon)`: a polygon is a list of vertices [x, y, z (tiles), then the other attributes], the answer a
    list of polygons (none: the triangle goes). Picture coordinates and normals are carried along; `normal_of` turns a normal. A part with nothing left keeps one
    degenerate triangle."""
    j, blob = scene_ground._read(path)
    tx, tz, sc = _root(j, path)
    body = bytes(blob)
    drawn = {nd['mesh'] for nd in j['nodes'] if 'mesh' in nd}
    for mi, mesh in enumerate(j['meshes']):
        if mi not in drawn:
            continue
        for prim in mesh['primitives']:
            attrs = prim['attributes']
            keys = ['POSITION'] + [k for k in sorted(attrs) if k != 'POSITION']
            cols = {k: scene_fit._accessor(j, body, attrs[k]) for k in keys}
            widths = [len(cols[k][0]) for k in keys]
            flat = [[c for k in keys for c in cols[k][i]] for i in range(len(cols['POSITION']))]
            idx = [i[0] for i in scene_fit._accessor(j, body, prim['indices'])] if 'indices' in prim else list(range(len(flat)))
            verts, out_idx = [], []
            for t in range(0, len(idx) - 2, 3):
                tri = []
                for i in idx[t:t + 3]:
                    v = list(flat[i])
                    v[0], v[1], v[2] = tx + sc * v[0], sc * v[1], tz + sc * v[2]
                    tri.append(v)
                for piece in pieces_of(tri):
                    if len(piece) < 3 or scene_fit._area(piece) < 1e-9:
                        continue
                    base = len(verts)
                    for v in piece:
                        v = list(v)
                        v[0], v[1], v[2] = (v[0] - tx) / sc, v[1] / sc, (v[2] - tz) / sc
                        if normal_of and 'NORMAL' in keys:
                            at = sum(widths[:keys.index('NORMAL')])
                            v[at:at + 3] = normal_of(v[at:at + 3])
                        verts.append(v)
                    for k in range(1, len(piece) - 1):
                        out_idx += [base, base + k, base + k + 1]
            if not verts:
                verts, out_idx = [list(flat[0])] * 3, [0, 1, 2]
            pos = 0
            for k, wd in zip(keys, widths):
                raw = b''.join(struct.pack('<%df' % wd, *v[pos:pos + wd]) for v in verts)
                mm = ([min(v[c] for v in verts) for c in range(3)], [max(v[c] for v in verts) for c in range(3)]) if k == 'POSITION' else None
                attrs[k] = scene_ground._add(j, blob, raw, {2: 'VEC2', 3: 'VEC3', 4: 'VEC4'}[wd], 5126, 34962, len(verts), mm)
                pos += wd
            prim['indices'] = scene_ground._add(j, blob, struct.pack('<%dI' % len(out_idx), *out_idx), 'SCALAR', 5125, 34963, len(out_idx))
    scene_ground._write(path, j, blob)


def stretch(path, kx, kz, dx, dz):
    """x' = x * kx + dx, z' = z * kz + dz."""
    def turn(n):
        n = (n[0] / kx, n[1], n[2] / kz)
        size = math.sqrt(sum(c * c for c in n)) or 1.0
        return [c / size for c in n]

    def move(tri):
        for v in tri:
            v[0], v[2] = v[0] * kx + dx, v[2] * kz + dz
        return [tri]
    rewrite(path, move, turn)


def outside_box(poly, box):
    """`poly` less the box (x0, x1, y0, y1, z0, z1): its pieces outside."""
    out, rest = [], poly
    for axis, plane, keep_low in ((0, box[0], True), (0, box[1], False), (1, box[2], True), (1, box[3], False), (2, box[4], True), (2, box[5], False)):
        lo, hi = scene_fit._split(rest, axis, plane)
        away, rest = (lo, hi) if keep_low else (hi, lo)
        if away:
            out.append(away)
        if not rest:
            break
    return out


def door_box(face, side, width, floor=0.0):
    """Rule d's box at an entry: as wide as the entry, DOOR_HIGH high, DOOR_THROUGH into the building and DOOR_FRONT in front of it."""
    (fx, fz), (sx, sz) = face, side
    half = width / 2.0
    a = (fx - sx * DOOR_FRONT, fz - sz * DOOR_FRONT)
    b = (fx + sx * DOOR_THROUGH, fz + sz * DOOR_THROUGH)
    px, pz = abs(sz) * half, abs(sx) * half
    return (min(a[0], b[0]) - px, max(a[0], b[0]) + px, floor - 0.05, floor + DOOR_HIGH, min(a[1], b[1]) - pz, max(a[1], b[1]) + pz)


# ---- rows and ends -------------------------------------------------------------------------------------------------------------------------------------

def pillars(tris):
    """The x of each pillar's middle on the building's front (+z): where the front stands PROUD out of its usual depth."""
    x0, x1, _, z1 = walls_box(tris)
    floor = min(v[1] for t in tris for v in t)
    front = [t for t in tris for n in [_normal(t)] if n and abs(n[2]) > 0.9 and max(v[2] for v in t) > z1 - 0.5 and min(v[1] for v in t) < floor + WALL_LOW]
    step = 0.05
    depth = []
    for i in range(int((x1 - x0) / step)):
        x = x0 + (i + 0.5) * step
        here = [max(v[2] for v in t) for t in front if min(v[0] for v in t) <= x <= max(v[0] for v in t)]
        depth.append(max(here) if here else None)
    seen = sorted(d for d in depth if d is not None)
    if not seen:
        return []
    usual = seen[len(seen) // 2]
    out, run = [], []
    for i, d in enumerate(depth + [None]):
        if d is not None and d >= usual + PROUD:
            run.append(i)
        elif run:
            out.append(x0 + (run[0] + run[-1] + 1) * step / 2.0)
            run = []
    return out


def bay_of(tris):
    """The width of the repeating bay of a row (two or more equal pillar spacings), else None."""
    p = pillars(tris)
    gaps = [b - a for a, b in zip(p, p[1:])]
    for g in gaps:
        if sum(abs(g - o) <= BAY_SAME for o in gaps) >= 2:
            return g
    return None


def end_walled(tris, x, box, top, floor=0.0):
    """The share of the end at `x` (over the walls' depth, to `top`) that an upright triangle facing along x covers."""
    z0, z1 = box[2], box[3]
    wall = [t for t in tris for n in [_normal(t)] if n and abs(n[0]) > 0.9 and all(abs(v[0] - x) <= END_SLAB for v in t)]
    hit = total = 0
    for i in range(8):
        for k in range(6):
            z, y = z0 + (z1 - z0) * (i + 0.5) / 8, floor + (top - floor) * (k + 0.5) / 6
            total += 1
            hit += any(_covers(t, z, y) for t in wall)
    return hit / total


def _covers(t, z, y):
    (az, ay), (bz, by), (cz, cy) = [(v[2], v[1]) for v in t]
    d = (by - cy) * (az - cz) + (cz - bz) * (ay - cy)
    if abs(d) < 1e-12:
        return False
    a = ((by - cy) * (z - cz) + (cz - bz) * (y - cy)) / d
    b = ((cy - ay) * (z - cz) + (az - cz) * (y - cy)) / d
    return min(a, b, 1 - a - b) >= -1e-9


def close_ends(path, log=print, name='', floor=0.0):
    """Every open end gets the building's own end wall: the other end's, mirrored; a building open at both ends gets a flat wall of its front's picture."""
    tris = read_tris(path)
    box = walls_box(tris)
    top = max(v[1] for t in tris for n in [_normal(t)] if n and abs(n[1]) < UPRIGHT for v in t)
    share = {x: end_walled(tris, x, box, top, floor) for x in (box[0], box[1])}
    opened = [x for x in share if share[x] < END_SHARE]
    for x in opened:
        other = box[1] if x == box[0] else box[0]
        if other not in opened:
            def add(tri, x=x, other=other):
                n = _normal(tri)
                if not (n and abs(n[0]) > 0.9 and all(abs(v[0] - other) <= END_SLAB for v in tri)):
                    return [tri]
                copy = [list(v) for v in reversed(tri)]
                for v in copy:
                    v[0] = x - (v[0] - other)
                return [tri, copy]
            rewrite(path, add)
        else:
            done = []

            def add(tri, x=x):
                n = _normal(tri)
                if done or not (n and n[2] > 0.9 and min(v[1] for v in tri) < floor + WALL_LOW):
                    return [tri]
                done.append(True)
                quad = []
                for z, y in ((box[2], floor), (box[3], floor), (box[3], top), (box[2], top)):
                    v = list(tri[0])
                    v[0], v[1], v[2] = x, y, z
                    quad.append(v)
                return [tri, quad if x == box[0] else quad[::-1]]
            rewrite(path, add)
        log(f'block_fit: {name}: the end at x {x:.2f} was open ({share[x]:.2f} walled): closed with the building\'s own wall')
    return len(opened)


def step_back(path, cells, floor=0.0):
    """The building's body leaves the walked cells `cells` free (Route 12's gate: the two beside its north door's recess): what stands under the top of the walls
    over such a cell is cut away (the roof stays, as an eave), and the notch is walled on its sides that are the house's own."""
    tris = read_tris(path)
    box = walls_box(tris)
    top = max(v[1] for t in tris for n in [_normal(t)] if n and abs(n[1]) < UPRIGHT for v in t)
    for x, z in cells:
        column = (x - 0.5, x + 0.5, floor - 0.05, top, z - 0.5, z + 0.5)
        rewrite(path, lambda tri: outside_box(tri, column))
    sides = []      # each wall faces into the notch
    for x, z in cells:
        x0, x1 = max(x - 0.5, box[0]), min(x + 0.5, box[1])
        z0, z1 = max(z - 0.5, box[2]), min(z + 0.5, box[3])
        for (dx, dz), ends in (((1, 0), ((x1, z0), (x1, z1))), ((-1, 0), ((x0, z1), (x0, z0))), ((0, 1), ((x1, z1), (x0, z1))), ((0, -1), ((x0, z0), (x1, z0)))):
            if (x + dx, z + dz) not in cells and box[0] < x + dx < box[1] and box[2] < z + dz < box[3]:
                sides.append(ends)
    done = []

    def add(tri):
        n = _normal(tri)
        if done or not (n and abs(n[1]) < UPRIGHT):
            return [tri]
        done.append(True)
        out = [tri]
        for a, b in sides:
            quad = []
            for (vx, vz), y in ((a, floor), (b, floor), (b, top), (a, top)):
                v = list(tri[0])
                v[0], v[1], v[2] = vx, y, vz
                quad.append(v)
            out.append(quad)
        return out
    rewrite(path, add)


# ---- the rule ------------------------------------------------------------------------------------------------------------------------------------------

def model_fits(boxes, block, box, entry_faces, doors):
    """Rule b: the model's buildings are taken as they are when (1) their walls stand within SIDE of the block's outline on every side, (2) they leave no block cell
    uncovered and stand on no cell outside it, and (3) have a doorway of their own within DOOR_NEAR of each entry's face."""
    union = (min(b[0] for b in boxes), max(b[1] for b in boxes), min(b[2] for b in boxes), max(b[3] for b in boxes))
    if any(abs(a - b) > SIDE for a, b in zip(union, box)):
        return False
    under = {(x, z) for b in boxes for x in range(math.ceil(b[0]), math.floor(b[1]) + 1) for z in range(math.ceil(b[2]), math.floor(b[3]) + 1)}
    core = {(x, z) for x, z in block if box[0] <= x <= box[1] and box[2] <= z <= box[3]}
    if core - under or under - block:
        return False
    return all(any(math.hypot(d[0] - f[0], d[1] - f[1]) <= DOOR_NEAR for d in doors) for f, _, _ in entry_faces)


def targets(box, houses):
    """Rule c: the box each building of a block takes: the whole, or shared along the line midway between their entries, along the axis they differ on most."""
    if len(houses) == 1:
        return [box]
    mids = [(sum(c[0] for e in h['entries'] for c in e['cells']) / sum(len(e['cells']) for e in h['entries']),
             sum(c[1] for e in h['entries'] for c in e['cells']) / sum(len(e['cells']) for e in h['entries'])) for h in houses]
    axis = max((0, 1), key=lambda a: max(m[a] for m in mids) - min(m[a] for m in mids))
    order = sorted(range(len(houses)), key=lambda i: mids[i][axis])
    lo, hi = box[2 * axis], box[2 * axis + 1]
    cuts = [lo] + [math.floor((mids[a][axis] + mids[b][axis]) / 2.0) + 0.5 for a, b in zip(order, order[1:])] + [hi]
    out = [None] * len(houses)
    for n, i in enumerate(order):
        part = list(box)
        part[2 * axis], part[2 * axis + 1] = cuts[n], cuts[n + 1]
        out[i] = tuple(part)
    return out


def scales(have, target):
    """What `fit` stretches walls of box `have` by to take `target`, x and z apart."""
    return tuple(min(SCALE_MAX, max(SCALE_MIN, (target[i + 1] - target[i]) / (have[i + 1] - have[i]))) for i in (0, 2))


def reach(path, ways):
    """A house the ceiling (SCALE_MAX) leaves short of its box stands against its way in, not in the middle of the box: its wall is on the face walked into."""
    have = walls_box(read_tris(path))
    move = [0.0, 0.0]
    for face, side, _ in ways:
        for i in (0, 1):
            if not side[i]:
                continue
            edge = have[2 * i] if side[i] > 0 else have[2 * i + 1]
            short = (face[i] - edge) * -side[i]      # over 0: the wall stands this far behind the face
            if short > 0.005:
                move[i] = face[i] - edge
    if move != [0.0, 0.0]:
        stretch(path, 1.0, 1.0, *move)
    return move


def fit(path, target, log=print, name=''):
    """Rule c for one building: its walls' box onto `target`, x and z apart. A row too long even at SCALE_MIN is first cut to the whole bays that fit, at a
    pillar's middle, and its end wall is set at the cut."""
    tris = read_tris(path)
    have = walls_box(tris)
    width = target[1] - target[0]
    bay = bay_of(tris)
    if bay and width / (have[1] - have[0]) < SCALE_MIN:
        posts = pillars(tris)
        fits = [p for p in posts if p - have[0] <= width / SCALE_MIN + BAY_SAME and p - have[0] >= width / SCALE_MAX - BAY_SAME]
        if fits:
            cut = max(fits, key=lambda p: -abs((p - have[0]) - width))
            end = [t for t in tris for n in [_normal(t)] if n and abs(n[0]) > 0.9 and all(abs(v[0] - have[1]) <= END_SLAB for v in t)]
            shift = cut - have[1]

            def cut_row(tri):
                n = _normal(tri)
                at_end = n and abs(n[0]) > 0.9 and all(abs(v[0] - have[1]) <= END_SLAB for v in tri)
                if at_end and end:
                    for v in tri:
                        v[0] += shift
                    return [tri]
                lo, _ = scene_fit._split(tri, 0, cut)
                return [lo] if lo else []
            rewrite(path, cut_row)
            log(f'block_fit: {name}: a row of bays {bay:.2f} wide cut at x {cut:.2f} of {have[0]:.2f}..{have[1]:.2f}, its end wall set there')
            tris = read_tris(path)
            have = walls_box(tris)
    kx, kz = scales(have, target)
    mx, mz = (target[0] + target[1]) / 2.0, (target[2] + target[3]) / 2.0
    ox, oz = (have[0] + have[1]) / 2.0, (have[2] + have[3]) / 2.0
    moved = (kx, kz, mx - ox * kx, mz - oz * kz)
    stretch(path, *moved)
    log(f'block_fit: {name}: fitted onto x {target[0]:.2f}..{target[1]:.2f} z {target[2]:.2f}..{target[3]:.2f}, x {kx:.2f} z {kz:.2f}')
    return moved


FRAME_WIDE, FRAME_PROUD, FRAME_SHADE = 0.1, 0.04, (0.75, 0.72, 0.66)
HALL_WIDE = 0.8       # an opening in the front this wide, from the floor up, is a hall
HALL_DEEP = 0.6       # nothing of the building this near behind the front: open


def frame(path, face, side, width, floor=0.0):
    """Rule d: the frame round a way in: two posts and a lintel, FRAME_PROUD before the face, outside the doorway's box."""
    j, blob = scene_ground._read(path)
    root_i = next(i for i, n in enumerate(j['nodes']) if n.get('name') == 'letsgo_root')
    tx, tz, sc = _root(j, path)
    (fx, fz), (sx, sz) = face, side
    px, pz = -sz, sx
    half = width / 2.0

    def at(u, v, y):
        return (fx + px * u + sx * v, y, fz + pz * u + sz * v)
    top = floor + DOOR_HIGH + FRAME_WIDE
    quads = []
    for u0, u1, y0, y1 in ((-half - FRAME_WIDE, -half, floor, top), (half, half + FRAME_WIDE, floor, top), (-half, half, floor + DOOR_HIGH, top)):
        v = -FRAME_PROUD
        quads.append((at(u0, v, y0), at(u1, v, y0), at(u1, v, y1), at(u0, v, y1)))
        for u in (u0, u1):
            quads.append((at(u, v, y0), at(u, 0.0, y0), at(u, 0.0, y1), at(u, v, y1)))
        quads.append((at(u0, v, y1), at(u1, v, y1), at(u1, 0.0, y1), at(u0, 0.0, y1)))
    scene_ground._write_dark(path, j, blob, root_i, tx, tz, sc, quads, FRAME_SHADE, name='door_frame')


def close_halls(path, ways, log=print, name='', floor=0.0):
    """Rule d: an open hall of the front (+z) that no way in uses is closed with the wall's own bay beside it, as wide as the hall."""
    tris = read_tris(path)
    x0, x1, _, z1 = walls_box(tris)
    near = [t for t in tris if max(v[2] for v in t) > z1 - HALL_DEEP]

    def covered(x, y):
        return any(_covers([(0.0, v[1], v[0]) for v in t], x, y) for t in near)
    step = 0.1
    runs, run = [], []
    for i in range(int((x1 - x0) / step) + 1):
        x = x0 + (i + 0.5) * step
        if x < x1 and not any(covered(x, floor + y) for y in (0.2, 0.7, 1.2)):
            run.append(x)
        elif run:
            runs.append((run[0] - step / 2, run[-1] + step / 2))
            run = []
    closed = 0
    for a, b in runs:
        wide = b - a
        if wide < HALL_WIDE or any(s_[1] < 0 and a - 0.5 <= f[0] <= b + 0.5 for f, s_, _ in ways):
            continue
        shift = wide if a - wide >= x0 - step else -wide      # the bay to the west, else the one to the east

        def add(tri, a=a, b=b, shift=shift):
            n = _normal(tri)
            if not (n and abs(n[2]) > 0.9 and max(v[2] for v in tri) > z1 - HALL_DEEP):
                return [tri]
            piece = tri
            for plane, keep_low in ((a - shift, False), (b - shift, True)):
                lo, hi = scene_fit._split(piece, 0, plane)
                piece = lo if keep_low else hi
                if not piece:
                    return [tri]
            return [tri, [[v[0] + shift, *v[1:]] for v in piece]]
        rewrite(path, add)
        closed += 1
        log(f'block_fit: {name}: the hall at x {a:.2f}..{b:.2f} no way in uses is closed with the bay beside it')
    return closed


WALL_BEHIND = 1.0     # the wall of a way in may stand this far behind the face (under an eave)


def wall_behind(tris, face, side, width, floor=0.0):
    """How far behind the face the building's own wall stands at a way in (0 when it stands on the face or before it, or when there is none within WALL_BEHIND)."""
    (fx, fz), (sx, sz) = face, side
    wall = []
    for t in tris:
        n = _normal(t)
        if n and abs(n[0] * sx + n[2] * sz) > 0.9:
            local = [((v[0] - fx) * -sz + (v[2] - fz) * sx, v[1], (v[0] - fx) * sx + (v[2] - fz) * sz) for v in t]      # (along the wall, up, into it)
            wall.append([(0.0, y, u) for u, y, _ in local] + [sum(d for _, _, d in local) / 3.0])
    found = []
    for i in range(3):
        for y in (floor + 0.5, floor + 1.0, floor + 1.5):
            u = width * (i - 1) * 0.3
            here = [t[3] for t in wall if -0.1 <= t[3] <= WALL_BEHIND and _covers(t[:3], u, y)]
            if here:
                found.append(min(here))
    return max(0.0, sorted(found)[len(found) // 2]) if found else 0.0


def open_way(path, face, side, width, floor=0.0):
    """Rule d at one entry: the box cut through whatever stands there, and the dark inside behind it, both from the wall's own surface."""
    box = door_box(face, side, width, floor)
    deep = wall_behind(read_tris(path), face, side, width, floor)
    rewrite(path, lambda tri: outside_box(tri, box))
    face = (face[0] + side[0] * deep, face[1] + side[1] * deep)
    scene_ground.dark_pocket(path, face, side, POCKET_DEEP, floor, DOOR_HIGH, half=width / 2.0 if width > 1 else 0.5)
    frame(path, face, side, width, floor)


def leaf_place(pl, door, stretch_, face):
    """Rule d: the leaf of a fitted building's door stands at the entry's face. `pl` is the building's placement (src the model's door point at `dst`, `scale`,
    `axis`), `stretch_` the fit's (kx, kz, dx, dz); the answer is the placement the door panel is set by (the building's own stays as it is)."""
    ax, az = pl.get('axis') or (1.0, 1.0)
    ax, az = ax * stretch_[0], az * stretch_[1]
    k = pl['scale']
    dx, dz = door['centre'][0] - pl['src'][0], door['centre'][1] - pl['src'][1]
    return dict(pl, axis=(ax, az), dst=(face[0] - dx * k * ax, face[1] - dz * k * az))


def town_leaf(pl, face, floor):
    """Rule d's leaf where the building has no doorway of its own at an entry: the town's house door, its foot on the ground (`floor`) at the face. `pl` is the
    building's placement; the answer is (the placement, the door) the panel is set by."""
    door = dict(node=world_fit.MADE_FRONT + 'leaf', leaf=True, opening='down', centre=tuple(face), bbox=(face[0], face[0], face[1], face[1]), parts=[],
                foot=(floor - pl['dy']) / pl['scale'])
    return dict(pl, src=tuple(face), dst=tuple(face), axis=None), door


def run(mid, fm, houses, log=print, ours=None, unhoused=(), ground=None, narrower=None):
    """The step over one map, after the doors are paired with entries and before the ground meets the buildings. `houses`: [dict(path=the placed building's glb,
    entries=[FireRed entries it stands for], doors=[(x, z) of the model's own doorways as placed])]. A block's buildings are all the model's or all fitted. Returns
    (the block cells of every block: none is a fill cell, rule e; the houses fitted anew)."""
    every = [e for h in houses for e in h['entries']] + list(unhoused)

    def floor_at(way):      # the ground one walks on in front of a way in: a placed building's file carries absolute heights
        (fx, fz), (sx, sz), _ = way
        return ground(fx - sx * 0.5, fz - sz * 0.5) if ground else 0.0
    blocks = []
    for i, h in enumerate(houses):
        cells = set()
        for e in h['entries']:
            cells |= building_block(fm, e, every, ours)
        if not cells:
            continue
        joined = [b for b in blocks if b[0] & cells]
        for b in joined:
            cells |= b[0]
            blocks.remove(b)
        blocks.append((cells, [i] + [k for b in joined for k in b[1]]))
    for e in unhoused:      # a way in with no building of its own is one of its block's house's (the nearest, when the block has several)
        face = faces(fm, e)[0]
        cells = building_block(fm, e, every, ours)
        members = [i for b, m in blocks if b & cells for i in m]
        if not members:
            log(f'{mid}: entry {e["cells"][0]}: no building stands on its block')
            continue

        def far(i):
            x0, x1, z0, z1 = walls_box(read_tris(houses[i]['path']))
            return math.hypot(max(x0 - face[0], 0.0, face[0] - x1), max(z0 - face[1], 0.0, face[1] - z1))
        houses[min(members, key=far)]['entries'].append(e)
    filled, fitted = set(), []
    for cells, members in blocks:
        here = [houses[i] for i in sorted(members)]
        box = outline(cells)
        entry_faces = [faces(fm, e) for h in here for e in h['entries']]
        boxes = [walls_box(read_tris(h['path'])) for h in here]
        if model_fits(boxes, cells, box, entry_faces, [d for h in here for d in h.get('doors', ())]):
            filled |= cells
            continue
        goals = [target_box(cells, [faces(fm, e) for e in h['entries']]) for h in here]
        if len(here) > 1 and any(goals):      # two buildings on one block: each keeps to its side of the line between their ways in
            boxed = [g for g in goals if g]
            union = (min(g[0] for g in boxed), max(g[1] for g in boxed), min(g[2] for g in boxed), max(g[3] for g in boxed))
            goals = [g and (max(g[0], p[0]), min(g[1], p[1]), max(g[2], p[2]), min(g[3], p[3])) for g, p in zip(goals, targets(union, here))]
        for h, target in zip(here, goals):
            name = f'{mid}: building of entry {h["entries"][0]["cells"][0]}'
            ways = [faces(fm, e) for e in h['entries']]
            floor = min(floor_at(w) for w in ways)
            wide = target is not None and target[1] - target[0] >= 1 and target[3] - target[2] >= 1 and too_wide(h['path'], target)
            if wide:      # no wall on a cell one walks on: a narrower house of the town takes the box, else this one is left where it is
                log(f'{name}: REPORT: {os.path.basename(h["path"])} is wider than its box {target} at the narrowest the rule allows')
                if narrower and narrower(h, target):
                    wide = False
                    log(f'{name}: a narrower house of the town takes its place')
                elif all(e['kind'] in SLICED for e in h['entries']):      # never a Center, Mart or Gym: their sign and badge hang over the middle
                    have = walls_box(read_tris(h['path']))
                    for axis, size, room in ((0, have[1] - have[0], target[1] - target[0]), (2, have[3] - have[2], target[3] - target[2])):
                        if size * SCALE_MIN - room > OVER_BOX:
                            gone = split(h['path'], axis, size - room, h.get('doors', ()))
                            log(f'{name}: no house of the town fits: {gone:.2f} cut out of its middle along {"x" if axis == 0 else "z"}')
                    wide = too_wide(h['path'], target)
            if target is None or wide or target[1] - target[0] < 1 or target[3] - target[2] < 1:
                log(f'{name}: no fit keeps it on its block with its way in on the edge: not fitted, it stands as placed, its way in is opened')
                have = walls_box(read_tris(h['path']))
                filled |= {(x, z) for x, z in cells if have[0] < x < have[1] and have[2] < z < have[3]}
            else:
                h['stretch'] = fit(h['path'], target, log, name)
                dx, dz = reach(h['path'], ways)
                h['stretch'] = (h['stretch'][0], h['stretch'][1], h['stretch'][2] + dx, h['stretch'][3] + dz)
                close_ends(h['path'], log, name, floor)
                close_halls(h['path'], ways, log, name, floor)
                filled |= {(x, z) for x, z in cells if target[0] < x < target[1] and target[2] < z < target[3]}
            if target is not None:
                walked = [(x, z) for x in range(int(target[0] + 0.5), int(target[1] + 0.5)) for z in range(int(target[2] + 0.5), int(target[3] + 0.5))
                          if (x, z) not in cells and fm['tiles'][z][x] != 'X']
                if walked and not wide:
                    step_back(h['path'], walked, floor)
                    filled -= set(walked)
                    log(f'{name}: stepped back off the walked cell(s) {walked}')
            for w in ways:
                open_way(h['path'], *w, floor=floor_at(w))
            fitted.append(h)
    blocked = {i for _, members in blocks for i in members}
    for i, h in enumerate(houses):      # a house on no block: an arrow's way in is opened on it all the same, the house carried to the face first
        ways = [faces(fm, e) for e in h['entries'] if e.get('arrow')]
        if i in blocked or not ways:
            continue
        have = walls_box(read_tris(h['path']))
        xs = [have[0], have[1]] + [f[0] for f, _, _ in ways]
        zs = [have[2], have[3]] + [f[1] for f, _, _ in ways]
        target = (min(xs), max(xs), min(zs), max(zs))
        if any(abs(a - b) > 0.05 for a, b in zip(have, target)):
            h['stretch'] = fit(h['path'], target, log, f'{mid}: building of entry {h["entries"][0]["cells"][0]}')
            dx, dz = reach(h['path'], ways)
            h['stretch'] = (h['stretch'][0], h['stretch'][1], h['stretch'][2] + dx, h['stretch'][3] + dz)
        for way in ways:
            open_way(h['path'], *way, floor=floor_at(way))
        fitted.append(h)
    return filled, fitted
