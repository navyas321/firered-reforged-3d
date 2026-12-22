"""far-building-blank (BUG-e991f161, D-1367): Silph Co.'s plain back, seen from Route 5, wears the window rows of the tower's own side. A made-up tower."""
import struct

import scene_fit
import scene_ground
import tower_back

X0, X1, Z0, Z1 = 10.0, 18.0, 20.0, 30.0


def _glb(path, parts):
    """`parts`: [(material name, [quad])]; a quad is four (x, y, z) in tiles, its normal from its winding."""
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=0)], bufferViews=[], accessors=[], materials=[], meshes=[],
             nodes=[dict(name='letsgo_root', scale=[0.01] * 3, translation=[0.0, 0.0, 0.0], children=[])], scenes=[dict(nodes=[0])], scene=0)
    blob = bytearray()
    flat = lambda vs: b''.join(struct.pack('<%df' % len(v), *v) for v in vs)
    for name, quads in parts:
        pos, nor, idx = [], [], []
        for q in quads:
            base = len(pos)
            a, b = [q[1][k] - q[0][k] for k in range(3)], [q[3][k] - q[0][k] for k in range(3)]
            n = (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
            size = sum(c * c for c in n) ** 0.5
            pos += [(x * 100, y * 100, z * 100) for x, y, z in q]
            nor += [tuple(c / size for c in n)] * 4
            idx += [base, base + 1, base + 2, base, base + 2, base + 3]
        mm = ([min(p[k] for p in pos) for k in range(3)], [max(p[k] for p in pos) for k in range(3)])
        attrs = dict(POSITION=scene_ground._add(j, blob, flat(pos), 'VEC3', 5126, 34962, len(pos), mm),
                     NORMAL=scene_ground._add(j, blob, flat(nor), 'VEC3', 5126, 34962, len(pos)))
        ind = scene_ground._add(j, blob, struct.pack('<%dI' % len(idx), *idx), 'SCALAR', 5125, 34963, len(idx))
        j['materials'].append(dict(name=name))
        j['meshes'].append(dict(primitives=[dict(attributes=attrs, indices=ind, material=len(j['materials']) - 1)]))
        j['nodes'].append(dict(mesh=len(j['meshes']) - 1))
        j['nodes'][0]['children'].append(len(j['nodes']) - 1)
    scene_ground._write(str(path), j, blob)
    return str(path)


def _north(y0, y1, x0=X0, x1=X1, z=Z0):
    return [(x1, y0, z), (x0, y0, z), (x0, y1, z), (x1, y1, z)]


def _west(y0, y1, z0=Z0, z1=Z1, x=X0):
    return [(x, y0, z0), (x, y0, z1), (x, y1, z1), (x, y1, z0)]


def _of(path, material):
    """[(corner positions in tiles, their normals)] of the triangles wearing `material`."""
    j, blob = scene_ground._read(path)
    out = []
    for mesh in j['meshes']:
        for prim in mesh['primitives']:
            if j['materials'][prim['material']]['name'] != material:
                continue
            pos = scene_fit._accessor(j, bytes(blob), prim['attributes']['POSITION'])
            nor = scene_fit._accessor(j, bytes(blob), prim['attributes']['NORMAL'])
            idx = [i[0] for i in scene_fit._accessor(j, bytes(blob), prim['indices'])]
            out += [([[c * 0.01 for c in pos[i]] for i in idx[t:t + 3]], [list(nor[i]) for i in idx[t:t + 3]]) for t in range(0, len(idx) - 2, 3)]
    return out


def _tower(path, height=12.0, back_windows=False):
    """A tower 8 wide and 10 deep: its back is a plain wall, its west side has a window panel 4 deep with three rows."""
    windows = [_west(y, y + 1.0, 22.0, 26.0) for y in (2.0, 5.0, 8.0) if y + 1.0 <= height] + ([_north(2.0, 3.0)] if back_windows else [])
    return _glb(path, [('wall', [_north(0, height), _west(0, height)]), ('house_window', windows)])


def test_a_towers_plain_back_wears_the_window_rows_of_its_side(tmp_path):
    path = _tower(tmp_path / 't.glb')
    assert tower_back.dress(path, log=lambda *a: None)
    back = [(p, n) for p, n in _of(path, 'house_window') if all(abs(v[2] - Z0) < 0.1 for v in p)]
    assert len(back) == 2 * 3 * 2, 'three rows, the 4-wide panel twice over the 8-wide back'
    assert all(n[2] < -0.9 for _, ns in back for n in ns), 'facing north'
    xs = [v[0] for p, _ in back for v in p]
    assert abs(min(xs) - X0) < 0.05 and abs(max(xs) - X1) < 0.05, 'over the whole back, none past its corners'
    assert {round(v[1]) for p, _ in back for v in p} == {2, 3, 5, 6, 8, 9}
    for p, _ in back:
        a, b = [p[1][k] - p[0][k] for k in range(3)], [p[2][k] - p[0][k] for k in range(3)]
        assert a[0] * b[1] - a[1] * b[0] < 0, 'wound to the north'
        assert all(v[2] < Z0 for v in p), 'proud of the wall'


def test_a_house_and_a_tower_with_windows_on_its_back_stay(tmp_path):
    for path in (_tower(tmp_path / 'low.glb', height=7.0), _tower(tmp_path / 'has.glb', back_windows=True)):
        before = open(path, 'rb').read()
        assert not tower_back.dress(path, log=lambda *a: None) and open(path, 'rb').read() == before


def test_a_towns_back_is_seen_where_its_piece_has_a_map_to_the_north():
    maps = dict(saffron=dict(connections=[]), saffron_connection=dict(connections=[dict(direction='up', map='route5')]),
                alone=dict(connections=[dict(direction='down', map='route6')]))
    piece = dict(saffron_connection='saffron')
    assert tower_back.seen_from_the_north('saffron', maps, piece) and not tower_back.seen_from_the_north('alone', maps, piece)


def test_a_house_on_a_hill_is_not_a_tower(tmp_path):
    """Cerulean, measured: houses 3.8 high on ground 8.9 came over 9.0 and got side windows on their backs."""
    path = _glb(tmp_path / 'hill.glb', [('wall', [_north(8.9, 12.7), _west(8.9, 12.7)]), ('house_window', [_west(9.5, 10.5, 22.0, 26.0)])])
    before = open(path, 'rb').read()
    assert not tower_back.dress(path, log=lambda *a: None) and open(path, 'rb').read() == before
