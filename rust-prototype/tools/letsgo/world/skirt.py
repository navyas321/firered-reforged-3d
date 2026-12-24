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


def skirt(zone, sides, reach=REACH, zones=None):
    """([(x, z, y)] of the ground carried out past `sides`, the sides that are water)."""
    cells, out, sea = zone.get('cells', []), [], []
    joined = beside(zone, zones)
    for side in sides:
        edge = edge_cells(zone, side)
        wet = sum(cells[z][x] == '~' for x, z in edge)
        if wet * 2 > len(edge):
            sea.append(side)
        for i, (x, z) in enumerate(edge):
            if cells[z][x] in '~ ' or i in joined.get(side, ()):
                continue
            top = zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
            out += [(*outside(zone, side, i, d), round(top - DROP * d, 4)) for d in range(1, reach + 1)]
    return out, sea
