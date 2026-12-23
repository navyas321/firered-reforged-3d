"""BUG-a03647f9: FireRed's round bush takes a round bush, the flat hedge keeps its block. No game file is needed.
usage: python -m pytest test_round_bush.py
"""
import json
import math
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402


def town(metatile):
    return dict(tiles=['...', '.X.', '...'], cells=[0] * 4 + [metatile] + [0] * 4, behaviors=[0] * 9, tilesets=['primary/general', 'secondary/lavender_town'],
                warps=[], signs=[], props=[], connections=[])


def test_a_round_bush_is_round_and_the_flat_hedge_a_block(tmp_path):
    assert area_rules.round_bush(town(0x005), 1, 1) and not area_rules.round_bush(town(0x13E), 1, 1)
    size, ys = rooms.made_fill('hedge', str(tmp_path / 'b.glb'), town(0x005), [1, 1])
    assert ys == [0.0, 0.64] and size[0] <= 1.0 and size[2] <= 1.0, (size, ys)
    assert rooms.made_fill('hedge', str(tmp_path / 'h.glb'), town(0x13E), [1, 1])[1] == [0.0, 0.45]


def read(path):
    """The glb's positions, picture places and triangles, of its one primitive."""
    data = open(path, 'rb').read()
    n = struct.unpack_from('<I', data, 12)[0]
    j, blob = json.loads(data[20:20 + n]), data[28 + n:]

    def take(i):
        a = j['accessors'][i]
        v = j['bufferViews'][a['bufferView']]
        k = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3}[a['type']]
        got = struct.unpack_from('<%d%s' % (a['count'] * k, {5126: 'f', 5125: 'I'}[a['componentType']]), blob, v.get('byteOffset', 0) + a.get('byteOffset', 0))
        return [got[x:x + k] for x in range(0, len(got), k)]

    p = j['meshes'][0]['primitives'][0]
    index = [i for i, in take(p['indices'])]
    return take(p['attributes']['POSITION']), take(p['attributes']['TEXCOORD_0']), [index[x:x + 3] for x in range(0, len(index), 3)]


def stretch(p, t):
    """How much longer the picture is drawn one way than the other on a triangle (1: not at all)."""
    e, f = [[q[k] - p[0][k] for k in range(3)] for q in p[1:]]
    a = math.sqrt(sum(x * x for x in e))
    b = sum(x * y for x, y in zip(e, f)) / a
    c = math.sqrt(max(sum(x * x for x in f) - b * b, 1e-12))
    (u1, v1), (u2, v2) = [(q[0] - t[0][0], q[1] - t[0][1]) for q in t[1:]]
    m = (u1 / a, (u2 - u1 * b / a) / c, v1 / a, (v2 - v1 * b / a) / c)      # picture per tile, along the triangle's two ways
    s, det = sum(x * x for x in m), m[0] * m[3] - m[1] * m[2]
    big = math.sqrt((s + math.sqrt(max(s * s - 4 * det * det, 0.0))) / 2)
    return big * big / abs(det)


def test_the_bushes_leaves_are_not_stretched(tmp_path):
    """round-bush-leaf-stretch (hero-4, 12-22): two pictures round the bush against 1.6 a tile up drew the leaves as a melon's rind."""
    out = str(tmp_path / 'b.glb')
    rooms.bush_piece(out, 1.0, 1.0)
    pos, uv, triangles = read(out)
    low = sorted(stretch([pos[i] for i in t], [uv[i] for i in t]) for t in triangles if max(pos[i][1] for i in t) <= 0.44)
    assert low[len(low) // 2] < 1.35 and low[-1] < 1.7, (low[len(low) // 2], low[-1])
