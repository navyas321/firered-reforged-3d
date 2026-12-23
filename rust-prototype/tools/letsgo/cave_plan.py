"""A cave's floor planned once from FireRed's cells (reports/design-cave-floors-1222.md, D-1352). `plan` says each cell's kind, the levels, each
level's height and each cell's top; `lay` (next) is the one writer of the floor. Let's Go's model gives a level its height and the cave its
pictures, and keeps its own floor where it draws a level whole."""
import math
import os
import re
import statistics

import scenery_kinds
import cave_marks
import stand_in
from PIL import Image
import terrain
import tile_clip
import world_fit

MB_ICE, MB_THIN_ICE, MB_ROCK_STAIRS = 0x23, 0x26, 0x2A
LEDGE_DROPS = {0x38: (1, 0), 0x39: (-1, 0), 0x3A: (0, -1), 0x3B: (0, 1)}
# the one-way edges (MB_IMPASSABLE_EAST, WEST, NORTH, SOUTH): the side of the cell that does not join
BLOCKED_SIDE = {0x30: (1, 0), 0x31: (-1, 0), 0x32: (0, -1), 0x33: (0, 1)}
LEVEL_KINDS = ('floor', 'ice', 'shaft', 'pit')
FLIGHT_CLIMB, FLIGHT_SET = 0.5, 1.0      # a flight's north level stands this far over its south one, else it is set that far over it
LEDGE_CLIMB, LEDGE_SET = 0.25, 0.5       # the same for a ledge's upper side
KEPT_SHARE, KEPT_TOL = 0.9, 0.05         # a level this share of whose cells Let's Go draws whole this near its height keeps that floor there
SIDES = ((0, -1), (1, 0), (0, 1), (-1, 0))
OPENING_END = -0.1        # D-1353: a ladder's opening is the north part of its cell and ends this far north of the cell's middle
BODY_HALF = 0.25          # half the width of the body standing on a ladder's cell, which the ladder never meets


class CavePlanError(Exception):
    """FireRed's flights and ledges ask for an order of levels that contradicts itself."""


def kinds(fm):
    """{(x, z): kind} by FireRed alone."""
    t, b = fm['tiles'], fm['behaviors']
    w, h = len(t[0]), len(t)
    ways = stand_in.opened(fm, stand_in.warp_looks(fm))
    wet = stand_in.cave_water(fm)      # FireRed's water, the currents it draws on floor tiles among it
    out = {}
    for z in range(h):
        for x in range(w):
            mb = b[z * w + x]
            if (x, z) in ways:
                k = 'way out'
            elif (x, z) in wet:
                k = 'water'
            elif mb == stand_in.MB_FALL_WARP:
                k = 'pit'
            elif mb == stand_in.MB_LADDER:
                k = 'shaft'
            elif mb == MB_ROCK_STAIRS:
                k = 'ramp'
            elif mb in LEDGE_DROPS:
                k = 'ledge'
            elif t[z][x] == 'X':
                k = 'floor' if stand_in.made_rock(fm, x, z) else 'rock'      # a boulder or rubble stands on floor (sevii-cave-things)
            else:
                k = {MB_ICE: 'ice', MB_THIN_ICE: 'thin ice'}.get(mb, 'floor')
            out[(x, z)] = k
    return out


def levels(fm, kind):
    """({cell: level number}, how many): the level cells joined side by side at one elevation with no one-way edge between. A cell of
    elevation 0 (or 15, FireRed's any) belongs to the level it touches."""
    w, b = len(fm['tiles'][0]), fm['behaviors']
    elevation = lambda c: fm['cells'][c[1] * w + c[0]] >> 12
    joins = lambda a, c, d: BLOCKED_SIDE.get(b[a[1] * w + a[0]]) != d and BLOCKED_SIDE.get(b[c[1] * w + c[0]]) != (-d[0], -d[1])
    cells = sorted((c for c, k in kind.items() if k in LEVEL_KINDS or k == 'thin ice'), key=lambda c: (c[1], c[0]))
    any_ = {c for c in cells if elevation(c) in (0, 15)}
    out, n = {}, 0

    def flood(start, take):
        stack = [start]
        while stack:
            a = stack.pop()
            for d in SIDES:
                c = (a[0] + d[0], a[1] + d[1])
                if c not in out and take(c) and joins(a, c, d):
                    out[c] = out[a]
                    stack.append(c)

    for c in cells:
        if c not in out and c not in any_:
            out[c] = n
            n += 1
            flood(c, lambda q, e=elevation(c): q in kind and (kind[q] in LEVEL_KINDS or kind[q] == 'thin ice') and elevation(q) == e)
    grew = True
    while grew:
        grew = False
        for c in sorted(any_ - set(out), key=lambda c: (c[1], c[0])):
            for d in SIDES:
                q = (c[0] + d[0], c[1] + d[1])
                if q in out and joins(c, q, d):
                    out[c] = out[q]
                    grew = True
                    break
    for c in sorted(any_ - set(out), key=lambda c: (c[1], c[0])):      # cells of no elevation that touch no level are one of their own
        if c not in out:
            out[c] = n
            n += 1
            flood(c, lambda q: q in any_)
    return out, n


def flights(kind):
    """[(x, z_north, z_south)]: each run of ramp cells in a column. A flight climbs north."""
    out, done = [], set()
    for x, z in sorted(c for c, k in kind.items() if k == 'ramp'):
        if (x, z) in done:
            continue
        z0 = z
        while kind.get((x, z0 - 1)) == 'ramp':
            z0 -= 1
        z1 = z0
        while kind.get((x, z1 + 1)) == 'ramp':
            z1 += 1
        done |= {(x, k) for k in range(z0, z1 + 1)}
        out.append((x, z0, z1))
    return out


def order(fm, kind, level):
    """[(low level, high level, the climb asked, the climb set)] of the flights and the ledges that join two levels."""
    w = len(fm['tiles'][0])
    out = []
    for x, z0, z1 in flights(kind):
        low, high = level.get((x, z1 + 1)), level.get((x, z0 - 1))
        if low is not None and high is not None and low != high:
            out.append((low, high, FLIGHT_CLIMB, FLIGHT_SET))
    for (x, z), k in sorted(kind.items()):
        if k == 'ledge':
            dx, dz = LEDGE_DROPS[fm['behaviors'][z * w + x]]
            low, high = level.get((x + dx, z + dz)), level.get((x - dx, z - dz))
            if low is not None and high is not None and low != high:
                out.append((low, high, LEDGE_CLIMB, LEDGE_SET))
    return out


def heights(fm, level, count, asked, hint=None):
    """[height a level]: the median of the hint at its cells' middles (0 without one), then FireRed's order put over it, lowest first."""
    cells = [[] for _ in range(count)]
    for c, n in level.items():
        cells[n].append(c)
    out = []
    for own in cells:
        said = [y for y in (hint(x, z) for x, z in own) if y is not None] if hint else []
        out.append(round(statistics.median(said), 3) if said else 0.0)
    for _ in range(count + 1):
        moved = False
        for low, high, climb, put in sorted(asked, key=lambda a: (out[a[0]], a)):
            if out[high] - out[low] < climb - 1e-9:
                out[high] = round(out[low] + put, 3)
                moved = True
        if not moved:
            return out
    raise CavePlanError(f"{fm.get('id')}: the flights and ledges ask for a level above itself: {asked}")


def ladder_place(cell, depth):
    """(x, z) of the middle of a ladder `depth` deep on `cell`: on the north edge of the cell (of its opening), and north of the body that stands there (D-1353)."""
    return float(cell[0]), round(min(cell[1] - 0.5, cell[1] - BODY_HALF - 0.01 - depth / 2), 3)


def floor_of(mid):
    """The floor a map's name says (`_2f` is 2, `_b1f` is -1), or None."""
    m = re.search(r'_(b?)(\d+)f(?=_|$)', mid or '')
    return None if not m else (-int(m[2]) if m[1] else int(m[2]))


def up_ladders(fm):
    """The ladder cells whose warp leads to a higher floor: a ladder that only goes up (D-1353). A warp whose floor cannot be told from the names is not one."""
    own, w = floor_of(fm.get('id')), len(fm['tiles'][0])
    out = []
    for wp in fm.get('warps', ()):
        x, z = wp['at']
        there = floor_of(wp.get('map'))
        if own is not None and there is not None and there > own and fm['behaviors'][z * w + x] == stand_in.MB_LADDER:
            out.append((x, z))
    return out


def filled(grid):
    """`grid` with each sample nobody walks at the height of the nearest walked one (0 where the map has none): what walls and pond beds stand on."""
    out = [row[:] for row in grid]
    todo = [(j, i) for j, row in enumerate(out) for i, v in enumerate(row) if v is not None]
    for j, i in todo:
        for dj, di in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            if 0 <= j + dj < len(out) and 0 <= i + di < len(out[0]) and out[j + dj][i + di] is None:
                out[j + dj][i + di] = out[j][i]
                todo.append((j + dj, i + di))
    return [[0.0 if v is None else v for v in row] for row in out]


def plan(fm, hint=None, own=None, up=()):
    """The floor of one cave: dict(kind, level, height, top, kept). `hint(x, z)`: the model's floor height at a cell's middle, or None. `own(x, z, y)`:
    whether the model draws that cell whole within KEPT_TOL of y. `top`: {cell: (the height at its north edge, at its south edge)} for every cell that
    has a top (rock, water, a shaft and a pit have none). `kept`: the cells that keep the model's floor, on the cell lines."""
    kind = kinds(fm)
    ladders = sorted(c for c, k in kind.items() if k == 'shaft')
    for c in ladders:      # a ladder that only goes up has no opening: its cell is floor
        if c in set(up):
            kind[c] = 'floor'
    level, count = levels(fm, kind)
    height = heights(fm, level, count, order(fm, kind, level), hint)
    top = {c: (height[n], height[n]) for c, n in level.items() if kind[c] not in ('shaft', 'pit')}
    for x, z0, z1 in flights(kind):
        low, high = level.get((x, z1 + 1)), level.get((x, z0 - 1))
        south = height[low] if low is not None else (height[high] - FLIGHT_SET if high is not None else 0.0)
        north = height[high] if high is not None else south + FLIGHT_SET
        step = (north - south) / (z1 - z0 + 1)
        for z in range(z0, z1 + 1):
            top[(x, z)] = (round(south + step * (z1 - z + 1), 3), round(south + step * (z1 - z), 3))
    w = len(fm['tiles'][0])
    for (x, z), k in kind.items():
        if k == 'ledge':
            dx, dz = LEDGE_DROPS[fm['behaviors'][z * w + x]]
            low, high = level.get((x + dx, z + dz)), level.get((x - dx, z - dz))
            if high is None and low is None:
                continue
            y = height[high] if high is not None else height[low] + LEDGE_SET
            if low == high:
                y += LEDGE_CLIMB
            top[(x, z)] = (round(y, 3), round(y, 3))
        elif k == 'way out':
            near = [level[q] for q in ((x + dx, z + dz) for dx, dz in SIDES) if q in level]
            if near:
                top[(x, z)] = (height[near[0]], height[near[0]])
    kept = set()
    if own:
        for n in range(count):
            flat = [c for c, m in level.items() if m == n and c in top]
            whole = [c for c in flat if own(c[0], c[1], height[n])]
            if flat and len(whole) >= KEPT_SHARE * len(flat):
                kept |= set(whole)
    return dict(kind=kind, level=level, height=height, top=top, kept=kept, ladders=ladders)


FALL_ROW = 0.5      # BUG-323b9b2b: how far the water falls for each row of FireRed's waterfall (six rows are six terraces)


def falls(fm):
    """BUG-323b9b2b: every fall of the map (the joined cells of behaviour MB_WATERFALL) that parts the water above it, to the north, from what lies south:
    [dict(cells, upper, north, south, rows, foot, head)], `upper` the cells one reaches from the fall's head without crossing a fall. A fall one walks round
    (something above it lies at or south of its first row) raises nothing."""
    import area_rules
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    fallen = {(x, z) for z in range(h) for x in range(w) if fm['behaviors'][z * w + x] == area_rules.MB_WATERFALL}
    out = []
    for group in sorted(area_rules.patches(fallen), key=min):
        z0, z1 = min(z for _, z in group), max(z for _, z in group)
        upper, queue = set(), [(x, z0 - 1) for x, z in group if z == z0]
        while queue:
            x, z = queue.pop()
            if (x, z) in upper or (x, z) in fallen or not (0 <= x < w and 0 <= z < h) or fm['tiles'][z][x] == 'X':
                continue
            upper.add((x, z))
            queue += [(x + a, z + b) for a, b in SIDES]
        if upper and all(z < z0 for _, z in upper):
            rows = z1 - z0 + 1
            out.append(dict(cells=group, upper=upper, north=z0 - 0.5, south=z1 + 0.5, rows=rows, foot=0.0, head=FALL_ROW * rows))
    return out


def open_falls(fm, ground):
    """The falls of an outdoor map that one walks round (`falls` raises none of them): no water lies higher than other water, but the cells are
    FireRed's falling water, not ground. Each group as a flat sheet of `wet_rules.write_fall`, at `ground(x, z)` of its first cell."""
    import area_rules
    raised_ = {c for f in falls(fm) for c in f['cells']}
    w = len(fm['tiles'][0])
    fallen = {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row) if c != 'X' and fm['behaviors'][z * w + x] == area_rules.MB_WATERFALL}
    out = []
    for group in sorted(area_rules.patches(fallen - raised_), key=min):
        z0, z1 = min(z for _, z in group), max(z for _, z in group)
        y = ground(*min(group))
        out.append(dict(cells=group, north=z0 - 0.5, south=z1 + 0.5, head=y, foot=y))
    return out


def wall_falls(fm, ground, high):
    """Falling water FireRed draws on blocked cells (a stream down a rock face): a sheet of `wet_rules.write_fall` standing on the face of each
    column, from `ground(x, z)` of the cell south of it up `high`, the wall's height."""
    import area_rules
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    face = {(x, z) for z in range(h) for x in range(w) if fm['tiles'][z][x] == 'X' and fm['behaviors'][z * w + x] == area_rules.MB_WATERFALL}
    out = []
    for x, z in sorted(face):
        if (x, z + 1) in face or z + 1 >= h or fm['tiles'][z + 1][x] == 'X':
            continue
        column, up = set(), z
        while (x, up) in face:
            column.add((x, up))
            up -= 1
        y = ground(x, z + 1)
        out.append(dict(cells=column, north=z + 0.52, south=z + 0.6, head=y + high, foot=y))
    return out


def raised(p, plans):
    """The plan `p` with the floor above each fall of `plans` at the fall's head (a copy); the foot is the level south of the fall."""
    top = dict(p['top'])
    for f in plans:
        for c in f['upper']:
            if c in top:
                top[c] = (round(top[c][0] + f['head'], 3), round(top[c][1] + f['head'], 3))
    return dict(p, top=top)


def fall_heights(fm, grid, plans, res=None):
    """The filled grid with each fall on the straight line from its head to its foot, and the walls beside it on one terrace a row (a copy)."""
    res = res or RES
    out = [row[:] for row in grid]
    for f in plans:
        for j, row in enumerate(out):
            z = (j + 0.5) / res - 0.5
            if not f['north'] <= z < f['south']:
                continue
            step = f['head'] * (f['south'] - 0.5 - int(z + 0.5) + 1) / f['rows']
            for i in range(len(row)):
                c = (i // res, j // res)
                if c in f['cells']:
                    row[i] = round(f['head'] * (f['south'] - z) / (f['south'] - f['north']), 3)
                elif fm['tiles'][c[1]][c[0]] == 'X':
                    row[i] = round(step, 3)
    return out


def same_heights(p, main):
    """Dunsparce Tunnel's two layouts are one place (BUG: review of #1697): `p`, the plan of another layout, takes the heights of `main`, the plan the height grid is made
    from, on every cell `main` has a top or a level for."""
    top = {c: main['top'].get(c, y) for c, y in p['top'].items()}
    height = list(p['height'])
    for c, n in sorted(p['level'].items()):
        if c in main['level']:
            height[n] = main['height'][main['level'][c]]
    return dict(p, top=top, height=height)


def rock_over(faces_, p):
    """`lay`'s `rock` from a cave model's own faces: how high Let's Go's rock behind side `side` of cell (x, z) begins: the lowest corner of its rock in the cell there
    that is not under the floor; None where the model has none there. The face under the wall goes up to it (design rule e, case 4)."""
    low = {}
    for m, t, _ in faces_:
        if scenery_kinds.kind((m or '').split('|')[0], True) == 'rock':
            for x, y, z in t:
                low.setdefault((int(math.floor(x + 0.5)), int(math.floor(z + 0.5))), set()).add(y)

    def over(x, z, side):
        floor = max(p['top'].get((x, z), (0.0, 0.0)))
        said = [y for y in low.get((x + side[0], z + side[1]), ()) if y >= floor - KEPT_TOL]
        return round(min(said), 3) if said else None
    return over


def thing_lift(p, grid, res, md, s, tx, tz, offset):
    """gf2glb.convert's `thing_lift` for a cave model: by how much (model units) the floor under (x, z) moved from the model's own to the plan's; 0 over a cell the
    plan gives no top and where the model draws no ground."""
    def lift(x, z):
        xt, zt = x * s + tx, z * s + tz
        i, j = int((xt + 0.5) * md['res']), int((zt + 0.5) * md['res'])
        if (int(math.floor(xt + 0.5)), int(math.floor(zt + 0.5))) not in p['top'] or not (0 <= j < len(md['holes']) and 0 <= i < len(md['holes'][j])) or md['holes'][j][i]:
            return 0.0
        return (terrain.sample(res, grid, xt, zt) - terrain.sample(md['res'], md['grid'], xt, zt) - offset) / s
    return lift


def stays(cave):
    """gf2glb.convert's `is_ground` for a planned cave: what is not moved with the floor: its ground and its walls (a boulder is a thing)."""
    return lambda name: terrain.is_ground(name, cave) or (scenery_kinds.kind(name, True) == 'rock' and not scenery_kinds.standing_piece(name))


def water_heights(fm, p, own_grid, res):
    """A terraced model cave's pools and falls laid into the plan's walked height (Seafoam). The rules read the model's OWN ground where nobody walks (a fall's foot
    with no pool is its bottom, not the nearest walked level: Seafoam B3F stopped the import there). Returns the grid."""
    import area_rules
    walked = grid_of(fm, p)
    seen = [[own_grid[j][i] if v is None else v for i, v in enumerate(row)] for j, row in enumerate(walked)]
    sea = {(x, z): 0.0 for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W'}
    pools = area_rules.cave_pools(fm, sea, lambda x, z: terrain.sample(res, seen, x, z))
    seen = area_rules.pool_floor(seen, res, pools)
    falls = area_rules.cave_fall_plan(fm, pools, {(x, z - 1): terrain.sample(res, seen, x, z - 1) for g in area_rules.cave_falls(fm) for x, z in g},
                                      lambda x, z: terrain.sample(res, seen, x, z))
    return area_rules.fall_grid(area_rules.pool_floor(filled(walked), res, pools), res, falls)


def row_maps(world):
    """The maps the plan takes: every map FireRed's header calls underground."""
    return sorted(m['id'] for m in (world.values() if isinstance(world, dict) else world) if m.get('map_type') == 'MAP_TYPE_UNDERGROUND')


RES = 4                   # samples (and floor quads) a cell's side
FOOT_REACH = 0.5          # a floor goes on under rock to the rock cell's middle
SHAFT_DARK = (12, 10, 8)      # the inside of a ladder's opening
UNDER = 0.1               # how far under the lowest shaft bottom the sheet under the whole map lies


def sample_height(p, c, i, j):
    """The top of sample (i, j) of cell `c` (0 to RES - 1, x then z): the cell's level, or on a ramp its tread (the line from the south
    edge to the north one at the sample's middle). None: no top."""
    if c not in p['top']:
        return None
    north, south = p['top'][c]
    return round(north + (south - north) * (j + 0.5) / RES, 3)


def grid_of(fm, p):
    """The walked height of every sample of the map as the plan has it (rows of samples), None where nobody walks. A shaft has no top but is walked (one arrives
    standing on a ladder's cell): it takes its level."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])

    def at(i, j):
        c = (i // RES, j // RES)
        if p['kind'][c] == 'shaft' and c in p['level']:
            return p['height'][p['level'][c]]
        return sample_height(p, c, i % RES, j % RES)

    return [[at(i, j) for i in range(w * RES)] for j in range(h * RES)]


HOLE_RADIUS, RIM_WIDE, RIM_HIGH, HOLE_SIDES = 0.36, 0.1, 0.04, 16      # sevii-cave-things: a hole one falls through (sides: four a cell side)


def round_hole(add, cx, cz, y, low, floor):
    """A fall cell: the floor (kind `floor`) whole round a round hole, a rock rim on its edge, dark sides and a dark bottom at `low`."""
    step = 4.0 / HOLE_SIDES      # round the cell's own edge, from the middle of its east side: the floor beside meets it point for point
    line = ([(0.5, k * step) for k in range(HOLE_SIDES // 8)] + [(0.5 - k * step, 0.5) for k in range(HOLE_SIDES // 4)] + [(-0.5, 0.5 - k * step) for k in range(HOLE_SIDES // 4)]
            + [(-0.5 + k * step, -0.5) for k in range(HOLE_SIDES // 4)] + [(0.5, -0.5 + k * step) for k in range(HOLE_SIDES // 8)])
    turn = [math.atan2(dz, dx) for dx, dz in line]
    turn.append(turn[0])
    at = lambda a, r, h: (cx + r * math.cos(a), h, cz + r * math.sin(a))
    sides = {a: (cx + dx, y, cz + dz) for a, (dx, dz) in zip(turn, line)}
    edge = sides.__getitem__
    out = HOLE_RADIUS + RIM_WIDE
    for a, b in zip(turn, turn[1:]):
        add(floor, [at(a, HOLE_RADIUS, y), edge(a), edge(b), at(b, HOLE_RADIUS, y)])
        add('wall_shaft', [at(a, HOLE_RADIUS, low), at(b, HOLE_RADIUS, low), at(b, HOLE_RADIUS, y), at(a, HOLE_RADIUS, y)])
        top = y + RIM_HIGH
        add('wall', [at(a, HOLE_RADIUS, top), at(b, HOLE_RADIUS, top), at(b, out, top), at(a, out, top)])
        add('wall', [at(a, HOLE_RADIUS, y), at(b, HOLE_RADIUS, y), at(b, HOLE_RADIUS, top), at(a, HOLE_RADIUS, top)])      # seen from the hole
        add('wall', [at(b, out, y), at(a, out, y), at(a, out, top), at(b, out, top)])      # seen from the floor
    for k in range(0, HOLE_SIDES, 2):
        add('floor_shaft', [(cx, low, cz), at(turn[k], HOLE_RADIUS, low), at(turn[k + 1], HOLE_RADIUS, low), at(turn[k + 2], HOLE_RADIUS, low)])


# D-1401: FireRed's thin ice is a dark oval with a slash across it: the same shape as cracks, lines in the cell's own units from its middle
CRACKS = (((-.26, .0), (-.2, -.2), (.02, -.28), (.2, -.2), (.28, .02), (.18, .22), (-.04, .28), (-.2, .18), (-.26, .0)),
          ((-.38, .36), (-.12, .1), (.0, .06), (.14, -.14), (.38, -.36)), ((.0, .06), (.12, .14)), ((-.12, .1), (-.16, -.06)))
CRACK_WIDE, CRACK_OVER, CRACK_DARK = 0.04, 0.012, (32, 92, 170)


def cracks(add, kind, cx, cz, y):
    """The crack lines of one cell of thin ice, each a narrow strip just over the floor at `y`."""
    for line in CRACKS:
        for (ax, az), (bx, bz) in zip(line, line[1:]):
            long_ = math.hypot(bx - ax, bz - az)
            nx, nz = -(bz - az) / long_ * CRACK_WIDE / 2, (bx - ax) / long_ * CRACK_WIDE / 2
            h = y + CRACK_OVER
            add(kind, [(cx + ax - nx, h, cz + az - nz), (cx + bx - nx, h, cz + bz - nz), (cx + bx + nx, h, cz + bz + nz), (cx + ax + nx, h, cz + az + nz)])


def wall_cells(kind, cells):
    """Which of `cells` are wall: rock cells beside rock or the map's edge. A lone blocked cell in open floor is a rock standing there, no wall."""
    return {c for c in cells if kind.get(c) == 'rock' and any(kind.get((c[0] + dx, c[1] + dz), 'rock') == 'rock' for dx, dz in SIDES)}


def faces(fm, p, rock=None, made=False, walls=()):
    """({kind: [quad]}, [(cell, side, height)] the sides beside water, for the banks rule). A quad is four (x, y, z) corners in order round it.
    Every sample of a top that is not kept is one floor quad; every side of every sample is one of the design's five cases. `rock(x, z, side)`:
    how high the model's rock stands over the line behind that side, or None. `made`: a made cave, whose wall stands on the cell line.
    `walls` (BUG-0b7aa320): the rock cells Let's Go's model leaves bare, each a made wall: its sides on the cell lines and a lid, a block in the
    cliff's picture (the fill stood a drum on each)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    kind, top = p['kind'], p['top']
    w_, h_ = w * RES, h * RES
    grid = [[sample_height(p, (i // RES, j // RES), i % RES, j % RES) for i in range(w_)] for j in range(h_)]     # the tops alone
    out, water = {}, []
    add = lambda k, q: out.setdefault(k, []).append(q)
    wall_height = 1.0

    def at(i, j):
        return grid[j][i] if 0 <= i < w * RES and 0 <= j < h * RES else None

    def flat(k, i, j, y, size=1.0 / RES):
        x0, z0 = i / RES - 0.5, j / RES - 0.5
        add(k, [(x0, y, z0), (x0 + size, y, z0), (x0 + size, y, z0 + size), (x0, y, z0 + size)])

    def upright(k, i, j, side, lo, hi, out_by=0.0):
        """The face on side `side` of sample (i, j), from lo to hi (a pair each: at the side's two ends), seen from the sample."""
        dx, dz = side
        x = i / RES - 0.5 + (0.5 + 0.5 * dx) / RES + dx * out_by
        z = j / RES - 0.5 + (0.5 + 0.5 * dz) / RES + dz * out_by
        a = (x - dz * 0.5 / RES, z + dx * 0.5 / RES)
        b = (x + dz * 0.5 / RES, z - dx * 0.5 / RES)
        add(k, [(a[0], lo, a[1]), (b[0], lo, b[1]), (b[0], hi, b[1]), (a[0], hi, a[1])])

    bottom = {}
    for c, k in kind.items():
        if k in ('shaft', 'pit', 'thin ice') and c in p['level']:
            bottom[c] = round(p['height'][p['level'][c]] - stand_in.SHAFT_DEPTH, 3)
    for c, y in sorted(bottom.items()):
        if kind[c] == 'shaft':
            continue
        if kind[c] == 'pit':
            round_hole(add, c[0], c[1], p['height'][p['level'][c]], y, 'floor')
            continue
        if kind[c] == 'thin ice':
            cracks(add, 'floor_thin_%d_%d_crack' % c, c[0], c[1], p['height'][p['level'][c]])
        add('wall2', [(c[0] + dx, y, c[1] + dz) for dx, dz in ((-.5, -.5), (.5, -.5), (.5, .5), (-.5, .5))])
    for j in range(h * RES):
        for i in range(w * RES):
            y, c = grid[j][i], (i // RES, j // RES)
            if y is None:
                continue
            kept = c in p['kept']
            if not kept:
                flat('floor_thin_%d_%d' % c if kind[c] == 'thin ice' else 'floor_ice' if kind[c] == 'ice' else 'floor_patch' if stand_in.floor_patch(fm, *c) else 'floor', i, j, y)
            for side in SIDES:
                dx, dz = side
                n = (i + dx, j + dz)
                q = (n[0] // RES, n[1] // RES)
                ny = at(*n)
                if kind.get(q) == 'shaft' and q in p['level']:      # the shaft's own faces close its opening; over its floor the two meet
                    level_y = p['height'][p['level'][q]]
                    if y - level_y > 1e-6:
                        upright('wall', i, j, side, level_y, y)
                elif ny is not None:
                    if y - ny > 1e-6 or (q in p['kept'] and ny - y > 1e-6):
                        upright('wall', i, j, side, ny, y)
                elif kind.get(q) == 'pit' and q in bottom:      # the round hole has its own sides; the floor goes on at its level to the cell's edge
                    level_y = p['height'][p['level'][q]]
                    if y - level_y > 1e-6:
                        upright('wall', i, j, side, level_y, y)
                elif q in bottom:
                    upright('wall', i, j, side, bottom[q], y)
                elif kind.get(q) == 'water':
                    water.append((c, side, y))
                elif q in walls:       # the made wall's own side closes it
                    continue
                else:       # rock, or the map's edge
                    if made or kept:
                        continue
                    steps = int(FOOT_REACH * RES)
                    for s_ in range(1, steps + 1):
                        flat('floor', i + dx * s_, j + dz * s_, y)
                    over = rock(c[0], c[1], side) if rock else None
                    upright('wall', i, j, side, y, over if over is not None and over > y else y + wall_height, out_by=FOOT_REACH)
    for x, z in cave_marks.dent_cells(fm):       # cave-floor-marks: FireRed's round grey dents, laid on the floor
        if (x, z) in p['level']:
            cave_marks.dents(add, x, z, p['height'][p['level'][(x, z)]])
    for c, low in sorted(bottom.items()):
        if kind[c] != 'shaft':
            continue
        cx, cz = c
        y, end = p['height'][p['level'][c]], round(cz + OPENING_END, 3)
        xs = [cx - 0.5 + k / RES for k in range(RES + 1)]
        for x0, x1 in zip(xs, xs[1:]):
            for z0, z1 in ((end, cz), (cz, cz + 0.25), (cz + 0.25, cz + 0.5)):       # the floor goes on over the south part
                add('floor', [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)])
            # the inside of the opening is dark, as the game's own shaft is (lost-cave-ladder: in the rock pictures it was a lit board under RED's feet)
            add('floor_shaft', [(x0, low, cz - 0.5), (x1, low, cz - 0.5), (x1, low, end), (x0, low, end)])       # the opening's bottom
            add('wall_shaft', [(x1, low, cz - 0.5), (x0, low, cz - 0.5), (x0, y, cz - 0.5), (x1, y, cz - 0.5)])      # its north side, facing south
            add('wall_shaft', [(x0, low, end), (x1, low, end), (x1, y, end), (x0, y, end)])                          # its south side, under the floor's edge
        for z0, z1 in ((cz - 0.5, cz - 0.25), (cz - 0.25, end)):
            add('wall_shaft', [(cx - 0.5, low, z0), (cx - 0.5, low, z1), (cx - 0.5, y, z1), (cx - 0.5, y, z0)])
            add('wall_shaft', [(cx + 0.5, low, z1), (cx + 0.5, low, z0), (cx + 0.5, y, z0), (cx + 0.5, y, z1)])
    lowest = min([v for row in grid for v in row if v is not None] + list(bottom.values()) + [0.0])
    walked = {c: p['height'][n] for c, n in p['level'].items()}
    lid = {c: max([walked[(c[0] + dx, c[1] + dz)] for dx in (-1, 0, 1) for dz in (-1, 0, 1) if (c[0] + dx, c[1] + dz) in walked] or list(walked.values()) or [0.0]) + wall_height
           for c in walls}
    for c, high in sorted(lid.items()):
        x, z = c
        add('wall', [(x - 0.5, high, z - 0.5), (x + 0.5, high, z - 0.5), (x + 0.5, high, z + 0.5), (x - 0.5, high, z + 0.5)])
        for dx, dz in SIDES:
            q = (x + dx, z + dz)
            if not (0 <= q[0] < w and 0 <= q[1] < h):
                continue
            for k in range(RES):       # seen from the neighbour: its samples along the shared line
                i = q[0] * RES + (k if not dx else 0 if dx > 0 else RES - 1)
                j = q[1] * RES + (k if not dz else 0 if dz > 0 else RES - 1)
                under = lid[q] if q in lid else grid[j][i] if grid[j][i] is not None else lowest
                if high - under > 1e-6:
                    upright('wall', i, j, (-dx, -dz), under, high)
    add('top', [(-0.5, round(lowest - UNDER, 3), -0.5), (-0.5, round(lowest - UNDER, 3), h - 0.5), (w - 0.5, round(lowest - UNDER, 3), h - 0.5),
                (w - 0.5, round(lowest - UNDER, 3), -0.5)])
    return out, water


def lay(out, mid, fm, p, looks, rock=None, made=False, walls=()):
    """The one writer of a cave's floor: `<mid>_floor.glb` in `out` and the grid of every walked sample. `looks`: dict(floor=(png, rate),
    cliff=(png, rate)). Returns (the grid, the sides beside water, the file's path)."""
    made_faces_, water = faces(fm, p, rock, made, walls)
    pictures, rates = {}, {}
    for k in made_faces_:
        picture = looks['floor'] if k.startswith('floor') else looks['cliff']
        pictures[k], rates[k] = picture
        if k == 'floor_ice' or (k.startswith('floor_thin_') and not k.endswith('_crack')):
            pictures[k] = ice_picture(os.path.join(out, '%s_floor_ice.png' % mid), fm, pictures[k])
        if k == 'floor_patch':
            pictures[k] = patch_picture(os.path.join(out, '%s_floor_patch.png' % mid), fm, pictures[k])
        if k in ('floor_dent', 'floor_dent_rim'):
            shade = cave_marks.DENT_SHADE if k == 'floor_dent' else cave_marks.RIM_SHADE
            pictures[k] = shaded_picture(os.path.join(out, '%s_%s.png' % (mid, k)), pictures[k], shade)
        if k.endswith('_crack'):
            pictures[k] = os.path.join(out, 'ice_crack.png')
            stand_in.save_picture(Image.new('RGB', (4, 4), CRACK_DARK), pictures[k])
        if k.endswith('_shaft'):
            pictures[k] = os.path.join(out, 'shaft_dark.png')
            stand_in.save_picture(Image.new('RGB', (4, 4), SHAFT_DARK), pictures[k])
    path = os.path.join(out, '%s_floor.glb' % mid)
    grid = grid_of(fm, p)
    on = filled(grid)
    stand_in.write_faces(path, made_faces_, pictures, rates, foot=stand_in.foot_of(lambda x, z: terrain.sample(RES, on, x, z)))
    return grid, water, path


def ice_picture(path, fm, floor):
    """cave-ice (Icefall Cave): FireRed's ice cells wear the floor's picture in the colour FireRed draws its ice in (its light and shade kept);
    the floor's own picture where the table holds no ice colour for this map."""
    import import_letsgo_rooms as rooms
    import tile_colour
    want = tile_colour.cave_rgb(rooms.PROTO, fm.get('id', '')).get('ice')
    return stand_in.tinted(floor, want, path) if want else floor


def patch_picture(path, fm, floor):
    """sevii-cave-things: the floor's picture `floor` in the tint of FireRed's patch: each colour by how FireRed's patch stands to its plain floor."""
    import import_letsgo_rooms as rooms
    import tile_colour
    w = len(fm['tiles'][0])
    cells = [(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch != 'X']
    patch = [c for c in cells if stand_in.floor_patch(fm, *c)]
    plain = [c for c in cells if not stand_in.floor_patch(fm, *c)]
    usual = lambda cs: statistics.mode([fm['cells'][z * w + x] & 0x3ff for x, z in cs])
    table = tile_colour.patch_rgb(rooms.PROTO, fm.get('id', ''))
    if table:      # cave-floor-marks: the colours of the patch's middle tile and of the floor round it
        rgb = [table['patch'], table['plain']]
    else:
        rgb = [tile_colour.metatile_rgb(rooms.PROTO, fm['tilesets'], usual(cs)) if cs else None for cs in (patch, plain)]
    tint = [a / max(b, 1e-3) for a, b in zip(*rgb)] if all(rgb) else (0.75, 0.66, 0.5)
    return shaded_picture(path, floor, tint)


def shaded_picture(path, floor, tint):
    """The picture `floor`, each channel by its share of `tint`, written to `path`."""
    img = stand_in.picture_rgba(floor).convert('RGB')
    stand_in.save_picture(Image.merge('RGB', [band.point(lambda v, t=t: min(255, round(v * t))) for band, t in zip(img.split(), tint)]), path)
    return path


def own_floor(p_of, res, grid, holes, offset):
    """`plan`'s `own`: whether the model draws cell (x, z) whole within KEPT_TOL of y (`grid`: the model's heights in samples, `holes` where it draws none)."""
    def own(x, z, y):
        return all(not holes[j][i] and abs(grid[j][i] + offset - y) <= KEPT_TOL for j in range(z * res, (z + 1) * res) for i in range(x * res, (x + 1) * res))
    return own


def bands(p):
    """{cell: (from, to)}: the heights over a planned cell the model's rock and ground are cut away in (None: from any depth). A kept cell keeps the floor the
    model draws there; a shaft and a pit are cut at any depth too, the plan makes their sides and bottom."""
    out = {}
    for c, k in p['kind'].items():
        if c in p['top']:
            out[c] = (max(p['top'][c]) + KEPT_TOL if c in p['kept'] else None, max(p['top'][c]) + world_fit.HEAD)
        elif k in ('shaft', 'pit', 'thin ice') and c in p['level']:
            out[c] = (None, p['height'][p['level'][c]] + world_fit.HEAD)
    # nothing of the model's ground or rock stands over water: its sheets over a pool go from just above the shore up (what lies under is the bed)
    shore = {c: p['height'][n] for c, n in p['level'].items()}
    edge = sorted(shore)
    while edge:
        next_ = {}
        for x, z in edge:
            for dx, dz in SIDES:
                c = (x + dx, z + dz)
                if p['kind'].get(c) == 'water' and c not in shore:
                    next_[c] = max(next_.get(c, shore[(x, z)]), shore[(x, z)])
        shore.update(next_)
        edge = sorted(next_)
    for c, k in p['kind'].items():
        if k == 'water' and c in shore:
            out[c] = (shore[c] + KEPT_TOL, shore[c] + world_fit.HEAD)
    return out


def _clip_y(poly, ys, bound, keep_above):
    """`poly` ((x, z, bary)) cut at height `bound`: the height of a point is its barycentric mix of the corners' heights `ys`."""
    out = []
    for k, a in enumerate(poly):
        b = poly[(k + 1) % len(poly)]
        da, db = (sum(w * y for w, y in zip(v[2], ys)) - bound for v in (a, b))
        if not keep_above:
            da, db = -da, -db
        if da >= 0:
            out.append(a)
        if (da > 0 and db < 0) or (da < 0 and db > 0):
            t = da / (da - db)
            out.append((a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]), tuple(a[2][q] + t * (b[2][q] - a[2][q]) for q in range(3))))
    return out if len(out) >= 3 else []


def cut_pieces(corners, band):
    """The triangle `corners` ((x, y, z) in tiles) less its parts over the cells of `band` (bands): None when nothing of it goes, else polygons of barycentric
    weights (gf2glb.convert's `cut`). A face that stands on a cell line is left whole: it is the side of the rock beside the floor."""
    for axis in (0, 2):
        line = corners[0][axis] - 0.5
        if abs(line - round(line)) < 1e-4 and all(abs(c[axis] - corners[0][axis]) < 1e-4 for c in corners):
            return None
    ys = [c[1] for c in corners]
    whole = [(c[0], c[2], tuple(1.0 if q == k else 0.0 for q in range(3))) for k, c in enumerate(corners)]
    cell = lambda v: int(math.floor(v + 0.5))
    lo = [min(c[a] for c in corners) for a in (0, 2)]
    hi = [max(c[a] for c in corners) for a in (0, 2)]
    span = [range(cell(lo[a] + 1e-6), cell(hi[a] - 1e-6) + 1) if hi[a] - lo[a] > 2e-6 else range(cell(lo[a]), cell(lo[a]) + 1) for a in (0, 1)]
    cells = [(x, z) for x in span[0] for z in span[1]]
    if not any(c in band and min(ys) < band[c][1] and (band[c][0] is None or max(ys) > band[c][0]) for c in cells):
        return None
    pieces = []
    for x, z in cells:
        poly = tile_clip._clip_polygon(whole, ((0, x - 0.5, True), (0, x + 0.5, False), (1, z - 0.5, True), (1, z + 0.5, False)))
        if not poly:
            continue
        if (x, z) not in band:
            pieces.append(poly)
            continue
        low, high = band[(x, z)]
        pieces.append(_clip_y(poly, ys, high, True))
        if low is not None:
            pieces.append(_clip_y(poly, ys, low, False))
    return [[v[2] for v in poly] for poly in pieces if poly]


def model_cut(p, scale, tx, tz, dy):
    """gf2glb.convert's `cut` for a cave model at (tx, tz) cells whose heights move by `dy`: its rock and ground over the planned cells goes, from under the
    floor to head height (design 3h). Nothing is bent and nothing is judged by its middle."""
    band = bands(p)

    def cut(name, corners):
        if not (terrain.is_ground(name, True) or scenery_kinds.kind(name, True) == 'rock'):
            return None
        return cut_pieces([(x * scale + tx, y * scale + dy, z * scale + tz) for x, y, z in corners], band)

    cut.heights = True
    return cut


def model_looks(faces_glb, fm, work, tag):
    """dict(floor=(png, rate), cliff=(png, rate)) from a cave model's own faces (the whole model converted at its place in `faces_glb`): the floor is the
    picture its up faces wear on most walked ground, the cliff its own rock (stand_in.cave_cliff_looks)."""
    faces = stand_in.glb_faces(faces_glb)
    kind = kinds(fm)
    area = {}
    for m, t, _ in faces:
        if terrain.tri_normal_y(t) > 0.7:
            c = (int(math.floor(sum(v[0] for v in t) / 3 + 0.5)), int(math.floor(sum(v[2] for v in t) / 3 + 0.5)))
            if kind.get(c) == 'floor':
                u, v = [t[1][q] - t[0][q] for q in (0, 2)], [t[2][q] - t[0][q] for q in (0, 2)]
                area[m] = area.get(m, 0.0) + abs(u[0] * v[1] - u[1] * v[0]) / 2
    cliff = stand_in.cave_cliff_looks([(m, t) for m, t, _ in faces])['wall']
    out = {}
    for key, order_ in (('floor', sorted(area, key=lambda m: (-area[m], m))), ('cliff', [cliff])):
        for m in order_:
            png = stand_in.material_picture(faces_glb, m, os.path.join(work, '%s_%s.png' % (tag, key)))
            if png is not None:
                out[key] = (png, stand_in.picture_rate(faces, m))
                break
        else:
            raise stand_in.SeviiError(f"{fm.get('id')}: the cave's model has no {key} picture")
    return out
