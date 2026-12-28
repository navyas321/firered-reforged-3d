"""Route 23's terraces (route23-walk-under-lawn, BUG-5e1a7bf8): Let's Go's collision runs on under a lawn drawn half a cell over it, where
a ledge face stands at the edge, so RED walked shin deep round Victory Road's cave. Those cells are shut where the zone is read, so that
the layers lay FireRed's guards, lines and things on the shut map and no cell under the lawn is kept for them."""
from . import searocks

SHADERS = ('FieldGroundShader', 'FieldCliffShader', 'FieldRockShader')
TERRACE = (0.3, 0.9)      # cells: ground this far over a walked cell's height, with ground at it too, is a terrace's top
# unseen.py's points (the middle and one in each quarter); not imported: the reading is made of no maker's file (read_cache)
QUARTERS = ((0.5, 0.5), (0.25, 0.27), (0.75, 0.23), (0.23, 0.75), (0.77, 0.73))


def flat_ground(model, origin, level=True):
    """The level ground triangles of a source model, corners in the zone's cells; not `level`: its sloping ones too."""
    from .meshes import triangles
    return [corners for material, corners, _ in triangles(model, origin)
            if (model['materials'][material]['shader'] or '').startswith(SHADERS)
            and (not level or max(p[1] for p in corners) - min(p[1] for p in corners) < 0.02)]


def heights_over(flat, cells, point):
    """{cell: [height]} of the triangles `flat` (an (n, 3, 3) array) over each cell's `point`, each at that very spot."""
    import numpy as np
    a, b, c = flat[:, 0], flat[:, 1], flat[:, 2]
    d = (b[:, 2] - c[:, 2]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 2] - c[:, 2])
    lo, hi = flat[:, :, [0, 2]].min(1), flat[:, :, [0, 2]].max(1)
    out = {}
    for x, z in cells:
        px, pz = x + point[0], z + point[1]
        k = ((lo[:, 0] <= px) & (hi[:, 0] >= px) & (lo[:, 1] <= pz) & (hi[:, 1] >= pz) & (d != 0)).nonzero()[0]
        u = ((b[k, 2] - c[k, 2]) * (px - c[k, 0]) + (c[k, 0] - b[k, 0]) * (pz - c[k, 2])) / d[k]
        v = ((c[k, 2] - a[k, 2]) * (px - c[k, 0]) + (a[k, 0] - c[k, 0]) * (pz - c[k, 2])) / d[k]
        over = k[(u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6)]
        w = np.isin(k, over)
        heights = u[w] * a[over, 1] + v[w] * b[over, 1] + (1 - u[w] - v[w]) * c[over, 1]
        out[x, z] = [float(y) for y in heights]
    return out


def under(flat, cells, heights=None, doors=()):
    """The walked cells ('.' of the rows `cells`) wholly under level ground (`flat`) drawn TERRACE over their height while ground lies at
    it as well. A door stays."""
    import numpy as np
    keep = {tuple(c) for d in doors for c in d.get('cells', [])}
    walked = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '.' and (x, z) not in keep]
    if not len(flat) or not walked:
        return set()
    drawn = np.array(flat, float)
    out = set(walked)
    for point in QUARTERS:
        for cell, found in heights_over(drawn, sorted(out), point).items():
            base = heights[cell[1]][cell[0]] / 100 if heights else 0.0
            over = any(TERRACE[0] < y - base <= TERRACE[1] for y in found)
            if not (over and any(abs(y - base) <= 0.1 for y in found)):
                out.discard(cell)
    return out


def ground(romfs, where, origin, level=True):
    """The level ground (not `level`: all of it, slopes and all) of a zone read from the game's files (every pack of a long zone), no picture read; none for one not read so."""
    from .meshes import let_go
    out = []
    for model, _ in searocks.models(romfs, where) if 'pack' in where else ():
        out += flat_ground(model, origin, level)
        let_go(model)
    return out


def of_neighbours(romfs, wheres, origin, cells, heights, doors):
    """`under` of a zone with its joined neighbours' level ground over it too (`wheres`: theirs; Route 23's neighbour lays a lawn half a
    cell over its walk, D-2106): read with the zone's own."""
    return under([t for where in wheres for t in ground(romfs, where, origin)], cells, heights, doors)


def of_zone(romfs, where, origin, cells, heights, doors):
    """`under` of a zone read from the game's files: its model's triangles (every pack of a long zone), no picture read. A room's floors
    are made as they are."""
    if 'pack' not in where:
        return set()
    return under(ground(romfs, where, origin), cells, heights, doors)
