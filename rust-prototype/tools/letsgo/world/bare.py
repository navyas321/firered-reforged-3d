"""What a made world draws under the cells one walks: for every place a line with the walked cells (`.` and `~`) that have nothing drawn under
them: the place's own model and pieces (its water among them) and the ground of a neighbour, Let's Go's black backdrop not counted. The
collision and the walk read cells; only this reads what is drawn (Route 12's middle was missing and nothing said so)."""
import json
import os
import struct

import numpy as np

import stopped

BACKDROP = 'bm_combg'


def triangles(path):
    """The triangles of a made .glb as an (n, 3, 3) array in cells, the black backdrop's left out."""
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
            out.append(points[order[:len(order) // 3 * 3]].reshape(-1, 3, 3))
    return np.concatenate(out) if out else np.zeros((0, 3, 3))


def stood(t, row):
    """`t` as a piece's row stands it: scaled, turned anticlockwise seen from above, moved."""
    turn = np.radians(row.get('turn', 0))
    p = t * np.array(row.get('scale', (1, 1, 1)), float)
    x, z = p[..., 0], p[..., 2]
    return np.stack([x * np.cos(turn) + z * np.sin(turn), p[..., 1], z * np.cos(turn) - x * np.sin(turn)], -1) + np.array(row['at'], float)


def covered(t):
    """{(x, z)}: the cells whose middle lies under a face of `t` that is nearer flat than upright (skirt.covered, over arrays)."""
    if not len(t):
        return set()
    a, b, c = t[:, 0], t[:, 1], t[:, 2]
    normal = np.cross(b - a, c - a)
    d = (b[:, 2] - c[:, 2]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 2] - c[:, 2])
    flat = (d != 0) & (np.abs(normal[:, 1]) >= 0.5 * np.linalg.norm(normal, axis=1))
    a, b, c, d = a[flat], b[flat], c[flat], d[flat]
    low = np.floor(np.minimum(np.minimum(a, b), c)[:, [0, 2]]).astype(int)
    size = np.ceil(np.maximum(np.maximum(a, b), c)[:, [0, 2]]).astype(int) - low
    count = size[:, 0] * size[:, 1]
    of = np.repeat(np.arange(len(a)), count)
    n = np.arange(len(of)) - np.repeat(np.cumsum(count) - count, count)
    x, z = low[of, 0] + n // size[of, 1], low[of, 1] + n % size[of, 1]
    a, b, c, d = a[of], b[of], c[of], d[of]
    s = ((b[:, 2] - c[:, 2]) * (x + 0.5 - c[:, 0]) + (c[:, 0] - b[:, 0]) * (z + 0.5 - c[:, 2])) / d
    u = ((c[:, 2] - a[:, 2]) * (x + 0.5 - c[:, 0]) + (a[:, 0] - c[:, 0]) * (z + 0.5 - c[:, 2])) / d
    inside = np.minimum(np.minimum(s, u), 1 - s - u) >= -1e-6
    return set(zip(x[inside].tolist(), z[inside].tolist()))


def drawn(world, name, pieces):
    """The cells, in its own frame, that a place's own model and placed pieces draw under; `pieces`: what was read of the pieces so far."""
    out = set()
    model = os.path.join(world, 'models', name + '.glb')
    if os.path.isfile(model):
        out |= covered(triangles(model))
    listed = os.path.join(world, 'models', name + '.json')
    if os.path.isfile(listed):
        with open(listed, encoding='utf-8') as f:
            rows = json.load(f)
        stand = []
        for row in rows if isinstance(rows, list) else rows.get('pieces', []):
            if row['model'] not in pieces:
                pieces[row['model']] = triangles(os.path.join(world, row['model']))
            stand.append(stood(pieces[row['model']], row))
        if stand:
            out |= covered(np.concatenate(stand))
    return out


def report(world, say):
    """Says a line for every place and one for all; returns {place: its count} of those above 0."""
    zones = {}
    folder = os.path.join(world, 'zones')
    for file in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        if file.endswith('.json'):
            with open(os.path.join(folder, file), encoding='utf-8') as f:
                zones[file[:-len('.json')]] = json.load(f)
    pieces, known, bare = {}, {}, {}

    def of(name):
        if name not in known:
            known[name] = drawn(world, name, pieces)
        return known[name]

    for name, zone in zones.items():
        try:
            left = {(x, z) for z, row in enumerate(zone.get('cells', [])) for x, c in enumerate(row) if c in '.~'}
            left -= of(name) if left else set()
            near = {}
            if left and 'origin' in zone:
                near = {other: [o['origin'][0] - zone['origin'][0], o['origin'][1] - zone['origin'][1]]
                        for other, o in zones.items() if other != name and 'origin' in o and o.get('area') == zone.get('area')}
            near.update({j['to']: j['offset'] for j in zone.get('joins', []) if j['to'] in zones and j['to'] not in near})
            for other, (dx, dz) in near.items():
                if not left:
                    break
                reach = of(other)
                left = {(x, z) for x, z in left if (x - dx, z - dz) not in reach}
        except Exception as e:      # a count: it stops no run
            if stopped.not_the_maps(e):
                raise
            say('world: %s: the walked cells under nothing were not counted: %s: %s' % (name, type(e).__name__, e))
            continue
        say('world: %s: walked cells with nothing drawn under them: %d' % (name, len(left)))
        if left:
            bare[name] = len(left)
    say('world: walked cells with nothing drawn under them: %d in all%s' % (
        sum(bare.values()), ' (%s)' % ', '.join('%s %d' % i for i in sorted(bare.items(), key=lambda i: -i[1])) if bare else ''))
    return bare
