"""Let's Go's own STRENGTH switches: the steel plates of a zone's model (materials `switch01_*`). The plan's switch is laid on the plate
where one lies within a cell (boulders.onto_plates), and no square of ours is made on it."""
import json
import os
import struct

PLATE = 'switch'


def cells(data):
    """{(x, z)}: the cells the plates' triangles of a made .glb lie in."""
    size = struct.unpack_from('<I', data, 12)[0]
    j, binary = json.loads(data[20:20 + size]), data[28 + size:]

    def values(index):
        a = j['accessors'][index]
        view = j['bufferViews'][a['bufferView']]
        kind, width = {5121: ('B', 1), 5123: ('H', 2), 5125: ('I', 4), 5126: ('f', 4)}[a['componentType']]
        n = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]
        start, step = view.get('byteOffset', 0) + a.get('byteOffset', 0), view.get('byteStride') or n * width
        return [struct.unpack_from('<%d%s' % (n, kind), binary, start + k * step) for k in range(a['count'])]

    out = set()
    for node in j.get('nodes', []):
        if 'mesh' not in node:
            continue
        off = node.get('translation', (0, 0, 0))
        for prim in j['meshes'][node['mesh']]['primitives']:
            if 'material' not in prim or not j['materials'][prim['material']].get('name', '').startswith(PLATE):
                continue
            points = values(prim['attributes']['POSITION'])
            order = [v[0] for v in values(prim['indices'])] if 'indices' in prim else range(len(points))
            for t in range(0, len(order) - 2, 3):
                three = [points[i] for i in order[t:t + 3]]
                out.add(tuple(int((sum(p[i] for p in three) / 3 + off[i]) // 1) for i in (0, 2)))
    return out


def of(world, zone):
    path = os.path.join(world, 'models', '%s.glb' % zone)
    if not os.path.isfile(path):
        return set()
    with open(path, 'rb') as f:
        data = f.read()
    return cells(data) if data[:4] == b'glTF' else set()      # (a made-up world's model is any bytes)


def unmade(asked, found):
    """`asked` (make_things') without the switches that lie on a plate of the model."""
    return [(what, a) for what, a in asked if not (what == 'act' and a['behavior'] == 0x20 and tuple(a['cell']) in found)]
