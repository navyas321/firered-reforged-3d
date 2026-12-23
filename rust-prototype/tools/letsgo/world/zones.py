"""Zones as grids of cells: where each lies in its area, which meet by an edge, and its doors (FORM.md). Pure: it takes what source.py
read and a `walked(x, z)` of the zone's own cells."""
import math

CELL = 100.0                    # Let's Go units to a cell
EPS = 0.01                      # cells: a box edge this near a cell line lies on it
SIDES = {'north': (0, -1), 'south': (0, 1), 'west': (-1, 0), 'east': (1, 0)}
BACK = {'north': 'south', 'south': 'north', 'west': 'east', 'east': 'west'}


class WorldError(Exception):
    pass


def frame(box):
    """(origin [x, z], width, height) of a zone's box (x0, z0, x1, z1 in units): every cell the box reaches into."""
    x0, z0 = math.floor(box[0] / CELL + EPS), math.floor(box[1] / CELL + EPS)
    x1, z1 = math.ceil(box[2] / CELL - EPS), math.ceil(box[3] / CELL - EPS)
    return [x0, z0], x1 - x0, z1 - z0


def joins(zones):
    """{zone: [{to, side, offset}]} for {zone: dict(area, origin, width, height)}: two zones of one area whose grids share an edge."""
    out = {name: [] for name in zones}
    for a, za in zones.items():
        for b, zb in zones.items():
            if a == b or za['area'] != zb['area']:
                continue
            (ax, az), (bx, bz) = za['origin'], zb['origin']
            over_x = min(ax + za['width'], bx + zb['width']) - max(ax, bx)
            over_z = min(az + za['height'], bz + zb['height']) - max(az, bz)
            if over_x > 0 and over_z > 0:
                raise WorldError('the grids of %s and %s overlap' % (a, b))
            side = None
            if over_x > 0:
                side = 'north' if bz + zb['height'] == az else 'south' if az + za['height'] == bz else None
            elif over_z > 0:
                side = 'west' if bx + zb['width'] == ax else 'east' if ax + za['width'] == bx else None
            if side:
                out[a].append(dict(to=b, side=side, offset=[bx - ax, bz - az]))
    return out


def facing(degrees):
    """Let's Go's turn about the upright: 0 looks south (towards +z), 90 east, 180 north, 270 west."""
    return ('south', 'east', 'north', 'west')[int(round(degrees / 90.0)) % 4]


def _reached(lo, hi):
    """The cells a stretch lo..hi reaches into."""
    return list(range(math.floor(lo + EPS), math.ceil(hi - EPS)))


def _held(lo, hi):
    """The cells whose middle the stretch holds; the one under its middle when it holds none."""
    held = [i for i in range(math.floor(lo), math.ceil(hi) + 1) if lo - EPS <= i + 0.5 <= hi + EPS]
    return held or [math.floor((lo + hi) / 2)]


def way_back(name, warp, warps):
    """The warp of the zone `warp` leads to that leads back to `name`, the one nearest to where `warp` sets one down; None."""
    back = [w for w in warps.get(warp['to'], []) if w['to'] == name]
    return min(back, key=lambda w: math.dist(w['at'], warp['arrive']), default=None)


def door_cells(middle, size, walked, front=None):
    """(cells, dir) of a door's trigger, its middle and size [x, z] in the zone's cells. `front` points from the door to where one stands
    before it (the way back sets one down there) and its longer part is the axis one comes by; without it the thin side of the box says.
    All its cells walked: one steps on it (dir None). Partly past the walked ground, or wholly: the walked cells before it, and the
    direction one walks into it. None when no walked cell is near."""
    if front:
        thin = 0 if abs(front[0]) > abs(front[1]) else 1
    else:
        thin = 0 if size[0] < size[1] - EPS else 1
    wide = 1 - thin
    across = _held(middle[wide] - size[wide] / 2, middle[wide] + size[wide] / 2)
    along = _reached(middle[thin] - size[thin] / 2, middle[thin] + size[thin] / 2)

    def cell(a, w):
        c = [0, 0]
        c[thin], c[wide] = a, w
        return c

    towards = ('west', 'east') if thin == 0 else ('north', 'south')      # towards the lower number, towards the higher
    lines = [a for a in along if any(walked(*cell(a, w)) for w in across)]
    if lines:
        cells = [cell(a, w) for a in lines for w in across if walked(*cell(a, w))]
        bare = [a for a in along if a not in lines]
        return cells, None if not bare else towards[1] if bare[0] > lines[-1] else towards[0]
    sides = [(along[-1] + 1, towards[0]), (along[0] - 1, towards[1])]
    if front and front[thin] < 0:
        sides.reverse()
    for a, way in sides:
        cells = [cell(a, w) for w in across if walked(*cell(a, w))]
        if cells:
            return cells, way
    return None


def nearest_walked(cell, walked, reach=3):
    """`cell`, or the walked cell nearest to it within `reach` steps (ties: the more southern, then the more eastern); None."""
    x, z = cell
    for d in range(reach + 1):
        ring = [(x + dx, z + dz) for dz in range(-d, d + 1) for dx in (d - abs(dz), abs(dz) - d)]
        for cx, cz in sorted(set(ring), key=lambda c: (-c[1], -c[0])):
            if walked(cx, cz):
                return [cx, cz]
    return None


def doors(name, warps, frames, walked):
    """The doors of zone `name`. `warps` is source.warps(), of all zones; `frames` {zone: origin}; `walked(zone, x, z)`. A warp to a zone that is
    not being made is left out; a warp with no walked cell before it or where it arrives stops the run, named."""
    out = []
    for n, w in enumerate(warps.get(name, [])):
        if w['to'] not in frames:
            continue
        ox, oz = frames[name]
        size = [w['size'][0] / CELL, w['size'][1] / CELL]
        if int(round(w['yaw'] / 90.0)) % 2:
            size.reverse()
        back = way_back(name, w, warps)
        front = back and ((back['arrive'][0] - w['at'][0]) / CELL, (back['arrive'][1] - w['at'][1]) / CELL)
        found = door_cells([w['at'][0] / CELL - ox, w['at'][1] / CELL - oz], size, lambda x, z: walked(name, x, z), front)
        if found is None:
            raise WorldError('%s: door %d to %s has no walked cell before it' % (name, n, w['to']))
        tx, tz = frames[w['to']]
        there = [math.floor(w['arrive'][0] / CELL) - tx, math.floor(w['arrive'][1] / CELL) - tz]
        arrive = nearest_walked(there, lambda x, z: walked(w['to'], x, z))
        if arrive is None:
            raise WorldError('%s: door %d arrives in %s at %s, with no walked cell near' % (name, n, w['to'], there))
        out.append({'id': '%s:door:%d' % (name, n), 'cells': found[0], 'dir': found[1], 'to': w['to'], 'arrive': arrive, 'face': facing(w['face'])})
    return out
