"""The made ground of an added place (FORM.md, "Added zones"), by rule from its zone file: a face over every half of every cell at its height
(walked ground by its kind, a mass of rock's lid, the bed under water) and a closed wall on every side where two heights differ. Pure but for
the material it is given to wear."""
import math
import struct

import added_cells
import made_ice
import skirt

UNITS = 100.0
COURSES = (1, 2, 2, 3)      # D-1665: how many courses a cave's rock stands, by its step from the walk (the fourth and on: three)
TOP = 1.0      # cells: how far a mass of rock's flat top stands over the highest walk beside it (one whole course)
KERB = 0.5      # cells: rock with one height all round it and no top stands half a course over that ground
LEAN = 0.5      # cells: how far back from its foot a cave's wall runs
PIT = 1.0      # cells: how deep the pit of a ladder down lies
BED = 0.4      # cells: how far under the water's height its bed lies
COURSED = ("course_", "bank_")      # roles whose sides are banded as Let's Go's courses
WALL_OUT = 0.2      # cells: how far out from its line a town's or a route's side in water stands: the land runs out to the upright wall there
EDGE = 1e-6


def stair_rise(zone, stairs, x, z):
    """What one cell of the flight through (x, z) climbs, by the walked heights at its two ends."""
    z0, z1 = z, z
    while (x, z0 - 1) in stairs:
        z0 -= 1
    while (x, z1 + 1) in stairs:
        z1 += 1
    high = lambda zz: zone['heights'][zz][x] / 100 if 'heights' in zone and 0 <= zz < len(zone['cells']) and zone['cells'][zz][x] != '#' else None
    north, south = high(z0 - 1), high(z1 + 1)
    if north is None or south is None:
        return 1.0
    return (north - south) / (z1 - z0 + 1)


def closed(zone):
    """`zone` with every walk that rock walls in on all sides made rock too, as high as what stands beside it (FireRed lets cells inside a
    cliff be walked that nothing comes to): such a cell was a square pit. A walk with a door or a thing in it, or that reaches anything but
    rock (water, the zone's edge), stays."""
    cells, walls = zone.get('cells', []), zone.get('walls')
    if not walls:
        return zone
    held = {tuple(s['cell']) for s in zone.get('spots', []) if s.get('cell')} | {tuple(c) for d in zone.get('doors', []) for c in d.get('cells', [])}
    heights = zone.get('heights') or [[0] * len(row) for row in cells]
    out, letters, high = [list(r) for r in cells], [list(r) for r in walls], [list(r) for r in heights]
    seen = set()
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            if c != '.' or (x, z) in seen:
                continue
            walk, todo, rock = [], [(x, z)], True
            seen.add((x, z))
            while todo:
                a, b = todo.pop()
                walk.append((a, b))
                for m, n in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)):
                    if not (0 <= n < len(cells) and 0 <= m < len(cells[n])) or cells[n][m] not in '.#':
                        rock = False
                    elif cells[n][m] == '.':
                        if (m, n) not in seen:
                            seen.add((m, n))
                            todo.append((m, n))
                    elif walls[n][m] != 'r':
                        rock = False
            if rock and not held.intersection(walk):
                for a, b in walk:
                    out[b][a], letters[b][a] = '#', 'r'
                    high[b][a] = max([heights[b][a]] + [heights[n][m] for m, n in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)) if cells[n][m] == '#'])
    return dict(zone, cells=[''.join(r) for r in out], walls=[''.join(r) for r in letters], heights=high)


COURSE_UP = 0.6      # the most a course's stored normal points up: flatter, the piece writer gives its triangle the ground's picture
PIER_EDGE = 0.2      # a pier's deck shows this much edge over the wood under it (Vermilion's)
BANK = 0.5      # cells above the water from which a shut shore cell's bank is face enough

def laid(zone, under=(), taken=(), wells=()):
    """`zone` as its ground and its rock are laid: closed(), and floor under the cells `under` a building stands on, so no mass shows inside its
    arch (a hall may reach over water or past the zone: its shut cells alone), and under the cells `taken` by furniture; no face at all over the
    cells `wells` (a stair down)."""
    zone = closed(zone)
    cells = zone.get('cells', [])
    shut = {(x, z) for x, z in (*under, *taken) if 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] == '#'}
    if shut:
        zone = dict(zone, cells=[''.join('.' if (x, z) in shut else c for x, c in enumerate(row)) for z, row in enumerate(cells)])
    return dict(zone, wells=sorted(wells)) if wells else zone


def flights(zone, of='stairs'):
    """{(x, z) of a walked cell of a flight (or, `of` 'waterfall', of a fall): (its middle's height, what the cell climbs)}."""
    kinds, floor = zone.get('floor_kinds', {}), zone.get('floor')
    plain = added_cells.PLAIN.get(zone.get('kind'), 'ground')
    stairs = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c not in '#~ ' and floor and kinds.get(floor[z][x], plain) == of}
    heights = zone.get('heights') or [[0] * len(row) for row in zone['cells']]
    return {(x, z): (heights[z][x] / 100, stair_rise(zone, stairs, x, z)) for x, z in stairs}


def carried(zone):
    """{(x, z) outside the grid: the edge cell it lies past} where a cave's rock goes on to where the camera stops seeing: past a shut edge
    cell alone."""
    cells = zone['cells']
    if zone.get('kind') != 'cave' or not cells:
        return {}
    w, h = len(cells[0]), len(cells)
    out = {}
    for z in range(-skirt.BORDER_REACH, h + skirt.BORDER_REACH_SOUTH):
        for x in range(-skirt.BORDER_REACH, w + skirt.BORDER_REACH):
            cx, cz = min(max(x, 0), w - 1), min(max(z, 0), h - 1)
            if (x, z) != (cx, cz) and cells[cz][cx] == '#':
                out[x, z] = cx, cz
    return out


def steps(zone, past):
    """{(x, z) of a shut cell, in the grid or past it: its steps through shut cells from a cell that is not shut}."""
    cells = zone['cells']
    shut = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#'} | set(past)
    edge = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c != '#']
    # a cell that touches such a cell by a corner alone is one step too: else the ledge was pinched out on every inside corner of a room
    out, n = {}, 0
    corner = {(x + dx, z + dz): 1 for x, z in edge for dx in (-1, 1) for dz in (-1, 1) if (x + dx, z + dz) in shut}
    while edge:
        n += 1
        new = []
        for x, z in edge:
            for cell in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if cell in shut and cell not in out:
                    out[cell] = n
                    new.append(cell)
        if n == 1:
            new += [cell for cell in corner if cell not in out]
            out.update({cell: 1 for cell in corner if cell not in out})
        edge = new
    return out


def components(cells):
    """The patches of `cells` joined side by side, each a set."""
    left, out = set(cells), []
    while left:
        patch, todo = set(), [min(left)]
        left.discard(todo[0])
        while todo:
            x, z = todo.pop()
            patch.add((x, z))
            for cell in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if cell in left:
                    left.discard(cell)
                    todo.append(cell)
        out.append(patch)
    return out


def rock_field(zone):
    """({top cell: its height}, {face cell: (its height, the ground it wears)}) of a town's or a route's rock. A cell of the zone's `tops` is a
    top: flat, all that touch at one height, a course over the highest walk nearest any of them (a rock cell's own height). Every other rock
    cell is a face, flat too: counted outward through rock from the walked cells and the tops together, a ring at a time, it takes the height and
    the ground of the nearest, the higher on a tie. Water is no source. A patch of faces with no top beside it and one height all round (the
    water's land counted) stands half a course over that."""
    rock = rocks(zone)
    if not rock:
        return {}, {}
    cells = zone['cells']
    heights = zone.get('heights') or [[0] * len(row) for row in cells]
    marked = zone.get('tops') or [' ' * len(row) for row in cells]
    floor, kinds = zone.get('floor'), zone.get('floor_kinds', {})
    plain = added_cells.PLAIN.get(zone.get('kind'), 'ground')
    top = {(x, z) for x, z in rock if marked[z][x] == 'T'}
    tops = {}
    for patch in components(top):
        high = round(max(heights[z][x] for x, z in patch) / 100 + TOP, 4)
        tops.update({cell: high for cell in patch})
    face = rock - top
    stairs, falls = flights(zone), flights(zone, 'waterfall')
    near = lambda x, z: ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))

    def source(x, z):      # (height, the ground it wears) a top or a walked cell hands the face beside it
        if (x, z) in tops:
            return tops[x, z], 'rock'
        if not (0 <= z < len(cells) and 0 <= x < len(cells[z])) or cells[z][x] in '#~ ' or (x, z) in falls:
            return None
        if (x, z) in stairs:      # a flight hands on its top level: its middle stood a step beside it that neither end of it has
            return round(heights[z][x] / 100 + abs(stairs[x, z][1]) / 2, 4), plain
        return round(heights[z][x] / 100, 4), plain if not floor else kinds.get(floor[z][x], plain)

    def water(x, z):      # the height of the water's land beside, which keeps a patch from being a lump of one height
        if 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] == '~':
            return round(heights[z][x] / 100 + added_cells.BANK / UNITS, 4)
        return None
    out = {}
    for patch in components(face):
        round_ = {n for cell in patch for n in near(*cell) if n not in patch}
        given = [f for n in round_ if (f := source(*n))]
        levels = [h for h, _ in given] + [h for n in round_ if (h := water(*n)) is not None]
        if not given or (not any(n in tops for n in round_) and max(levels) - min(levels) < EDGE):
            under = min(levels) if levels else max(heights[z][x] for x, z in patch) / 100
            out.update({cell: (round(under + KERB, 4), 'lid') for cell in patch})
            continue
        todo = set(patch)
        while todo:
            ring = {}
            for x, z in todo:
                found = [f for n in near(x, z) if (f := out.get(n) if n in patch else source(*n))]
                if found:
                    ring[x, z] = max(found, key=lambda f: (f[0], f[1] == 'rock', f[1]))
            out.update(ring)
            todo -= set(ring)
    return tops, out


def doorways(zone):
    """The cells of a place's doors: a cave's wall stands upright beside one."""
    return {tuple(c) for d in zone.get('doors', []) for c in d.get('cells', [])}


def pier_heads(zone):
    """The cells of a building's front (`walls` 'h') that a walked pier runs into (One Island's harbour, below a south door): planks, no bush."""
    cells, walls, floor, kinds = zone.get('cells', []), zone.get('walls'), zone.get('floor'), zone.get('floor_kinds', {})
    if not (walls and floor):
        return set()
    pier = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '.' and kinds.get(floor[z][x]) == 'plank'}
    return {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row)
            if c == '#' and walls[z][x] == 'h' and any(n in pier for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)))}


def tops_of(dress):
    """{letter: cells its mass rises} of a dress."""
    return {'r': 1.0, **{letter: edge['top'] for letter, edge in dress.get('edges', {}).items() if edge.get('top')}}


def rocks(zone):
    """{(x, z)}: the rock cells of a town or a route. A cave's mass comes down by its corners instead (faces())."""
    walls = zone.get('walls')
    if not walls or zone.get('kind') not in ('town', 'route'):
        return set()
    return {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c == '#' and walls[z][x] == 'r'}


def lean_of(high, low, low_role):
    """How far back from its line the top of an open-air rock side lies: half its height, at most LEAN; over water, half its height over the
    land's own level at that water (the part below stands upright)."""
    foot = low + BED + added_cells.BANK / UNITS if low_role == 'bed' else low
    return max(0.0, min(LEAN, round((high - foot) / 2, 4)))


def surface(zone, tops):
    """{(i, j) of a half cell: (height in cells, role)}. A role is a kind of ground, 'lid' (the top of a mass: a shut cell whose letter has a
    height in `tops` {letter: cells}; in a cave a shut cell of no letter is rock too) or 'bed'."""
    cells, walls, kinds = zone['cells'], zone.get('walls'), zone.get('floor_kinds', {})
    heights = zone.get('heights') or [[0] * len(row) for row in cells]
    plain = added_cells.PLAIN.get(zone.get('kind'), 'ground')
    floor = zone.get('floor')
    kind_at = lambda x, z: kinds.get(floor[z][x], plain) if floor else plain
    cave = zone.get('kind') == 'cave'
    stairs, falls = flights(zone), flights(zone, 'waterfall')
    past = carried(zone)
    far = steps(zone, past) if cave else {}
    course = lambda cell: COURSES[min(far.get(cell, len(COURSES)), len(COURSES)) - 1]
    wells = {tuple(c) for c in zone.get('wells', ())}
    heads = pier_heads(zone)
    tops_, faced = rock_field(zone)
    out = {}
    for (x, z), (cx, cz) in past.items():
        here = round(heights[cz][cx] / 100 + tops.get('r', 0) * course((x, z)), 4), 'lid'
        for i in (2 * x, 2 * x + 1):
            out[i, 2 * z] = out[i, 2 * z + 1] = here
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            if (x, z) in wells or (c == ' ' and zone.get('kind') not in ('town', 'route')):      # blank: no floor, nothing there (FORM.md)
                continue
            h = heights[z][x] / 100
            if c == '~':
                here = [(h - BED, 'bed')] * 2
            elif c == '#':
                letter = walls[z][x] if walls else ' '
                if letter == ' ' and zone.get('kind') == 'cave':
                    letter = 'r'
                if (x, z) in tops_ or (x, z) in faced:      # a mass of rock: its flat top, or a face's flat on the ground it continues
                    for i in (2 * x, 2 * x + 1):
                        out[i, 2 * z] = out[i, 2 * z + 1] = (tops_[x, z], 'rock') if (x, z) in tops_ else faced[x, z]
                    continue
                top = tops.get(letter, 0) * (course((x, z)) if cave and letter == 'r' else 1)
                if any(0 <= n < len(cells) and 0 <= m < len(cells[n]) and cells[n][m] == '~' and heights[z][x] - heights[n][m] >= BANK * 100
                                              for m, n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))):
                    top = 0      # a bank a step above the water is that cell's face already: no block stands on it
                here = [(h + top, 'lid') if top else (h, 'plank' if (x, z) in heads else plain)] * 2
            elif (x, z) in stairs or (x, z) in falls:      # the north half higher; the cell's middle height between them
                quarter = (stairs.get((x, z)) or falls[x, z])[1] / 4
                role = 'waterfall' if (x, z) in falls else plain      # a flight is a slope of the ground, a fall a slope of water
                here = [(h + quarter, role), (h - quarter, role)]
            else:
                here = [(h, kind_at(x, z))] * 2
                if cave and kind_at(x, z) == 'ladder':      # a ladder down stands in a pit in the cell's north half
                    here = [(h - PIT, 'pit'), (h, plain)]
            for half, (high, role) in enumerate(here):
                for i in (2 * x, 2 * x + 1):
                    out[i, 2 * z + half] = round(high, 4), role
    return seen_over(zone, out)


SHOWN_LINE = 0.3      # over the floor of one who stands: what is seen over the rock south of him (a ball's top, the lowest of the lines)


def seen_over(zone, half):
    """surface()'s half cells with no shut one higher than the camera's line to somebody or a ball standing north of it in its column (`stood`:
    their cells; `pitch`: the camera's, in degrees): Two Island's ball, a man in Dunsparce Tunnel and Navel Rock's HO-OH lay behind made rock."""
    cells = zone['cells']
    heights = zone.get('heights') or [[0] * len(row) for row in cells]
    for x, z in zone.get('stood', ()):
        if not (0 <= z < len(cells) and 0 <= x < len(cells[z])):
            continue
        floor = heights[z][x] / 100
        for south in range(z, len(cells)):
            if cells[south][x] != '#':
                continue
            cap = floor if south == z else floor + SHOWN_LINE + (south - z - 0.5) * math.tan(math.radians(zone['pitch']))
            cap = math.floor(cap * 100) / 100
            for q in ((i, j) for i in (2 * x, 2 * x + 1) for j in (2 * south, 2 * south + 1)):
                if q in half and half[q][0] > cap:
                    half[q] = cap, half[q][1]
    return half


def land_over(low, low_role):
    """The height a side rises from as seen: its low ground, or the land's own level over the water a bed lies under."""
    return round(low + BED + added_cells.BANK / UNITS, 4) if low_role == 'bed' else low


def cliff_in_water(high, bed):
    """Whether a wet side's top stands a cliff over its water (BANK or more over the land's level there): no low shore stands under it."""
    return high - land_over(bed, 'bed') >= BANK - EDGE


def runs_of(sides_, slopes, stairs=(), half=()):
    """The sides of a town's or a route's rock that lie on one line, face one way, touch end to end and stand under one flat are a run: it has
    one lean, so its crest is one straight line and its courses one stack. The lean is half its smallest rise, at most LEAN, and at most a
    quarter of the rock behind it (`half`: the half cells counted back from each side to lower ground, the least along the run). A run with a
    side beside one of `stairs` stands upright, those sides from the flight's low end: a stair comes up level with its flank. A run beside any
    other slope (`slopes`) leans by its lowest foot, and has that one foot. Sets `lean` and `foot` of each side marked `rock`."""
    lines = {}
    for s in sides_:
        if s['rock']:
            lines.setdefault((s['turn'], s['line'], s['high']), []).append(s)

    def behind(m):      # how many half cells of rock lie back from this side before lower ground; past the grid the rock goes on
        step = m['hi'][0] - m['lo'][0], m['hi'][1] - m['lo'][1]
        q, n = m['hi'], 0
        while q in half:
            if half[q][0] < m['high'] - EDGE:
                return n
            q, n = (q[0] + step[0], q[1] + step[1]), n + 1
        return 10 ** 6
    for members in lines.values():
        members.sort(key=lambda s: s['start'])
        run = [members[0]]
        for s in members[1:] + [None]:
            if s is not None and s['start'] - run[-1]['start'] - run[-1]['length'] < EDGE:
                run.append(s)
                continue
            cell = lambda m: (m['lo'][0] // 2, m['lo'][1] // 2)
            foot = min(land_over(m['low'], m['low_role']) for m in run)
            flank = [m for m in run if cell(m) in stairs]
            sloping = any(cell(m) in slopes for m in run)
            rise = run[0]['high'] - foot if sloping else min(m['high'] - land_over(m['low'], m['low_role']) for m in run)
            lean = 0 if flank else max(0.0, min(LEAN, round(rise / 2, 4), min(behind(m) for m in run) / 8))
            for m in run:
                m['lean'] = lean
                if m in flank:
                    middle, climbs = stairs[cell(m)]
                    m['foot'] = round(middle - abs(climbs) / 2, 4)
                elif sloping and m['low_role'] != 'bed':
                    m['foot'] = foot
            run = [s]


def sides(zone, tops, half=None):
    """Every side between two half cells of different height, as dict(cell (of the high side), turn (it faces, made_edges.SIDES), line and start
    (where it runs, cells), length, low, high, low_role, high_role, foot, lean, hi, lo (the half cells), rock). `foot` is `low`, but beside a
    slope on a rock run (runs_of). `lean`: how far back from `line` the side's top lies (rock, but at a door)."""
    half = surface(zone, tops) if half is None else half
    cells = zone['cells']
    wide, deep = len(cells[0]) * 2, len(cells) * 2
    none = (0.0, 'out')      # past the zone's edge: the lowest ground's height
    cave = zone.get('kind') == 'cave'
    slopes = {**flights(zone), **flights(zone, 'waterfall')}
    upright = doorways(zone)
    rock = rocks(zone)
    out = []
    if not half:
        return out
    lows, highs = [min(k[n] for k in half) for n in (0, 1)], [max(k[n] for k in half) for n in (0, 1)]
    for j in range(lows[1] - 1, highs[1] + 1):
        for i in range(lows[0] - 1, highs[0] + 1):
            here = half.get((i, j), none)
            x0, x1, z0, z1 = i / 2, (i + 1) / 2, j / 2, (j + 1) / 2
            for there, along_x, at in ((half.get((i + 1, j), none), False, (i + 1, j)), (half.get((i, j + 1), none), True, (i, j + 1))):
                if abs(here[0] - there[0]) < EDGE:
                    continue
                if (here[1] == 'out' and there[0] < 0) or (there[1] == 'out' and here[0] < 0):      # a bed at the edge stays open
                    continue
                if (i // 2, j // 2) in slopes and (at[0] // 2, at[1] // 2) in slopes:      # a slope's own quarters meet
                    continue
                first = here[0] > there[0]      # the high side is this half
                low, high = (there, here) if first else (here, there)
                hi, lo = ((i, j), at) if first else (at, (i, j))
                turn = (0 if first else 180) if along_x else (90 if first else 270)
                lean, stony = 0, False
                if low[1] not in ('out', 'pit') and (lo[0] // 2, lo[1] // 2) not in upright:
                    if cave and high[1] == 'lid':
                        lean = LEAN
                    elif (hi[0] // 2, hi[1] // 2) in rock:
                        stony = True
                out.append(dict(cell=(hi[0] // 2, hi[1] // 2), turn=turn, line=z1 if along_x else x1, start=x0 if along_x else z0, length=0.5,
                                low=low[0], high=high[0], low_role=low[1], high_role=high[1], foot=low[0], lean=lean, hi=hi, lo=lo, rock=stony))
    runs_of(out, slopes, flights(zone), half)
    return out


def pool_rows(half, sides_, row):
    """{(high half cell, low half cell): row} of the sides on a pool, water that touches no edge of the zone: all its walls wear one row, that
    of most of its wet sides (sand loses a tie). Water that reaches the edge keeps each side's own. (Let's Go's sand wall stands at the sea.)"""
    bed = {q for q in half if half[q][1] == 'bed'}
    if not bed:
        return {}
    last = [max(q[n] for q in half) for n in (0, 1)]
    out, seen = {}, set()
    for start in sorted(bed):
        if start in seen:
            continue
        seen.add(start)
        pool, todo = {start}, [start]
        while todo:
            i, j = todo.pop()
            for q in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)):
                if q in bed and q not in pool:
                    pool.add(q)
                    seen.add(q)
                    todo.append(q)
        if any(i == 0 or j == 0 or i == last[0] or j == last[1] for i, j in pool):
            continue
        wet = [(s, row(s['high_role'])) for s in sides_ if s['lo'] in pool and s['high_role'] not in ('waterfall', 'pit', 'out')]
        names = [name for _, name in wet if name]
        if names:
            most = max(sorted(set(names)), key=lambda name: (names.count(name), name != 'sand'))
            out.update({(s['hi'], s['lo']): most for s, name in wet if name})
    return out


def shore_strips(sides_, half):
    """[(the ground it wears, four corners)] of the level strip on each wet side's water wall: from the cell's line out to the wall's, at the
    land's height over that water, run on WALL_OUT past each end that no land lies at (there it would only lie under it). No point of the land
    is moved for it."""
    out = []
    wet = [s for s in sides_ if s['low_role'] == 'bed' and s['high_role'] not in ('waterfall', 'pit', 'out')]
    goes_on = {(s['turn'], s['line'], s['start']) for s in wet}      # a straight shore's next piece lies there
    for s in wet:
        if cliff_in_water(s['high'], s['low']):      # its face runs into the water: no strip before it
            continue
        y = land_over(s['low'], 'bed')
        dx, dz = {0: (0, 1), 90: (1, 0), 180: (0, -1), 270: (-1, 0)}[s['turn']]      # the way the side faces: toward the water
        a, b = s['start'], s['start'] + s['length']
        (li, lj) = s['lo']      # the half cell of water the side looks on
        past = lambda by: half.get((li + by, lj) if dz else (li, lj + by), (0.0, 'out'))[1] in ('bed', 'out', 'waterfall', 'pit')
        a, b = a - WALL_OUT if past(-1) and (s['turn'], s['line'], round(a - 0.5, 4)) not in goes_on else a, b + WALL_OUT if past(1) and (s['turn'], s['line'], b) not in goes_on else b
        if dx:      # in a pool's corner the strip that faces north or south covers the square: this one stops at it
            corner = lambda e, way: any(q['turn'] == (0 if way > 0 else 180) and q['line'] == e and q['start'] < s['line'] + dx * WALL_OUT / 2 < q['start'] + q['length'] for q in wet)
            a, b = a + WALL_OUT if corner(a, 1) else a, b - WALL_OUT if corner(b, -1) else b
            # at a headland the strip that faces north or south runs past the corner and covers the square: this one does not run on
            out_ = lambda e: any(q['turn'] in (0, 180) and q['line'] == e and s['line'] == q['start'] + (q['length'] if dx > 0 else 0) for q in wet)
            a, b = s['start'] if a < s['start'] and out_(s['start']) else a, s['start'] + s['length'] if b > s['start'] + s['length'] and out_(s['start'] + s['length']) else b
        if dz:
            z0, z1 = sorted((s['line'], round(s['line'] + dz * WALL_OUT, 4)))
            out.append((s['high_role'], ((a, y, z0), (a, y, z1), (b, y, z1), (b, y, z0))))
        else:
            x0, x1 = sorted((s['line'], round(s['line'] + dx * WALL_OUT, 4)))
            out.append((s['high_role'], ((x0, y, a), (x0, y, b), (x1, y, b), (x1, y, a))))
    return out


def stack(high, whole, half):
    """The courses that make a side `high` cells, bottom first: a whole course for each cell of height and a half course for a last half
    (whole, half: made_edges.profile; either may be None). What is left under a quarter cell is taken up by the courses there are."""
    if not (whole and half):
        return [whole or half] * max(1, int(round(high / (whole or half)['high'])))
    full = int(high + 1e-6)
    rest = high - full
    return [whole] * full + ([half] if rest >= 0.25 - 1e-6 or not full else [])


def shared_whole(sides_):
    """The upright lines (as tuples) that two or more of `sides_` [(left line, right line)] stand on whole, and no side on a part or a bend of:
    there alone a course may leave the straight line by its own shape, for the sides there leave it alike. Elsewhere a row that left the
    line opened a wedge to the neighbour."""
    used, at = {}, {}
    for side in sides_:
        for line in side:
            line = tuple(line)
            used[line] = used.get(line, 0) + 1
            for p in line:
                at.setdefault(p, set()).add(line)
    return {line for line, n in used.items() if n > 1 and all(at[p] == {line} for p in line)}


def banded(left, right, courses, straight=(False, False)):
    """The bands of one side of a made ground: `left` and `right` its two upright lines (points from the foot up, x and z leaning as the side
    does), `courses` the profiles that make its height, bottom first, each its share of it. A row's point stands on the straight line
    between its course's two ends on that upright line, at the row's share of the height, drawn back by the row's share of the course's own
    lean: two sides that share a line share every row point. An end marked `straight` keeps its rows on the line itself. Every point a line
    bends at is a row of both ends. A list of dict(course, band, points (left low, right low, right high, left high), rows (the two rows
    the points carry))."""
    def at(line, y):
        for a, b in zip(line, line[1:]):
            if y <= b[1] + EDGE and b[1] - a[1] > EDGE:
                t = max(0.0, (y - a[1]) / (b[1] - a[1]))
                return a[0] + (b[0] - a[0]) * t, y, a[2] + (b[2] - a[2]) * t
        return line[-1]

    def row_at(rows, u):
        """The profile's row at the share `u` of its height: one of its own, else mixed from the two round it."""
        for a, b in zip(rows, rows[1:]):
            if u <= b['up'] + 1e-6:
                if abs(u - a['up']) < 1e-6:
                    return a
                if abs(u - b['up']) < 1e-6:
                    return b
                t = (u - a['up']) / (b['up'] - a['up'])
                mix = lambda m, n: m + (n - m) * t
                return dict(b, up=u, back=mix(a['back'], b['back']), up_value=mix(a['up_value'], b['up_value']),
                            fringe=a['fringe'] and b['fringe'] and (a['fringe'][0], mix(a['fringe'][1], b['fringe'][1])),
                            colour=tuple(int(round(mix(m, n))) for m, n in zip(a['colour'], b['colour'])))
        return rows[-1]
    total = sum(c['high'] for c in courses)
    lines = (left, right)
    bends = [(p[1] - line[0][1]) / (line[-1][1] - line[0][1]) for line in lines if line[-1][1] - line[0][1] > EDGE for p in line[1:-1]]
    out, done = [], 0.0
    for n, course in enumerate(courses):
        low, high = done / total, (done + course['high']) / total
        rows = course['rows']
        ups = sorted({r['up'] for r in rows} | {round((s - low) / (high - low), 6) for s in bends if low + 1e-4 < s < high - 1e-4})
        worn = [row_at(rows, u) for u in ups]
        full = rows[-1]['back']
        points = []
        for u, row in zip(ups, worn):
            here = []
            for line, held in zip(lines, straight):
                foot, top = line[0][1], line[-1][1]
                y = foot + (top - foot) * (low + (high - low) * u)
                p = at(line, y)
                if not held and abs(full) > 0.05:      # a wall in water stands upright: its rows are the line's
                    a, b = at(line, foot + (top - foot) * low), at(line, foot + (top - foot) * high)
                    off = row['back'] / full - u
                    p = p[0] + (b[0] - a[0]) * off, p[1], p[2] + (b[2] - a[2]) * off
                here.append((round(p[0], 4), round(p[1], 4), round(p[2], 4)))
            points.append(here)
        for k in range(len(ups) - 1):
            out.append(dict(course=n, band=k, points=(points[k][0], points[k][1], points[k + 1][1], points[k + 1][0]), rows=(worn[k], worn[k + 1])))
        done += course['high']
    return out


def slope_sides(corners):
    """The sides of a course that make one sloped half cell: `corners` its four, round the face that looks up. Each side is (left line,
    right line), foot to crest, its front the way the half cell's is: a straight slope is one side; else the half cell is folded along a
    diagonal into two, each a triangle: a hip and a valley share the line between two opposite corners and come to a point, and where the
    corners stand at three heights or more (two tiers of a cave's mass meet) a line bends at the middle one."""
    ys = [p[1] for p in corners]
    low, high = min(ys), max(ys)
    at_foot = [y - low < EDGE for y in ys]
    two = all(f or high - y < EDGE for f, y in zip(at_foot, ys))
    n = at_foot.count(True)
    if two and n == 2 and at_foot[0] != at_foot[2]:      # two neighbours down
        k = next(i for i in range(4) if at_foot[i] and not at_foot[i - 1])
        a, b, c, d = (corners[(k + i) % 4] for i in range(4))
        return [([a, d], [b, c])]
    if two:      # through the one that is alone; of two opposite corners down, through both
        fold = at_foot.index(n != 3) % 2
    else:
        middle = sorted(range(4), key=ys.__getitem__)[1:3]
        fold = 1 if sorted(middle) == [1, 3] else 0
    out = []
    for half in (((0, 1, 2), (2, 3, 0)), ((1, 2, 3), (3, 0, 1)))[fold]:
        tri = [corners[i] for i in half]
        least, most = min(p[1] for p in tri), max(p[1] for p in tri)
        if most - least < EDGE:
            continue
        down = [p[1] - least < EDGE for p in tri]
        if down.count(True) == 2:      # one line up each side to the point
            k = down.index(False)
            top, a, b = (tri[(k + i) % 3] for i in range(3))
            out.append(([a, top], [b, top]))
            continue
        k = down.index(True)
        a, b, c = (tri[(k + i) % 3] for i in range(3))
        if abs(b[1] - c[1]) < EDGE:      # one foot, two at the crest
            out.append(([a, c], [a, b]))
        elif c[1] > b[1]:      # the right line bends at the middle corner
            out.append(([a, c], [a, b, c]))
        else:
            out.append(([a, c, b], [a, b]))
    return out


def faces(zone, tops, row=None):
    """{role: [four corners (x, y, z) in cells, round the face, its front the way they turn]}: the ground's roles, 'wall' and 'shore' (a wall
    that stands in water). With `row` (a high side's ground role -> its cliff row), a town's or a route's sides are not walls: they are
    'course_<row>' and, under water's land, 'bank_<row>', each side as its two upright lines (banded()). A mass of rock's flat top is 'rock'."""
    half = surface(zone, tops)
    out = {}

    def add(role, *corners):
        if len(corners) == 4 and corners[1] == corners[3]:      # a lean drew the quad to a triangle: one triangle, wound up
            a, b, c = corners[:3]
            down = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]) < -EDGE
            corners = (a, c, b, b) if down else (a, b, c, c)
        elif len(corners) == 4 and len({p[1] for p in corners}) == 1:      # a level quad with a corner on its own side: split
            turn = lambda a, b, c: (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2])      # so no half looks down
            if min(turn(*corners[:3]), turn(corners[0], *corners[2:])) < -EDGE:
                corners = corners[1:] + corners[:1]
        for n in (1, 2):      # a face a lean has drawn to nothing is no face
            a, b, c = corners[0], corners[n], corners[n + 1]
            u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
            if any(abs(u[i] * v[j] - u[j] * v[i]) > EDGE for i, j in ((0, 1), (1, 2), (2, 0))):
                out.setdefault(role, []).append(corners)
                return
    across, down = len(zone['cells'][0]), len(zone['cells'])
    cave = zone.get('kind') == 'cave'
    slopes = {**flights(zone), **flights(zone, 'waterfall')}
    upright = doorways(zone)
    rock = rocks(zone)      # whose sides lean
    blank = {(x, z): zone['heights'][z][x] / 100 if zone.get('heights') else 0.0
             for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c == ' '} if cave else {}

    def level(q, vj):      # a quarter's own height along the lattice line z = vj / 2: flat, but on a cave's flight
        cell = q[0] // 2, q[1] // 2
        if cell in slopes:
            middle, rise = slopes[cell]
            return round(middle + rise * (0.5 - (vj / 2 - cell[1])), 4)
        return half[q][0]

    def corner(q, vi, vj):
        """The height of quarter `q` at the lattice point (vi, vj): a cave's mass comes down there to the lowest quarter round the point."""
        here = level(q, vj)
        if not cave or half[q][1] != 'lid':
            return here
        round_ = [(a, b) for a in (vi - 1, vi) for b in (vj - 1, vj) if (a, b) in half]
        # a blank cell is open sky: the mass comes down to its height too, else its side stood open to it
        sky = [blank[a // 2, b // 2] for a in (vi - 1, vi) for b in (vj - 1, vj) if (a // 2, b // 2) in blank]
        return min([here] + sky + [level(o, vj) for o in round_ if half[o][1] != 'pit' and (o[0] // 2, o[1] // 2) not in upright])
    ring = lambda i, j: ((i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j))      # a quarter's corners, round the face that looks up
    heights = {q: tuple(corner(q, *v) for v in ring(*q)) for q in half}

    def shore(vi, vj):
        """(the beds, the land, the land's height over that water) round a lattice point of a town's or a route's shore; no beds elsewhere."""
        round_ = [(a, b) for a in (vi - 1, vi) for b in (vj - 1, vj) if (a, b) in half]
        bed = [q for q in round_ if half[q][1] == 'bed']
        land = [q for q in round_ if half[q][1] not in ('bed', 'waterfall', 'pit')]
        if not (bed and land and zone.get('kind') in ('town', 'route')):
            return [], land, 0.0
        return bed, land, round(min(half[q][0] for q in bed) + BED + added_cells.BANK / UNITS, 4)

    listed = sides(zone, tops, half) if rock or zone.get('kind') in ('town', 'route') else []
    side_at = {(s['hi'], s['lo']): s for s in listed}
    pooled = pool_rows(half, listed, row) if row and zone.get('kind') in ('town', 'route') else {}
    high_of = lambda q, v: heights[q][ring(*q).index(v)] if q in half else 0.0

    def quarters(v):
        """The four half cells round the lattice point `v`."""
        return [(a, b) for a in (v[0] - 1, v[0]) for b in (v[1] - 1, v[1])]

    def wall_point(vi, vj, h):
        """A point of a water wall (or of the bed at its foot): out from the cell's line by WALL_OUT, toward the water."""
        sign = lambda n: (n > 0) - (n < 0)
        bed, land, _ = shore(vi, vj)
        if not bed:
            return vi / 2, h, vj / 2
        x = vi / 2 + sign(sum(a for a, _ in bed) * len(land) - sum(a for a, _ in land) * len(bed)) * WALL_OUT
        z = vj / 2 + sign(sum(b for _, b in bed) * len(land) - sum(b for _, b in land) * len(bed)) * WALL_OUT
        return round(x, 4), h, round(z, 4)

    def flat_point(q, vi, vj):
        """Where the corner of the flat that `q` belongs to stands over the lattice point (vi, vj): moved back at right angles to each line on
        which THAT flat drops, by that run's lean. A side that rises from it moves nothing of it; beside a slope, the slope's own ground is
        carried under the face to the crest's line."""
        v = (vi, vj)
        h = high_of(q, v)
        if half.get(q, (0, ''))[1] == 'bed':
            return wall_point(vi, vj, h)
        four = quarters(v)
        beside = lambda g: ((2 * vi - 1 - g[0], g[1]), (g[0], 2 * vj - 1 - g[1]))      # across the line x = vi / 2, across z = vj / 2
        group, todo = {q}, [q]
        while todo:
            for n in beside(todo.pop()):
                if n in half and n not in group and n in four and half[n][1] != 'bed' and abs(high_of(n, v) - h) < EDGE:
                    group.add(n)
                    todo.append(n)
        move = [[0.0, 0.0], [0.0, 0.0]]      # by axis: the furthest toward lower numbers, toward higher
        for g in group:
            for axis, n in enumerate(beside(g)):
                s = side_at.get((g, n))
                if s and s['rock'] and high_of(n, v) < h - EDGE:      # this flat drops there
                    toward = 1 if g[axis] >= v[axis] else -1
                    move[axis][toward > 0] = max(move[axis][toward > 0], s['lean'])
                s = side_at.get((n, g))
                if s and s['rock'] and (g[0] // 2, g[1] // 2) in slopes and high_of(n, v) > h + EDGE:      # a slope under a face
                    toward = 1 if n[axis] >= v[axis] else -1
                    move[axis][toward > 0] = max(move[axis][toward > 0], s['lean'])
        for axis, n in enumerate(beside(q)):      # ground that drops upright of itself here keeps its line: the rock beside it turns square
            s = side_at.get((q, n))
            if s and not s['rock'] and high_of(n, v) < h - EDGE:
                move[axis][q[axis] >= v[axis]] = 0.0
        x, z = (round(v[axis] / 2 - move[axis][0] + move[axis][1], 4) for axis in (0, 1))
        return x, h, z

    def point(q, v):
        """The one point of quarter `q` over the lattice point `v`; past the grid's rim the lattice point at the lowest ground's height."""
        return flat_point(q, *v) if q in half else (v[0] / 2, 0.0, v[1] / 2)

    def line(a, b, v):
        """[points] from quarter `a`'s point over `v` to quarter `b`'s: the one edge that both sides and the cap of `v` take, whichever asks. It
        depends on nothing but the two quarters and the point (design 12-25, cliff corners, rule 2)."""
        first, second = half.get(a, (0.0, 'out')), half.get(b, (0.0, 'out'))
        ends = point(a, v), point(b, v)
        swapped = high_of(a, v) < high_of(b, v)      # built from the higher quarter down, turned round at the end
        (high, qh, top_point), (low, ql, foot_point) = (((second, b, ends[1]), (first, a, ends[0])) if swapped
                                                        else ((first, a, ends[0]), (second, b, ends[1])))
        run = [foot_point, top_point]
        if low[1] == 'bed' and high[1] != 'bed' and zone.get('kind') in ('town', 'route') and qh in half:
            bed_y = high_of(ql, v)
            top = high_of(qh, v)
            if high[1] == 'plank':
                edge = round(top - PIER_EDGE, 4)
                run = [foot_point, (v[0] / 2, bed_y, v[1] / 2), (v[0] / 2, edge, v[1] / 2), wall_point(*v, edge), wall_point(*v, top), top_point]
            elif not cliff_in_water(high[0], low[0]):
                land = min(land_over(bed_y, 'bed'), top)
                run = [foot_point, wall_point(*v, land), (v[0] / 2, land, v[1] / 2), top_point]
        else:      # every other quarter's point that lies on the line is a point of it
            (ax, ay, az), (bx, by, bz) = run
            d = (bx - ax, by - ay, bz - az)
            long_ = sum(c * c for c in d)
            between = []
            for q in quarters(v):
                if q in (a, b) or q not in half:
                    continue
                p = point(q, v)
                t = sum((p[n] - run[0][n]) * d[n] for n in range(3)) / long_ if long_ > EDGE else 0.0
                if EDGE < t < 1 - EDGE and sum((run[0][n] + t * d[n] - p[n]) ** 2 for n in range(3)) < EDGE:
                    between.append((t, p))
            run = [run[0]] + [p for _, p in sorted(set(between))] + [run[1]]
        return run[::-1] if not swapped else run

    for x, z in sorted({(i // 2, j // 2) for i, j in half}, key=lambda c: (c[1], c[0])):
        own = [(i, j) for j in (2 * z, 2 * z + 1) for i in (2 * x, 2 * x + 1) if (i, j) in half]
        level_ = len({h for q in own for h in heights[q]}) == 1
        straight = level_ and all(flat_point(q, *v)[::2] == (v[0] / 2, v[1] / 2) for q in own for v in ring(*q))
        if len(own) == 4 and len({half[q] for q in own}) == 1 and straight:
            h, role = heights[own[0]][0], half[own[0]][1]
            add(role, (x, h, z), (x, h, z + 1), (x + 1, h, z + 1), (x + 1, h, z))
            continue
        for q in own:
            corners = [flat_point(q, *v) for v in ring(*q)]
            ys = [p[1] for p in corners]
            sloped = half[q][1] == 'lid' and max(ys) - min(ys) > EDGE
            coursed = slope_sides(corners) if sloped and cave and row and row('lid') == 'cave' else None
            if coursed:      # the slope is the wall (design 12-25, step 2)
                out.setdefault('course_cave', []).extend(coursed)
                continue
            odd = next((n for n in range(4) if len(set(ys[:n] + ys[n + 1:])) == 1 and ys[n] != ys[n - 1]), 0)
            add('wall' if sloped else half[q][1], *(corners[odd:] + corners[:odd]))      # the fold goes through the odd corner
    # a low flat's corner drawn back along one of its lines leaves a triangle open at the foot of a higher rock face on its other line (BUG-5e1a7b33)
    for q in sorted(half):
        if half[q][1] == 'bed':
            continue
        for v in ring(*q):
            for axis, n in enumerate(((2 * v[0] - 1 - q[0], q[1]), (q[0], 2 * v[1] - 1 - q[1]))):
                face_ = side_at.get((n, q))
                if not (face_ and face_['rock']) or high_of(n, v) - high_of(q, v) < EDGE:
                    continue
                p = flat_point(q, *v)
                if (p[2 * axis] - v[axis] / 2) * (1 if q[axis] >= v[axis] else -1) < EDGE:      # not drawn back from this face's line
                    continue
                other = list(v)
                other[1 - axis] += 1 if q[1 - axis] >= v[1 - axis] else -1
                on_line = (v[0] / 2, p[1], v[1] / 2)
                a, b, c = on_line, p, flat_point(q, *other)
                if (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0]) < 0:      # wound to look up, as a flat's ring is
                    b, c = c, b
                add(half[q][1], a, b, c, c)
    for role, quad in shore_strips(listed, half):
        add(role, *quad)

    # frost along every side where a cell of ice meets one that is none
    iced = lambda x, z: 0 <= x < across and 0 <= z < down and half.get((2 * x, 2 * z), (0, 'out'))[1] in ('ice', 'thin_ice')
    wide = made_ice.FROST
    for z in range(down):
        for x in range(across):
            if not iced(x, z):
                continue
            up = round(half[2 * x, 2 * z][0] + 0.004, 4)
            for (dx, dz), (x0, z0, x1, z1) in (((0, -1), (x, z, x + 1, z + wide)), ((0, 1), (x, z + 1 - wide, x + 1, z + 1)),
                                               ((-1, 0), (x, z, x + wide, z + 1)), ((1, 0), (x + 1 - wide, z, x + 1, z + 1))):
                if not iced(x + dx, z + dz):
                    add('frost', (x0, up, z0), (x0, up, z1), (x1, up, z1), (x1, up, z0))

    none = (0.0, 'out')
    pairs = {(q, (q[0] + 1, q[1])) for q in half} | {(q, (q[0], q[1] + 1)) for q in half} | {((q[0] - 1, q[1]), q) for q in half} | {((q[0], q[1] - 1), q) for q in half}
    for a, b in sorted(pairs, key=lambda p: (p[0][1], p[0][0], p[1])):
        first, second = half.get(a, none), half.get(b, none)
        if (first[1] == 'out' and second[0] < 0) or (second[1] == 'out' and first[0] < 0):      # a bed at the edge stays open
            continue
        along_x = a[1] != b[1]
        ends = [(a[0], b[1]), (a[0] + 1, b[1])] if along_x else [(b[0], a[1]), (b[0], a[1] + 1)]
        at = lambda q, v: heights[q][ring(*q).index(v)] if q in half else 0.0
        both = [(at(a, v), at(b, v)) for v in ends]
        if all(abs(m - n) < EDGE for m, n in both):
            continue
        a_high = sum(m - n for m, n in both) > 0
        low, high = (second, first) if a_high else (first, second)
        turn = (0 if a_high else 180) if along_x else (90 if a_high else 270)
        # the ends run so that the front looks at the lower side
        if turn in (180, 90):
            ends, both = ends[::-1], both[::-1]
        qh, ql = (a, b) if a_high else (b, a)
        record = side_at.get((qh, ql))
        stony = bool(record and record['rock'])
        role = 'waterfall' if high[1] == 'waterfall' else 'pit' if low[1] == 'pit' else 'shore' if low[1] == 'bed' else 'wall'
        name = row and zone.get('kind') in ('town', 'route') and role in ('wall', 'shore') and low[1] != 'out' and row(high[1])
        course, bank = (('bare', name) if name == 'sand' else (name, name)) if name else (None, None)      # Let's Go has no sand cliff
        bank = name and pooled.get((qh, ql), bank)      # a pool's one row dresses its water walls alone

        def face(left, right):
            """A side on two upright lines: banded courses where it has a cliff row, else plain faces."""
            if name:
                out.setdefault('course_' + course, []).append((left, right))
                return
            if len(left) == 2 and len(right) == 2:
                quad = [left[0], right[0], right[-1], left[-1]]
                if right[0] == right[-1]:      # the face comes to a point at its far end: start at the near one, so that it says which way it looks
                    quad = quad[3:] + quad[:3]
                add(role, *quad)
                return
            m, n = 0, 0      # a strip of triangles up the two lines
            while m < len(left) - 1 or n < len(right) - 1:
                if n == len(right) - 1 or (m < len(left) - 1 and left[m + 1][1] <= right[n + 1][1]):
                    add(role, left[m], right[n], left[m + 1], left[m + 1])
                    m += 1
                else:
                    add(role, left[m], right[n], right[n + 1], right[n + 1])
                    n += 1

        lines, banks, hips = [], [], []
        for v, h in zip(ends, both):
            top_, foot = max(h), min(h)
            crest = flat_point(qh, *v) if stony else (v[0] / 2, top_, v[1] / 2)
            if stony:
                foot = land_over(record['foot'], low[1])
            wet = low[1] == 'bed'
            if wet and high[1] == 'plank' and zone.get('kind') in ('town', 'route'):
                foot = top_      # the pier's own faces stand below, after both ends are read
            elif wet and zone.get('kind') in ('town', 'route') and cliff_in_water(high[0], low[0]):      # one face, from the bed to the crest
                line = [wall_point(*v, min(h)), crest]
            elif wet:
                bed_y = min(h)
                land = min(land_over(bed_y, 'bed'), top_)
                banks.append([wall_point(*v, bed_y), wall_point(*v, land)])
                foot = land
            if not (wet and zone.get('kind') in ('town', 'route') and cliff_in_water(high[0], low[0])):
                line = [(v[0] / 2, foot, v[1] / 2), crest]
            if rock and not stony and not wet:      # every height a quarter round the point stands at is a point of the line: no gap between faces
                mids = sorted({high_of(q, v) for q in quarters(v) if q in half and foot + EDGE < high_of(q, v) < top_ - EDGE})
                line = [line[0]] + [(v[0] / 2, y, v[1] / 2) for y in mids] + [line[1]]
            lines.append(line)
            # three heights: the hip of the highest runs from its corner to the lowest foot at the point; this face takes the triangle under its end
            if stony and (crest[0], crest[2]) != (v[0] / 2, v[1] / 2):
                lower = [land_over(high_of(q, v), half[q][1]) for q in quarters(v) if q in half and q != qh and half[q][1] != 'pit']
                if lower and min(lower) < foot - EDGE:
                    beds = [high_of(q, v) for q in quarters(v) if q in half and half[q][1] == 'bed']
                    if beds and zone.get('kind') in ('town', 'route') and cliff_in_water(high_of(qh, v), min(beds)):
                        under = wall_point(*v, min(beds))      # where the water faces beside start: no ledge to run to
                    else:
                        under = (v[0] / 2, min(lower), v[1] / 2)
                    hips.append((len(lines) - 1, under))
        if low[1] == 'bed' and high[1] == 'plank' and zone.get('kind') in ('town', 'route'):
            top_ = max(both[0])
            edge = round(top_ - PIER_EDGE, 4)      # the deck's edge face at the strip's outer line, the wood under it on the cell's own
            for bottom, up, out_ in ((edge, top_, True), (min(both[0]), edge, False)):
                left_, right_ = ([wall_point(*v, y) if out_ else (v[0] / 2, y, v[1] / 2) for y in (bottom, up)] for v in ends)
                add('pier', left_[0], right_[0], right_[1], left_[1])
        if banks:
            left_bank, right_bank = banks
            if name:
                out.setdefault('bank_' + bank, []).append((left_bank, right_bank))
            else:
                face(left_bank, right_bank)
        left, right = lines
        if left[-1][1] - left[0][1] > EDGE or right[-1][1] - right[0][1] > EDGE:
            face(left, right)
        for end, under in hips:
            mine = lines[end]
            other = [under, mine[-1]]
            face(*((other, mine) if end == 0 else (mine, other)))
        if not stony:
            continue
        # where walked ground beside keeps its line and this crest is drawn back, a closed end stands under the walked ground's edge
        axis = 0 if along_x else 2      # the line's own direction
        for n, v in enumerate(ends):
            step_ = 1 if v[not along_x] > ends[1 - n][not along_x] else -1
            beyond = (qh[0] + step_, qh[1]) if along_x else (qh[0], qh[1] + step_)
            across = (beyond[0] + ql[0] - qh[0], beyond[1] + ql[1] - qh[1])
            walked = side_at.get((beyond, across))
            if walked and not walked['rock'] and abs(high_of(beyond, v) - high_of(qh, v)) < EDGE and flat_point(beyond, *v) != flat_point(qh, *v):
                point, edge = lines[n][0], flat_point(beyond, *v)
                pair = [point, edge], [point, lines[n][-1]]
                if point != (v[0] / 2, point[1], v[1] / 2):
                    continue
                look = (-step_ if along_x else 0, 0 if along_x else -step_)      # back at the run, where the crest was drawn from
                way = (look[1], -look[0])
                face(*sorted(pair, key=lambda line: line[-1][0] * way[0] + line[-1][2] * way[1]))
        # where an upright run goes on from this end, its face looks at the gap the lean leaves: the end triangle closes it
        for n, v in enumerate(ends):
            step_ = 1 if v[not along_x] > ends[1 - n][not along_x] else -1
            next_low = (ql[0] + step_, ql[1]) if along_x else (ql[0], ql[1] + step_)
            turned = side_at.get((next_low, ql))
            crest = lines[n][-1]
            if not turned or turned['rock'] or abs(high_of(next_low, v) - high_of(qh, v)) > EDGE or (crest[0], crest[2]) == (v[0] / 2, v[1] / 2):
                continue
            point, top_edge = lines[n][0], (v[0] / 2, crest[1], v[1] / 2)
            front = (-step_, 0) if along_x else (0, -step_)
            way = (front[1], -front[0])
            face(*sorted(([point, top_edge], [point, crest]), key=lambda line: line[-1][0] * way[0] + line[-1][2] * way[1]))
        # an upright closed end where the low flat has itself dropped away before this side's end; it and its face run half a cell on under
        for n, v in enumerate(ends):
            if low[1] == 'bed' or ql not in half or ql[0] // 2 < 0:
                break
            mine = lines[n]
            corner_ = flat_point(ql, *v)
            gone = round(corner_[axis] - v[along_x is False] / 2, 4)
            if abs(gone) < EDGE:
                continue
            lower = [land_over(high_of(q, v), half[q][1]) for q in quarters(v) if q in half and half[q][1] != 'pit']
            bottom, level_ = min(lower), corner_[1]
            if bottom > level_ - EDGE:
                continue
            step = lambda p, k, by: tuple(round(p[i] + (by if i == k else 0), 4) for i in range(3))
            here = [(v[0] / 2, bottom, v[1] / 2), (v[0] / 2, level_, v[1] / 2)]
            there = [step(p, axis, gone) for p in here]
            face(*((here, there) if n == 0 else (there, here)))
            # under the higher side: from the point across the line, into the higher ground
            other = 2 if along_x else 0
            into = 0.5 * (1 if qh[other == 2] >= v[other == 2] else -1)
            foot_low = here[0]
            crest_low = step(here[1], axis, gone)
            run_on = [foot_low, crest_low], [step(foot_low, other, into), step(crest_low, other, into)]
            front = [0, 0]
            front[axis == 2] = -1 if gone > 0 else 1      # the low flat's own drop looks away from where its corner went
            way = (front[1], -front[0])      # left to right of a face that looks to `front`
            run_on = sorted(run_on, key=lambda line: line[0][0] * way[0] + line[0][2] * way[1])
            face(*run_on)
            x0, x1 = sorted((crest_low[0], round(step(crest_low, axis, 0.5 if gone > 0 else -0.5)[0] if axis == 0 else crest_low[0] + into, 4)))
            z0, z1 = sorted((crest_low[2], round(crest_low[2] + into if axis == 0 else crest_low[2] + (0.5 if gone > 0 else -0.5), 4)))
            add(half[ql][1], (x0, level_, z0), (x0, level_, z1), (x1, level_, z1), (x1, level_, z0))
    return out


def cut_wall(profile, high):
    """A wall's profile cut to `high` cells from its top down, at its own measure: the top row keeps its values, the foot's are the donor's at
    `high` under its top (straight between its rows), and what would lie under that is cut off. Pressed to the height instead, a sand
    wall's fade into rock lay over the little that showed."""
    low = 1 - high / profile['high']      # the share of the donor's height where the cut foot lies
    rows = profile['rows']
    for a, b in zip(rows, rows[1:]):
        if a['up'] - EDGE <= low <= b['up'] + EDGE:
            t = (low - a['up']) / (b['up'] - a['up'])
            mix = lambda m, n: m + (n - m) * t
            foot = dict(a, up=0.0, back=mix(a['back'], b['back']), up_value=mix(a['up_value'], b['up_value']),
                        fringe=a['fringe'] and b['fringe'] and (a['fringe'][0], mix(a['fringe'][1], b['fringe'][1])),
                        colour=tuple(int(round(mix(m, n))) for m, n in zip(a['colour'], b['colour'])))
            break
    above = [dict(r, up=round((r['up'] - low) / (1 - low), 6)) for r in rows if r['up'] > low + EDGE]
    return dict(profile, high=high, rows=[foot] + above)


def course_mesh(courses, wear):
    """The mesh of the banded sides {role: [(left line, right line)]}: the donor course's own sets by row. The first set is the ground's by
    place (a third of a cell), the second the rock's (along the side, the row's height), the third the fringe's (nothing on the bare
    rock), and each corner its row's colour. Normals are smooth over a role's sides, and none is stored flatter than a side (COURSE_UP)."""
    data, polys, count = bytearray(), {}, 0
    def stacked(role, left, right):
        high = max(left[-1][1] - left[0][1], right[-1][1] - right[0][1])
        if role.startswith('bank'):
            wall = courses_wear[role]['wall']
            return [cut_wall(wall, round(high, 4)) if EDGE < high < wall['high'] - EDGE else wall]
        return stack(high, courses_wear[role].get('whole'), courses_wear[role].get('half'))
    courses_wear = {role: wear[role][1] for role in courses}
    heights_of = {}      # an upright line -> the row heights of each side that stands on it
    for role, sides_ in courses.items():
        for left, right in sides_:
            made = stacked(role, left, right)
            total = sum(c['high'] for c in made)
            for line in (tuple(left), tuple(right)):
                foot, top, done, ys = line[0][1], line[-1][1], 0.0, set()
                for c in made:
                    ys |= {round(foot + (top - foot) * (done + r['up'] * c['high']) / total, 4) for r in c['rows']}
                    done += c['high']
                heights_of.setdefault(line, []).append(ys)
    # two sides of different courses on one line bent it each its own way and the sky showed between them: such a line stays straight, and
    # both take every row point of either on it
    uneven = {line: set().union(*all_) for line, all_ in heights_of.items() if any(ys != all_[0] for ys in all_)}

    def with_rows(line):
        out = [line[0]]
        for a, b in zip(line, line[1:]):
            for y in sorted(y for y in uneven.get(tuple(line), ()) if a[1] + 1e-3 < y < b[1] - 1e-3):
                t = (y - a[1]) / (b[1] - a[1])
                out.append((a[0] + (b[0] - a[0]) * t, y, a[2] + (b[2] - a[2]) * t))
            out.append(b)
        return out
    whole = shared_whole([side for sides_ in courses.values() for side in sides_]) - set(uneven)
    # a whole number that keeps a cave's rim coordinate above zero (its u goes by x - z of a line's middle)
    past = 1 + math.ceil(max([(line[0][2] + line[-1][2] - line[0][0] - line[-1][0]) / 2 for side in courses.get('course_cave', ()) for line in side], default=0))
    for role, sides_ in sorted(courses.items()):
        profiles = wear[role][1]
        faces_, normals = [], {}
        for side in sides_:
            left, right = side
            made = stacked(role, left, right)
            held = tuple(left) not in whole, tuple(right) not in whole
            left, right = with_rows(left), with_rows(right)
            along = 0 if abs(right[0][0] - left[0][0]) >= abs(right[0][2] - left[0][2]) else 2
            for band in banded(left, right, made, held):
                q = band['points']
                u, v = [q[1][i] - q[0][i] for i in range(3)], [q[2][i] - q[0][i] for i in range(3)]
                n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
                if not any(n):
                    u, v = [q[2][i] - q[0][i] for i in range(3)], [q[3][i] - q[0][i] for i in range(3)]
                    n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
                    if not any(n):
                        continue
                length = math.sqrt(sum(c * c for c in n))
                for p in set(q):
                    have = normals.setdefault(p, [0.0, 0.0, 0.0])
                    for i in range(3):
                        have[i] += n[i] / length
                rows = band['rows']
                worn = all(r['fringe'] for r in rows)
                # a cave's picture runs by (x - z) of each upright line's middle, from foot and crest: no shear up the slope, one value on a
                # line two faces share, and lines that start at one point of an inside corner still differ (no level stripes)
                feet = [[(side[i][0][k] + side[i][-1][k]) / 2 for k in range(3)] for i in (0, 1, 1, 0)] if role == 'course_cave' else None
                faces_.append((q, rows, worn, along, made[band['course']], feet))
        for q, rows, worn, along, profile, feet in faces_:
            for i, (p, row) in enumerate(zip(q, (rows[0], rows[0], rows[1], rows[1]))):
                n = normals[p]
                length = math.sqrt(sum(c * c for c in n)) or 1.0
                n = [c / length for c in n]
                if n[1] > COURSE_UP:      # where two top bands meet in an inside corner their sum points up past the piece writer's limit
                    level = math.sqrt(1 - COURSE_UP * COURSE_UP) / (math.hypot(n[0], n[2]) or 1.0)
                    n = [n[0] * level, COURSE_UP, n[2] * level]
                s = feet[i][0] - feet[i][2] if feet else p[along]
                if worn and feet:      # the piece writer lays a rim only where this u is over -0.04: past every x - z of the mesh
                    fringe = ((s + past) * abs(row['fringe'][0]), row['fringe'][1])
                else:
                    fringe = (s * row['fringe'][0], row['fringe'][1]) if worn else (-0.05, 0.9)
                data += struct.pack('<12f4B', p[0] * UNITS, p[1] * UNITS, p[2] * UNITS, *n,
                                    p[0] / 3, -p[2] / 3, s * profile['rate'], row['up_value'], *fringe, *row['colour'])
            polys.setdefault(rows[1].get('material', profile['material']), []).extend([count, count + 1, count + 2, count, count + 2, count + 3])
            count += 4
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)] + [dict(type=k, fmt=0, count=2) for k in (3, 4, 5)] + [dict(type=7, fmt=3, count=4)]
    return dict(polys=[dict(material=m, faces=f) for m, f in sorted(polys.items())], attrs=attrs, data=bytes(data))


CUT_FOOT = 0.1      # a cut bank's side goes this far under the water


def cut_faces(cut, kept, level):
    """The sides of a bank the maker cut over water (make_zone.zone_glb `banks`): one upright quad under every edge a triangle left out shares
    with a triangle kept, from the edge down to just under the water, looking over the water. Without them the cut was a bare hole in the ledge
    (Route 12, BUG-1f017983). `cut`, `kept`: triangles as three (x, y, z) in cells; `level`: the water's height."""
    point = lambda p: tuple(round(float(c), 2) for c in p)
    edges = lambda t: ((t[0], t[1]), (t[1], t[2]), (t[2], t[0]))
    stays = {frozenset((point(a), point(b))) for t in kept for a, b in edges(t)}
    quads, done = [], set()
    low = round(level - CUT_FOOT, 4)
    for t in cut:
        mid = [sum(p[i] for p in t) / 3 for i in (0, 2)]
        for a, b in edges(t):
            key = frozenset((point(a), point(b)))
            if key in done or key not in stays or max(a[1], b[1]) <= level + EDGE:
                continue
            ux, uz = b[0] - a[0], b[2] - a[2]
            if abs(ux) + abs(uz) < 0.01:      # an upright edge stands no side
                continue
            done.add(key)
            if -uz * (mid[0] - (a[0] + b[0]) / 2) + ux * (mid[1] - (a[2] + b[2]) / 2) < 0:
                a, b, ux, uz = b, a, -ux, -uz
            quads.append(((a[0], low, a[2]), (b[0], low, b[2]), tuple(b), tuple(a)))
    return quads


def model_of(shapes, wear, donor):
    """A model (as gfbmdl.load gives one) of `shapes` (faces(), or some of its roles) wearing `wear` {role: (the number of a material of the
    donor model, {attribute: its two picture rows} for a flat face, or None, and the picture's repeat over a cell)}. A role of courses
    (`course_<row>`, `bank_<row>`) holds sides as their two upright lines, and is worn by the profiles of its row ({'whole', 'half'} or
    {'wall'}) in place of the picture rows."""
    courses = {role: shapes[role] for role in shapes if role.startswith(COURSED)}
    shapes = {role: quads for role, quads in shapes.items() if role not in courses}
    kinds = sorted({kind for role in shapes for kind in (wear[role][1] or {}) if kind != 7} | {3})
    buffers = {}      # whether its corners say a soil weight (a road of the floor's own soil layer) -> (data, {material: faces})
    for role, quads in sorted(shapes.items()):
        material, rows, repeat = wear[role]
        soiled = 7 in (rows or {})
        data, polys = buffers.setdefault(soiled, (bytearray(), {}))
        for q in quads:
            u, v = [q[1][i] - q[0][i] for i in range(3)], [q[2][i] - q[0][i] for i in range(3)]
            normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
            length = math.sqrt(sum(n * n for n in normal)) or 1.0
            flat = max(p[1] for p in q) - min(p[1] for p in q) < EDGE
            along = 0 if abs(normal[2]) >= abs(normal[0]) else 2      # the picture runs along the side the face looks to
            high = max(p[1] for p in q)
            at = len(data) // (4 * (6 + 2 * len(kinds) + soiled))
            stored = [n / length for n in normal]
            if role in ('wall', 'pit') and not flat and stored[1] > COURSE_UP:      # flatter, the piece writer gives it the ground's picture
                level = math.sqrt(1 - COURSE_UP * COURSE_UP) / (math.hypot(stored[0], stored[2]) or 1.0)
                stored = [stored[0] * level, COURSE_UP, stored[2] * level]
            for p in q:
                values = [p[0] * UNITS, p[1] * UNITS, p[2] * UNITS, *stored]
                for kind in kinds:
                    if not flat and kind == 5:      # no lip layer on a slope: the lip is a band at a crest (zone_glb lays it where u is over it)
                        values += [-0.05, 0.0]
                    elif not flat:
                        values += [p[along] * repeat, (high - p[1]) * repeat]
                    elif rows:
                        row = rows.get(kind) or next(iter(rows.values()))
                        values += [r[0] * p[0] + r[1] * p[2] + r[2] for r in row]
                    else:
                        values += [p[0] * repeat, p[2] * repeat]
                data += struct.pack('<%df' % len(values), *values)
                if soiled:
                    data += struct.pack('<4B', 255, 255, 255, 255)
            polys.setdefault(material, []).extend([at, at + 1, at + 2, at, at + 2, at + 3])
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)] + [dict(type=k, fmt=0, count=2) for k in kinds]
    meshes = [dict(polys=[dict(material=m, faces=f) for m, f in sorted(polys.items())],
                   attrs=attrs + ([dict(type=7, fmt=3, count=4)] if soiled else []), data=bytes(data))
              for soiled, (data, polys) in sorted(buffers.items()) if polys]
    if courses:
        meshes.append(course_mesh(courses, wear))
    return dict(textures=donor['textures'], materials=donor['materials'], bones=[dict(name='ground', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))],
                groups=[dict(bone=0, mesh=n) for n in range(len(meshes))], meshes=meshes)
