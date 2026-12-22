"""BUG-37debd39: decal_ground.conform lays a shadow decal on the drawn ground, 2 cm over it, vertex by vertex; nothing else in the file moves."""
import json, os, struct, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import decal_ground, world_fit

MAT = {'decal': 'shadow01_01_2|shadow01_01', 'table': 'shadowtable01_t|firehydrant01', 'tile': 'tile01_01_area07|tile01_01_area07'}


def make(path, meshes, nodes):
    """meshes: [(material key, [(x, y, z)])] one triangle fan each; nodes: [(mesh index, translation)]."""
    binary, views, accs, prims = bytearray(), [], [], []
    for key, pos in meshes:
        raw = b''.join(struct.pack('<3f', *p) for p in pos)
        views.append(dict(buffer=0, byteOffset=len(binary), byteLength=len(raw))); binary += raw
        accs.append(dict(bufferView=len(views) - 1, componentType=5126, count=len(pos), type='VEC3',
                         min=[min(p[c] for p in pos) for c in range(3)], max=[max(p[c] for p in pos) for c in range(3)]))
        idx = []
        for k in range(1, len(pos) - 1): idx += [0, k, k + 1]
        raw = struct.pack('<%dI' % len(idx), *idx)
        views.append(dict(buffer=0, byteOffset=len(binary), byteLength=len(raw))); binary += raw
        accs.append(dict(bufferView=len(views) - 1, componentType=5125, count=len(idx), type='SCALAR'))
        prims.append(dict(attributes=dict(POSITION=len(accs) - 2), indices=len(accs) - 1, material=len(prims)))
    js = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=list(range(len(nodes))))],
              nodes=[dict(name='n%d' % i, mesh=m, translation=t) for i, (m, t) in enumerate(nodes)],
              meshes=[dict(primitives=[p]) for p in prims], materials=[dict(name=MAT[k]) for k, _ in meshes],
              accessors=accs, bufferViews=views, buffers=[dict(byteLength=len(binary))])
    j = json.dumps(js, separators=(',', ':')).encode(); j += b' ' * (-len(j) % 4)
    b = bytes(binary) + b'\0' * (-len(binary) % 4)
    with open(path, 'wb') as f:
        f.write(struct.pack('<III', 0x46546C67, 2, 28 + len(j) + len(b)) + struct.pack('<II', len(j), 0x4E4F534A) + j + struct.pack('<II', len(b), 0x004E4942) + b)


SLOPE = lambda x, z: 3.0 + 0.1 * x    # a ground that rises to the east


def test_a_decal_on_a_slope_is_laid_on_it_two_centimetres_over_vertex_by_vertex():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'f.glb')
        make(p, [('decal', [(0, 2.9, 0), (4, 2.9, 0), (4, 2.9, 3), (0, 2.9, 3)])], [(0, [10, 0, 5])])
        assert decal_ground.conform(p, SLOPE) == 4
        got = sorted({round(v[1], 3) for _, m, vs in world_fit.glb_triangles(p, materials=True) for v in vs})
        assert got == [round(SLOPE(10, 0) + 0.02, 3), round(SLOPE(14, 0) + 0.02, 3)], got


def test_other_materials_and_a_cave_floors_shadowtable_do_not_move():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'f.glb')
        flat = [(0, 2.9, 0), (4, 2.9, 0), (4, 2.9, 3)]
        make(p, [('table', flat), ('tile', flat), ('decal', flat)], [(0, [0, 0, 0]), (1, [0, 0, 0]), (2, [0, 0, 0])])
        assert decal_ground.conform(p, SLOPE) == 3
        by = {}
        for _, m, vs in world_fit.glb_triangles(p, materials=True):
            by[m] = by.get(m, set()) | {round(v[1], 3) for v in vs}
        assert by[MAT['table'].split('|')[0]] == {2.9} and by[MAT['tile'].split('|')[0]] == {2.9}, by
        assert by[MAT['decal'].split('|')[0]] == {round(SLOPE(0, 0) + 0.02, 3), round(SLOPE(4, 0) + 0.02, 3)}, by


def test_a_decal_mesh_placed_twice_is_laid_on_each_places_own_ground():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'f.glb')
        make(p, [('decal', [(0, 2.9, 0), (2, 2.9, 0), (2, 2.9, 2)])], [(0, [0, 0, 0]), (0, [20, 0, 0])])
        assert decal_ground.conform(p, SLOPE) == 6
        ys = sorted({round(v[1], 3) for _, m, vs in world_fit.glb_triangles(p, materials=True) for v in vs})
        assert ys == sorted({round(SLOPE(x, 0) + 0.02, 3) for x in (0, 2, 20, 22)}), ys


def test_the_field_importer_lays_the_decals_of_the_fills_it_merged():
    here = os.path.dirname(os.path.abspath(__file__))
    src = open(os.path.join(here, 'import_letsgo_field.py'), encoding='utf-8').read()
    i = src.index('glb_merge.merge(sources + cliff_bridges + fence_sources, fills_path)')
    assert 'decal_ground.conform(fills_path, fill_ground)' in src[i:i + 400], 'the fills file is written without its shadow decals laid on the ground'
