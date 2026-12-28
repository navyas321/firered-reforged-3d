"""BUG-24511ded: a model of several parts that never changes (a tree, a wave piece, a sea rock), placed often, becomes one mesh a
material in each 16 x 16 chunk."""
import json
import struct

import floor_chunks
import placed_chunks

TREE = (('bark', None), ('leaf', 'MASK'))


def model_glb(parts=TREE, nodes=1, extra=None):
    """A made-up model: `nodes` nodes, each with one primitive for each (material, alpha mode) of `parts`, standing 2 high."""
    blob, views, accessors, meshes = bytearray(), [], [], []

    def add(values, component, kind):
        start = len(blob)
        blob.extend(b''.join(struct.pack('<%d%s' % (len(v), 'H' if component == 5123 else 'f'), *v) for v in values))
        views.append(dict(buffer=0, byteOffset=start, byteLength=len(blob) - start))
        accessors.append(dict(bufferView=len(views) - 1, componentType=component, count=len(values), type=kind))
        while len(blob) % 4:
            blob.append(0)
        return len(accessors) - 1

    for n in range(nodes):
        prims = []
        for m in range(len(parts)):
            points = [(-0.4, 0.0, n * 0.1), (0.4, 0.0, n * 0.1), (0.1 * m, 2.0, 0.2)]
            at = dict(POSITION=add(points, 5126, 'VEC3'), NORMAL=add([(0.0, 0.0, 1.0), (0.6, 0.0, 0.8), (0.0, 1.0, 0.0)], 5126, 'VEC3'),
                      TEXCOORD_0=add([(0.0, 0.0), (1.0, 0.0), (0.5, 0.25 * m)], 5126, 'VEC2'))
            prims.append(dict(attributes=at, indices=add([(0,), (1,), (2,)], 5123, 'SCALAR'), material=m))
        meshes.append(dict(primitives=prims))
    materials = [dict(name=name, **({'alphaMode': alpha} if alpha else {})) for name, alpha in parts]
    doc = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=list(range(nodes)))], nodes=[dict(mesh=n, name='part%d' % n) for n in range(nodes)],
               materials=materials, meshes=meshes, buffers=[dict(byteLength=len(blob))], bufferViews=views, accessors=accessors, **(extra or {}))
    head = json.dumps(doc).encode()
    head += b' ' * (-len(head) % 4)
    return b''.join([struct.pack('<III', 0x46546C67, 2, 28 + len(head) + len(blob)), struct.pack('<II', len(head), 0x4E4F534A), head,
                     struct.pack('<II', len(blob), 0x004E4942), bytes(blob)])


def write(path, data):
    with open(path, 'wb') as f:
        f.write(data)


def stand(tmp_path, cells, name='tree', **kw):
    (tmp_path / 'pieces').mkdir(exist_ok=True)
    (tmp_path / 'pieces' / (name + '.glb')).write_bytes(model_glb(**kw))
    return [dict(model='pieces/%s.glb' % name, at=[x + 0.5, 0.31, z + 0.5], turn=(x + z) % 4 * 90,
                 scale=[1, 1, 1] if x % 3 else [1.2, 1.1, 1.2], dress='wood') for x, z in cells]


def triangles(tmp_path, pieces):
    """Every triangle of `pieces` as (material, its corners: point, picture point, normal), in the winding it is drawn."""
    out = []
    for p in pieces:
        doc, blob = floor_chunks.read_glb(str(tmp_path / p['model']))
        for node in doc['scenes'][0]['nodes']:
            for prim in doc['meshes'][doc['nodes'][node]['mesh']]['primitives']:
                rows = {n: floor_chunks.rows_of(doc, blob, i) for n, i in prim['attributes'].items()}
                order = [i[0] for i in floor_chunks.rows_of(doc, blob, prim['indices'])]
                scale = p.get('scale', [1, 1, 1])
                for k in range(0, len(order), 3):
                    corners = []
                    for i in order[k:k + 3]:
                        point = floor_chunks.turned([rows['POSITION'][i][c] * scale[c] for c in range(3)], p.get('turn', 0))
                        normal = floor_chunks.turned([rows['NORMAL'][i][c] / scale[c] for c in range(3)], p.get('turn', 0))
                        long_ = sum(v * v for v in normal) ** 0.5
                        corners.append((tuple(round(point[c] + p['at'][c], 3) + 0.0 for c in range(3)), tuple(round(u, 3) for u in rows['TEXCOORD_0'][i]),
                                        tuple(round(v / long_, 3) + 0.0 for v in normal)))
                    first = min(range(3), key=lambda j: corners[j])       # the same face whatever corner it starts at
                    out.append((doc['materials'][prim['material']]['name'], tuple(corners[first:] + corners[:first])))
    return sorted(out)


def parts_of(tmp_path, piece):
    doc, _ = floor_chunks.read_glb(str(tmp_path / piece['model']))
    return [(doc['materials'][p['material']]['name'], doc['materials'][p['material']].get('alphaMode')) for n in doc['scenes'][0]['nodes']
            for p in doc['meshes'][doc['nodes'][n]['mesh']]['primitives']]


def test_64_equal_trees_come_out_as_one_mesh_a_material_in_their_chunk_with_the_same_triangles(tmp_path):
    pieces = stand(tmp_path, [(x, z) for x in range(8) for z in range(8)])
    out, files, count = placed_chunks.join(str(tmp_path), pieces, write)
    assert len(out) == 1 and count == 64 and files == {out[0]['model']} and out[0]['dress'] == 'wood'
    assert parts_of(tmp_path, out[0]) == list(TREE), 'one mesh a material, the cut-out leaves their own'
    assert len(triangles(tmp_path, out)) == 128 and triangles(tmp_path, out) == triangles(tmp_path, pieces)


def test_a_mirrored_piece_keeps_the_face_it_shows(tmp_path):
    pieces = stand(tmp_path, [(x, 0) for x in range(16)])
    pieces[3]['scale'] = [-1.0, 1.0, 1.0]
    out, _, count = placed_chunks.join(str(tmp_path), pieces, write)
    own, joined = (triangles(tmp_path, p) for p in ([pieces[3]], out))
    assert count == 16 and all((name, (c[0], c[2], c[1])) in joined or (name, (c[1], c[0], c[2])) in joined
                               or (name, (c[2], c[1], c[0])) in joined for name, c in own)


def test_a_wave_piece_of_two_nodes_is_one_blended_mesh_and_each_chunk_has_its_own(tmp_path):
    pieces = stand(tmp_path, [(x, z) for x in range(20) for z in range(2)], name='wave', parts=(('wave', 'BLEND'),), nodes=2)
    out, files, count = placed_chunks.join(str(tmp_path), pieces, write)
    assert count == 40 and len(out) == 2 == len(files) and all(parts_of(tmp_path, p) == [('wave', 'BLEND')] for p in out)
    assert triangles(tmp_path, out) == triangles(tmp_path, pieces)


def test_the_pieces_given_are_left_as_they_were_for_the_walk_solid_and_camera(tmp_path):
    pieces = stand(tmp_path, [(x, z) for x in range(6) for z in range(6)])
    before = json.dumps(pieces)
    placed_chunks.join(str(tmp_path), pieces, write)
    assert json.dumps(pieces) == before


def test_anything_with_a_state_or_a_name_the_game_finds_keeps_its_own_piece(tmp_path):
    pieces = stand(tmp_path, [(x, z) for x in range(8) for z in range(8)])
    pieces[0]['removable'] = [0, 0]             # a tree HM Cut takes
    pieces[9]['shown_when'] = ['flag']
    pieces[18]['ours'] = True
    door = dict(pieces[20], door=[[2, 4]])
    pieces[20] = door
    out, _, count = placed_chunks.join(str(tmp_path), pieces, write)
    assert pieces[0] in out and pieces[9] in out and pieces[18] in out and door in out
    assert count < 61


def test_tall_grass_tufts_stay_pieces(tmp_path):
    pieces = stand(tmp_path, [(x, z) for x in range(8) for z in range(8)], name='tuft', parts=(('grass', 'MASK'),))
    out, files, count = placed_chunks.join(str(tmp_path), pieces, write, {(x, z) for x in range(8) for z in range(8)})
    assert (out, files, count) == (pieces, set(), 0)


def test_a_model_that_moves_or_is_placed_little_stays(tmp_path):
    moving = stand(tmp_path, [(x, 0) for x in range(30)], name='flag', extra=dict(animations=[{}]))
    assert placed_chunks.join(str(tmp_path), moving, write) == (moving, set(), 0)
    few = stand(tmp_path, [(x, 0) for x in range(15)])
    assert placed_chunks.join(str(tmp_path), few, write) == (few, set(), 0)
    lone = stand(tmp_path, [(x * 16, 0) for x in range(20)])     # one to a chunk: nothing to join
    assert placed_chunks.join(str(tmp_path), lone, write) == (lone, set(), 0)
