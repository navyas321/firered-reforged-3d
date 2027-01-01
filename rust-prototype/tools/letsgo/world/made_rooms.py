"""The walls and counters of a room Let's Go has none for, made by rule in its cells (design-added-places M6): one height field over the room
(field()), a face wherever a shut cell stands higher than its neighbour, and a top on every one lower than the wall. The south side is open:
a sill there is no higher than the camera's line to the feet of a player on the cell before it (nothing fades, D-1550)."""
import math
import struct

UNITS = 100      # as gfbmdl gives positions
TALL = 3.0      # D-1665: how high a made wall stands where its donor's cuts say none
UNDER = -0.3      # how far under the floor the black lies south of a room
DOWN = 6.0      # how far a tower's wall goes down under its roof's south edge


def sill(pitch):
    """How high a south wall may stand: the camera's line to the feet half a cell before it (`pitch`: degrees from the ground)."""
    return math.floor(50 * math.tan(math.radians(pitch))) / 100


COUNTER = PARTITION = 0.74      # a counter, and a wall FireRed draws across a room: a player north of one is hidden to the knee at most
NEAR = ((0, 1), (1, 0), (-1, 0), (0, -1))      # a cell's four sides: south, east, west, north


def capped(floor, x, z, height, pitch):
    """How high the wall cell (x, z) may stand so that the floor north of it in its column is seen over it: the camera's line to the feet on
    the nearest floor there, at the cell's north edge (D-1550). `height` where no floor is north of it, or the line passes over it."""
    north = [n for n in range(z) if (x, n) in floor]
    if not north:
        return height
    return min(height, math.floor(100 * (z - (max(north) + 0.5)) * math.tan(math.radians(pitch))) / 100)


def floors(cells, shown=()):
    """The walked cells of a room whose rows are `cells` ('.' floor, '~' water), with the shut cells `shown`: a thing's, a person's or a
    ball's."""
    return {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c in '.~'} | set(shown)


def field(cells, counters, height, pitch, shown=(), sky=False, beside=True):
    """{shut cell: ('wall' | 'counter' | 'partition' | 'sill', how high it stands)} of the room and of the ring of wall past its north, west
    and east edges. `counters`: the cells of FireRed's counter behaviour."""
    floor, counters = floors(cells, shown), set(counters)
    rows, wide = len(cells), max((len(row) for row in cells), default=0)
    out = {}
    for z in range(-1, rows):      # north first: a sill takes its height from the sill cell north of it
        for x in range(-1, wide + 1):
            if (x, z) in floor:
                continue
            off = not (0 <= z < rows and 0 <= x < len(cells[z]))
            north = any(a == x and b < z for a, b in floor)
            # `beside`: the cells beside a counter are its ends (the gate houses); not where the room's counter cells are read one by one
            if (x, z) in counters or beside and any((x + dx, z + dz) in counters for dx, dz in NEAR):
                out[(x, z)] = ('counter', COUNTER)
            elif sky:      # a roof: no wall ring, a low parapet round the floor; past it south nothing stands (the tower's wall goes down)
                if z <= max((b for _, b in floor), default=-1) + 1 and (off or not north or (x, z - 1) in floor or any(a == x and b > z for a, b in floor)):
                    out[(x, z)] = ('partition', PARTITION)
            elif off or not north:
                out[(x, z)] = ('wall', height)
            elif any(a == x and b > z for a, b in floor):
                out[(x, z)] = ('partition', PARTITION)
            elif out.get((x, z - 1), ('',))[0] == 'sill':
                out[(x, z)] = out[(x, z - 1)]
            else:
                out[(x, z)] = ('sill', capped(floor | counters, x, z, height, pitch))      # a counter's end is seen over too
    return out


def posts(found, repeat=1.0, band=False):
    """walls()'s rows of the round posts made by rule: `found` [(x, z, radius, height)], one on the middle of its cell, eight sides under a
    domed top, in the wall's pale material; with `band`, as FireRed draws its pillars, a grey-white 'foot', a ring of kind 'band' (dark
    slate) round it and an orange 'mark' on the ring's south face alone, 0.38 of the post's width."""
    out = []
    for x, z, radius, high in found:
        def ring(part, at):
            return [((x + 0.5 + radius * part * math.cos(math.radians(45 * i + 22.5)), at, z + 0.5 - radius * part * math.sin(math.radians(45 * i + 22.5))))
                    for i in range(8)]
        shoulder = high - min(radius * 0.6, high / 4)      # where the dome begins
        cuts = [(0.0, 'wall', (0.0, 0.0, repeat)), (shoulder, None, None)]
        if band:
            cuts = [(0.0, 'foot', (0.0, 0.0, repeat)), (shoulder * 0.55, 'band', (0.0, 0.0, repeat)), (shoulder * 0.75, 'wall', (0.0, 0.0, repeat)), cuts[1]]
        courses = [(1.0, lo, 1.0, hi, kind, look_, 0.0) for (lo, kind, look_), (hi, _, _) in zip(cuts, cuts[1:])]
        courses.append((1.0, shoulder, 0.55, high, 'wall', (0.0, 0.0, repeat), 0.7))
        for below, lo, above, hi, kind, (u, v, side), up in courses:
            low, top = ring(below, lo), ring(above, hi)
            for i in range(8):
                k = (i + 1) % 8
                flat = math.sqrt(1 - up * up)
                look = (math.cos(math.radians(45 * i + 45)) * flat, up, -math.sin(math.radians(45 * i + 45)) * flat)
                # (face 5 of the eight looks south)
                out.append(((x, z), 'mark' if kind == 'band' and i == 5 else kind, [(low[i], (u, v)), (low[k], (u + side, v)), (top[k], (u + side, v + side)), (top[i], (u, v + side))], look))
        cap = ring(0.55, high)
        for i in range(1, 7, 2):      # the top, as three quads of the eight corners
            four = [cap[0], cap[i], cap[i + 1], cap[(i + 2) % 8]]
            out.append(((x, z), 'wall', [(p, ((p[0] - x) * repeat, (p[2] - z) * repeat)) for p in four], (0, 1, 0)))
    return out


DOORWAY = 1.48      # cells: how high the dark doorway in a fourth wall stands (make_zone.SLAB_TALL)
ROUND = 22      # how far the black behind a fourth wall goes south, west and east (skirt.BORDER_REACH)


def south_lines(cells):
    """{column: the row edge its fourth wall stands on}: south of the column's last floor row, one straight line over columns whose last rows
    differ by one at most (the southmost decides). {} where a floor's south edge is water."""
    wide = max((len(row) for row in cells), default=0)
    last = {x: z for z, row in enumerate(cells) for x, c in enumerate(row) if c in '.~'}
    if not last or any(x < len(cells[z]) and cells[z][x] == '~' for x, z in last.items()):
        return {}
    stretches = []
    for x in range(wide):
        if x not in last:
            continue
        if stretches and abs(last[x] - last[stretches[-1][-1]]) <= 1:
            stretches[-1].append(x)
        else:
            stretches.append([x])
    lines = {x: max(last[n] for n in run) + 1 for run in stretches for x in run}
    for x in range(min(lines), max(lines) + 1):      # a column shut all the way goes on as its neighbour
        lines.setdefault(x, lines.get(x - 1))
    return lines


def fourth(cells, height, repeat=1.0, bands=(), doors=(), sky=False):
    """{'wall' | 'black': walls()'s rows} of the side a room lacks (BUG-5e1a7c5d): the wall south of its floor, looking north, in the room's
    own wall (`height`, `bands`, `repeat` as its side walls); `doors`: the cells of its ways out to the south, each open to DOORWAY and dark
    one cell behind; and the black above and behind at the wall's height. No face of it looks south. {}: a roof, or water to the south."""
    lines = {} if sky else south_lines(cells)
    if not lines:
        return {}
    walls_, black = [], []

    def upright(cell, ends, low, normal):
        """The faces from `low` to the wall's height along `ends`, one a band."""
        u = (ends[0][0] * normal[2] - ends[0][1] * normal[0]) * repeat
        pieces, foot = [], low
        for top, v in bands:
            to = height if top is None else min(height, top)
            if to > foot:
                pieces.append((foot, to, v))
                foot = to
        for foot, to, v in pieces or [(low, height, 0.0)]:
            corners = [((ends[0][0], foot, ends[0][1]), (u, v + foot * repeat)), ((ends[1][0], foot, ends[1][1]), (u + repeat, v + foot * repeat)),
                       ((ends[1][0], to, ends[1][1]), (u + repeat, v + to * repeat)), ((ends[0][0], to, ends[0][1]), (u, v + to * repeat))]
            walls_.append((cell, 'wall', corners, normal))

    def dark(cell, points, normal):
        black.append((cell, 'black', [(p, (p[0], p[2])) for p in points], normal))

    doors = {(x, z) for x, z in doors if lines.get(x) == z + 1}
    first, end = min(lines), max(lines)
    for x in range(first, end + 1):
        z = lines[x]
        way = (x, z - 1) in doors
        upright((x, z), ((x + 1, z), (x, z)), DOORWAY if way and height > DOORWAY else 0.0, (0, 0, -1))
        if way:
            dark((x, z), [(x + 1, 0.0, z + 1), (x, 0.0, z + 1), (x, DOORWAY, z + 1), (x + 1, DOORWAY, z + 1)], (0, 0, -1))
            dark((x, z), [(x, DOORWAY, z), (x + 1, DOORWAY, z), (x + 1, DOORWAY, z + 1), (x, DOORWAY, z + 1)], (0, -1, 0))
            if (x - 1, z - 1) not in doors:
                dark((x, z), [(x, 0.0, z + 1), (x, 0.0, z), (x, DOORWAY, z), (x, DOORWAY, z + 1)], (1, 0, 0))
            if (x + 1, z - 1) not in doors:
                dark((x, z), [(x + 1, 0.0, z), (x + 1, 0.0, z + 1), (x + 1, DOORWAY, z + 1), (x + 1, DOORWAY, z)], (-1, 0, 0))
        if x > first and lines[x - 1] != z:      # two depths: the short wall between, looking into the deeper part
            a, b = sorted((lines[x - 1], z))
            way_ = 1 if z > lines[x - 1] else -1
            for k in range(a, b):
                ends = ((x, k + 1), (x, k)) if way_ == 1 else ((x, k), (x, k + 1))
                upright((x, k), ends, 0.0, (way_, 0, 0))
    for x in range(first - ROUND, end + ROUND + 1):
        z = lines[min(max(x, first), end)]
        for k in range(z, z + ROUND):
            out = [(x, height, k + 1), (x + 1, height, k + 1), (x + 1, height, k), (x, height, k)]
            black.append(((x, k), 'black', [(p, (p[0], p[2])) for p in out], (0, 1, 0)))
    return {'wall': walls_, 'black': black}


def wells(cells, depth):
    """walls()'s rows closing the well of a stair that goes down: a face up from `depth` under the floor on every side the well has no more
    of itself, and a bottom."""
    cells, out = set(cells), []
    for x, z in sorted(cells):
        for dx, dz in NEAR:
            if (x + dx, z + dz) in cells:
                continue
            cx, cz = x + 0.5 + dx / 2, z + 0.5 + dz / 2
            ax, az = -dz / 2, dx / 2      # seen from inside the well
            ends = ((cx - ax, cz - az), (cx + ax, cz + az))
            out.append(((x, z), 'wall', [((ends[0][0], -depth, ends[0][1]), (0.0, 0.0)), ((ends[1][0], -depth, ends[1][1]), (1.0, 0.0)),
                                         ((ends[1][0], 0.0, ends[1][1]), (1.0, depth)), ((ends[0][0], 0.0, ends[0][1]), (0.0, depth))], (-dx, 0, -dz)))
        out.append(((x, z), 'black', [((x, -depth, z + 1), (0.0, 1.0)), ((x + 1, -depth, z + 1), (1.0, 1.0)), ((x + 1, -depth, z), (1.0, 0.0)),
                                      ((x, -depth, z), (0.0, 0.0))], (0, 1, 0)))
    return out


def walls(cells, height, pitch, repeat=1.0, stood=(), shown=(), counters=(), patch=None, cap_patch=None, sky=False, beside=True, bands=()):
    """[(shut cell, 'wall' | 'cap' | 'counter' | 'black', [(point, picture point)] x 4, the way it looks)] of a room whose rows are `cells`:
    '.' floor, '~' water (floor too, but with no wall at the grid's edge), any other shut. `stood`, `shown`: shut cells a thing takes, or
    somebody or a ball stands on: nothing is drawn over them. The second item is the picture a quad wears. `patch` (u, v, side): the part
    of its picture every counter's top wears, a cell each, and every other low top too unless `cap_patch` says theirs. `sky`: a roof.
    `bands` [(top, v)]: a wall's picture cut as its donor's room cuts it: from the band below up to `top` cells (None: all the
    rest) a face wears the picture from `v` + its height times `repeat`."""
    rows, wide = len(cells), max((len(row) for row in cells), default=0)
    water = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '~'}
    heights = field(cells, counters, height, pitch, set(stood) | set(shown), sky, beside)
    out = []
    for (x, z), (kind, high) in heights.items():
        off = not (0 <= z < rows and 0 <= x < len(cells[z]))
        for dx, dz in NEAR:
            near = (x + dx, z + dz)
            if kind in ('counter', 'partition') and dz == 1 and near == (x, rows - 1) and near in heights:
                low = 0.0      # its end against the room's south wall, which is not seen from the south: one looked into the block (BUG-5e1a7b85)
            elif near in heights:
                low = heights[near][1]
            elif -1 <= near[0] <= wide and -1 <= near[1] < rows:      # floor
                if off and near in water:      # a harbour's hall stands open to the sea: no wall at its water's edge
                    continue
                low = 0.0
            elif kind in ('counter', 'partition') and near == (x, rows):      # its end at the room's open south
                low = 0.0
            else:
                continue      # past the ring, or the open south
            if low >= high:
                continue
            cx, cz = x + 0.5 + dx / 2, z + 0.5 + dz / 2
            ax, az = dz / 2, -dx / 2      # along the face, left to right as it is looked at (so wound to be seen from there)
            ends = ((cx - ax, cz - az), (cx + ax, cz + az))
            # the picture runs on along the wall from cell to cell: begun again on each face, a picture longer than a cell showed
            # its joints doubled at every seam (BUG-5e1a7c18)
            u = (ends[0][0] * dz - ends[0][1] * dx) * repeat
            # (the face itself where no bands are named; else one piece a band, its picture from the band's own place)
            pieces, foot = [], low
            for top, v in (bands if kind != 'counter' else ()):
                to = high if top is None else min(high, top)
                if to > foot:
                    pieces.append((foot, to, v))
                    foot = to
            for foot, to, v in pieces or [(low, high, 0.0)]:
                corners = [((ends[0][0], foot, ends[0][1]), (u, v + foot * repeat)), ((ends[1][0], foot, ends[1][1]), (u + repeat, v + foot * repeat)),
                           ((ends[1][0], to, ends[1][1]), (u + repeat, v + to * repeat)), ((ends[0][0], to, ends[0][1]), (u, v + to * repeat))]
                out.append(((x, z), 'counter' if kind == 'counter' else 'wall', corners, (dx, 0, dz)))
        if high < height:      # its top, seen from above
            if kind == 'counter':
                wears = 'counter'
            elif kind == 'sill' and heights.get((x, z - 1), ('',))[0] == 'sill':
                wears = 'black'
            else:
                wears = 'cap'
            top = [(x, z + 1), (x + 1, z + 1), (x + 1, z), (x, z)]
            own = patch if wears == 'counter' else cap_patch or patch
            if own:
                laid = [(own[0] + (px - x) * own[2], own[1] + (pz - z) * own[2]) for px, pz in top]
            else:
                laid = [(px * repeat, pz * repeat) for px, pz in top]
            out.append(((x, z), wears, [((px, high, pz), uv) for (px, pz), uv in zip(top, laid)], (0, 1, 0)))
        if sky and (x, z - 1) in floors(cells, set(stood) | set(shown)) and not any(a == x and b > z for a, b in floors(cells, shown)):
            out.append(((x, z), 'wall', [((x, -DOWN, z + 1), (x * repeat, 0.0)), ((x + 1, -DOWN, z + 1), ((x + 1) * repeat, 0.0)),
                                         ((x + 1, 0.0, z + 1), ((x + 1) * repeat, DOWN * repeat)), ((x, 0.0, z + 1), (x * repeat, DOWN * repeat))], (0, 0, 1)))
    return out


def gaps(heights, quads, water=()):
    """[(cell, side, from, to)]: the upright strips between a shut cell of field() and a lower neighbour that no face of walls() covers."""
    rows = max((z for _, z in heights), default=-1) + 1
    wide = max((x for x, _ in heights), default=0)
    faces = {}
    for cell, _, corners, normal in quads:
        if not normal[1]:
            ys = [p[1] for p, _ in corners]
            faces.setdefault((cell, (normal[0], normal[2])), []).append((min(ys), max(ys)))
    out = []
    for (x, z), (_, high) in heights.items():
        for dx, dz in NEAR:
            near = (x + dx, z + dz)
            if near in heights:
                low = heights[near][1]
            elif -1 <= near[0] <= wide and -1 <= near[1] < rows and not (near in water and (x in (-1, wide) or z == -1)):
                low = 0.0
            else:
                continue
            if low < high and not any(a <= low and b >= high for a, b in faces.get(((x, z), (dx, dz)), ())):
                out.append(((x, z), (dx, dz), low, high))
    return out


BLACK_SOUTH = 6      # how far the black under a room's floor lies to its south, where its own fourth wall stands (D-1665)


def lid(cells, height, reach, south, pitch=None, stood=(), shown=(), counters=()):
    """walls()'s rows of the black that closes a room (D-1665): flat at the walls' `height` over its full-height cells and `reach` cells past
    the grid north, west and east, and at UNDER `south` cells past it to the south, under the floor's level. A lower cell has its own top."""
    rows, wide = len(cells), max((len(row) for row in cells), default=0)
    floor = floors(cells, set(stood) | set(shown))
    # a counter has its own top (walls()): the lid over one that stands against the north wall was a black slab above it (BUG-5e1a7b85)
    counters = set(counters)
    out = []
    for z in range(-reach, rows + south):
        for x in range(-reach, wide + reach):
            off = not (0 <= z < rows and 0 <= x < len(cells[z]))
            if (x, z) in floor or (x, z) in counters or (not off and any(a == x and b < z for a, b in floor)):
                continue
            y = UNDER if z >= rows else height
            top = [(x, z + 1), (x + 1, z + 1), (x + 1, z), (x, z)]
            out.append(((x, z), 'lid', [((px, y, pz), (px, pz)) for px, pz in top], (0, 1, 0)))
    return out


def looped(quads, window):
    """`quads` with each upright wall face's picture read inside `window` = [from, to] across the sheet and begun again at `from`, the face
    split where that falls (BUG-5e1a7cb6: a sheet whose two ends do not meet broke the dotted band). No window: `quads` as they are."""
    if not window:
        return quads
    low, high = window
    wide, out = high - low, []
    for quad in quads:
        cell, kind, corners, normal = quad
        (a, (u0, v0)), (b, (u1, v1)), (c, (u2, v2)), (d, (u3, v3)) = corners
        if kind != 'wall' or u1 - u0 <= 1e-9 or abs(u0 - u3) > 1e-9 or abs(u1 - u2) > 1e-9:
            out.append(quad)
            continue
        seams = [low + k * wide for k in range(math.floor((u0 - low) / wide) + 1, math.ceil((u1 - low) / wide))]
        edges = [u0] + [u for u in seams if u0 + 1e-6 < u < u1 - 1e-6] + [u1]
        for start, end in zip(edges, edges[1:]):
            shift = math.floor(((start + end) / 2 - low) / wide) * wide
            first, last = (start - u0) / (u1 - u0), (end - u0) / (u1 - u0)

            def at(p, q, t):
                return tuple(m + (n - m) * t for m, n in zip(p, q))
            out.append((cell, kind, [(at(a, b, first), (round(start - shift, 6), v0)), (at(a, b, last), (round(end - shift, 6), v1)),
                                     (at(d, c, last), (round(end - shift, 6), v2)), (at(d, c, first), (round(start - shift, 6), v3))], normal))
    return out


def model_of(quads, material, source):
    """(model, materials) in gfbmdl.load's form of `quads` (walls()) wearing the material numbered `material` of `source` = (model, settings)."""
    theirs, settings = source
    data, faces = bytearray(), []
    for _, _, corners, normal in quads:
        at = len(data) // 32
        for (x, y, z), (u, v) in corners:
            data += struct.pack('<8f', x * UNITS, y * UNITS, z * UNITS, *normal, u, v)
        faces += [at, at + 1, at + 2, at, at + 2, at + 3]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    model = dict(textures=theirs['textures'], materials=[theirs['materials'][material]], meshes=[dict(polys=[dict(material=0, faces=faces)], attrs=attrs, data=bytes(data))],
                 groups=[dict(bone=0, mesh=0)], bones=[dict(name='walls', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))])
    return model, [settings[material]]


def donor(zone, zones):
    """make_zone.room_wear()'s row for the room a room's doors lead to, the nearest one first: a lift is a room of its building, and wears
    its wall. `zones`: {name: zone file}. None where no room Let's Go has is reached."""
    seen, queue = {zone}, [zone]
    for name in queue:
        for door in zones.get(name, {}).get('doors', ()):
            to = door.get('to')
            if to in seen or to not in zones:
                continue
            if zones[to].get('source'):
                return {'from': to, 'material': 'wall'}
            seen.add(to)
            queue.append(to)
    return None
