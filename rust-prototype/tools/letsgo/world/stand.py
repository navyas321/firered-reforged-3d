"""D-1528 (R15): a thing FireRed has and Let's Go lacks is made in its cell, from Let's Go's own material. The first one: a small stand beside a
table, for the third starter ball in Oak's lab. It is as high as the table and wears the material and the patch of picture the table's own top
wears: a square top on a post, both centred in the cell.

The layers ask for it (layers/<zone>.json): "made": [{"what": "stand", "cell": [x, z], "of": [x, z]}], `of` a cell of the table."""
import math
import struct

TOP, THICK, POST = 0.5, 0.08, 0.18      # cells: the top's side, its thickness, the post's side
UNITS = 100.0
FLAT = 0.9      # a face is a top when its normal is this near upright
BONE = dict(name='stand', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))


def surface(triangles, x, z, lowest=0.1, highest=2.0):
    """(material, (u0, v0, u1, v1), height) of the highest flat face over the point (x, z) between `lowest` and `highest` cells, or None.
    `triangles`: (material, three (x, y, z) in cells, three (u, v))."""
    best = None
    for material, (a, b, c), uv in triangles:
        e, f = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        n = (e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0])
        length = math.sqrt(sum(v * v for v in n))
        if not length or abs(n[1]) / length < FLAT:
            continue
        d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
        if not d:
            continue
        s = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d
        t = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d
        r = 1 - s - t
        if min(s, t, r) < -1e-6:
            continue
        height = s * a[1] + t * b[1] + r * c[1]
        if lowest <= height <= highest and (best is None or height > best[2]):
            box = (min(p[0] for p in uv), min(p[1] for p in uv), max(p[0] for p in uv), max(p[1] for p in uv))
            best = (material, box, height)
    return best


def box(x, y0, y1, side):
    """The faces (all but the bottom) of an upright square block `side` wide around (x, x) from y0 to y1: (normal, four corners)."""
    a, b = -side / 2, side / 2
    return [((0, 1, 0), [(a, y1, a), (a, y1, b), (b, y1, b), (b, y1, a)]),
            ((0, 0, 1), [(a, y0, b), (b, y0, b), (b, y1, b), (a, y1, b)]),
            ((0, 0, -1), [(b, y0, a), (a, y0, a), (a, y1, a), (b, y1, a)]),
            ((1, 0, 0), [(b, y0, b), (b, y0, a), (b, y1, a), (b, y1, b)]),
            ((-1, 0, 0), [(a, y0, a), (a, y0, b), (a, y1, b), (a, y1, a)])]


def stand(model, material, uv, height):
    """A model (as gfbmdl.load gives one) of the stand: its top at `height` cells, wearing `material` of `model` with the picture patch `uv`."""
    data, faces = bytearray(), []
    u0, v0, u1, v1 = uv
    for normal, corners in box(0, height - THICK, height, TOP) + box(0, 0.0, height - THICK, POST):
        at = len(data) // 32
        for corner, (p, q) in zip(corners, ((0, 0), (1, 0), (1, 1), (0, 1))):
            data += struct.pack('<8f', *[c * UNITS for c in corner], *normal, u0 + (u1 - u0) * p, v0 + (v1 - v0) * q)
        faces += [at, at + 1, at + 2, at, at + 2, at + 3]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    return dict(textures=model['textures'], materials=model['materials'], bones=[BONE], groups=[dict(bone=0, mesh=0)],
                meshes=[dict(polys=[dict(material=material, faces=faces)], attrs=attrs, data=bytes(data))])
