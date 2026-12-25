"""The walls of a room Let's Go has none for, made by rule in its cells (design-added-places M6): a flat face from the floor to the donor
wall's height wherever a wall cell lies north, west or east of the floor, and on the south a sill no higher than the camera's line to the feet
of a player on the cell before it (the walls stay solid and nothing fades, D-1550)."""
import math
import struct

UNITS = 100      # as gfbmdl gives positions
TALL = 3.0      # D-1665: how high a made wall stands where its donor's cuts say none
UNDER = -0.3      # how far under the floor the black lies south of a room
SIDES = ((0, 1), (1, 0), (-1, 0), (0, -1))      # from a wall cell to its floor: the floor south, east, west, north of it


def sill(pitch):
    """How high a south wall may stand: the camera's line to the feet half a cell before it (`pitch`: degrees from the ground)."""
    return math.floor(50 * math.tan(math.radians(pitch))) / 100


INNER = 0.8      # how high a wall cell inside a room stands at most: a counter's height, with its own top (BUG-147b0868)


def inside(floor, x, z):
    """A wall cell inside the room, not of its outer wall: floor on both its sides, across or along, however thick the block."""
    across, along = [a for a, b in floor if b == z], [b for a, b in floor if a == x]
    return any(c and min(c) < at < max(c) for c, at in ((across, x), (along, z)))


def capped(floor, x, z, height, pitch):
    """How high the wall cell (x, z) may stand so that the floor north of it in its column is seen over it: the camera's line to the feet on
    the nearest floor there, at the cell's north edge (D-1550). `height` where no floor is north of it, or the line passes over it."""
    north = [n for n in range(z) if (x, n) in floor]
    if not north:
        return height
    return min(height, math.floor(100 * (z - (max(north) + 0.5)) * math.tan(math.radians(pitch))) / 100)


def walls(cells, height, pitch, repeat=1.0, stood=(), shown=()):
    """[(wall cell, 'wall' | 'sill', [(point, picture point)] x 4, the way it looks)] of a room whose rows are `cells`: '.' floor, '~' water (floor too, but with no wall at the grid's edge), any other a wall. `shown`: wall cells somebody or a ball stands on, seen over the walls south of them as floor is."""
    rows = len(cells)
    floor = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c in '.~'}
    water = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '~'}
    wide = max((len(row) for row in cells), default=0)
    out = []
    # past the grid's north, west and east edges is wall too: a floor that reaches an edge leaves no cell of the grid for it
    for z in range(-1, rows):
        for x in range(-1, wide + 1):
            if (x, z) in floor or ((x, z) in stood and inside(floor, x, z)):      # a thing stands there: no block over it
                continue
            lit = [(dx, dz) for dx, dz in SIDES if (x + dx, z + dz) in floor]
            if not (0 <= z < rows and 0 <= x < len(cells[z])):      # a harbour's hall stands open to the sea: no wall at its water's edge
                lit = [(dx, dz) for dx, dz in lit if (x + dx, z + dz) not in water]
            high = capped(floor | set(shown), x, z, height, pitch)
            if inside(floor, x, z):
                high = min(high, INNER)
            south = high < height      # a low wall, with its top (the second row of a thick one between two passages too)
            for dx, dz in lit:
                cx, cz = x + 0.5 + dx / 2, z + 0.5 + dz / 2
                ax, az = dz / 2, -dx / 2      # along the face, left to right as it is looked at (so wound to be seen from there)
                ends = ((cx - ax, cz - az), (cx + ax, cz + az))
                corners = [((ends[0][0], 0.0, ends[0][1]), (0.0, 0.0)), ((ends[1][0], 0.0, ends[1][1]), (repeat, 0.0)),
                           ((ends[1][0], high, ends[1][1]), (repeat, high * repeat)), ((ends[0][0], high, ends[0][1]), (0.0, high * repeat))]
                out.append(((x, z), 'sill' if south else 'wall', corners, (dx, 0, dz)))
            # BUG-147b0868: a low block that is part of the north wall (no floor north of it) keeps that wall behind it, at its whole
            # height: without it the room was open there, a black square behind the Prize Room's counter
            if south and inside(floor, x, z) and not any(a == x and b < z for a, b in floor):
                face = [((x, 0.0, z), (0.0, 0.0)), ((x + 1, 0.0, z), (repeat, 0.0)),
                        ((x + 1, height, z), (repeat, height * repeat)), ((x, height, z), (0.0, height * repeat))]
                out.append(((x, z), 'wall', face, (0, 0, 1)))
            if south:      # its top, seen from above
                top = [(x, z + 1), (x + 1, z + 1), (x + 1, z), (x, z)]
                out.append(((x, z), 'sill', [((px, high, pz), (px * repeat, pz * repeat)) for px, pz in top], (0, 1, 0)))
    return out


def lid(cells, height, reach, south, pitch=None, stood=()):
    """walls()'s rows of the black that closes a room (D-1665): flat at the walls' `height` over its wall cells and `reach` cells past the grid
    north, west and east, and at UNDER `south` cells past it to the south, and over a south wall, under the floor's level."""
    rows, wide = len(cells), max((len(row) for row in cells), default=0)
    floor = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '.'}
    out = []
    for z in range(-reach, rows + south):
        for x in range(-reach, wide + reach):
            if (x, z) in floor or inside(floor, x, z):      # an inner run shows its own top (or the thing on it does)
                continue
            below = z >= rows or (any((x, n) in floor for n in range(z)) and not any((x, n) in floor for n in range(z + 1, rows)))
            low = pitch is not None and capped(floor, x, z, height, pitch) < height      # over a low wall: its own top is seen
            y = UNDER if below or low else height
            top = [(x, z + 1), (x + 1, z + 1), (x + 1, z), (x, z)]
            out.append(((x, z), 'lid', [((px, y, pz), (px, pz)) for px, pz in top], (0, 1, 0)))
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
