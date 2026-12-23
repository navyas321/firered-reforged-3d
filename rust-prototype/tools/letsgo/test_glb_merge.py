"""glb_merge keeps each mesh to the vertices its primitives use (letsgo-fills-glb-size): a fill is a few parts of a Let's Go model
whose primitives index into the model's whole vertex list, and route2_fills.glb carried that list once per fill (221 MB, 27 MB
distinct). The source here is written as gf2glb writes a model cut by skip_parts: two meshes over ONE shared vertex list, each
drawing a few of its vertices."""
import json
import os
import struct
import tempfile

import glb_merge
import standing_glb
import world_fit


def _source(path, extras=None):
    """Twelve vertices (position, normal, colour); mesh 0 draws vertices 2, 3, 4 and 9, 10, 11 in two primitives, mesh 1 draws 7, 5, 6."""
    o = glb_merge.Out()
    pos = [(float(i), float(i % 3), -float(i)) for i in range(12)]
    nrm = [(0.0, 1.0, 0.0)] * 12
    col = [(i * 20, 255 - i * 20, 7, 255) for i in range(12)]

    def acc(vals, kind, comp, ch, target, minmax=False):
        flat = [c for v in vals for c in v] if isinstance(vals[0], tuple) else list(vals)
        a = dict(bufferView=o.view(struct.pack('<%d%s' % (len(flat), ch), *flat), {'target': target}), componentType=comp, count=len(vals), type=kind)
        if minmax:
            a['min'] = [min(c) for c in zip(*vals)]
            a['max'] = [max(c) for c in zip(*vals)]
        o.j['accessors'].append(a)
        return len(o.j['accessors']) - 1
    attrs = dict(POSITION=acc(pos, 'VEC3', 5126, 'f', 34962, True), NORMAL=acc(nrm, 'VEC3', 5126, 'f', 34962),
                 COLOR_0=acc(col, 'VEC4', 5121, 'B', 34962))
    tri = lambda ix: acc(ix, 'SCALAR', 5125, 'I', 34963)
    o.j['meshes'] = [dict(name='part', primitives=[dict(attributes=attrs, indices=tri([4, 2, 3])), dict(attributes=attrs, indices=tri([9, 11, 10]))]),
                     dict(name='other', primitives=[dict(attributes=attrs, indices=tri([7, 5, 6]))])]
    if extras:
        o.j['meshes'][0]['extras'] = extras
    o.j['nodes'] = [dict(mesh=0), dict(mesh=1)]
    o.j['scenes'][0]['nodes'] = [0, 1]
    o.save(path)
    return pos, col


def _corners(j, b, p):
    idx = glb_merge.accessor_values(j, b, p['indices'])[0]
    out = []
    for i in idx:
        c = {}
        for k, a in p['attributes'].items():
            vals, w, _ = glb_merge.accessor_values(j, b, a)
            c[k] = vals[i * w:(i + 1) * w]
        out.append(c)
    return out


def test_each_mesh_keeps_only_the_vertices_it_draws_and_draws_the_same_triangles():
    with tempfile.TemporaryDirectory() as d:
        src, dst = os.path.join(d, 'thing.glb'), os.path.join(d, 'fills.glb')
        pos, col = _source(src)
        glb_merge.merge([(src, [(1.0, 0.0, 2.0), (5.0, 0.0, 2.0)])], dst)
        sj, sb = glb_merge.read(src)
        j, b = glb_merge.read(dst)
        # The same triangles, corner by corner, every attribute.
        for sm, m in zip(sj['meshes'], j['meshes']):
            for sp, p in zip(sm['primitives'], m['primitives']):
                assert _corners(j, b, p) == _corners(sj, sb, sp)
        # Mesh 0's two primitives share its kept list: vertices 2, 3, 4, 9, 10, 11 in their order; mesh 1 keeps 5, 6, 7.
        a0 = j['meshes'][0]['primitives'][0]['attributes']
        assert j['meshes'][0]['primitives'][1]['attributes'] == a0
        p0 = glb_merge.accessor_values(j, b, a0['POSITION'])[0]
        assert [p0[i:i + 3] for i in range(0, len(p0), 3)] == [pos[v] for v in (2, 3, 4, 9, 10, 11)]
        assert glb_merge.accessor_values(j, b, j['meshes'][0]['primitives'][0]['indices'])[0] == (2, 0, 1)
        assert glb_merge.accessor_values(j, b, j['meshes'][0]['primitives'][1]['indices'])[0] == (3, 5, 4)
        a1 = j['meshes'][1]['primitives'][0]['attributes']
        c1 = glb_merge.accessor_values(j, b, a1['COLOR_0'])[0]
        assert [c1[i:i + 4] for i in range(0, len(c1), 4)] == [col[v] for v in (5, 6, 7)]
        assert glb_merge.accessor_values(j, b, j['meshes'][1]['primitives'][0]['indices'])[0] == (2, 0, 1)
        # Every accessor's count is what it holds, and a position's bounds are those of the kept vertices.
        assert [j['accessors'][a]['count'] for a in a0.values()] == [6, 6, 6]
        pa = j['accessors'][a0['POSITION']]
        assert pa['min'] == [2.0, 0.0, -11.0] and pa['max'] == [11.0, 2.0, -2.0]
        assert [j['accessors'][a]['count'] for a in a1.values()] == [3, 3, 3]
        pb = j['accessors'][a1['POSITION']]
        assert pb['min'] == [5.0, 0.0, -7.0] and pb['max'] == [7.0, 2.0, -5.0]
        # Both places stand, with the meshes written once.
        assert len(j['meshes']) == 2 and [n.get('translation') for n in j['nodes'] if n.get('name') == 'fill'] == [[1.0, 0.0, 2.0], [5.0, 0.0, 2.0]]


def test_an_accessor_it_cannot_read_whole_is_refused_by_name():
    """An interleaved accessor, a matrix, and one that runs past its buffer view stop the merge with a named error."""
    import pytest
    with tempfile.TemporaryDirectory() as d:
        src = os.path.join(d, 'thing.glb')
        _source(src)
        j, b = glb_merge.read(src)
        pos = j['meshes'][0]['primitives'][0]['attributes']['POSITION']
        view = j['accessors'][pos]['bufferView']
        bad = json.loads(json.dumps(j))
        bad['bufferViews'][view]['byteStride'] = 16
        with pytest.raises(ValueError, match='interleaved'):
            glb_merge.accessor_values(bad, b, pos)
        bad = json.loads(json.dumps(j))
        bad['accessors'][pos]['type'] = 'MAT3'
        with pytest.raises(ValueError, match='not read here'):
            glb_merge.accessor_values(bad, b, pos)
        bad = json.loads(json.dumps(j))
        bad['accessors'][pos]['count'] = 13
        with pytest.raises(ValueError, match='runs past the end'):
            glb_merge.accessor_values(bad, b, pos)


def test_a_meshs_crown_owners_are_kept_in_the_numbers_of_the_vertices_it_keeps():
    """gf2glb's `lg_crowns` ([[first vertex, count, trunk vertex]]) name vertices of the whole list; the merged mesh keeps vertices 2, 3, 4, 9, 10, 11
    as 0..5, so the runs are renumbered (a crown vertex nothing draws is dropped, `lg_mesh` stays) and float_census / standing_glb read the owners."""
    import pytest
    with tempfile.TemporaryDirectory() as d:
        src, dst = os.path.join(d, 'thing.glb'), os.path.join(d, 'fills.glb')
        _source(src, dict(lg_mesh=7, lg_crowns=[[3, 2, 2], [6, 1, 2], [10, 2, 9]]))
        glb_merge.merge([(src, [(1.0, 0.0, 2.0)])], dst)
        j, _ = glb_merge.read(dst)
        assert j['meshes'][0]['extras'] == dict(lg_mesh=7, lg_crowns=[[1, 2, 0], [4, 2, 3]])
        assert 'extras' not in j['meshes'][1]
        _source(src, dict(lg_crowns=[[3, 1, 6]]))
        with pytest.raises(ValueError, match='trunk vertex 6, which no triangle uses'):
            glb_merge.merge([(src, [(1.0, 0.0, 2.0)])], dst)


def test_a_points_scale_is_one_number_or_one_per_axis():
    with tempfile.TemporaryDirectory() as d:
        src, dst = os.path.join(d, 'thing.glb'), os.path.join(d, 'fills.glb')
        _source(src)
        glb_merge.merge([(src, [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0, 2.0), (2.0, 0.0, 0.0, (1.05, 1.0, 1.0)), (3.0, 0.0, 0.0, (1.0, 1.0, 1.0))])], dst)
        j, _ = glb_merge.read(dst)
        fills = [n for n in j['nodes'] if n.get('name') == 'fill']
        assert [n.get('scale') for n in fills] == [None, [2.0, 2.0, 2.0], [1.05, 1.0, 1.0], None]


def test_merge_names_the_node_each_point_stands_in():
    with tempfile.TemporaryDirectory() as d:
        a, b, dst = os.path.join(d, 'a.glb'), os.path.join(d, 'b.glb'), os.path.join(d, 'out.glb')
        _source(a)
        _source(b)
        nodes = glb_merge.merge([(a, [(1.0, 0.0, 2.0), (5.0, 0.0, 2.0)]), (b, [(9.0, 1.0, 3.0)])], dst)
        j, _ = glb_merge.read(dst)
        assert [len(n) for n in nodes] == [2, 1]
        assert [[j['nodes'][n]['translation'] for n in ns] for ns in nodes] == [[[1.0, 0.0, 2.0], [5.0, 0.0, 2.0]], [[9.0, 1.0, 3.0]]]
        assert all(j['nodes'][n]['name'] == 'fill' for ns in nodes for n in ns)
        assert j['scenes'][0]['nodes'] == [n for ns in nodes for n in ns], 'the scene lists them in the order they are named'


def test_a_part_cut_down_to_no_triangle_is_left_out_of_the_merged_file():
    """12-21: Route 17's fills held a part a cut had taken every triangle of: the merge read the least of no numbers and the map was not made."""
    tmp = tempfile.mkdtemp()
    whole, cut, bare = (os.path.join(tmp, n + '.glb') for n in ('whole', 'cut', 'bare'))
    _source(whole)
    j, b = glb_merge.read(whole)

    def emptied(path, prims):
        jj = json.loads(json.dumps(j))
        for mi, pi in prims:
            p = jj['meshes'][mi]['primitives'][pi]
            jj['accessors'].append(dict(jj['accessors'][p['indices']], count=0))
            p['indices'] = len(jj['accessors']) - 1
        o = glb_merge.Out()
        o.j.update(jj)
        o.bin = bytearray(b)
        o.save(path)
    emptied(cut, [(0, 1), (1, 0)])      # one of mesh 0's two parts, and all mesh 1 has
    emptied(bare, [(0, 0), (0, 1), (1, 0)])
    out = os.path.join(tmp, 'out.glb')
    at = glb_merge.merge([(cut, [(0, 0, 0)]), (bare, [(5, 0, 0)])], out)
    jj, _ = glb_merge.read(out)
    assert [len(m['primitives']) for m in jj['meshes']] == [1], 'only the part that still draws'
    assert [n['mesh'] for n in jj['nodes'] if 'mesh' in n] == [0]
    assert all(n.get('children') != [] for n in jj['nodes']), 'a node with no child has no empty list'
    assert [jj['nodes'][k]['translation'][0] for (k,) in at] == [0, 5], 'each point still has its node'


def test_sources_that_wear_one_material_share_one_entry():
    """BUG-20df8f14: Viridian Forest's fills held 2682 material entries, 13 different: the game makes one material per entry, so
    nothing was drawn together. Equal materials are written once; one that differs keeps its own."""
    with tempfile.TemporaryDirectory() as d:
        paths = [os.path.join(d, n + '.glb') for n in 'abc']
        for path, rough in zip(paths, (1.0, 1.0, 0.5)):
            _source(path)
            j, b = glb_merge.read(path)
            o = glb_merge.Out()
            o.j.update(j)
            o.bin = bytearray(b)
            o.j['materials'] = [dict(name='shadow', pbrMetallicRoughness=dict(roughnessFactor=rough))]
            for mesh in o.j['meshes']:
                for p in mesh['primitives']:
                    p['material'] = 0
            o.save(path)
        dst = os.path.join(d, 'out.glb')
        glb_merge.merge([(p, [(float(i), 0.0, 0.0)]) for i, p in enumerate(paths)], dst)
        j, _ = glb_merge.read(dst)
        used = [p['material'] for m in j['meshes'] for p in m['primitives']]
        assert len(j['materials']) == 2 and sorted(m['pbrMetallicRoughness']['roughnessFactor'] for m in j['materials']) == [0.5, 1.0]
        assert [j['materials'][i]['pbrMetallicRoughness']['roughnessFactor'] for i in used] == [1.0] * 6 + [0.5] * 3


def test_flat_tree_shadows_are_one_mesh_a_square_and_stand_where_they_stood():
    """BUG-20df8f14: Viridian Forest drew 3337 flat tree-shadow planes one by one. Those of one material in one square of the map
    are one mesh; the same triangles stand at the same places; anything else in the file is as it was."""
    def corners(path, name):
        j, b = glb_merge.read(path)
        out = []

        def walk(i, m):
            nd = j['nodes'][i]
            m = world_fit.mat_mul(m, world_fit.node_matrix(nd))
            for p in (j['meshes'][nd['mesh']]['primitives'] if 'mesh' in nd else []):
                if j['materials'][p['material']]['name'].startswith(name):
                    for c in _corners(j, b, p):
                        out.append(tuple(round(v, 4) for v in standing_glb.world(m, c['POSITION'])) + tuple(c['COLOR_0']))
            for c in nd.get('children', []):
                walk(c, m)
        for r in j['scenes'][0]['nodes']:
            walk(r, world_fit.node_matrix({}))
        return sorted(out), j
    with tempfile.TemporaryDirectory() as d:
        src, dst = os.path.join(d, 'tree.glb'), os.path.join(d, 'fills.glb')
        _source(src)
        j, b = glb_merge.read(src)
        o = glb_merge.Out()
        o.j.update(j)
        o.bin = bytearray(b)
        o.j['materials'] = [dict(name='shadowtable01|t'), dict(name='tree01|leaf')]
        o.j['meshes'][0]['primitives'][0]['material'] = 0
        o.j['meshes'][0]['primitives'][1]['material'] = 1
        o.j['meshes'][1]['primitives'][0]['material'] = 0
        o.save(src)
        glb_merge.merge([(src, [(0.0, 0.0, 0.0), (3.0, 0.0, 0.0), (96.0, 0.0, 0.0, 2.0)])], dst)
        shadows, leaves = corners(dst, 'shadowtable')[0], corners(dst, 'tree01')[0]
        glb_merge.join_flat(dst)
        got, j = corners(dst, 'shadowtable')
        assert got == shadows and corners(dst, 'tree01')[0] == leaves
        drawn = [p for nd in j['nodes'] if 'mesh' in nd for p in j['meshes'][nd['mesh']]['primitives']]
        assert sum(j['materials'][p['material']]['name'].startswith('shadowtable') for p in drawn) == 2, 'one a square: near and far'
        assert all(m['primitives'] for m in j['meshes'])
