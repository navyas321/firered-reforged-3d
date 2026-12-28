"""A source model's triangles where its bones stand them, for the maker and for the reading (the sea's rocks): no file of the maker's
comes with it into the reading's key (read_cache)."""
import numpy as np

import gf2glb

from .bones import placed

UNITS = 100.0                                   # Let's Go units in one cell


def stood_all(bones, bone, vertices, direction=False):
    """[placed(bones, bone, v[:3], direction)] for a list of vertices, at once: the same arithmetic on columns of numbers, so the same
    numbers to the last bit."""
    if not len(vertices):
        return []
    columns = np.array([v[:3] for v in vertices], np.float64)
    x, y, z = placed(bones, bone, (columns[:, 0], columns[:, 1], columns[:, 2]), direction)
    return list(zip(x.tolist(), y.tolist(), z.tolist()))


def let_go(model):
    """What gf2glb.decoded has kept of `model`'s meshes, dropped: a reader of zone after zone holds none of one for the next
    (every town's and route's ground stayed to the run's end, 19 GB)."""
    for mesh in model.get('meshes', ()):
        gf2glb._DECODED.pop(id(mesh), None)


def triangles(model, origin):
    """(material, corners in the zone's cells, first picture coordinates) of every triangle of a source model."""
    ox, oz = origin
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        _, cols = gf2glb.decoded(mesh)
        if 0 not in cols or 3 not in cols:
            continue
        # each vertex once, a mesh at a time: many triangles share it
        at = [(x / UNITS - ox, y / UNITS, z / UNITS - oz) for x, y, z in stood_all(model['bones'], group['bone'], cols[0])]
        for poly in mesh['polys']:
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                corners = [at[v] for v in f[t:t + 3]]
                yield (poly['material'], corners, [cols[3][v][:2] for v in f[t:t + 3]])
