"""A cave's floor planned once from FireRed's cells (reports/design-cave-floors-1222.md, D-1352). `plan` says each cell's kind, the levels, each
level's height and each cell's top; `lay` (next) is the one writer of the floor. Let's Go's model gives a level its height and the cave its
pictures, and keeps its own floor where it draws a level whole."""
import statistics

import stand_in

MB_ICE, MB_THIN_ICE, MB_ROCK_STAIRS = 0x23, 0x26, 0x2A
LEDGE_DROPS = {0x38: (1, 0), 0x39: (-1, 0), 0x3A: (0, -1), 0x3B: (0, 1)}
# the one-way edges (MB_IMPASSABLE_EAST, WEST, NORTH, SOUTH): the side of the cell that does not join
BLOCKED_SIDE = {0x30: (1, 0), 0x31: (-1, 0), 0x32: (0, -1), 0x33: (0, 1)}
LEVEL_KINDS = ('floor', 'ice', 'shaft', 'pit')
FLIGHT_CLIMB, FLIGHT_SET = 0.5, 1.0      # a flight's north level stands this far over its south one, else it is set that far over it
LEDGE_CLIMB, LEDGE_SET = 0.25, 0.5       # the same for a ledge's upper side
KEPT_SHARE, KEPT_TOL = 0.9, 0.05         # a level this share of whose cells Let's Go draws whole this near its height keeps that floor there
SIDES = ((0, -1), (1, 0), (0, 1), (-1, 0))


class CavePlanError(Exception):
    """FireRed's flights and ledges ask for an order of levels that contradicts itself."""


def kinds(fm):
    """{(x, z): kind} by FireRed alone."""
    t, b = fm['tiles'], fm['behaviors']
    w, h = len(t[0]), len(t)
    ways = stand_in.opened(fm, stand_in.warp_looks(fm))
    out = {}
    for z in range(h):
        for x in range(w):
            mb = b[z * w + x]
            if (x, z) in ways:
                k = 'way out'
            elif t[z][x] == 'W':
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
                k = 'rock'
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


def plan(fm, hint=None, own=None):
    """The floor of one cave: dict(kind, level, height, top, kept). `hint(x, z)`: the model's floor height at a cell's middle, or None. `own(x, z, y)`:
    whether the model draws that cell whole within KEPT_TOL of y. `top`: {cell: (the height at its north edge, at its south edge)} for every cell that
    has a top (rock, water, a shaft and a pit have none). `kept`: the cells that keep the model's floor, on the cell lines."""
    kind = kinds(fm)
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
    return dict(kind=kind, level=level, height=height, top=top, kept=kept)


def row_maps(world):
    """The maps the plan takes: every map FireRed's header calls underground."""
    return sorted(m['id'] for m in (world.values() if isinstance(world, dict) else world) if m.get('map_type') == 'MAP_TYPE_UNDERGROUND')
