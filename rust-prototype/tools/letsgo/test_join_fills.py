"""cerulean-pieces: a long row of one fill is drawn as a few joined pieces, every triangle where it stood."""
import json
import os

import gf2glb
import glb_merge
import join_fills
import world_fit


def post(path, faces=1, field=True):
    g = gf2glb.GLB()
    mi = g.material('wood|a', None, False, True, color=(0.5, 0.4, 0.3, 1.0))
    if field:      # drawn by the field shader
        g.j["materials"][mi]["extras"] = dict(lg=dict(tex=[]))
    pos = [(0.0, 0.0, 0.0), (0.2, 0.0, 0.0), (0.0, 1.0, 0.0)]
    prim = dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True), NORMAL=g.acc([(0.0, 0.0, 1.0)] * 3, "VEC3")),
                indices=g.acc([0, 1, 2] * faces, "SCALAR", comp=5125, target=34963), material=mi, mode=4)
    g.j["meshes"].append(dict(primitives=[prim]))
    g.j["nodes"].append(dict(name='post', mesh=0))
    g.j["scenes"][0]["nodes"].append(len(g.j["nodes"]) - 1)
    g.save(path)


def triangles(path):
    return sorted(tuple(tuple(round(c, 4) for c in v) for v in t) for _, t in world_fit.glb_triangles(path))


def test_a_long_row_of_one_fill_is_a_piece_to_every_chunk(tmp_path):
    post(str(tmp_path / 'post.glb'))
    row = str(tmp_path / 't_fills.glb')
    glb_merge.merge([(str(tmp_path / 'post.glb'), [(float(x), 0.0, 2.0) for x in range(64)] + [(3.0, 0.0, 4.0, (-1.0, 1.0, 1.0))])], row)
    stood = triangles(row)
    json.dump({'t': dict(scenes=[dict(path='letsgo/t_fills.glb', sha256='x', fills=True)])}, open(tmp_path / 'scenery.json', 'w'))
    said = []
    join_fills.run(str(tmp_path), None, dict(t=dict(map_type='MAP_TYPE_ROUTE')), log=said.append)
    j, _ = glb_merge.read(row)
    pieces = sum(len(j['meshes'][n['mesh']]['primitives']) for n in j['nodes'] if 'mesh' in n)
    assert pieces == 4, (pieces, said)      # 64 tiles of row, 16 to a chunk
    assert len(triangles(row)) == len(stood) == 65
    assert sorted(tuple(sorted(t)) for t in triangles(row)) == sorted(tuple(sorted(t)) for t in stood), 'every copy where it stood'
    for _, (a, b, c) in world_fit.glb_triangles(row):      # a mirrored copy is wound back, so every face still looks the way its normal does
        u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        assert u[0] * v[1] - u[1] * v[0] > 0, (a, b, c)
    assert json.load(open(tmp_path / 'scenery.json'))['t']['scenes'][0]['sha256'] != 'x'


def test_a_big_mesh_stays_one_mesh_placed_again_beside_the_joined_small_ones(tmp_path):
    post(str(tmp_path / 'post.glb'))
    post(str(tmp_path / 'tree.glb'), faces=join_fills.SMALL + 1)
    row = str(tmp_path / 't_fills.glb')
    glb_merge.merge([(str(tmp_path / 'post.glb'), [(float(x), 0.0, 2.0) for x in range(8)]), (str(tmp_path / 'tree.glb'), [(float(x), 0.0, 5.0) for x in range(8)])], row)
    stood = triangles(row)
    assert join_fills.join(row) == (16, 9)
    j, _ = glb_merge.read(row)
    assert len(j['meshes']) == 2, 'the tree is held once'
    assert triangles(row) == stood


def test_a_piece_the_game_hides_by_itself_near_the_camera_is_not_joined(tmp_path):
    post(str(tmp_path / 'post.glb'), field=False)
    row = str(tmp_path / 't_fills.glb')
    glb_merge.merge([(str(tmp_path / 'post.glb'), [(float(x), 0.0, 2.0) for x in range(32)])], row)
    before = open(row, 'rb').read()
    assert join_fills.join(row) == (32, 32)
    assert open(row, 'rb').read() == before
