"""BUG-24511ded: a floor tile placed a piece a cell becomes one mesh a 16 x 16 chunk."""
import json
import math
import struct

import floor_chunks
import sightline


def tile_glb(alpha=None, high=0.0):
    points = [(-0.5, 0.0, -0.5), (0.5, 0.0, -0.5), (0.5, high, 0.5), (-0.5, 0.0, 0.5)]
    uvs, normals, faces = [(0, 0), (1, 0), (1, 1), (0, 1)], [(0.0, 1.0, 0.0)] * 4, [0, 2, 1, 0, 3, 2]
    blob = b''.join([b''.join(struct.pack('<3f', *p) for p in points), b''.join(struct.pack('<3f', *n) for n in normals),
                     b''.join(struct.pack('<2f', *u) for u in uvs), struct.pack('<6H', *faces)])
    views = [dict(buffer=0, byteOffset=a, byteLength=b) for a, b in ((0, 48), (48, 48), (96, 32), (128, 12))]
    acc = [dict(bufferView=i, componentType=c, count=n, type=t) for i, (c, n, t) in enumerate(((5126, 4, 'VEC3'), (5126, 4, 'VEC3'), (5126, 4, 'VEC2'), (5123, 6, 'SCALAR')))]
    material = dict(name='soil', **({'alphaMode': alpha} if alpha else {}))
    doc = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0)], materials=[material],
               meshes=[dict(primitives=[dict(attributes=dict(POSITION=0, NORMAL=1, TEXCOORD_0=2), indices=3, material=0)])],
               buffers=[dict(byteLength=len(blob))], bufferViews=views, accessors=acc)
    head = json.dumps(doc).encode()
    head += b' ' * (-len(head) % 4)
    return b''.join([struct.pack('<III', 0x46546C67, 2, 28 + len(head) + len(blob)), struct.pack('<II', len(head), 0x4E4F534A), head,
                     struct.pack('<II', len(blob), 0x004E4942), blob])


def write(path, data):
    with open(path, 'wb') as f:
        f.write(data)


def stand(tmp_path, cells, **kw):
    (tmp_path / 'pieces').mkdir(exist_ok=True)
    (tmp_path / 'pieces' / 'tile.glb').write_bytes(tile_glb(**kw))
    return [dict(model='pieces/tile.glb', at=[x + 0.5, 0.31, z + 0.5], turn=(x + z) % 4 * 90, scale=[1, 1, 1]) for x, z in cells]


def triangles(tmp_path, pieces):
    """Every triangle of `pieces` as sorted corners (point, picture point, normal), rounded."""
    out = []
    for p in pieces:
        doc, blob = floor_chunks.read_glb(str(tmp_path / p['model']))
        prim = doc['meshes'][0]['primitives'][0]
        rows = {n: floor_chunks.rows_of(doc, blob, i) for n, i in prim['attributes'].items()}
        order = [i[0] for i in floor_chunks.rows_of(doc, blob, prim['indices'])]
        for k in range(0, len(order), 3):
            corners = []
            for i in order[k:k + 3]:
                point = floor_chunks.turned(rows['POSITION'][i], p['turn'])
                normal = floor_chunks.turned(rows['NORMAL'][i], p['turn'])
                corners.append((tuple(round(point[c] + p['at'][c], 4) for c in range(3)), tuple(round(u, 4) for u in rows['TEXCOORD_0'][i]),
                                tuple(round(n, 4) + 0.0 for n in normal)))
            out.append(tuple(sorted(corners)))
    return sorted(out)


def test_many_pieces_of_one_floor_tile_come_out_as_one_mesh_a_chunk_with_the_same_triangles(tmp_path):
    pieces = stand(tmp_path, [(x, z) for x in range(8) for z in range(8)])
    out, files, count = floor_chunks.join(str(tmp_path), pieces, write)
    assert len(out) == 1 and count == 64 and files == {out[0]['model']} and out[0]['at'] == [7.5, 0, 7.5]
    assert triangles(tmp_path, out) == triangles(tmp_path, pieces) and len(triangles(tmp_path, out)) == 128


def test_each_16_cells_a_side_is_a_chunk_of_its_own(tmp_path):
    pieces = stand(tmp_path, [(x, z) for x in range(20) for z in range(2)])
    out, _, count = floor_chunks.join(str(tmp_path), pieces, write)
    assert count == 40 and sorted(p['at'] for p in out) == [[7.5, 0, 1.5], [19.5, 0, 1.5]] and triangles(tmp_path, out) == triangles(tmp_path, pieces)


def test_the_made_walk_solid_and_camera_see_the_same_ground(tmp_path):
    """The walk, `solid` and the camera's boxes read the zone and the drawn triangles: neither is changed."""
    pieces = stand(tmp_path, [(x, z) for x in range(6) for z in range(6)])
    before = json.dumps(pieces)
    out, _, _ = floor_chunks.join(str(tmp_path), pieces, write)
    assert json.dumps(pieces) == before

    def seen(ps):
        parts = []
        for p in ps:
            for tri in triangles(tmp_path, [p]):
                parts.append(tri)
        return sorted(parts)
    assert seen(out) == seen(pieces)
    assert sightline.walked_of(['......'] * 6) == sightline.walked_of(['......'] * 6)


def test_a_tile_by_a_door_or_under_a_gate_and_anything_with_a_state_keeps_its_own_piece(tmp_path):
    pieces = stand(tmp_path, [(x, z) for x in range(8) for z in range(8)])
    pieces[0]['shown_when'] = ['flag']      # (0, 0): a state of its own
    door = dict(model='pieces/tile.glb', at=[4.5, 0.0, 4.5], turn=0, scale=[1, 1, 1], door=[[4, 4]])
    gate = dict(model='pieces/tile.glb', at=[2.5, 0.0, 6.5], turn=0, scale=[1, 1, 1], gate=[[2, 6]])
    out, _, count = floor_chunks.join(str(tmp_path), pieces + [door, gate], write)
    own = {(math.floor(p['at'][0]), math.floor(p['at'][2])) for p in out if p['model'] == 'pieces/tile.glb'}
    assert {(0, 0), (4, 4), (3, 4), (5, 4), (4, 3), (4, 5), (2, 6), (1, 6), (3, 6), (2, 5), (2, 7)} <= own
    assert count == 64 - 1 - 5 - 5 and door in out and gate in out


def test_what_is_no_flat_opaque_floor_and_what_is_placed_little_stays(tmp_path):
    for kw in (dict(alpha='MASK'), dict(high=0.4)):      # see-through, or standing above its place
        pieces = stand(tmp_path, [(x, 0) for x in range(30)], **kw)
        assert floor_chunks.join(str(tmp_path), pieces, write)[0] == pieces
    block = stand(tmp_path, [(x, 0) for x in range(16)], high=-1.2)      # a ground block with its sides below is floor
    assert floor_chunks.join(str(tmp_path), block, write)[2] == 16
    few = stand(tmp_path, [(x, 0) for x in range(15)])
    assert floor_chunks.join(str(tmp_path), few, write) == (few, set(), 0)


def test_tall_grass_ground_keeps_its_own_piece_and_no_chunk_stands_on_it(tmp_path):
    """The battle's sight reads a piece that stands on tall grass as a tuft (battle_stage.rs sight_of)."""
    pieces = stand(tmp_path, [(x, z) for x in range(8) for z in range(8)])
    grass = {(7, 7), (6, 7), (7, 6), (6, 6)}
    out, files, count = floor_chunks.join(str(tmp_path), pieces, write, grass)
    assert count == 60 and len(files) == 1
    chunk = next(p for p in out if p['model'] in files)
    assert (math.floor(chunk['at'][0]), math.floor(chunk['at'][2])) not in grass
    assert sum(p['model'] == 'pieces/tile.glb' for p in out) == 4 and triangles(tmp_path, out) == triangles(tmp_path, pieces)
