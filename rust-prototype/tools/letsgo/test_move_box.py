"""CELEBRATE's gift box as it is made (BUG-b2c8d680): each piece is skinned to its own bone, its points written where it rests, 3 m over
the model's place, and the clip carries it from there to the ground. An engine that keeps or drops a piece by the box of its stored
points drops all twelve, so the player never culls a move's model (made_play.rs). Needs the player's Let's Go files; skipped without."""
import json
import os
import struct

import pytest

import import_letsgo_effects as effects

ROMFS = os.environ.get('FIRERED_LG_ROMFS', r'C:\Users\navya\Downloads\workspace\firered-build\lg-work\romfs')
MODEL = os.path.join(ROMFS, effects.WAZA, 'model', 'ew606_box01', 'ew606_box01.gfbmdl')

np = pytest.importorskip('numpy')


def _glb(path):
    with open(path, 'rb') as f:
        data = f.read()
    n = struct.unpack_from('<I', data, 12)[0]
    return json.loads(data[20:20 + n]), data[28 + n:]


def _array(j, binary, i):
    a = j['accessors'][i]
    view = j['bufferViews'][a['bufferView']]
    kind = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}[a['componentType']]
    wide = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}[a['type']]
    at = view.get('byteOffset', 0) + a.get('byteOffset', 0)
    step = view.get('byteStride') or kind().itemsize * wide
    rows = [np.frombuffer(binary, kind, wide, at + k * step) for k in range(a['count'])]
    out = np.array(rows)
    if a.get('normalized'):
        out = out / float(np.iinfo(kind).max)
    return out


def _local(node, moved):
    t = np.array(moved.get('translation', node.get('translation', [0, 0, 0])), float)
    x, y, z, w = moved.get('rotation', node.get('rotation', [0, 0, 0, 1]))
    s = np.array(moved.get('scale', node.get('scale', [1, 1, 1])), float)
    r = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                  [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                  [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
    m = np.eye(4)
    m[:3, :3] = r * s
    m[:3, 3] = t
    return m


def test_every_piece_of_the_box_ends_wholly_outside_the_box_of_its_own_stored_points(tmp_path):
    if not os.path.isfile(MODEL):
        pytest.skip("no Let's Go files here")
    out = str(tmp_path / 'box.glb')
    effects.convert_model(ROMFS, 'ew606_box01/ew606_box01.gfbmdl', 'anm/ew606_box01.gfbanm', out)
    j, binary = _glb(out)
    moved = {}
    clip = j['animations'][0]
    for channel in clip['channels']:
        sampler = clip['samplers'][channel['sampler']]
        moved.setdefault(channel['target']['node'], {})[channel['target']['path']] = _array(j, binary, sampler['output'])[-1]
    worlds = {}

    def walk(i, under):
        worlds[i] = under @ _local(j['nodes'][i], moved.get(i, {}))
        for child in j['nodes'][i].get('children', ()):
            walk(child, worlds[i])

    for root in j['scenes'][j.get('scene', 0)]['nodes']:
        walk(root, np.eye(4))
    pieces = []
    for node in j['nodes']:
        if 'mesh' not in node or 'skin' not in node:
            continue
        skin = j['skins'][node['skin']]
        bind = _array(j, binary, skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)     # column by column
        joints = [worlds[n] @ bind[k] for k, n in enumerate(skin['joints'])]
        for primitive in j['meshes'][node['mesh']]['primitives']:
            at = primitive['attributes']
            points = _array(j, binary, at['POSITION']).astype(float)
            bones, weights = _array(j, binary, at['JOINTS_0']).astype(int), _array(j, binary, at['WEIGHTS_0']).astype(float)
            homogeneous = np.c_[points, np.ones(len(points))]
            drawn = sum(weights[:, k:k + 1] * np.einsum('nij,nj->ni', np.array(joints)[bones[:, k]], homogeneous) for k in range(4))[:, :3]
            pieces.append((points.min(0), points.max(0), drawn.min(0), drawn.max(0)))
    assert len(pieces) == 12, len(pieces)
    for rest_low, rest_high, low, high in pieces:
        assert (low > rest_high).any() or (high < rest_low).any(), 'a piece that stands inside its box: %s %s %s %s' % (rest_low, rest_high, low, high)
