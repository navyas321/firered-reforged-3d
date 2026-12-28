"""What a made world draws under the cells one walks: for every place a line with the walked cells (`.` and `~`) that have nothing drawn under
them: the place's own model and pieces (its water among them) and the ground of a neighbour, Let's Go's black backdrop not counted; and the
cells Let's Go's own floor data calls land, walked or not, that have only the water's sheet under them, or outdoors nothing at all. The
collision and the walk read cells; only this reads what is drawn (Route 12's middle was missing and nothing said so)."""
import json
import os
import struct

import numpy as np

import stopped

from . import grid
import made_ground
import skirt

BACKDROP = 'bm_combg'
WATER = 'FieldWaterShader'
# where in a cell a face is looked for: a stair's riser can stand at the very middle
AT = ((0.5, 0.5), (0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75))


def triangles(path):
    """(the triangles of a made .glb as an (n, 3, 3) array in cells, which of them are water's), the black backdrop's left out."""
    with open(path, 'rb') as f:
        data = f.read()
    size = struct.unpack_from('<I', data, 12)[0]
    j, binary = json.loads(data[20:20 + size]), data[28 + size:]

    def values(index):
        a = j['accessors'][index]
        view = j['bufferViews'][a['bufferView']]
        kind = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}[a['componentType']]
        n = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]
        width = np.dtype(kind).itemsize
        start, step = view.get('byteOffset', 0) + a.get('byteOffset', 0), view.get('byteStride') or n * width
        raw = np.frombuffer(binary, np.uint8, count=step * (a['count'] - 1) + n * width, offset=start) if a['count'] else np.zeros(0, np.uint8)
        take = (np.arange(a['count'])[:, None] * step + np.arange(n * width)).ravel()
        return np.frombuffer(raw[take].tobytes(), kind).reshape(a['count'], n)

    out, wet = [], []
    for node in j.get('nodes', []):
        if 'mesh' not in node:
            continue
        off = np.array(node.get('translation', (0, 0, 0)), float)
        for prim in j['meshes'][node['mesh']]['primitives']:
            material = j['materials'][prim['material']] if 'material' in prim else {}
            if material.get('name', '').startswith(BACKDROP):
                continue
            points = values(prim['attributes']['POSITION']).astype(float) + off
            order = values(prim['indices']).ravel() if 'indices' in prim else np.arange(len(points))
            out.append(points[order[:len(order) // 3 * 3]].reshape(-1, 3, 3))
            shader = ((material.get('extras') or {}).get('lg') or {}).get('shader') or ''
            wet.append(np.full(len(out[-1]), shader.startswith(WATER)))
    return (np.concatenate(out), np.concatenate(wet)) if out else (np.zeros((0, 3, 3)), np.zeros(0, bool))


def stood(t, row):
    """`t` as a piece's row stands it: scaled, turned anticlockwise seen from above, moved."""
    turn = np.radians(row.get('turn', 0))
    p = t * np.array(row.get('scale', (1, 1, 1)), float)
    x, z = p[..., 0], p[..., 2]
    return np.stack([x * np.cos(turn) + z * np.sin(turn), p[..., 1], z * np.cos(turn) - x * np.sin(turn)], -1) + np.array(row['at'], float)


STEEP = 0.25      # a flight's face: a normal this far off upright still lies under one who climbs it (2.2 cells a cell and more)


def covered(t, least=0.5):
    """{(x, z)}: the cells with a face of `t` that is nearer flat than upright (its normal's height at least `least`) over one of the points AT."""
    if not len(t):
        return set()
    a, b, c = t[:, 0], t[:, 1], t[:, 2]
    normal = np.cross(b - a, c - a)
    d = (b[:, 2] - c[:, 2]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 2] - c[:, 2])
    flat = (d != 0) & (np.abs(normal[:, 1]) >= least * np.linalg.norm(normal, axis=1))
    a, b, c, d = a[flat], b[flat], c[flat], d[flat]
    low = np.floor(np.minimum(np.minimum(a, b), c)[:, [0, 2]]).astype(int)
    size = np.ceil(np.maximum(np.maximum(a, b), c)[:, [0, 2]]).astype(int) - low
    count = size[:, 0] * size[:, 1]
    of = np.repeat(np.arange(len(a)), count)
    n = np.arange(len(of)) - np.repeat(np.cumsum(count) - count, count)
    x, z = low[of, 0] + n // size[of, 1], low[of, 1] + n % size[of, 1]
    a, b, c, d = a[of], b[of], c[of], d[of]
    inside = np.zeros(len(x), bool)
    for dx, dz in AT:
        s = ((b[:, 2] - c[:, 2]) * (x + dx - c[:, 0]) + (c[:, 0] - b[:, 0]) * (z + dz - c[:, 2])) / d
        u = ((c[:, 2] - a[:, 2]) * (x + dx - c[:, 0]) + (a[:, 0] - c[:, 0]) * (z + dz - c[:, 2])) / d
        inside |= np.minimum(np.minimum(s, u), 1 - s - u) >= -1e-6
    return set(zip(x[inside].tolist(), z[inside].tolist()))


def drawn(world, name, pieces, least=0.5):
    """(the cells, in its own frame, a place's own model and placed pieces draw under, those of them they draw land under); `pieces`: what
    was read of the pieces so far."""
    every, land = set(), set()

    def add(t, wet):
        every.update(covered(t, least))
        land.update(covered(t[~wet], least))

    model = os.path.join(world, 'models', name + '.glb')
    if os.path.isfile(model):
        add(*triangles(model))
    listed = os.path.join(world, 'models', name + '.json')
    if os.path.isfile(listed):
        with open(listed, encoding='utf-8') as f:
            rows = json.load(f)
        stand, wets = [], []
        for row in rows if isinstance(rows, list) else rows.get('pieces', []):
            if row['model'] not in pieces:
                pieces[row['model']] = triangles(os.path.join(world, row['model']))
            stand.append(stood(pieces[row['model']][0], row))
            wets.append(pieces[row['model']][1])
        if stand:
            add(np.concatenate(stand), np.concatenate(wets))
    return every, land


def floored(zone):
    """{(x, z)}: the cells Let's Go's own data calls land, walked or not: a floor of a kind that is no water (grid.py SEA), or a walked
    cell that is no water cell."""
    water = {key for key, kind in (zone.get('floor_kinds') or {}).items() if 'col_' + kind in grid.SEA or kind == 'waterfall'}
    under = zone.get('floor') or []
    return {(x, z) for z, row in enumerate(zone.get('cells', [])) for x, c in enumerate(row)
            if c == '.' and not (z < len(under) and x < len(under[z]) and (zone.get('floor_kinds') or {}).get(under[z][x]) == 'waterfall')
            or c not in '.~' and z < len(under) and x < len(under[z]) and under[z][x] != ' ' and under[z][x] not in water}


def report(world, say, only=None):
    """`only`: a run of named places counts those alone. Says a line for every place and one for all, then one for the land over water; returns {place: its count of bare cells} of those above
    0."""
    zones = {}
    folder = os.path.join(world, 'zones')
    for file in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        if file.endswith('.json'):
            with open(os.path.join(folder, file), encoding='utf-8') as f:
                zones[file[:-len('.json')]] = json.load(f)
    pieces, known, bare, flooded = {}, {}, {}, {}

    def of(name):
        if name not in known:
            known[name] = drawn(world, name, pieces)
        return known[name]

    for name, zone in zones.items():
        if only is not None and name not in only:
            continue
        try:
            # a walk rock walls in on every side is drawn as rock (made_ground.closed): nothing comes to it, so no floor is owed there
            walked = {(x, z): c for z, row in enumerate(made_ground.closed(zone).get('cells', [])) for x, c in enumerate(row) if c in '.~'}
            every, land = of(name) if walked or zone.get('floor') else (set(), set())
            left, dry = set(walked) - every, floored(zone) - land
            wet = dry & every       # drawn under, by water alone so far
            near = {}
            if (left or dry) and 'origin' in zone:
                near = {other: [o['origin'][0] - zone['origin'][0], o['origin'][1] - zone['origin'][1]]
                        for other, o in zones.items() if other != name and 'origin' in o and o.get('area') == zone.get('area')}
            near.update({j['to']: j['offset'] for j in zone.get('joins', []) if j['to'] in zones and j['to'] not in near})
            for other, (dx, dz) in near.items():
                if not left and not dry:
                    break
                theirs, their_land = of(other)
                left = {(x, z) for x, z in left if (x - dx, z - dz) not in theirs}
                wet |= {(x, z) for x, z in dry if (x - dx, z - dz) in theirs}
                dry = {(x, z) for x, z in dry if (x - dx, z - dz) not in their_land}
            floor, kinds = zone.get('floor') or [], zone.get('floor_kinds') or {}
            flights = {(x, z) for x, z in left | dry if z < len(floor) and x < len(floor[z]) and kinds.get(floor[z][x]) == 'stairs'}
            if flights:      # a flight's face is steep and is drawn under him all the same
                steep, steep_land = drawn(world, name, pieces, STEEP)
                left -= steep & flights
                dry -= steep_land & flights
        except Exception as e:      # a count: it stops no run
            if stopped.not_the_maps(e):
                raise
            say('world: %s: the walked cells under nothing were not counted: %s: %s' % (name, type(e).__name__, e))
            continue
        say('world: %s: walked cells with nothing drawn under them: %d' % (name, len(left)))
        if left:
            bare[name] = len(left)
        # a floor runs on under a room's walls and is not drawn there; outdoors nothing under it is a hole in the land
        lost = dry - left if zone.get('kind') in skirt.OUTDOOR else dry & wet
        if lost:
            flooded[name] = len(lost)
    # (a zone with no layers file holds no place of FireRed's: the game shows none of it; named apart on the land's line, as takes.py does)
    layers = os.path.join(world, 'layers')
    unused = sorted(n for n in flooded if os.path.isdir(layers) and not os.path.isfile(os.path.join(layers, n + '.json')))
    apart = "; and in zones no place of FireRed's holds: %d (%s)" % (sum(flooded[n] for n in unused), ', '.join(unused)) if unused else ''
    for name in unused:
        del flooded[name]
    bare = {name: n for name, n in bare.items() if not os.path.isdir(layers) or os.path.isfile(os.path.join(layers, name + '.json'))}
    for text, found, more in (('walked cells with nothing drawn under them', bare, ''), ('land walked or not with no land drawn under it', flooded, apart)):
        say('world: %s: %d in all%s%s' % (text, sum(found.values()), ' (%s)' % ', '.join('%s %d' % i for i in sorted(found.items(), key=lambda i: -i[1])) if found else '', more))
    return bare
