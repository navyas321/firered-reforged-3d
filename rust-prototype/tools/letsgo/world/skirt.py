"""D-1557: the turned camera stays within an arc about Let's Go's direction, and inside it a zone's own side still shows. Where nothing lies past
the edge of an outdoor zone (neither Let's Go's own surroundings in its model nor a neighbour it joins) the edge's ground is carried out and
down; a side that is water has no ground to carry: it is named, and the game carries its sheet on."""
import math

OUTDOOR = ('town', 'route', 'wood')
SIDES = ('north', 'south', 'west', 'east')
NEAR = 6         # cells past an edge that are looked at
REACH = 8        # cells the ground is carried out
DROP = 0.2       # cells down for each cell out


def outside(zone, side, i, d):
    """The cell `d` (from 1) cells past `side` beside the edge's `i`th cell."""
    w, h = zone['width'], zone['height']
    return {'north': (i, -d), 'south': (i, h - 1 + d), 'west': (-d, i), 'east': (w - 1 + d, i)}[side]


def edge_cells(zone, side):
    w, h = zone['width'], zone['height']
    return [{'north': (i, 0), 'south': (i, h - 1), 'west': (0, i), 'east': (w - 1, i)}[side] for i in range(w if side in ('north', 'south') else h)]


def covered(triangles):
    """The cells whose middle lies under a face that is nearer flat than upright. `triangles`: (material, three (x, y, z) in cells, uv)."""
    out = set()
    for _, (a, b, c), _ in triangles:
        e, f = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        n = (e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0])
        d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
        if not d or abs(n[1]) < 0.5 * math.sqrt(sum(v * v for v in n)):
            continue
        for x in range(math.floor(min(a[0], b[0], c[0])), math.ceil(max(a[0], b[0], c[0]))):
            for z in range(math.floor(min(a[2], b[2], c[2])), math.ceil(max(a[2], b[2], c[2]))):
                s = ((b[2] - c[2]) * (x + 0.5 - c[0]) + (c[0] - b[0]) * (z + 0.5 - c[2])) / d
                t = ((c[2] - a[2]) * (x + 0.5 - c[0]) + (a[0] - c[0]) * (z + 0.5 - c[2])) / d
                if min(s, t, 1 - s - t) >= -1e-6:
                    out.add((x, z))
    return out


def beside(zone, zones):
    """{side: the edge's cells (their places along it) a joined neighbour lies beside}, the neighbour's span from the join's `offset` and its
    size in `zones`; one `zones` does not hold lies beside the whole side."""
    out = {}
    for j in zone.get('joins', []):
        side = j.get('side')
        if side not in SIDES:
            continue
        along = 0 if side in ('north', 'south') else 1
        count = zone['width' if along == 0 else 'height']
        other = (zones or {}).get(j.get('to'), {})
        size = other.get('width' if along == 0 else 'height')
        start = j.get('offset', (0, 0))[along] if size else 0
        out.setdefault(side, set()).update(range(max(0, start), min(count, start + (size or count))))
    return out


FRINGE = 2       # cells: how far behind the outermost open cell of a side a line may end and still be on that side's edge (a shut row, blanks)


def water_sides(zone, zones=None):
    """The sides of an outdoor zone whose edge is water, whatever its model covers past them (BUG-5e1a7c5e). A line's edge cell is its
    outermost one that is neither blank nor shut: a route ends in a shut row, or its grid runs on blank past the water. Lines that end more
    than FRINGE cells behind the side's outermost, and lines a neighbour lies beside, are not that side's edge."""
    if zone.get('kind') not in OUTDOOR or not zone.get('cells'):
        return []
    cells, joined, out = zone['cells'], beside(zone, zones), []
    for side in SIDES:
        lines = []
        for i, (x, z) in enumerate(edge_cells(zone, side)):
            if i in joined.get(side, ()):
                continue
            step = {'north': (0, 1), 'south': (0, -1), 'west': (1, 0), 'east': (-1, 0)}[side]
            d = 0
            while 0 <= x < zone['width'] and 0 <= z < zone['height']:
                if cells[z][x] not in ' #':
                    lines.append((d, cells[z][x] == '~'))
                    break
                x, z, d = x + step[0], z + step[1], d + 1
        if lines:
            least = min(d for d, _ in lines)
            edge = [wet for d, wet in lines if d <= least + FRINGE]
            if sum(edge) * 2 > len(edge):
                out.append(side)
    return out


def open_sides(zone, covered, zones=None):
    """The sides of an outdoor zone past which less than half of the near cells hold anything of `covered` (the cells its model's ground lies
    over, in the zone's own numbers) and no join leads."""
    if zone.get('kind') not in OUTDOOR:
        return []
    joined = beside(zone, zones)
    out = []
    for side in SIDES:
        lone = [i for i in range(len(edge_cells(zone, side))) if i not in joined.get(side, ())]      # no neighbour lies beside these
        past = [outside(zone, side, i, d) for i in lone for d in range(1, NEAR + 1)]
        if past and sum(c in covered for c in past) * 2 < len(past):
            out.append(side)
    return out


def _behind(zone, side, x, z):
    """The first cell inward from the edge cell (x, z) of `side` that is neither blank nor shut."""
    dx, dz = {'north': (0, 1), 'south': (0, -1), 'west': (1, 0), 'east': (-1, 0)}[side]
    while 0 <= x < zone['width'] and 0 <= z < zone['height']:
        if zone['cells'][z][x] not in ' #':
            return zone['cells'][z][x]
        x, z = x + dx, z + dz
    return None


def skirt(zone, sides, reach=REACH, zones=None):
    """([(x, z, y)] of the ground carried out past `sides`, the sides that are water)."""
    cells, out, sea = zone.get('cells', []), [], []
    joined = beside(zone, zones)
    watery = water_sides(zone, zones) if sides else []
    for side in sides:
        edge = edge_cells(zone, side)
        wet = sum(cells[z][x] == '~' for x, z in edge)
        if wet * 2 > len(edge):
            sea.append(side)
        for i, (x, z) in enumerate(edge):
            if cells[z][x] in '~ ' or i in joined.get(side, ()):
                continue
            # (the shut row or column past a sea side's water is that water's frame: ground carried from it stood on the far sea, BUG-5e1a7c5e)
            if side in watery and cells[z][x] == '#' and _behind(zone, side, x, z) in ('~', None):
                continue
            top = zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
            out += [(*outside(zone, side, i, d), round(top - DROP * d, 4)) for d in range(1, reach + 1)]
    return out, sea


# D-1661: how far past an added place's edge FireRed's border block stands, from the outdoor camera (10.5 cells from a point 1.15 over the feet, 32
# degrees down, lens 34.5 high and 58 wide; the player turns it all the way round). On flat ground the picture's top meets the ground 16.6 cells ahead
# and 13.9 to each side there: its corner 21.7 at any turn, so one reach on every side (BUG-5e1a7c5d: south stopped at 6).
BORDER_REACH = 22


def _border(zone, zones):
    """{(x, z) outside: (letter, height)} of FireRed's border past the cells of each side no neighbour lies beside, repeated as FireRed repeats it
    (`border[(x & 1) + 2 * (z & 1)]`), at the height of the edge cell it lies past; never on a joined place's own grid."""
    w, h, block = zone['width'], zone['height'], zone['border']
    joined = beside(zone, zones)
    grids = [(j['offset'], zones[j['to']]) for j in zone.get('joins', []) if j.get('to') in (zones or {})]
    out = {}
    for z in range(-BORDER_REACH, h + BORDER_REACH):
        for x in range(-BORDER_REACH, w + BORDER_REACH):
            cx, cz = min(max(x, 0), w - 1), min(max(z, 0), h - 1)
            sides = [side for side, past_it in (('west', x < 0), ('east', x >= w), ('north', z < 0), ('south', z >= h)) if past_it]
            if not sides or any((cx if side in ('north', 'south') else cz) in joined.get(side, ()) for side in sides):
                continue
            if any(ox <= x < ox + other['width'] and oz <= z < oz + other['height'] for (ox, oz), other in grids):
                continue
            out[x, z] = block[(x & 1) + 2 * (z & 1)], zone['heights'][cz][cx] / 100 if 'heights' in zone else 0.0
    return out


def past(zone, zones=None):
    """[(x, z, letter, height)] of the border `zone` lays. A cell a joined place's border lies on too is the nearer place's; at the same distance
    land's over water's, then the place of the lower name."""
    out = _border(zone, zones)
    far = lambda x, z, w, h: math.hypot(max(-x, 0, x - w + 1), max(-z, 0, z - h + 1))
    for j in zone.get('joins', []):
        other = (zones or {}).get(j.get('to'))
        if not other or not other.get('border'):
            continue
        ox, oz = j['offset']
        for (x, z), (letter, _) in _border(other, zones).items():
            mine = out.get((x + ox, z + oz))
            if not mine:
                continue
            here = far(x + ox, z + oz, zone['width'], zone['height']), mine[0] == '~', zone['zone']
            there = far(x, z, other['width'], other['height']), letter == '~', other['zone']
            if there < here:
                del out[x + ox, z + oz]
    return [(x, z, letter, height) for (x, z), (letter, height) in sorted(out.items(), key=lambda i: (i[0][1], i[0][0]))]
