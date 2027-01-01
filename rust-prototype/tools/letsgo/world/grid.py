"""Let's Go's collision turned into a zone's grid at 100 units a cell (FORM.md: cells, floor, heights). Pure: triangles in the area's
frame, in units, as gfbcol.load gives them.

Walls are upright prisms: their ground outline is drawn on a raster of 25 units (4 x 4 samples a cell). A cell is free to walk when half
its samples lie on floor and clear of that outline. A ledge is a thin wall on a cell line where the floor drops: the cell below the line
is the ledge cell, jumped towards the lower side. Which free cells are WALKED is what one can reach from where Let's Go sets one down
(reach)."""
import math
import string

import numpy as np

from .zones import CELL

SAMPLE = CELL / 4
BLOCKING = ('col_wall', 'col_sky', 'col_water', 'col_sekichiku')
NOT_FLOOR = BLOCKING + ('col_jump', 'col_safety', 'col_zone')
SEA = ('col_sea', 'col_poolhanada', 'col_poolice')     # the sea, and the pools of Cerulean's cave and of Seafoam
LEDGES = {(0, -1): '^', (0, 1): 'v', (-1, 0): '<', (1, 0): '>'}


def _outline(triangles):
    """Sample points over the ground outline of triangles: their edges every 6 units and the inside of those that lie flat."""
    out = []
    for t in triangles:
        a, b, c = t[:, [0, 2]]
        for u, v in ((a, b), (b, c), (c, a)):
            n = max(2, int(np.hypot(*(v - u)) / 6) + 1)
            out.append(u + (v - u) * np.linspace(0, 1, n)[:, None])
        area = abs((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2
        if area > 50:
            n = int(math.sqrt(area) / 8) + 2
            u, v = np.meshgrid(np.linspace(0, 1, n), np.linspace(0, 1, n))
            keep = u + v <= 1
            out.append(a + (b - a) * u[keep][:, None] + (c - a) * v[keep][:, None])
    return np.concatenate(out) if out else np.zeros((0, 2))


def covered(triangle, xs, zs):
    """(inside, heights) of the points xs x zs (arrays of one shape) over a triangle seen from above."""
    a, b, c = triangle
    det = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
    if abs(det) < 1e-6:
        return np.zeros(xs.shape, bool), np.zeros(xs.shape)
    u = ((b[2] - c[2]) * (xs - c[0]) + (c[0] - b[0]) * (zs - c[2])) / det
    v = ((c[2] - a[2]) * (xs - c[0]) + (a[0] - c[0]) * (zs - c[2])) / det
    w = 1 - u - v
    return (u >= -1e-9) & (v >= -1e-9) & (w >= -1e-9), u * a[1] + v * b[1] + w * c[1]


def _layer(floors, xs, zs):
    """(kind number or -1, height of the highest floor) of each point; `floors` is [(kind, triangles)]."""
    kind = np.full(xs.shape, -1)
    high = np.full(xs.shape, -np.inf)
    for n, (_, triangles) in enumerate(floors):
        for t in triangles:
            inside, y = covered(t, xs, zs)
            top = inside & (y >= high - 0.5)           # of two floors at one height the later in the file
            kind[top] = n
            high[top] = y[top]
    return kind, high


def cells(origin, width, height, floor, walls, patches=()):
    """The raw grid of a zone. `floor` and `walls` are [(kind name, triangles)]; `patches` are triangles of tall grass, placed. Returns
    dict(free, water, floor (kind name or None), heights, ledges {(x, z): character}, grass {(x, z)}), lists indexed [z][x]."""
    x0, z0 = origin[0] * CELL, origin[1] * CELL
    xs, zs = np.meshgrid(x0 + (np.arange(width * 4) + 0.5) * SAMPLE, z0 + (np.arange(height * 4) + 0.5) * SAMPLE)
    cx, cz = np.meshgrid(x0 + (np.arange(width) + 0.5) * CELL, z0 + (np.arange(height) + 0.5) * CELL)
    floors = [(k, t) for k, t in floor if k not in NOT_FLOOR]
    kind, _ = _layer(floors, xs, zs)
    at_kind, at_high = _layer(floors, cx, cz)
    sea, _ = _layer([(k, t) for k, t in floors if k in SEA], cx, cz)
    blocked = np.zeros(xs.shape, bool)
    for k, triangles in walls:
        if k in BLOCKING:
            p = _outline(triangles)
            ix = np.floor((p[:, 0] - x0) / SAMPLE).astype(int)
            iz = np.floor((p[:, 1] - z0) / SAMPLE).astype(int)
            on = (ix >= 0) & (ix < width * 4) & (iz >= 0) & (iz < height * 4)
            blocked[iz[on], ix[on]] = True

    def per_cell(a):
        return a.reshape(height, 4, width, 4).sum((1, 3))

    water = sea >= 0
    samples = (kind >= 0) & ~blocked & ~np.repeat(np.repeat(water, 4, 0), 4, 1)
    free = per_cell(samples) >= 8
    names, high = [], []
    for z in range(height):
        row, up = [], []
        for x in range(width):
            n = at_kind[z, x]
            if n < 0:                                   # the middle is bare: the kind most of the cell has
                here = kind[z * 4:z * 4 + 4, x * 4:x * 4 + 4]
                here = here[here >= 0]
                n = np.bincount(here).argmax() if len(here) else -1
            row.append(floors[n][0].replace('col_', '', 1) if n >= 0 else None)
            up.append(int(round(float(at_high[z, x]))) if at_kind[z, x] >= 0 else 0)
        names.append(row)
        high.append(up)
    return dict(samples=samples, free=free.tolist(), water=water.tolist(), floor=names, heights=high,
                ledges=ledges(origin, width, height, walls, high, names), grass=grass(origin, width, height, patches))


def ledges(origin, width, height, walls, heights, floor):
    """{(x, z): character}: the cells below the ledges' lines, each with the direction of its jump (towards the lower floor; where both
    sides lie level, south, or east). A ledge is a thin wall, and its two long faces, which may lie on two cell lines, are ONE ledge: a
    face that sees the floor drop says which cell and which way (the other, on a level line, would name a second cell beside it, and the
    game takes the first of two ledge cells in a row for a wall, BUG-5e1a7cac)."""
    faces = {}      # (axis the line runs, cell along it): [(where across it, the drop it sees, foot, way)]
    for kind, triangles in walls:
        if kind != 'col_jump':
            continue
        for t in triangles:
            p = t[:, [0, 2]]
            span = p.max(0) - p.min(0)
            along = int(np.argmax(span))                # 0: the line runs east-west
            if span[along] <= CELL / 2:                 # an end cap (a thin wall is 40 units across)
                continue
            across = 1 - along
            at = float(p[:, across].mean()) / CELL - origin[across]
            line = int(round(float(p[:, across].mean()) / CELL)) - origin[across]
            lo, hi = p[:, along].min() / CELL - origin[along], p[:, along].max() / CELL - origin[along]
            for i in range(max(0, math.floor(lo)), math.ceil(hi)):
                if not lo <= i + 0.5 <= hi:
                    continue
                before, after = [0, 0], [0, 0]
                before[along] = after[along] = i
                before[across], after[across] = line - 1, line
                if not all(0 <= c[0] < width and 0 <= c[1] < height and floor[c[1]][c[0]] for c in (before, after)):
                    continue
                up = heights[after[1]][after[0]] - heights[before[1]][before[0]]
                way = -1 if up > 0 else 1               # up after the line: jumped back towards `before`
                foot = before if way < 0 else after
                step = [0, 0]
                step[across] = way
                faces.setdefault((along, i), []).append((at, abs(up), (foot[0], foot[1]), LEDGES[tuple(step)]))
    out = {}
    for row in faces.values():
        row.sort()
        walls_of = []                                   # faces within half a cell are one thin wall's
        for f in row:
            if walls_of and f[0] - walls_of[-1][-1][0] <= 0.5:
                walls_of[-1].append(f)
            else:
                walls_of.append([f])
        for wall in walls_of:
            _, _, foot, way = max(wall, key=lambda f: f[1])      # the greatest drop; all level: the first line's
            out[foot] = way
    return out


def met_grass(found, walked, under, rows):
    """The grass cells a zone is written with: walked, under no terrace, and no ledge's (the game reads a grass cell as tall grass, so
    a ledge named here lost its jump)."""
    return sorted([list(c) for c in found if c in walked and c not in under and rows[c[1]][c[0]] not in '^v<>'])


def grass(origin, width, height, patches):
    """The cells whose middle a patch of tall grass covers."""
    if not len(patches):
        return set()
    cx, cz = np.meshgrid((origin[0] + np.arange(width) + 0.5) * CELL, (origin[1] + np.arange(height) + 0.5) * CELL)
    on = np.zeros(cx.shape, bool)
    for t in patches:
        on |= covered(t, cx, cz)[0]
    return {(int(x), int(z)) for z, x in zip(*np.nonzero(on))}


def blank(g, cells):
    """Takes the cells (x, z) out of a grid: no floor, nothing there."""
    for x, z in cells:
        g['free'][z][x] = g['water'][z][x] = False
        g['floor'][z][x], g['heights'][z][x] = None, 0
        g['samples'][z * 4:z * 4 + 4, x * 4:x * 4 + 4] = False
        g['ledges'].pop((x, z), None)
        g['grass'].discard((x, z))


def fill(g, other):
    """Where a zone's own collision has no floor, takes the cell of `other`, a neighbour's read over the same box: Let's Go's packs
    reach past their boxes, and part of a zone's ground can lie in the pack beside it."""
    for z, row in enumerate(g['floor']):
        for x, kind in enumerate(row):
            if kind is None and other['floor'][z][x] is not None:
                for key in ('free', 'water', 'floor', 'heights'):
                    g[key][z][x] = other[key][z][x]
                g['samples'][z * 4:z * 4 + 4, x * 4:x * 4 + 4] = other['samples'][z * 4:z * 4 + 4, x * 4:x * 4 + 4]
                if (x, z) in other['ledges']:
                    g['ledges'][(x, z)] = other['ledges'][(x, z)]


def reach(grids, frames, seeds):
    """{zone: set of (x, z)}: the cells one can come to from `seeds` [(zone, x, z)], points in a zone's cells. The raster of an area's zones is flooded as one
    piece (so joins carry it, and the inside of a house, ringed by its outline, is never come to); a cell is come to when half its
    samples are. A ledge is no wall, so it is passed over. `grids` {zone: cells()}, `frames` {zone: dict(area, origin, width, height)}."""
    seen = {zone: set() for zone in grids}
    def piece(z):                                   # rooms of one folder have frames that may lie over one another: each alone
        return (frames[z]['area'], '' if frames[z].get('joins', True) else z)

    for area in sorted({piece(z) for z in grids}):
        zones = [z for z in grids if piece(z) == area]
        x0 = min(frames[z]['origin'][0] for z in zones)
        z0 = min(frames[z]['origin'][1] for z in zones)
        wide = max(frames[z]['origin'][0] + frames[z]['width'] for z in zones) - x0
        deep = max(frames[z]['origin'][1] + frames[z]['height'] for z in zones) - z0
        canvas = np.zeros((deep * 4 + 2, wide * 4 + 2), bool)          # a shut border all round
        corner = {}
        for z in zones:
            ox, oz = (frames[z]['origin'][0] - x0) * 4 + 1, (frames[z]['origin'][1] - z0) * 4 + 1
            corner[z] = (ox, oz)
            part = grids[z]['samples']
            canvas[oz:oz + part.shape[0], ox:ox + part.shape[1]] |= part
        stride = canvas.shape[1]
        todo = []
        for zone, x, y in seeds:
            if zone in corner:
                ox, oz = corner[zone]
                # the one sample under the point, or the nearest open one: a whole cell could reach into a house its front runs through
                px, py = ox + int(x * 4), oz + int(y * 4)
                near = sorted(((i * i + j * j, py + j, px + i) for j in range(-6, 7) for i in range(-6, 7)
                               if 0 <= py + j < canvas.shape[0] and 0 <= px + i < stride and canvas[py + j, px + i]))
                if near:
                    todo.append(near[0][1] * stride + near[0][2])
        shut = bytearray((~canvas).ravel().tobytes())
        come = np.zeros(canvas.size, bool)
        while todo:
            i = todo.pop()
            if not shut[i]:
                shut[i] = 1
                come[i] = True
                todo += (i - 1, i + 1, i - stride, i + stride)
        come = come.reshape(canvas.shape)
        for z in zones:
            ox, oz = corner[z]
            h, w = frames[z]['height'], frames[z]['width']
            count = (come[oz:oz + h * 4, ox:ox + w * 4] & grids[z]['samples']).reshape(h, 4, w, 4).sum((1, 3))
            seen[z] = {(int(x), int(y)) for y, x in zip(*np.nonzero(count >= 8))}
    return seen


def landed(grids, frames, walked, stood):
    """{zone: cells} more that are walked: the piece of ground a story Pokemon of Let's Go stands on, not come to, when some cell of it
    lies beside water that joins, over water only, water beside a walked cell (a surfer lands on it; D-1727). `stood`: [(zone, x, z)]."""
    sides, out = ((0, 1), (0, -1), (1, 0), (-1, 0)), {}
    for zone, x, y in stood:
        g = grids[zone]
        water = lambda c: 0 <= c[1] < len(g['water']) and 0 <= c[0] < len(g['water'][c[1]]) and bool(g['water'][c[1]][c[0]])
        if (int(x), int(y)) in walked[zone]:
            continue
        piece = {c for c in reach(grids, frames, [(zone, x, y)])[zone] if c not in walked[zone] and not water(c)}
        if (int(x), int(y)) not in piece:
            continue
        todo = [n for c in piece for n in ((c[0] + dx, c[1] + dz) for dx, dz in sides) if water(n)]
        seen, ashore = set(todo), False
        while todo and not ashore:
            c = todo.pop()
            for n in ((c[0] + dx, c[1] + dz) for dx, dz in sides):
                if n in walked[zone] and not water(n):
                    ashore = True
                elif water(n) and n not in seen:
                    seen.add(n)
                    todo.append(n)
        if ashore:
            out.setdefault(zone, set()).update(piece)
    return out


def write_rows(grid, walked):
    """(cells, floor_kinds, floor) as FORM.md writes them: a free cell that is not in `walked` is blocked."""
    kinds = sorted({k for row in grid['floor'] for k in row if k})
    keys = dict(zip(kinds, string.ascii_letters))
    out, floor = [], []
    for z, row in enumerate(grid['floor']):
        line = ''
        for x, k in enumerate(row):
            if grid['water'][z][x]:
                line += '~'
            elif (x, z) in grid['ledges']:
                line += grid['ledges'][(x, z)]
            elif (x, z) in walked:
                line += '.'
            else:
                line += '#' if k else ' '
        out.append(line)
        floor.append(''.join(keys[k] if k else ' ' for k in row))
    return out, {v: k for k, v in keys.items()}, floor
