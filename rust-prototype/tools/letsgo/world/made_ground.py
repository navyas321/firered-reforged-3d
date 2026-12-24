"""The made ground of an added place (FORM.md, "Added zones"), by rule from its zone file: a face over every half of every cell at its height
(walked ground by its kind, a mass of rock's lid, the bed under water) and a closed wall on every side where two heights differ. Pure but for
the material it is given to wear."""
import math
import struct

import added_cells
import made_ice
import skirt

UNITS = 100.0
COURSES = (1, 1, 2, 3)      # D-1665: how many courses a cave's rock stands, by its step from the walk (the fourth and on: three)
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
    out, n = {}, 0
    while edge:
        n += 1
        new = []
        for x, z in edge:
            for cell in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if cell in shut and cell not in out:
                    out[cell] = n
                    new.append(cell)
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
    """({top cell: its height}, {half cell of a face: (its corners' heights, round it as faces() takes them, the face's lowest and highest)})
    of a town's or a route's rock. A cell of the zone's `tops` is a top: flat, all that touch at one height, a course over the highest walk
    nearest any of them (a rock cell's own height). Every other rock cell is face, with no height of its own: a corner of it that touches
    walked ground, a top or the water's land has that height, every corner inside is the mean of its neighbours."""
    rock = rocks(zone)
    if not rock:
        return {}, {}
    cells = zone['cells']
    heights = zone.get('heights') or [[0] * len(row) for row in cells]
    marked = zone.get('tops') or [' ' * len(row) for row in cells]
    top = {(x, z) for x, z in rock if marked[z][x] == 'T'}
    tops = {}
    for patch in components(top):
        high = round(max(heights[z][x] for x, z in patch) / 100 + TOP, 4)
        tops.update({cell: high for cell in patch})
    face = rock - top
    slopes = {**flights(zone), **flights(zone, 'waterfall')}

    def beside(vi, vj, a, b):
        """The height the half cell (a, b) gives the corner (vi, vj), and whether it is a top's; None where it gives none."""
        x, z = a // 2, b // 2
        if not (0 <= z < len(cells) and 0 <= x < len(cells[z])) or (x, z) in face or cells[z][x] == ' ':
            return None
        if (x, z) in tops:
            return tops[x, z], True
        if (x, z) in slopes:
            middle, rise = slopes[x, z]
            return round(middle + rise * (0.5 - (vj / 2 - z)), 4), False
        return round(heights[z][x] / 100 + (added_cells.BANK / UNITS if cells[z][x] == '~' else 0), 4), False
    field = {}
    for patch in components(face):
        quarters = [(i, j) for x, z in sorted(patch) for j in (2 * z, 2 * z + 1) for i in (2 * x, 2 * x + 1)]
        ring = lambda i, j: ((i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j))
        corners = sorted({v for q in quarters for v in ring(*q)})
        fixed, topped = {}, False
        for vi, vj in corners:
            found = [f for a in (vi - 1, vi) for b in (vj - 1, vj) if (f := beside(vi, vj, a, b))]
            if found:
                fixed[vi, vj] = min(h for h, _ in found)
                topped = topped or any(t for _, t in found)
        if not fixed or (not topped and max(fixed.values()) - min(fixed.values()) < EDGE):      # one height all round: a kerb
            under = min(fixed.values()) if fixed else max(heights[z][x] for x, z in patch) / 100
            here = {v: round(under + KERB, 4) for v in corners}
        else:
            here = {v: fixed.get(v, sum(fixed.values()) / len(fixed)) for v in corners}
            free = [v for v in corners if v not in fixed]
            moved = 1.0
            while moved > 1e-6:
                moved = 0.0
                for vi, vj in free:
                    round_ = [here[n] for n in ((vi + 1, vj), (vi - 1, vj), (vi, vj + 1), (vi, vj - 1)) if n in here]
                    mean = sum(round_) / len(round_)
                    moved = max(moved, abs(mean - here[vi, vj]))
                    here[vi, vj] = mean
            here = {v: round(h, 4) for v, h in here.items()}
        low, high = min(here.values()), max(here.values())
        for q in quarters:
            field[q] = tuple(here[v] for v in ring(*q)), low, high
    return tops, field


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
    tops_, field = rock_field(zone)
    out = {}
    for (x, z), (cx, cz) in past.items():
        here = round(heights[cz][cx] / 100 + tops.get('r', 0) * course((x, z)), 4), 'lid'
        for i in (2 * x, 2 * x + 1):
            out[i, 2 * z] = out[i, 2 * z + 1] = here
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            if (x, z) in wells:
                continue
            h = heights[z][x] / 100
            if c == '~':
                here = [(h - BED, 'bed')] * 2
            elif c == '#':
                letter = walls[z][x] if walls else ' '
                if letter == ' ' and zone.get('kind') == 'cave':
                    letter = 'r'
                if (x, z) in tops_:      # a mass of rock's flat top
                    for i in (2 * x, 2 * x + 1):
                        out[i, 2 * z] = out[i, 2 * z + 1] = tops_[x, z], 'lid'
                    continue
                if (2 * x, 2 * z) in field:      # a face: its height is its corners'
                    for q in ((i, j) for i in (2 * x, 2 * x + 1) for j in (2 * z, 2 * z + 1)):
                        four, low, high = field[q]
                        out[q] = round(sum(four) / 4, 4), 'face' if max(four) - min(four) > EDGE else 'lid'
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
    return out


def sides(zone, tops, half=None):
    """Every side between two half cells of different height, as dict(cell (of the high side), turn (it faces, made_edges.SIDES), line and start
    (where it runs, cells), length, low, high, low_role, high_role, foot, lean). `foot` is `low`. `lean`: how far back from `line` the side's
    top lies (rock, but at a door)."""
    half = surface(zone, tops) if half is None else half
    cells = zone['cells']
    wide, deep = len(cells[0]) * 2, len(cells) * 2
    none = (0.0, 'out')      # past the zone's edge: the lowest ground's height
    cave = zone.get('kind') == 'cave'
    slopes = {**flights(zone), **flights(zone, 'waterfall')}
    upright = doorways(zone)
    rock = rocks(zone) - {(i // 2, j // 2) for (i, j), (_, role) in half.items() if role == 'face'}
    out = []
    if not half:
        return out
    lows, highs = [min(k[n] for k in half) for n in (0, 1)], [max(k[n] for k in half) for n in (0, 1)]
    for j in range(lows[1] - 1, highs[1] + 1):
        for i in range(lows[0] - 1, highs[0] + 1):
            here = half.get((i, j), none)
            x0, x1, z0, z1 = i / 2, (i + 1) / 2, j / 2, (j + 1) / 2
            for there, along_x, at in ((half.get((i + 1, j), none), False, (i + 1, j)), (half.get((i, j + 1), none), True, (i, j + 1))):
                if abs(here[0] - there[0]) < EDGE or 'face' in (here[1], there[1]):      # a face's edge is its neighbours'
                    continue
                if (here[1] == 'out' and there[0] < 0) or (there[1] == 'out' and here[0] < 0):      # a bed at the edge stays open
                    continue
                if (i // 2, j // 2) in slopes and (at[0] // 2, at[1] // 2) in slopes:      # a slope's own quarters meet
                    continue
                first = here[0] > there[0]      # the high side is this half
                low, high = (there, here) if first else (here, there)
                hi, lo = ((i, j), at) if first else (at, (i, j))
                turn = (0 if first else 180) if along_x else (90 if first else 270)
                lean = 0
                if low[1] not in ('out', 'pit') and (lo[0] // 2, lo[1] // 2) not in upright:
                    if cave and high[1] == 'lid':
                        lean = LEAN
                    elif (hi[0] // 2, hi[1] // 2) in rock:
                        lean = lean_of(high[0], low[0], low[1])
                out.append(dict(cell=(hi[0] // 2, hi[1] // 2), turn=turn, line=z1 if along_x else x1, start=x0 if along_x else z0, length=0.5,
                                low=low[0], high=high[0], low_role=low[1], high_role=high[1], foot=low[0], lean=lean))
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
                return dict(up=u, back=mix(a['back'], b['back']), up_value=mix(a['up_value'], b['up_value']),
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


def levelled(triangle, levels):
    """[(k, corners)]: the parts of a sloped `triangle` between `levels` k and k + 1 (heights, rising), cut along the level, wound as it is."""
    def clip(poly, y, above):
        out = []
        for a, b in zip(poly, poly[1:] + poly[:1]):
            ina, inb = (a[1] >= y - EDGE, b[1] >= y - EDGE) if above else (a[1] <= y + EDGE, b[1] <= y + EDGE)
            if ina:
                out.append(a)
            if ina != inb and abs(b[1] - a[1]) > EDGE:
                t = (y - a[1]) / (b[1] - a[1])
                out.append(tuple(a[i] + (b[i] - a[i]) * t for i in range(3)))
        return out
    out = []
    flat = max(p[1] for p in triangle) - min(p[1] for p in triangle) < EDGE
    for k, (low, high) in enumerate(zip(levels, levels[1:])):
        poly = clip(clip(list(triangle), low, True), high, False)
        poly = [p for n, p in enumerate(poly) if any(abs(p[i] - poly[n - 1][i]) > EDGE for i in range(3))]
        if len(poly) < 3 or (not flat and max(p[1] for p in poly) - min(p[1] for p in poly) < EDGE):
            continue
        out.append((k, poly))
        if flat:
            break
    return out


def bare_ends(rows, foot, lip):
    """`rows` of a course without its foot's fringe (not `foot`) or its top's (not `lip`): those rows take the bare rock's, as the course has it
    between them."""
    bare = next((r for r in rows if not r['fringe']), None)
    if not bare:
        return rows
    first, last = rows.index(bare), max(n for n, r in enumerate(rows) if not r['fringe'])
    return [dict(r, fringe=None, colour=bare['colour']) if (n < first and not foot) or (n > last and not lip) else r for n, r in enumerate(rows)]


def slope_pieces(slope, profiles):
    """[(corners, their rows' values, profile)] of one triangle of a face, {slope, foot, high}: whole courses from the face's lowest foot up, the
    rows of each at their own heights, the triangle cut along each row's level. Only the lowest foot has the grass fringe, only the highest top
    the lip. Each corner's values: (up_value, fringe or None, colour)."""
    foot, high = slope['foot'], slope['high']
    made = stack(high - foot, profiles.get('whole'), profiles.get('half'))
    total = sum(c['high'] for c in made)
    levels, rows, done = [], [], 0.0
    for n, course in enumerate(made):
        worn = bare_ends(course['rows'], n == 0, n == len(made) - 1)
        for k, row in enumerate(worn):
            if k == 0 and n:
                continue
            levels.append(foot + (high - foot) * (done + row['up'] * course['high']) / total)
            if k:
                rows.append((worn[k - 1], row, course))
        done += course['high']
    out = []
    for k, corners in levelled(slope['slope'], levels):
        a, b, course = rows[k]
        values = []
        for p in corners:
            t = min(max((p[1] - levels[k]) / (levels[k + 1] - levels[k]), 0.0), 1.0) if levels[k + 1] - levels[k] > EDGE else 0.0
            fringe = (a['fringe'][0], a['fringe'][1] + (b['fringe'][1] - a['fringe'][1]) * t) if a['fringe'] and b['fringe'] else None
            values.append((a['up_value'] + (b['up_value'] - a['up_value']) * t, fringe,
                           tuple(int(round(m + (n - m) * t)) for m, n in zip(a['colour'], b['colour']))))
        out.append((corners, values, course))
    return out


def faces(zone, tops, row=None):
    """{role: [four corners (x, y, z) in cells, round the face, its front the way they turn]}: the ground's roles, 'wall' and 'shore' (a wall
    that stands in water). With `row` (a high side's ground role -> its cliff row), a town's or a route's sides are not walls: they are
    'course_<row>' and, under water's land, 'bank_<row>', each side as its two upright lines (banded()); a face of rock is 'course_<row>' too,
    each triangle as dict(slope, foot, high). A mass of rock's flat top is 'rock'."""
    half = surface(zone, tops)
    out = {}

    def add(role, *corners):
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
    tops_, field = rock_field(zone)
    rock = rocks(zone) - {(i // 2, j // 2) for (i, j), (_, role) in half.items() if role == 'face'}      # whose sides lean: a face is its own slope

    def along_of(x, z):      # which way a face's picture runs on the cell: across the way it falls, one for the whole cell
        fall = [0.0, 0.0]
        for q in ((i, j) for i in (2 * x, 2 * x + 1) for j in (2 * z, 2 * z + 1) if (i, j) in field):
            a, b, c, d = field[q][0]      # (i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)
            fall[0] += abs(c + d - a - b)
            fall[1] += abs(b + c - a - d)
        return 0 if fall[1] >= fall[0] - EDGE else 2

    def level(q, vj):      # a quarter's own height along the lattice line z = vj / 2: flat, but on a cave's flight
        cell = q[0] // 2, q[1] // 2
        if cell in slopes:
            middle, rise = slopes[cell]
            return round(middle + rise * (0.5 - (vj / 2 - cell[1])), 4)
        return half[q][0]

    def corner(q, vi, vj):
        """The height of quarter `q` at the lattice point (vi, vj): a cave's mass comes down there to the lowest quarter round the point."""
        if q in field:
            return field[q][0][ring(*q).index((vi, vj))]
        here = level(q, vj)
        if not cave or half[q][1] != 'lid':
            return here
        round_ = [(a, b) for a in (vi - 1, vi) for b in (vj - 1, vj) if (a, b) in half]
        return min([here] + [level(o, vj) for o in round_ if half[o][1] != 'pit' and (o[0] // 2, o[1] // 2) not in upright])
    ring = lambda i, j: ((i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j))      # a quarter's corners, round the face that looks up
    heights = {q: tuple(corner(q, *v) for v in ring(*q)) for q in half}

    def shore(vi, vj):
        """(the beds, the land, the land's height over that water) round a lattice point of a town's or a route's shore; no beds elsewhere."""
        round_ = [(a, b) for a in (vi - 1, vi) for b in (vj - 1, vj) if (a, b) in half]
        bed = [q for q in round_ if half[q][1] == 'bed']
        land = [q for q in round_ if half[q][1] not in ('bed', 'waterfall', 'pit')]
        if not (bed and land and zone.get('kind') in ('town', 'route')):
            return [], land, 0.0
        if any((a // 2, b // 2) in slopes for a, b in land):      # a flight down to the water goes out whole, no ledge on it
            return bed, land, 99.0
        return bed, land, round(min(half[q][0] for q in bed) + BED + added_cells.BANK / UNITS, 4)

    def place(vi, vj, h):
        """Where the corner at height `h` over the lattice point (vi, vj) stands: at an open-air rock side it is drawn back into the high
        ground by the side's lean, so that the face under it slopes."""
        x, z = vi / 2, vj / 2
        sign = lambda n: (n > 0) - (n < 0)
        round_ = [(a, b) for a in (vi - 1, vi) for b in (vj - 1, vj) if (a, b) in half]
        bed, land, foot = shore(vi, vj)
        if bed and h <= foot + EDGE:      # the land stands out to the water's wall, to its own height over that water
            x += sign(sum(a for a, _ in bed) * len(land) - sum(a for a, _ in land) * len(bed)) * WALL_OUT
            z += sign(sum(b for _, b in bed) * len(land) - sum(b for _, b in land) * len(bed)) * WALL_OUT
            return round(x, 4), h, round(z, 4)
        if not rock:
            return x, h, z
        high = [q for q in round_ if abs(heights[q][ring(*q).index((vi, vj))] - h) < EDGE]
        if not any((a // 2, b // 2) in rock for a, b in high):
            return x, h, z
        low = [(q, heights[q][ring(*q).index((vi, vj))]) for q in round_ if heights[q][ring(*q).index((vi, vj))] < h - EDGE
               and half[q][1] != 'pit' and (q[0] // 2, q[1] // 2) not in upright]
        if not low:
            return x, h, z
        back = max(lean_of(h, y, half[q][1]) for q, y in low)
        # towards the low quarters from the high ones: at the grid's edge only one row of each stands, and it pulls no point out of the zone
        dx = sign(sum(a for (a, _), _ in low) * len(high) - sum(a for a, _ in high) * len(low))
        dz = sign(sum(b for (_, b), _ in low) * len(high) - sum(b for _, b in high) * len(low))
        return x - dx * back, h, z - dz * back
    for x, z in sorted({(i // 2, j // 2) for i, j in half}, key=lambda c: (c[1], c[0])):
        own = [(i, j) for j in (2 * z, 2 * z + 1) for i in (2 * x, 2 * x + 1) if (i, j) in half]
        level_ = len({h for q in own for h in heights[q]}) == 1
        straight = level_ and all(place(i, j, heights[own[0]][0])[::2] == (i / 2, j / 2) for i in (2 * x, 2 * x + 1, 2 * x + 2) for j in (2 * z, 2 * z + 1, 2 * z + 2))
        if len(own) == 4 and len({half[q] for q in own}) == 1 and straight:
            h, role = heights[own[0]][0], 'rock' if (x, z) in tops_ else half[own[0]][1]
            add(role, (x, h, z), (x, h, z + 1), (x + 1, h, z + 1), (x + 1, h, z))
            continue
        for q in own:
            corners = [place(*v, h) for v, h in zip(ring(*q), heights[q])]
            ys = [p[1] for p in corners]
            odd = next((n for n in range(4) if len(set(ys[:n] + ys[n + 1:])) == 1 and ys[n] != ys[n - 1]), 0)
            sloped = half[q][1] in ('lid', 'face') and max(ys) - min(ys) > EDGE
            turned = corners[odd:] + corners[:odd]      # the fold goes through the odd corner
            name = sloped and q in field and row and row('rock')      # the bare rock's: a grass cliff lays lawn on a gentle face
            if name:      # a face is banded by its own height (course_mesh)
                for tri in ((turned[0], turned[1], turned[2]), (turned[0], turned[2], turned[3])):
                    out.setdefault('course_' + name, []).append(dict(slope=tri, foot=field[q][1], high=field[q][2], along=along_of(q[0] // 2, q[1] // 2)))
                continue
            add('wall' if sloped else 'rock' if (q[0] // 2, q[1] // 2) in tops_ else half[q][1], *turned)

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
        # each end's upright line runs through every height a quarter round that point stands at, leaning as each does: faces beside it
        # share the line, so no gap opens between them
        lines, ledges = [], []
        for v, h in zip(ends, both):
            round_ = [(m, n) for m in (v[0] - 1, v[0]) for n in (v[1] - 1, v[1]) if (m, n) in half]
            between = {y for y in (heights[q][ring(*q).index(v)] for q in round_) if rock and min(h) + EDGE < y < max(h) - EDGE}
            beds, _, foot = shore(*v)
            ys = between | set(h)
            over = beds and min(ys) < foot - EDGE and max(ys) > foot + EDGE
            line, ledge = [], None
            for y in sorted(ys | ({foot} if over else set())):
                line.append(place(*v, y))
                if over and abs(y - foot) < EDGE:      # the ledge on the wall's top, back to the line the rock stands on
                    ledge = len(line)
                    line.append((v[0] / 2, foot, v[1] / 2))
            lines.append(line)
            ledges.append(ledge)
        left, right = lines
        quad = [left[0], right[0], right[-1], left[-1]]
        role = 'waterfall' if high[1] == 'waterfall' else 'pit' if low[1] == 'pit' else 'shore' if low[1] == 'bed' else 'wall'
        name = row and zone.get('kind') in ('town', 'route') and role in ('wall', 'shore') and low[1] != 'out' and row(high[1])
        if name:
            course, bank = ('bare', name) if name == 'sand' else (name, name)      # Let's Go has no sand cliff
            if ledges == [None, None]:
                out.setdefault('bank_' + bank if role == 'shore' else 'course_' + course, []).append((left, right))
                continue
            i, j = ledges      # the wall up to the land's height over the water, its ledge, and the courses standing on it
            upper = [left if i is None else left[i:], right if j is None else right[j:]]
            if i is not None and j is not None:
                out.setdefault('bank_' + bank, []).append((left[:i], right[:j]))
                add('shore', left[i - 1], right[j - 1], right[j], left[i])
            elif i is not None:      # one end alone stands in the water: the gap under its ledge closes to the other end's foot
                for k in range(i):
                    add('shore', left[k], right[0], left[k + 1], left[k + 1])
            else:
                for k in range(j):
                    add('shore', left[0], right[k], right[k + 1], right[k + 1])
            if any(line[-1][1] - line[0][1] > EDGE for line in upper):
                out.setdefault('course_' + course, []).append(tuple(upper))
            continue
        if len(left) == 2 and len(right) == 2:
            if right[0] == right[-1]:      # the face comes to a point at its far end: start at the near one, so that it says which way it looks
                quad = quad[3:] + quad[:3]
            add(role, *quad)
            continue
        m, n = 0, 0      # a strip of triangles up the two lines
        while m < len(left) - 1 or n < len(right) - 1:
            if n == len(right) - 1 or (m < len(left) - 1 and left[m + 1][1] <= right[n + 1][1]):
                add(role, left[m], right[n], left[m + 1], left[m + 1])
                m += 1
            else:
                add(role, left[m], right[n], right[n + 1], right[n + 1])
                n += 1
    return out


def course_mesh(courses, wear):
    """The mesh of the banded sides {role: [(left line, right line)]}: the donor course's own sets by row. The first set is the ground's by
    place (a third of a cell), the second the rock's (along the side, the row's height), the third the fringe's (nothing on the bare
    rock), and each corner its row's colour. Normals are smooth over a role's sides."""
    data, polys, count = bytearray(), {}, 0
    whole = shared_whole([side for sides_ in courses.values() for side in sides_ if not isinstance(side, dict)])
    for role, sides_ in sorted(courses.items()):
        profiles = wear[role][1]
        faces_, normals, slopes = [], {}, []
        for side in sides_:
            if isinstance(side, dict):
                for q, values, profile in slope_pieces(side, profiles):
                    u, v = [q[1][i] - q[0][i] for i in range(3)], [q[-1][i] - q[0][i] for i in range(3)]
                    n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
                    length = math.sqrt(sum(c * c for c in n))
                    if length < 1e-9:
                        continue
                    q = [tuple(round(c, 4) for c in p) for p in q]
                    for p in set(q):
                        have = normals.setdefault(p, [0.0, 0.0, 0.0])
                        for i in range(3):
                            have[i] += n[i] / length
                    slopes.append((q, values, side.get('along', 0 if abs(n[2]) >= abs(n[0]) else 2), profile))
                continue
            left, right = side
            if role.startswith('bank'):
                made = [profiles['wall']]
            else:
                high = max(left[-1][1] - left[0][1], right[-1][1] - right[0][1])
                made = stack(high, profiles.get('whole'), profiles.get('half'))
            along = 0 if abs(right[0][0] - left[0][0]) >= abs(right[0][2] - left[0][2]) else 2
            for band in banded(left, right, made, (tuple(left) not in whole, tuple(right) not in whole)):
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
                faces_.append((q, rows, worn, along, made[band['course']]))
        for q, rows, worn, along, profile in faces_:
            for p, row in zip(q, (rows[0], rows[0], rows[1], rows[1])):
                n = normals[p]
                length = math.sqrt(sum(c * c for c in n)) or 1.0
                s = p[along]
                fringe = (s * row['fringe'][0], row['fringe'][1]) if worn else (-0.05, 0.9)
                data += struct.pack('<12f4B', p[0] * UNITS, p[1] * UNITS, p[2] * UNITS, *[c / length for c in n],
                                    p[0] / 3, -p[2] / 3, s * profile['rate'], row['up_value'], *fringe, *row['colour'])
            polys.setdefault(profile['material'], []).extend([count, count + 1, count + 2, count, count + 2, count + 3])
            count += 4
        for q, values, along, profile in slopes:
            for p, (up_value, fringe, colour) in zip(q, values):
                n = normals[p]
                length = math.sqrt(sum(c * c for c in n)) or 1.0
                s = p[along]
                # set 0 is the side set turned over, as the game reads it on a steep triangle: whatever a face's tilt, it wears the rock's side
                data += struct.pack('<12f4B', p[0] * UNITS, p[1] * UNITS, p[2] * UNITS, *[c / length for c in n],
                                    s * profile['rate'], 1 - up_value, s * profile['rate'], up_value, *((s * fringe[0], fringe[1]) if fringe else (-0.05, 0.9)), *colour)
            polys.setdefault(profile['material'], []).extend(x for n in range(1, len(q) - 1) for x in (count, count + n, count + n + 1))
            count += len(q)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)] + [dict(type=k, fmt=0, count=2) for k in (3, 4, 5)] + [dict(type=7, fmt=3, count=4)]
    return dict(polys=[dict(material=m, faces=f) for m, f in sorted(polys.items())], attrs=attrs, data=bytes(data))


def model_of(shapes, wear, donor):
    """A model (as gfbmdl.load gives one) of `shapes` (faces(), or some of its roles) wearing `wear` {role: (the number of a material of the
    donor model, {attribute: its two picture rows} for a flat face, or None, and the picture's repeat over a cell)}. A role of courses
    (`course_<row>`, `bank_<row>`) holds sides as their two upright lines, and is worn by the profiles of its row ({'whole', 'half'} or
    {'wall'}) in place of the picture rows."""
    courses = {role: shapes[role] for role in shapes if role.startswith(COURSED)}
    shapes = {role: quads for role, quads in shapes.items() if role not in courses}
    kinds = sorted({kind for role in shapes for kind in (wear[role][1] or {})} | {3})
    data, polys = bytearray(), {}
    for role, quads in sorted(shapes.items()):
        material, rows, repeat = wear[role]
        for q in quads:
            u, v = [q[1][i] - q[0][i] for i in range(3)], [q[2][i] - q[0][i] for i in range(3)]
            normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
            length = math.sqrt(sum(n * n for n in normal)) or 1.0
            flat = max(p[1] for p in q) - min(p[1] for p in q) < EDGE
            along = 0 if abs(normal[2]) >= abs(normal[0]) else 2      # the picture runs along the side the face looks to
            high = max(p[1] for p in q)
            at = len(data) // (4 * (6 + 2 * len(kinds)))
            for p in q:
                values = [p[0] * UNITS, p[1] * UNITS, p[2] * UNITS, *[n / length for n in normal]]
                for kind in kinds:
                    if not flat:
                        values += [p[along] * repeat, (high - p[1]) * repeat]
                    elif rows:
                        row = rows.get(kind) or next(iter(rows.values()))
                        values += [r[0] * p[0] + r[1] * p[2] + r[2] for r in row]
                    else:
                        values += [p[0] * repeat, p[2] * repeat]
                data += struct.pack('<%df' % len(values), *values)
            polys.setdefault(material, []).extend([at, at + 1, at + 2, at, at + 2, at + 3])
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)] + [dict(type=k, fmt=0, count=2) for k in kinds]
    meshes = [dict(polys=[dict(material=m, faces=f) for m, f in sorted(polys.items())], attrs=attrs, data=bytes(data))] if polys else []
    if courses:
        meshes.append(course_mesh(courses, wear))
    return dict(textures=donor['textures'], materials=donor['materials'], bones=[dict(name='ground', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))],
                groups=[dict(bone=0, mesh=n) for n in range(len(meshes))], meshes=meshes)
