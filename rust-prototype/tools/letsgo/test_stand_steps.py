"""R3: import_map's steps for the big Safari trees (safari-hill-lumps-133) and a planned cave's stones (cave-stones-grass-tops), each run to its end on a made-up
map, with the files they write read back."""
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

import area_rules  # noqa: E402
import import_letsgo_field as field  # noqa: E402
import world_fit  # noqa: E402

LOW, HIGH = 50.0, 400.0      # model units (100 a tile) over the thing's foot


def tree_file(path):
    """A thing's file as gf2glb writes one: a root that scales model units to tiles, one mesh in the tree shader: flat triangles round the trunk, low and high."""
    pos = [v for y in (LOW, HIGH) for dx, dz in ((-90, -90), (90, -90), (-90, 90), (90, 90), (0, 0)) for v in ((dx, y, dz), (dx + 8, y, dz), (dx, y, dz + 8))]
    blob = struct.pack('<%df' % (3 * len(pos)), *[c for v in pos for c in v]) + struct.pack('<%dH' % len(pos), *range(len(pos)))
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[1])], nodes=[dict(mesh=0), dict(name='letsgo_root', scale=[0.01] * 3, children=[0])],
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=0), indices=1, material=0)])], materials=[dict(name='t', extras=dict(lg=dict(shader='FieldTreeShader04')))],
             accessors=[dict(bufferView=0, componentType=5126, count=len(pos), type='VEC3', min=[-90, LOW, -90], max=[98, HIGH, 98]),
                        dict(bufferView=1, componentType=5123, count=len(pos), type='SCALAR')],
             bufferViews=[dict(buffer=0, byteOffset=0, byteLength=12 * len(pos)), dict(buffer=0, byteOffset=12 * len(pos), byteLength=2 * len(pos))],
             buffers=[dict(byteLength=len(blob))])
    text = json.dumps(j).encode()
    text += b' ' * (-len(text) % 4)
    blob += b'\0' * (-len(blob) % 4)
    with open(path, 'wb') as f:
        f.write(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(blob)) + struct.pack('<II', len(text), 0x4E4F534A) + text + struct.pack('<II', len(blob), 0x004E4942) + blob)


def placed_triangles(path):
    """Every triangle of the file where it stands (tiles)."""
    with open(path, 'rb') as f:
        data = f.read()
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(data[20:20 + n])
    blob = data[28 + n:]
    out = []

    def read(i, fmt, size):
        a = j['accessors'][i]
        v = j['bufferViews'][a['bufferView']]
        return struct.unpack_from('<%d%s' % (a['count'] * size, fmt), blob, v.get('byteOffset', 0) + a.get('byteOffset', 0))

    def walk(i, over):
        m = world_fit.mat_mul(over, world_fit.node_matrix(j['nodes'][i]))
        if 'mesh' in j['nodes'][i]:
            for prim in j['meshes'][j['nodes'][i]['mesh']]['primitives']:
                pos = read(prim['attributes']['POSITION'], 'f', 3)
                idx = read(prim['indices'], 'H' if j['accessors'][prim['indices']]['componentType'] == 5123 else 'I', 1)
                pts = [tuple(sum(m[r][c] * pos[3 * k + c] for c in range(3)) + m[r][3] for r in range(3)) for k in idx]
                out.extend(tuple(pts[t:t + 3]) for t in range(0, len(pts) - 2, 3) if len(set(idx[t:t + 3])) == 3)
        for child in j['nodes'][i].get('children', []):
            walk(child, m)

    for root in j['scenes'][0]['nodes']:
        walk(root, [[float(r == c) for c in range(4)] for r in range(4)])
    return out


def test_the_big_tree_step_runs_to_its_end(tmp_path, monkeypatch):
    # two crowns side by side over their trunk row, walked cells to the south and the east
    tiles = ['XXXXXX.', 'XXXXXX.', 'XXXXXX.', '.......']
    cells = [757, 758, 759, 757, 758, 759, 1, 765, 766, 767, 765, 766, 767, 1, 773, 774, 775, 773, 774, 775, 1] + [1] * 7
    fm = dict(id='made_up', tiles=tiles, cells=cells, tilesets=['primary/general', 'secondary/fuchsia_city'])
    blocked = sorted(area_rules.big_tree_cells(fm))
    heights = dict(fill=[dict(cell=list(c), kind='tree', source=None) for c in blocked], cover=[[0.0] * 7 for _ in range(4)])
    monkeypatch.setattr(field.gf2glb, 'convert', lambda tmp, texdir, out, **kw: tree_file(out))

    class Models:
        work = str(tmp_path)

        def get(self, area, model, root):
            return dict(tmp=None, texdir=None, root=(0.0, 0.0), wparts=[dict(group=0, first=0)])

    part = dict(key=(0, 0), group=0, first=0, bbox=(-1.0, 1.0, -1.0, 1.0), tris=[('tree01', ((0, 0, 0), (1, 4, 0), (0, 0, 1)))])
    entries = []
    field.stand_big_trees('made_up', fm, heights, entries, [('m', [dict(kind='tree', parts=[part], centre=(0.0, 0.0))])],
                          dict(m=dict(area='a', model='m', root=(0.0, 0.0))), Models(), str(tmp_path), lambda x, z: 0.0, None, lambda *_: None)
    assert [e['path'] for e in entries] == ['letsgo/made_up_bigtrees.glb']
    assert heights['fill'] == [] and all(heights['cover'][z][x] == 1.0 for x, z in blocked)
    tris = placed_triangles(tmp_path / 'made_up_bigtrees.glb')
    assert tris and {round(sum(v[0] for v in t) / 3) for t in tris} >= {0, 1, 4}, 'a tree stands at each crown'
    low = [t for t in tris if t[0][1] < area_rules.BIG_TREE_CLEAR]
    assert low and len(low) < 20, 'some low leaf stays over the blocked cells, and some was cut'
    for t in tris:
        assert not area_rules.crown_over_walked(fm, lambda x, z: 0.0, t), t


def test_the_cave_stone_step_runs_to_its_end(tmp_path):
    # a wall along the north, one rock alone in the open floor
    tiles = ['XXXXX', '.....', '..X..', '.....']
    fm = dict(id='made_up', tiles=tiles, cells=[0] * 20, tilesets=['primary/general', 'secondary/cave'])
    kind = {(x, z): 'rock' if c == 'X' else 'floor' for z, row in enumerate(tiles) for x, c in enumerate(row)}
    heights = dict(fill=[dict(cell=[x, z], kind='rock') for (x, z), k in kind.items() if k == 'rock'], cover=[[0.0] * 5 for _ in range(4)])
    walls = {(x, 0) for x in range(5)}
    entries = []
    stones = field.stand_cave_stones('made_up', fm, heights, entries, dict(kind=kind), walls, lambda x, z: 0.5, str(tmp_path), str(tmp_path), lambda *_: None)
    assert stones == {(2, 2)} and heights['cover'][2][2] == 1.0 and [e['path'] for e in entries] == ['letsgo/made_up_stones.glb']
    assert os.path.getsize(tmp_path / 'made_up_stones.glb') > 200
    assert field.stand_cave_stones('made_up', fm, heights, entries, None, set(), lambda x, z: 0.0, str(tmp_path), str(tmp_path), lambda *_: None) == set()
