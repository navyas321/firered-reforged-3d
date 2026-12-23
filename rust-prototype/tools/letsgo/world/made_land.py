"""Land FireRed has where Let's Go's zone is all sea (R15): the cells a layer names (layers/<zone>.json `land`, cells [x, z] in water) are made
a low islet of the zone's own ground, at the height its walked ground has, with a slope of its own sand into the water on every side that meets
water. Built as a model of Let's Go's form, so it is drawn by the same materials as the ground around."""
import struct

import gf2glb

UNITS = 100.0
REACH = 0.5      # cells: how far the sand runs out from the land
UNDER = 0.4      # cells: how far under the water's height it ends
ATTR = (3, 4, 5, 6)      # the picture coordinates a ground may be read by


def level(zone):
    """The height of the zone's walked ground, in cells; 0 where it has none."""
    found = [zone['heights'][z][x] for z, row in enumerate(zone.get('cells', [])) for x, c in enumerate(row) if c == '.'] if 'heights' in zone else []
    return max(set(found), key=found.count) / 100 if found else 0.0


def sample(model, wanted):
    """(material, {attribute: the two rows that give a picture coordinate at (x, z) in cells}) of the model's largest flat triangle whose material
    `wanted` takes, or None."""
    best = None
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        _, cols = gf2glb.decoded(mesh)
        if 0 not in cols:
            continue
        for poly in mesh['polys']:
            source = model['materials'][poly['material']]
            if not wanted(source):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                a, b, c = ([cols[0][v][0] / UNITS, cols[0][v][2] / UNITS] for v in f[t:t + 3])
                e, g = (b[0] - a[0], b[1] - a[1]), (c[0] - a[0], c[1] - a[1])
                area = e[0] * g[1] - e[1] * g[0]
                if abs(area) < 1e-6 or (best and abs(area) <= best[0]):
                    continue
                rows = {}
                for kind in ATTR:
                    if kind in cols:
                        rows[kind] = []
                        for k in (0, 1):
                            p, q, r = (cols[kind][v][k] for v in f[t:t + 3])
                            sx = ((q - p) * g[1] - (r - p) * e[1]) / area
                            sz = ((r - p) * e[0] - (q - p) * g[0]) / area
                            rows[kind].append((sx, sz, p - sx * a[0] - sz * a[1]))
                if rows:
                    best = abs(area), poly['material'], rows
    return best and best[1:]


def ground_of(source):
    return (source.get('shader') or '').startswith('FieldGroundShader')


def sand_of(source):
    return 'sand' in (source.get('name') or '').lower()


def islet(model, cells, zone):
    """A model (as gfbmdl.load gives one) of the made land over `cells`, in the zone's own cells; None where the zone's model has no ground to wear."""
    ground = sample(model, ground_of)
    if not ground:
        return None
    sand = sample(model, sand_of) or ground
    land = {tuple(c) for c in cells}
    top = level(zone)
    water = min((h for row in zone.get('heights', []) for h in row), default=0) / 100
    low = min(water, top) - UNDER
    walked = zone.get('cells', [])
    dry = lambda x, z: (x, z) in land or (0 <= z < len(walked) and 0 <= x < len(walked[z]) and walked[z][x] == '.')

    tris = {0: [], 1: []}      # 0 ground, 1 sand: lists of three corners
    for x, z in sorted(land):
        a, b, c, d = (x, top, z), (x, top, z + 1), (x + 1, top, z + 1), (x + 1, top, z)
        tris[0] += [(a, b, c), (a, c, d)]
        for (dx, dz), (p, q) in (((0, -1), (a, d)), ((1, 0), (d, c)), ((0, 1), (c, b)), ((-1, 0), (b, a))):
            if dry(x + dx, z + dz):
                continue
            out = lambda r: (r[0] + dx * REACH, low, r[2] + dz * REACH)
            tris[1] += [(p, q, out(q)), (p, out(q), out(p))]
        for dx in (-1, 1):
            for dz in (-1, 1):      # an outer corner: the sand goes round it
                if dry(x + dx, z) or dry(x, z + dz) or dry(x + dx, z + dz):
                    continue
                c0 = (x + (dx > 0), top, z + (dz > 0))
                along_x, along_z = (c0[0] + dx * REACH, low, c0[2]), (c0[0], low, c0[2] + dz * REACH)
                corner = (c0[0] + dx * REACH, low, c0[2] + dz * REACH)
                tris[1] += [(c0, along_x, corner), (c0, corner, along_z)]

    kinds = sorted(set(ground[1]) | set(sand[1]))
    data, polys = bytearray(), []
    for key, (material, rows) in ((0, ground), (1, sand)):
        faces = []
        for tri in tris[key]:
            u, v = [tri[1][i] - tri[0][i] for i in range(3)], [tri[2][i] - tri[0][i] for i in range(3)]
            n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
            if n[1] < 0:      # front side up
                tri, n = (tri[0], tri[2], tri[1]), [-i for i in n]
            length = sum(i * i for i in n) ** 0.5 or 1.0
            for corner in tri:
                at = len(data) // (4 * (6 + 2 * len(kinds)))
                values = [corner[0] * UNITS, corner[1] * UNITS, corner[2] * UNITS, *[i / length for i in n]]
                for kind in kinds:
                    row = rows.get(kind) or next(iter(rows.values()))
                    values += [r[0] * corner[0] + r[1] * corner[2] + r[2] for r in row]
                data += struct.pack('<%df' % len(values), *values)
                faces.append(at)
        if faces:
            polys.append(dict(material=material, faces=faces))
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)] + [dict(type=k, fmt=0, count=2) for k in kinds]
    bone = dict(name='land', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))
    return dict(textures=model['textures'], materials=model['materials'], bones=[bone], groups=[dict(bone=0, mesh=0)],
                meshes=[dict(polys=polys, attrs=attrs, data=bytes(data))])

