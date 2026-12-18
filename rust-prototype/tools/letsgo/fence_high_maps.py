"""The maps whose fences stand high over their own ground in a folder of made Let's Go files (`assets/letsgo` of a shipped install): the maps
the thing_lift double move reached (area_rules.wants_thing_lift: Route 5's fences moved by twice the change, 9 over the ground).
`high_share(folder, mid)` is the share of a map's fence vertices (sampled) more than HIGH over the map's ground (its height file); a map with
no fence has None. `maps_with_high_fences(folder)` lists the maps with half or more of them high."""
import glob
import json
import os
import struct

import numpy as np

import terrain

HIGH = 3.0
COMP = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B'}
WIDTH = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}


def _matrix(nd):
    t = np.eye(4)
    t[:3, 3] = nd.get('translation', [0, 0, 0])
    x, y, z, w = nd.get('rotation', [0, 0, 0, 1])
    r = np.eye(4)
    r[:3, :3] = [[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                 [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                 [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]
    return t @ r @ np.diag(list(nd.get('scale', [1, 1, 1])) + [1])


def _fence_vertices(path):
    d = open(path, 'rb').read()
    n = struct.unpack_from('<I', d, 12)[0]
    j = json.loads(d[20:20 + n])
    b0 = 20 + n + 8

    def acc(i):
        a = j['accessors'][i]
        v = j['bufferViews'][a['bufferView']]
        w = WIDTH[a['type']]
        vals = struct.unpack_from('<%d%s' % (a['count'] * w, COMP[a['componentType']]), d, b0 + v.get('byteOffset', 0) + a.get('byteOffset', 0))
        return np.array(vals, dtype=float).reshape(-1, w)
    out = []

    def walk(i, m):
        nd = j['nodes'][i]
        m2 = m @ _matrix(nd)
        if 'mesh' in nd:
            for pr in j['meshes'][nd['mesh']]['primitives']:
                if 'fence' in (j['materials'][pr['material']]['name'] or '').lower() if 'material' in pr else False:
                    p = acc(pr['attributes']['POSITION'])
                    out.append((np.c_[p, np.ones(len(p))] @ m2.T)[::7, :3])
        for c in nd.get('children', []):
            walk(c, m2)
    for r in j['scenes'][0]['nodes']:
        walk(r, np.eye(4))
    return out


def high_share(folder, mid):
    """Of the sampled fence vertices of the map's numbered scene files and fills, the share more than HIGH over the map's ground; None with none."""
    hp = os.path.join(folder, mid + '_height.json')
    if not os.path.exists(hp):
        return None
    h = json.load(open(hp, encoding='utf-8'))
    n = high = 0
    for fp in sorted(glob.glob(os.path.join(folder, mid + '_[0-9]*.glb'))) + [os.path.join(folder, mid + '_fills.glb')]:
        if not os.path.exists(fp):
            continue
        for v in _fence_vertices(fp):
            for x, y, z in v:
                n += 1
                if y - terrain.sample(h['res'], h['grid'], x, z) > HIGH:
                    high += 1
    return None if not n else high / n


def maps_with_high_fences(folder):
    mids = sorted({os.path.basename(f)[:-len('_height.json')] for f in glob.glob(os.path.join(folder, '*_height.json'))})
    out = {}
    for mid in mids:
        share = high_share(folder, mid)
        if share is not None and share >= 0.5:
            out[mid] = share
    return out


if __name__ == '__main__':
    import sys
    print(maps_with_high_fences(sys.argv[1]))
