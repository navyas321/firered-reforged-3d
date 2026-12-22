"""indigo-plank-stacks (BUG-c5c797c2): a pillar ends at its flat stone cap. A made-up pillar: a tile shaft through a stone block and a stub above it."""
import struct

import flat_caps
import scene_fit
import scene_ground


def _ring(x0, x1, z0, z1, y0, y1):
    return [[(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)], [(x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0)]]


def _glb(path, parts, node='town010_00_pillar01_05_base01'):
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=0)], bufferViews=[], accessors=[], materials=[], meshes=[],
             nodes=[dict(name='letsgo_root', scale=[0.01] * 3, translation=[0.0, 0.0, 0.0], children=[1]), dict(name=node, mesh=0)],
             scenes=[dict(nodes=[0])], scene=0)
    blob = bytearray()
    flat = lambda vs: b''.join(struct.pack('<%df' % len(v), *v) for v in vs)
    prims = []
    for name, quads in parts:
        pos, idx = [], []
        for q in quads:
            base = len(pos)
            pos += [(x * 100, y * 100, z * 100) for x, y, z in q]
            idx += [base, base + 1, base + 2, base, base + 2, base + 3]
        mm = ([min(p[k] for p in pos) for k in range(3)], [max(p[k] for p in pos) for k in range(3)])
        attrs = dict(POSITION=scene_ground._add(j, blob, flat(pos), 'VEC3', 5126, 34962, len(pos), mm),
                     NORMAL=scene_ground._add(j, blob, flat([(0.0, 0.0, 1.0)] * len(pos)), 'VEC3', 5126, 34962, len(pos)),
                     TEXCOORD_0=scene_ground._add(j, blob, flat([(0.0, 0.0)] * len(pos)), 'VEC2', 5126, 34962, len(pos)))
        ind = scene_ground._add(j, blob, struct.pack('<%dI' % len(idx), *idx), 'SCALAR', 5125, 34963, len(idx))
        j['materials'].append(dict(name=name))
        prims.append(dict(attributes=attrs, indices=ind, material=len(j['materials']) - 1))
    j['meshes'].append(dict(primitives=prims))
    scene_ground._write(str(path), j, blob)
    return str(path)


def _tris(path, material):
    j, blob = scene_ground._read(path)
    out = []
    for mesh in j['meshes']:
        for prim in mesh['primitives']:
            if j['materials'][prim['material']]['name'] == material:
                pos = scene_fit._accessor(j, bytes(blob), prim['attributes']['POSITION'])
                idx = [i[0] for i in scene_fit._accessor(j, bytes(blob), prim['indices'])]
                out += [[[c * 0.01 for c in pos[i]] for i in idx[t:t + 3]] for t in range(0, len(idx) - 2, 3)]
    return out


SHAFT = _ring(0.2, 0.8, 0.2, 0.8, 0.0, 3.0) + _ring(0.2, 0.8, 0.2, 0.8, 3.0, 3.6)
STONE = _ring(0.0, 1.0, 0.0, 1.0, 2.7, 3.0)


def test_the_stub_above_the_stone_goes_and_the_cap_is_closed_flat(tmp_path):
    path = _glb(tmp_path / 'p.glb', [('rooftile01', SHAFT), ('build01_02', STONE)])
    assert flat_caps.cut(path, log=lambda *a: None)
    assert max(v[1] for t in _tris(path, 'rooftile01') for v in t) <= 3.0 + 1e-6, 'nothing above the cap'
    assert len(_tris(path, 'rooftile01')) == 4, 'the shaft under it stays'
    lid = [t for t in _tris(path, 'build01_02') if all(abs(v[1] - 3.0) < 1e-6 for v in t)]
    assert len(lid) == 2
    for t in lid:
        a, b = [t[1][k] - t[0][k] for k in range(3)], [t[2][k] - t[0][k] for k in range(3)]
        assert a[2] * b[0] - a[0] * b[2] > 0, 'faces up'
    assert {(round(v[0], 3), round(v[2], 3)) for t in lid for v in t} == {(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)}, 'as wide as the stone'


def test_another_things_tiles_stay(tmp_path):
    path = _glb(tmp_path / 'house.glb', [('rooftile01', SHAFT), ('build01_02', STONE)], node='house_roof')
    before = open(path, 'rb').read()
    assert not flat_caps.cut(path, log=lambda *a: None) and open(path, 'rb').read() == before
