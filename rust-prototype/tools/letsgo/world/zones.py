"""Zones as grids of cells: where each lies in its area, which meet by an edge, and its doors (FORM.md). Pure: it takes what source.py
read and a `walked(x, z)` of the zone's own cells."""
import math

CELL = 100.0                    # Let's Go units to a cell
ON_LINE = 0.15                  # cells: a doorway's middle this near a cell line stands on it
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


def own(zones, floor):
    """Let's Go's zone boxes of one area may lie over one another; a cell of the world is one zone's. Where two grids of an area lie
    over one another a cell goes to the zone with floor on it, and where both have, to the one in whose box it lies deeper. `floor`
    {zone: set of area cells with floor}. Returns {zone: set of area cells that are not its own}."""
    def depth(name, x, z):
        f = zones[name]
        (ox, oz), w, h = f['origin'], f['width'], f['height']
        return (max(abs(x + 0.5 - ox - w / 2) / (w / 2), abs(z + 0.5 - oz - h / 2) / (h / 2)), name)

    given = {name: set() for name in zones}
    names = sorted(zones)
    for i, a in enumerate(names):
        for b in names[i + 1:]:
            if not _neighbours(zones[a], zones[b]):
                continue
            for x, z in floor[a] & floor[b]:
                given[max(a, b, key=lambda n: depth(n, x, z))].add((x, z))
    return given


def _neighbours(a, b):
    return a['area'] == b['area'] and a.get('joins', True) and b.get('joins', True)


def joins(zones):
    """{zone: [{to, side, offset}]} for {zone: dict(area, origin, width, height)}: two zones of one area whose grids share an edge or
    lie over one another. Where they overlap the side is the one the other's middle lies to."""
    out = {name: [] for name in zones}
    for a, za in zones.items():
        for b, zb in zones.items():
            if a == b or not _neighbours(za, zb):
                continue
            (ax, az), (bx, bz) = za['origin'], zb['origin']
            over_x = min(ax + za['width'], bx + zb['width']) - max(ax, bx)
            over_z = min(az + za['height'], bz + zb['height']) - max(az, bz)
            side = None
            if over_x > 0 and over_z > 0:
                dx = (bx + zb['width'] / 2 - ax - za['width'] / 2) / (za['width'] + zb['width'])
                dz = (bz + zb['height'] / 2 - az - za['height'] / 2) / (za['height'] + zb['height'])
                side = ('east' if dx > 0 else 'west') if abs(dx) > abs(dz) else ('south' if dz > 0 else 'north')
            elif over_x > 0:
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


def way_back(name, warp, warps, boxes=None):
    """The warp of the zone `warp` leads to that leads back to `name`, the one nearest to where `warp` sets one down; None. A zone
    named that has none: the one whose grid one arrives in (with `boxes`)."""
    back = [w for w in warps.get(warp['to'], []) if w['to'] == name]
    if not back and boxes:
        back = [w for w in warps.get(arrived(warp, boxes), []) if w['to'] == name]
    return min(back, key=lambda w: math.dist(w['at'], warp['arrive']), default=None)


def _inside(box, at):
    x, z = math.floor(at[0] / CELL) - box['origin'][0], math.floor(at[1] / CELL) - box['origin'][1]
    return 0 <= x < box['width'] and 0 <= z < box['height']


def holders(named, at, boxes):
    """The zones a point (units) of zone `named`'s frame may lie in: `named` when its grid holds the point, then the others of its
    area whose grid does (boxes lie over one another, and a way can stand past its own zone's box); `named` when none does.
    `boxes` {zone: dict(area, origin, width, height)}."""
    out = [named] if _inside(boxes[named], at) else []
    out += [n for n in sorted(boxes) if n != named and boxes[n]['area'] == boxes[named]['area'] and _inside(boxes[n], at)]
    return out or [named]


def arrived(warp, boxes):
    """The zone a warp sets one down in (the first holder of its arrival point)."""
    return holders(warp['to'], warp['arrive'], boxes)[0]


def door_cells(middle, size, walked, front=None, drawn=False):
    """(cells, dir) of a door's trigger, its middle and size [x, z] in the zone's cells. `front` points from the door to where one stands
    before it (the way back sets one down there) and its longer part is the axis one comes by; without it the thin side of the box says.
    All its cells walked: one steps on it (dir None). Partly past the walked ground, or wholly: the walked cells before it, and the
    direction one walks into it. None when no walked cell is near. `drawn`: the way has a door's leaf, and one drawn on the line between two
    cells is walked into from both."""
    if front:
        thin = 0 if abs(front[0]) > abs(front[1]) else 1
    else:
        thin = 0 if size[0] < size[1] - EPS else 1
    wide = 1 - thin
    held = _held(middle[wide] - size[wide] / 2, middle[wide] + size[wide] / 2)
    if front and 0.25 <= abs(front[wide]) <= 1 and size[wide] <= 0.7:      # a narrow box off the line one is set down on: it stands at a leaf's hinge
        held = [math.floor(middle[wide] + front[wide])]
    # the middle of the doorway Let's Go draws is where the way back sets one down: on a cell line it lies half in each cell
    if drawn and front and abs(front[wide]) <= 1 and abs(middle[wide] + front[wide] - round(middle[wide] + front[wide])) <= ON_LINE:
        held = [round(middle[wide] + front[wide]) - 1, round(middle[wide] + front[wide])]
    along = _reached(middle[thin] - size[thin] / 2, middle[thin] + size[thin] / 2) or [math.floor(middle[thin])]

    def cell(a, w):
        c = [0, 0]
        c[thin], c[wide] = a, w
        return c

    towards = ('west', 'east') if thin == 0 else ('north', 'south')      # towards the lower number, towards the higher
    wider = _reached(middle[wide] - size[wide] / 2, middle[wide] + size[wide] / 2)
    longest = _reached(middle[wide] - max(size) / 2, middle[wide] + max(size) / 2)
    for across in (held, wider, longest):           # the cells it holds the middle of; all it reaches into; its long side either way
        lines = [a for a in along if any(walked(*cell(a, w)) for w in across)]
        if lines:
            bare = [a for a in along if a not in lines]
            if front and not bare and len(lines) > 1:
                lines = [lines[0] if front[thin] > 0 else lines[-1]]        # all walked: the line farthest from where one stands
            cells = [cell(a, w) for a in lines for w in across if walked(*cell(a, w))]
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


def _refuse(say, what):
    """A door that cannot be made: it is left out and named; with nobody to tell, the run stops."""
    if say is None:
        raise WorldError(what)
    say('LEFT OUT ' + what)


def doors(names, warps, frames, walked, boxes=None, say=None, surfed=None):
    """{zone: [door]} for the zones `names`. `warps` is source.warps(), of all zones; `frames` {zone: origin}; `walked(zone, x, z)`.
    A warp to a zone that is not being made is left out. A door stands in the zone whose grid holds it and has walked ground before
    it, which need not be the zone the file lists it under; its id keeps that zone's name. `boxes` {zone: dict(area, origin, width,
    height)}: without it every point is taken to lie in the zone that names it."""
    out = {name: [] for name in names}
    for name in names:
        for n, w in enumerate(warps.get(name, [])):
            if w['to'] not in frames:
                continue
            made = None
            size = [w['size'][0] / CELL, w['size'][1] / CELL]
            if int(round(w['yaw'] / 90.0)) % 2:
                size.reverse()
            back = way_back(name, w, warps, boxes)
            front = back and ((back['arrive'][0] - w['at'][0]) / CELL, (back['arrive'][1] - w['at'][1]) / CELL)
            for host in (holders(name, w['at'], boxes) if boxes else [name]):
                ox, oz = frames[host]
                found = door_cells([w['at'][0] / CELL - ox, w['at'][1] / CELL - oz], size, lambda x, z: walked(host, x, z), front, 'leaf' in w)
                if found:
                    break
            if not found and surfed:                        # a way in the water: a current carries one through it
                for host in (holders(name, w['at'], boxes) if boxes else [name]):
                    ox, oz = frames[host]
                    found = door_cells([w['at'][0] / CELL - ox, w['at'][1] / CELL - oz], size, lambda x, z: surfed(host, x, z), front)
                    if found:
                        break
            if not found:
                _refuse(say, '%s: door %d to %s has no walked cell before it' % (name, n, w['to']))
                continue
            for to in (holders(w['to'], w['arrive'], boxes) if boxes else [w['to']]):
                tx, tz = frames[to]
                there = [math.floor(w['arrive'][0] / CELL) - tx, math.floor(w['arrive'][1] / CELL) - tz]
                made = there if surfed and surfed(to, *there) else nearest_walked(there, lambda x, z: walked(to, x, z), reach=4)
                if made:
                    break
            if not made:
                _refuse(say, '%s: door %d arrives in %s at %s, with no walked cell near' % (name, n, to, there))
                continue
            out[host].append({'id': '%s:door:%d' % (name, n), 'cells': found[0], 'dir': found[1], 'to': to, 'arrive': made,
                              'face': facing(w['face'])})
            if 'leaf' in w:
                (ox, oz), (x, y, z) = frames[host], w['leaf']['at']
                out[host][-1]['leaf'] = {'model': w['leaf']['model'], 'at': [round(x / CELL - ox, 3), round(y / CELL, 3), round(z / CELL - oz, 3)],
                                         'turn': round(w['leaf']['turn'], 3)}
    return out
