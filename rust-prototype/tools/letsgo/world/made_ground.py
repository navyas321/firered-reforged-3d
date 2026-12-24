"""The made ground of an added place (FORM.md, "Added zones"), by rule from its zone file: a face over every half of every cell at its height
(walked ground by its kind, a mass of rock's lid, the bed under water) and a closed wall on every side where two heights differ. Pure but for
the material it is given to wear."""
import math
import struct

import added_cells

UNITS = 100.0
BED = 0.4      # cells: how far under the water's height its bed lies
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

def surface(zone, tops):
    """{(i, j) of a half cell: (height in cells, role)}. A role is a kind of ground, 'lid' (the top of a mass: a shut cell whose letter has a
    height in `tops` {letter: cells}; in a cave a shut cell of no letter is rock too) or 'bed'."""
    cells, walls, kinds = zone['cells'], zone.get('walls'), zone.get('floor_kinds', {})
    heights = zone.get('heights') or [[0] * len(row) for row in cells]
    plain = added_cells.PLAIN.get(zone.get('kind'), 'ground')
    floor = zone.get('floor')
    kind_at = lambda x, z: kinds.get(floor[z][x], plain) if floor else plain
    stairs = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c not in '#~ ' and kind_at(x, z) == 'stairs'}
    out = {}
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            h = heights[z][x] / 100
            if c == '~':
                here = [(h - BED, 'bed')] * 2
            elif c == '#':
                letter = walls[z][x] if walls else ' '
                if letter == ' ' and zone.get('kind') == 'cave':
                    letter = 'r'
                top = tops.get(letter, 0)
                if z + 1 < len(cells) and cells[z + 1][x] == '~' and heights[z][x] - heights[z + 1][x] >= BANK * 100:
                    top = 0      # a bank a step above the water is that cell's face already: no block stands on it
                here = [(h + top, 'lid') if top else (h, plain)] * 2
            elif (x, z) in stairs:      # two treads, the north one higher; the cell's middle height between them
                quarter = stair_rise(zone, stairs, x, z) / 4
                here = [(h + quarter, 'stairs'), (h - quarter, 'stairs')]
            else:
                here = [(h, kind_at(x, z))] * 2
            for half, (high, role) in enumerate(here):
                for i in (2 * x, 2 * x + 1):
                    out[i, 2 * z + half] = round(high, 4), role
    return out


def faces(zone, tops):
    """{role: [four corners (x, y, z) in cells, round the face, its front the way they turn]}: the ground's roles, 'wall' and 'shore' (a wall
    that stands in water)."""
    half = surface(zone, tops)
    out = {}
    add = lambda role, *corners: out.setdefault(role, []).append(corners)
    across, down = len(zone['cells'][0]), len(zone['cells'])
    for z in range(down):
        for x in range(across):
            own = [half[i, j] for j in (2 * z, 2 * z + 1) for i in (2 * x, 2 * x + 1)]
            if len(set(own)) == 1:
                pieces = [(x, z, x + 1, z + 1, own[0])]
            else:
                pieces = [(x + a / 2, z + b / 2, x + a / 2 + 0.5, z + b / 2 + 0.5, half[2 * x + a, 2 * z + b]) for b in (0, 1) for a in (0, 1)]
            for x0, z0, x1, z1, (h, role) in pieces:
                add(role, (x0, h, z0), (x0, h, z1), (x1, h, z1), (x1, h, z0))

    def wall(a, b, low, high):
        """A face over the side from `a` to `b` (x, z), its front to the left of the way there as seen from above with north up."""
        add('shore' if low[1] == 'bed' else 'wall', (a[0], low[0], a[1]), (b[0], low[0], b[1]), (b[0], high[0], b[1]), (a[0], high[0], a[1]))

    wide, deep = across * 2, down * 2
    none = (0.0, 'out')      # past the zone's edge: the lowest ground's height
    for j in range(-1, deep):
        for i in range(-1, wide):
            here = half.get((i, j), none)
            x0, x1, z0, z1 = i / 2, (i + 1) / 2, j / 2, (j + 1) / 2
            for there, inside, ends in ((half.get((i + 1, j), none), 0 <= j < deep, ((x1, z0), (x1, z1))),
                                        (half.get((i, j + 1), none), 0 <= i < wide, ((x1, z1), (x0, z1)))):
                if not inside or abs(here[0] - there[0]) < EDGE:
                    continue
                if (here[1] == 'out' and there[0] < 0) or (there[1] == 'out' and here[0] < 0):      # a bed at the edge stays open
                    continue
                low, high = (here, there) if here[0] < there[0] else (there, here)
                # the ends run so that the front looks at the lower side
                a, b = ends if here[0] < there[0] else (ends[1], ends[0])
                wall(a, b, low, high)
    return out


def model_of(shapes, wear, donor):
    """A model (as gfbmdl.load gives one) of `shapes` (faces(), or some of its roles) wearing `wear` {role: (the number of a material of the
    donor model, {attribute: its two picture rows} for a flat face, or None, and the picture's repeat over a cell)}."""
    kinds = sorted({kind for role in shapes for kind in (wear[role][1] or {})} | {3})
    data, polys = bytearray(), {}
    for role, quads in sorted(shapes.items()):
        material, rows, repeat = wear[role]
        for q in quads:
            u, v = [q[1][i] - q[0][i] for i in range(3)], [q[2][i] - q[0][i] for i in range(3)]
            normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
            length = math.sqrt(sum(n * n for n in normal)) or 1.0
            flat = max(p[1] for p in q) - min(p[1] for p in q) < EDGE
            along = 0 if abs(q[1][0] - q[0][0]) > EDGE else 2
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
    return dict(textures=donor['textures'], materials=donor['materials'], bones=[dict(name='ground', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))],
                groups=[dict(bone=0, mesh=0)], meshes=[dict(polys=[dict(material=m, faces=f) for m, f in sorted(polys.items())], attrs=attrs, data=bytes(data))])
