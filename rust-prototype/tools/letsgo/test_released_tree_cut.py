"""relfit (BUG-c7f94c15): see released_trees.py. Made-up glb, no game files."""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as ilf  # noqa: E402
import released_trees  # noqa: E402

TREE = {'extras': {'lg': {'shader': 'FieldTreeShader05'}}, 'name': 'tree001'}
OTHER = {'extras': {'lg': {'shader': 'FieldObjectShader'}}, 'name': 'house'}


def make_glb():
    """Two primitives of two triangles each (positions then indices): a tree's and a house's."""
    tri_a = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (5, 0, 5), (6, 0, 5), (5, 1, 5)]
    tri_b = [(10, 0, 0), (11, 0, 0), (10, 1, 0), (15, 0, 5), (16, 0, 5), (15, 1, 5)]
    binary = bytearray()
    views, accessors, prims = [], [], []
    for mat, pts in ((0, tri_a), (1, tri_b)):
        views.append(dict(buffer=0, byteOffset=len(binary), byteLength=72))
        for p in pts:
            binary += struct.pack('<3f', *p)
        accessors.append(dict(bufferView=len(views) - 1, componentType=5126, count=6, type='VEC3'))
        pos = len(accessors) - 1
        views.append(dict(buffer=0, byteOffset=len(binary), byteLength=12))
        binary += struct.pack('<6H', 0, 1, 2, 3, 4, 5)
        accessors.append(dict(bufferView=len(views) - 1, componentType=5123, count=6, type='SCALAR'))
        prims.append(dict(attributes={'POSITION': pos}, indices=len(accessors) - 1, material=mat))
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=len(binary))], bufferViews=views, accessors=accessors, materials=[TREE, OTHER], meshes=[dict(primitives=prims)])
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * (-len(js) % 4)
    body = struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(binary), b'BIN\0') + bytes(binary)
    return b'glTF' + struct.pack('<II', 2, 12 + len(body)) + body


def parse(glb):
    n = struct.unpack_from('<I', glb, 12)[0]
    j = json.loads(glb[20:20 + n])
    size = struct.unpack_from('<I', glb, 20 + n)[0]
    return j, glb[28 + n:28 + n + size]


def indices(j, binary, prim):
    a = j['accessors'][prim['indices']]
    v = j['bufferViews'][a['bufferView']]
    return list(struct.unpack_from('<%dH' % a['count'], binary, v['byteOffset']))


def test_a_doomed_tree_triangle_is_taken_out_and_nothing_else_of_the_file_changes():
    glb = make_glb()
    out = released_trees.cut_triangles(glb, lambda t: t[0][0] == 5)         # the tree's second triangle
    assert out != glb, 'a triangle was cut'
    j0, b0 = parse(glb)
    j1, b1 = parse(out)
    tree, house = j1['meshes'][0]['primitives']
    assert indices(j1, b1, tree) == [0, 1, 2], 'the tree lost its doomed triangle'
    assert indices(j1, b1, house) == [0, 1, 2, 3, 4, 5], 'the house is untouched'
    j0['accessors'][j0['meshes'][0]['primitives'][0]['indices']]['count'] = 3
    assert j0 == j1, 'only the tree index count changed in the JSON'
    v = j0['bufferViews']
    for k in range(len(v)):
        lo, hi = v[k]['byteOffset'], v[k]['byteOffset'] + v[k]['byteLength']
        if k != 1:
            assert b0[lo:hi] == b1[lo:hi], f'bufferView {k} is byte for byte as it was'


def test_a_house_triangle_is_never_cut_and_cutting_again_changes_nothing():
    glb = make_glb()
    assert released_trees.cut_triangles(glb, lambda t: t[0][0] == 15) == glb, 'a triangle of a house is no tree triangle'
    once = released_trees.cut_triangles(glb, lambda t: t[0][0] == 5)
    assert once != glb
    assert released_trees.cut_triangles(once, lambda t: t[0][0] == 5) == once, 'a file already cut is not written again'


def test_the_setup_row_names_the_released_maps_from_the_rule():
    ids = released_trees.released_ids(ilf.MAPS)
    assert ids == ['pallet', 'route1'], ids
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'released-maps-trees-low-crown-cut.json')
    assert os.path.exists(row), 'the row of 1.2.0 is missing'
    j = json.load(open(row, encoding='utf-8'))
    assert j['at'] == '1.2.0' and j['areas'] == ids
