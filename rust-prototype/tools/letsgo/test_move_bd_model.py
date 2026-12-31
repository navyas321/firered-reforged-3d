"""A Brilliant Diamond effect model made into a .glb (moves/bd_model.py), from a made-up model: nothing is from a game."""
import struct

import bdsp_reader as br
from moves import bd_model

STILL = dict(q=(0, 0, 0, 1), s=(1, 1, 1))
BIND = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]


def made_up(bones):
    nodes = [dict(name='root', parent=None, t=(0, 0, 0), **STILL), dict(name='arm', parent=0, t=(1, 2, 3), **STILL)]
    mesh = dict(name='made', node=1, pos=[(1, 0, 0), (0, 1, 0), (0, 0, 1)], uv=[(0, 0), (1, 0), (0, 1)], tris=[(0, 1, 2)], png=None,
                bones=[1] if bones else None, joints=[(0, 0, 0, 0)] * 3, weights=[(1.0, 0, 0, 0)] * 3, ibm=[BIND])
    return nodes, [mesh]


def read(data, j, blob, accessor):
    a = j['accessors'][accessor]
    view = j['bufferViews'][a['bufferView']]
    width = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]
    ch = {5126: 'f', 5125: 'I', 5123: 'H'}[a['componentType']]
    return struct.unpack_from('<%d%s' % (a['count'] * width, ch), blob, view['byteOffset'])


def test_a_model_that_stands_on_its_node_is_mirrored_into_gltfs_space_unlit():
    data = bd_model.glb(*made_up(False))
    j, blob = br.parse_glb(data)
    assert j['nodes'][1]['translation'] == [-1, 2, 3] and j['nodes'][1]['children'] == [2] and j['scenes'][0]['nodes'] == [0]
    prim = j['meshes'][0]['primitives'][0]
    assert read(data, j, blob, prim['attributes']['POSITION'])[:3] == (-1.0, 0.0, 0.0)
    assert read(data, j, blob, prim['attributes']['TEXCOORD_0'])[:2] == (0.0, 1.0)
    assert read(data, j, blob, prim['indices']) == (0, 2, 1)
    assert 'KHR_materials_unlit' in j['materials'][0]['extensions'] and 'skins' not in j and 'animations' not in j


def test_a_model_on_bones_has_its_skin_and_its_one_clip():
    tracks = ([0.0, 0.5], {1: {'translation': [(0, 0, 0), (0, 1, 0)]}})
    j, _ = br.parse_glb(bd_model.glb(*made_up(True), tracks=tracks))
    assert j['skins'][0]['joints'] == [1] and j['nodes'][2]['skin'] == 0 and j['scenes'][0]['nodes'] == [0, 2]
    assert [a['name'] for a in j['animations']] == ['Play']
    assert j['animations'][0]['channels'][0]['target'] == {'node': 1, 'path': 'translation'}


def test_a_prefab_file_of_two_trees_keeps_both():
    trs = {7: dict(parent=None, children=[]), 3: dict(parent=None, children=[4]), 4: dict(parent=3, children=[])}
    assert bd_model.tree_order(trs) == [7, 3, 4]
    nodes, meshes = made_up(False)
    nodes.append(dict(name='other', parent=None, t=(0, 0, 0), **STILL))
    j, _ = br.parse_glb(bd_model.glb(nodes, meshes))
    assert j['scenes'][0]['nodes'] == [0, 2]


def test_a_part_its_file_draws_solid_is_not_blended():
    """HAMMER ARM's fist (BUG-5e1a7bce): its material lays nothing through and writes its depth; blended and two sided, the far
    side of the fist was painted over the near one in patches."""
    tree = lambda **floats: {'m_SavedProperties': {'m_Floats': list(floats.items())}}
    solid = tree(_SrcBlend=1.0, _DstBlend=0.0, _ZWrite=1.0)
    assert bd_model.drawn_solid(solid)
    assert not bd_model.drawn_solid(tree(_SrcBlend=5.0, _DstBlend=10.0, _ZWrite=0.0))
    assert not bd_model.drawn_solid(tree(_SrcBlend=1.0, _DstBlend=10.0, _ZWrite=1.0))
    nodes, meshes = made_up(False)
    for said, mode in ((True, 'OPAQUE'), (False, 'BLEND')):
        meshes[0]['solid'] = said
        assert br.parse_glb(bd_model.glb(nodes, meshes))[0]['materials'][0]['alphaMode'] == mode
