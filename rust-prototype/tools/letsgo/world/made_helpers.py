"""A placed helper's model (spots.CHANSEY) made still: the game's own skinned model of the Pokemon with its wait's first frame baked into
the vertices, so that it is a piece like every other (FORM.md): every reader of pieces takes its positions as they lie. Pure."""
import json
import struct

import numpy as np

KINDS = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDTHS = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}


def _view(j, binary, i):
    """Accessor `i` as an array over `binary` (a bytearray): writing to it writes the file's numbers."""
    a = j['accessors'][i]
    v = j['bufferViews'][a['bufferView']]
    kind, width = KINDS[a['componentType']], WIDTHS[a['type']]
    size = np.dtype(kind).itemsize
    return np.ndarray((a['count'], width), kind, binary, v.get('byteOffset', 0) + a.get('byteOffset', 0),
                      (v.get('byteStride') or size * width, size))


def _local(node):
    if 'matrix' in node:
        return np.array(node['matrix'], float).reshape(4, 4).T
    x, y, z, w = node.get('rotation', (0, 0, 0, 1))
    m = np.identity(4)
    m[:3, :3] = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                          [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                          [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]) * np.array(node.get('scale', (1, 1, 1)))
    m[:3, 3] = node.get('translation', (0, 0, 0))
    return m


def still(data, clip='Idle'):
    """The glb `data` with no skin and no clips, its meshes as they stand at the first frame of `clip`."""
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(data[20:20 + n])
    binary = bytearray(data[28 + n:])
    nodes = [dict(node) for node in j['nodes']]
    for a in j.get('animations', []):
        if a.get('name') == clip:
            for c in a['channels']:
                node, key = nodes[c['target']['node']], c['target']['path']
                if key in ('translation', 'rotation', 'scale'):
                    node[key] = [float(v) for v in _view(j, binary, a['samplers'][c['sampler']]['output'])[0]]
    parent = {c: i for i, node in enumerate(nodes) for c in node.get('children', [])}

    def world(i):
        return (world(parent[i]) if i in parent else np.identity(4)) @ _local(nodes[i])

    meshes = []
    for i, node in enumerate(j['nodes']):
        if 'mesh' not in node:
            continue
        meshes.append(i)
        if 'skin' in node:
            skin = j['skins'][node['skin']]
            inverse = _view(j, binary, skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
            joints = np.array([world(at) @ back for at, back in zip(skin['joints'], inverse)])
        else:
            joints = None
        done = set()
        for p in j['meshes'][node['mesh']]['primitives']:
            at, attributes = p['attributes']['POSITION'], p['attributes']
            if at in done:
                continue
            done.add(at)
            points = _view(j, binary, at)
            normals = _view(j, binary, attributes['NORMAL']) if 'NORMAL' in attributes else None
            if joints is None:
                each = np.broadcast_to(world(i), (len(points), 4, 4))
            else:
                weights = _view(j, binary, attributes['WEIGHTS_0']).astype(float)
                if weights.max() > 1.5:
                    weights = weights / weights.sum(1, keepdims=True)
                each = np.einsum('vk,vkab->vab', weights, joints[_view(j, binary, attributes['JOINTS_0'])])
            points[:] = np.einsum('vab,vb->va', each[:, :3, :3], points.astype(float)) + each[:, :3, 3]
            if normals is not None:
                turned = np.einsum('vab,vb->va', each[:, :3, :3], normals.astype(float))
                normals[:] = turned / np.maximum(np.linalg.norm(turned, axis=1, keepdims=True), 1e-9)
            j['accessors'][at].update(min=[float(v) for v in points.min(0)], max=[float(v) for v in points.max(0)])
    for node in j['nodes']:
        node.pop('skin', None)
        node.pop('children', None)
    for i in meshes:
        for key in ('matrix', 'translation', 'rotation', 'scale'):
            j['nodes'][i].pop(key, None)
    for p in (p for m in j['meshes'] for p in m['primitives']):
        p['attributes'].pop('JOINTS_0', None)
        p['attributes'].pop('WEIGHTS_0', None)
    j.pop('skins', None)
    j.pop('animations', None)
    j['scenes'] = [{'nodes': meshes}]
    j['scene'] = 0
    said = json.dumps(j, separators=(',', ':')).encode()
    said += b' ' * (-len(said) % 4)
    return b'glTF' + struct.pack('<II', 2, 28 + len(said) + len(binary)) + struct.pack('<I', len(said)) + b'JSON' + said + \
        struct.pack('<I', len(binary)) + b'BIN\x00' + bytes(binary)
