"""A player never meets a wall he cannot see: the shut cells that look like the walked floor beside them. Such a cell has nothing standing
over it (stand.solids), and the top of what is drawn at its middle is the same material at the same height as a walked neighbour's. The
maker stands a hedge there outdoors and a wall's block indoors (make_zone.made_blocked); a cell a person, a thing, a door or a gate holds
is drawn by them."""
import json
import os
import struct

import numpy as np

BACKDROP = 'bm_combg'      # Let's Go's black plane under and over what a room does not show

NEAR = ((1, 0), (-1, 0), (0, 1), (0, -1))
DIAGONAL = ((1, 1), (1, -1), (-1, 1), (-1, -1))
LEVEL = 0.2         # cells: tops this far apart or farther are a step one sees
# the layers' blocked cells something else lies over: the dock's truck, the sea's rocks, the computer's desk (make_zone.made_blocked)
LAIN = ('truck', 'water behind the rocks', 'under the computer')
MIDDLE = (0.47, 0.53)      # where a cell is looked at: off its middle, so no line between two faces runs through


def held(layers, zone):
    """{(x, z)}: the cells something of the game's own is drawn on or leads through: a layer's events, stands and gates, the zone's doors."""
    out = {tuple(c) for layer in layers for c in layer.get('cells', {}).values()}
    out |= {tuple(c) for layer in layers for c in layer.get('stands', [])}
    out |= {tuple(c) for layer in layers for gate in layer.get('gates', []) for c in gate['cells']}
    out |= {tuple(b['cell']) for layer in layers for b in layer.get('blocked', []) if b.get('what') in LAIN}
    return out | {tuple(c) for door in zone.get('doors', []) for c in door['cells']}


def rows_of(zone, layers):
    """(the walked cells, the shut ones) with the layers' `open` and `blocked` on the zone's rows."""
    opened = {tuple(c) for layer in layers for c in layer.get('open', [])}
    blocked = {tuple(b['cell']) for layer in layers for b in layer.get('blocked', [])}
    every = [((x, z), c) for z, row in enumerate(zone.get('cells', ())) for x, c in enumerate(row)]
    walked = {at for at, c in every if (c == '.' or at in opened) and at not in blocked}
    return walked, ({at for at, c in every if c == '#'} - opened) | blocked


def alike(candidates, walked, tops, ledge=False, low=None, one_floor=False):
    """Those of `candidates` whose top ({cell: (material, height)}) is a walked neighbour's, and which have no walked neighbour LEVEL or more
    below them: there the cell is a ledge's rim, seen by its drop (Let's Go's own: Seafoam B4F). `ledge` (out of doors, where the maker lays no rock on a ledge):
    a walked diagonal neighbour that much below or above shows the step too; `low` {cell: height}: a flight's low end. `one_floor`: the
    place's grounds are drawn as one, so a material tells nothing."""
    same = lambda a, b: a in tops and b in tops and (one_floor or tops[a][0] == tops[b][0]) and abs(tops[a][1] - tops[b][1]) < LEVEL
    low = low or {}
    drop = lambda a, b: a in tops and b in tops and tops[a][1] - low.get(b, tops[b][1]) >= LEVEL
    foot = lambda a, b: a in tops and b in tops and tops[b][1] - tops[a][1] >= LEVEL
    near = lambda x, z: [c for c in ((x + dx, z + dz) for dx, dz in NEAR) if c in walked]
    around = lambda x, z: near(x, z) + [c for c in ((x + dx, z + dz) for dx, dz in DIAGONAL) if c in walked] if ledge else near(x, z)
    shown = lambda a, b: drop(a, b) or ledge and foot(a, b)
    return [a for a in candidates if any(same(a, b) for b in near(*a)) and not any(shown(a, b) for b in around(*a))]


def parts(path):
    """[(material, (n, 3, 3) triangles in cells)] of a made .glb, the black backdrop's left out."""
    with open(path, 'rb') as f:
        data = f.read()
    size = struct.unpack_from('<I', data, 12)[0]
    j, binary = json.loads(data[20:20 + size]), data[28 + size:]

    def values(index):
        a = j['accessors'][index]
        view = j['bufferViews'][a['bufferView']]
        kind = np.dtype({5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}[a['componentType']])
        n = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]
        step = view.get('byteStride') or n * kind.itemsize
        start = view.get('byteOffset', 0) + a.get('byteOffset', 0)
        take = (np.arange(a['count'])[:, None] * step + np.arange(n * kind.itemsize)).ravel()
        return np.frombuffer(np.frombuffer(binary, np.uint8, offset=start)[take].tobytes(), kind).reshape(a['count'], n)

    out = []
    for node in j.get('nodes', []):
        if 'mesh' not in node:
            continue
        off = np.array(node.get('translation', (0, 0, 0)), float)
        for prim in j['meshes'][node['mesh']]['primitives']:
            name = j['materials'][prim['material']].get('name', '') if 'material' in prim else ''
            if name.startswith(BACKDROP):
                continue
            points = values(prim['attributes']['POSITION']).astype(float) + off
            order = values(prim['indices']).ravel() if 'indices' in prim else np.arange(len(points))
            out.append((name.split('|')[0], points[order[:len(order) // 3 * 3]].reshape(-1, 3, 3)))
    return out


def stood(t, row):
    """`t` as a piece's row stands it: scaled, turned anticlockwise seen from above, moved."""
    turn = np.radians(row.get('turn', 0))
    p = t * np.array(row.get('scale', (1, 1, 1)), float)
    x, z = p[..., 0], p[..., 2]
    return np.stack([x * np.cos(turn) + z * np.sin(turn), p[..., 1], z * np.cos(turn) - x * np.sin(turn)], -1) + np.array(row['at'], float)


def tops(drawn, cells, middle=MIDDLE):
    """{cell: (material, height)} of the highest of `drawn` ([(material, triangles)]) at each cell's middle."""
    drawn = [(name, t) for name, t in drawn if len(t)]
    if not drawn:
        return {}
    names = [name for name, t in drawn for _ in range(len(t))]
    t = np.concatenate([t for _, t in drawn])
    lo, hi = t[:, :, [0, 2]].min(1), t[:, :, [0, 2]].max(1)
    out = {}
    for x, z in cells:
        px, pz = x + middle[0], z + middle[1]
        k = np.where((lo[:, 0] <= px) & (hi[:, 0] >= px) & (lo[:, 1] <= pz) & (hi[:, 1] >= pz))[0]
        a, b, c = t[k, 0], t[k, 1], t[k, 2]
        d = (b[:, 2] - c[:, 2]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 2] - c[:, 2])
        ok = d != 0
        k, a, b, c, d = k[ok], a[ok], b[ok], c[ok], d[ok]
        s = ((b[:, 2] - c[:, 2]) * (px - c[:, 0]) + (c[:, 0] - b[:, 0]) * (pz - c[:, 2])) / d
        u = ((c[:, 2] - a[:, 2]) * (px - c[:, 0]) + (a[:, 0] - c[:, 0]) * (pz - c[:, 2])) / d
        inside = np.minimum(np.minimum(s, u), 1 - s - u) >= -1e-6
        if inside.any():
            y = (s * a[:, 1] + u * b[:, 1] + (1 - s - u) * c[:, 1])[inside]
            out[x, z] = (names[k[inside][np.argmax(y)]], float(y.max()))
    return out


def rims(world, name, zone, cells):
    """Those of a cave's `cells` where Let's Go's own model of the zone `name` stands LEVEL or more above a water cell beside: a ledge's rim,
    seen by its drop (Seafoam B4F (14, 18))."""
    glb = os.path.join(world, 'models', name + '.glb')
    if zone.get('kind') != 'cave' or not os.path.isfile(glb):      # out of doors the shore's hedge stands
        return set()
    wet = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c == '~'}
    beside = {c: [n for n in ((c[0] + dx, c[1] + dz) for dx, dz in NEAR) if n in wet] for c in cells}
    near = {n for ns in beside.values() for n in ns}
    own = tops(parts(glb), set(cells) | near)
    level = {n: own[n][1] if n in own else zone['heights'][n[1]][n[0]] / 100 for n in near}      # water the game draws has no face of the model
    return {c for c, ns in beside.items() if c in own and any(own[c][1] - level[n] >= LEVEL for n in ns)}


def on_ground(world, name, zone, cells):
    """`zone` with the height of each of `cells` raised to the ground Let's Go's own model of the zone `name` draws there: a shut cell's
    height is 0, and a block stood at it under a ledge that draws higher was buried. `zone` itself where the place has no model of its own."""
    glb = os.path.join(world, 'models', name + '.glb')
    if 'heights' not in zone or not os.path.isfile(glb):
        return zone
    own = tops(parts(glb), set(cells))
    heights = [list(row) for row in zone['heights']]
    for x, z in cells:
        if (x, z) in own:
            heights[z][x] = max(heights[z][x], round(own[x, z][1] * 100))
    return dict(zone, heights=heights)


def cells(world, name, zone, rows, solid, own=True, ledge=False):
    """The unseen shut cells of the zone `name`, in reading order: `rows` its placed pieces, `solid` its stand.solids, `own` whether it has a
    model of its own (models/<name>.glb)."""
    path = os.path.join(world, 'layers', name + '.json')
    layers = []
    if os.path.isfile(path):
        with open(path, encoding='utf-8') as f:
            top = json.load(f)
        layers = [top] + top.get('also', [])
    if not layers or any(layer.get('unseen_walls') for layer in layers):      # never shown; or walls nobody is meant to see
        return []
    walked, shut = rows_of(zone, layers)
    standing = {(x, z) for x, z, _ in solid}
    from make_zone import harbour_feet      # (here: make_zone imports this file)
    from made_ground import boulder_lanes, mouth_cells, shut_flights, shut_sand
    # a harbour's deck is no wall: nothing of ours grows through it
    deck = harbour_feet(zone) | {(x, z) for x, z, _ in zone.get('hall_deck', ())}
    some = {c for c in shut - standing - held(layers, zone) - deck - shut_flights(zone) - shut_sand(zone) - boulder_lanes(zone) - mouth_cells(zone) if any((c[0] + dx, c[1] + dz) in walked for dx, dz in NEAR)}
    if not some:
        return []
    glb = os.path.join(world, 'models', name + '.glb')
    drawn = parts(glb) if own and os.path.isfile(glb) else []
    read = {}
    for row in rows:
        if row['model'] not in read:
            read[row['model']] = parts(os.path.join(world, row['model']))
        drawn += [(material, stood(t, row)) for material, t in read[row['model']]]
    near = {(c[0] + dx, c[1] + dz) for c in some for dx, dz in NEAR + (DIAGONAL if ledge else ())} & walked
    low = {}
    if ledge and 'floor' in zone:      # a flight's middle shows only half its step
        flights = {(x, z) for x, z in near if zone.get('floor_kinds', {}).get(zone['floor'][z][x]) == 'stairs'}
        for corner in ((0.05, 0.05), (0.95, 0.05), (0.05, 0.95), (0.95, 0.95)):
            for c, (_, y) in tops(drawn, flights, corner).items():
                low[c] = min(y, low.get(c, y))
    # out of doors the second dress draws the set's floor on the first one's faces: two grounds there are one brown floor (BUG-5e1a7c46)
    painted = bool(top.get('dress2')) and zone.get('kind') in ('town', 'route')
    return sorted(alike(some, walked, tops(drawn, some | near), ledge, low, painted), key=lambda c: (c[1], c[0]))


# what stands this far over a walked cell's ground looks to shut it: from a kerb's height to a man's head and a block over it
OVER = (0.45, 2.5)
# where a cell is looked at: its middle and its four quarters. All five covered: an eave or a bough over one side of a cell hides nobody
QUARTERS = (MIDDLE, (0.25, 0.27), (0.75, 0.23), (0.23, 0.75), (0.77, 0.73))
WADED = ('grassdecoration', 'flower')      # plants one walks through (by the material's name)


def hits(drawn, cells, middle=MIDDLE):
    """{cell: [(height, material)]} of every face of `drawn` over each cell's middle."""
    out = {c: [] for c in cells}
    drawn = [(name, t) for name, t in drawn if len(t)]
    if not drawn:
        return out
    names = [name for name, t in drawn for _ in range(len(t))]
    t = np.concatenate([t for _, t in drawn])
    lo, hi = t[:, :, [0, 2]].min(1), t[:, :, [0, 2]].max(1)
    for x, z in cells:
        px, pz = x + middle[0], z + middle[1]
        k = np.where((lo[:, 0] <= px) & (hi[:, 0] >= px) & (lo[:, 1] <= pz) & (hi[:, 1] >= pz))[0]
        a, b, c = t[k, 0], t[k, 1], t[k, 2]
        d = (b[:, 2] - c[:, 2]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 2] - c[:, 2])
        ok = d != 0
        k, a, b, c, d = k[ok], a[ok], b[ok], c[ok], d[ok]
        s = ((b[:, 2] - c[:, 2]) * (px - c[:, 0]) + (c[:, 0] - b[:, 0]) * (pz - c[:, 2])) / d
        u = ((c[:, 2] - a[:, 2]) * (px - c[:, 0]) + (a[:, 0] - c[:, 0]) * (pz - c[:, 2])) / d
        inside = np.minimum(np.minimum(s, u), 1 - s - u) >= -1e-6
        y = (s * a[:, 1] + u * b[:, 1] + (1 - s - u) * c[:, 1])[inside]
        out[x, z] = [(float(h), names[i]) for h, i in zip(y, k[inside])]
    return out


def covered(world, name, zone, rows, own=True):
    """{(x, z): (how far over the cell's ground, the material)}: the walked cells of the zone `name` that look shut, with something drawn
    over their middle within OVER of the ground: a wall's block, a rock, a tree, the ground itself standing as a cliff. The other way round
    from `cells`. A flight's and a ledge's cells are drawn sloped, and a person's, a thing's and a door's are drawn by them: passed over."""
    path = os.path.join(world, 'layers', name + '.json')
    layers = []
    if os.path.isfile(path):
        with open(path, encoding='utf-8') as f:
            top = json.load(f)
        layers = [top] + top.get('also', [])
    if not layers or 'heights' not in zone:
        return {}
    walked, _ = rows_of(zone, layers)
    kinds, floor = zone.get('floor_kinds', {}), zone.get('floor')
    sloped = {(x, z) for x, z in walked if floor and kinds.get(floor[z][x]) in ('stairs', 'ladder')}
    some = walked - sloped - held(layers, zone)
    glb = os.path.join(world, 'models', name + '.glb')
    drawn = parts(glb) if own and os.path.isfile(glb) else []
    read = {}
    for row in rows:
        if row['model'] not in read:
            read[row['model']] = parts(os.path.join(world, row['model']))
        drawn += [(material, stood(t, row)) for material, t in read[row['model']]]
    drawn = [(m, t) for m, t in drawn if not any(word in m.lower() for word in WADED)]
    out = {}
    for point in QUARTERS:
        for (x, z), found in hits(drawn, some, point).items():
            ground = zone['heights'][z][x] / 100
            high = [(h - ground, m) for h, m in found if OVER[0] <= h - ground <= OVER[1]]
            if high:
                out[x, z] = max(out.get((x, z), high[0]), max(high))
            else:
                some.discard((x, z))
    return {c: found for c, found in out.items() if c in some}
