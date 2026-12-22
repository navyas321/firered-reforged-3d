"""Proposal 3 of the Brilliant Diamond review: a kind's meshes and clips are read once for all its looks; only the pictures and materials are read
again for a shiny. On made-up bundles (no game file): the files, the manifest and the report are those of today's path, byte for byte, for a kind with
a shiny and a form look, and a counter of reads sees the saving. A look that differs in its clips, its transforms or its meshes is read whole.
Run: python -m pytest tools/letsgo/test_bdsp_read_once.py"""
import inspect
import json
import os
import sys
import types

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_clips as bc
import bdsp_import as bi
import bdsp_reader as br
import bdsp_unity as bu
import test_bdsp_reader as tr
import test_bdsp_stages as ts

NO_BALLS = types.SimpleNamespace(BALLS=[], write_balls=lambda romfs, models: ([], {}, {}))
READS = dict(meshes=0, clips=0, tracks=0)


def read_whole(r):
    """What the reader does for one look today: the meshes, the skeleton and the clips are all made again."""
    READS['meshes'] += 1
    READS['clips'] += 1
    sk = br.Skeleton(tr.prefab(), clip_origin_scale=(1.0, 1.0, 1.0))
    ibm = [[1, 0, 0, -0.5], [0, 1, 0, -1.0], [0, 0, 1, 0], [0, 0, 0, 1]]
    mesh = dict(name='Body', pos=[br.convert_vertex(v) for v in ((0, 0, 0), (1, 0, 0), (0, 1, 0))], nrm=[br.convert_vertex((0, 0, 1))] * 3,
                uv=[(0, 1), (1, 1), (0, 0)], joints=[(0, 0, 0, 0)] * 3, weights=[(1.0, 0, 0, 0)] * 3, skin_nodes=[2], ibm=[ibm],
                prims=[(br.convert_triangles([(0, 1, 2)]), 0)], hidden=False)
    clip = bc.Clip(tr.walk_clip())
    chosen = {role: ('ba20_buturi01' if role == 'Attack' else 'fi20_walk01', clip) for role in ('Idle', 'Walk', 'Run', 'Attack', 'Hurt')}
    return sk, mesh, chosen


def picture(r):
    png = tr.tiny_png(r['MonsNo'] % 100 + 100 * (1 + r['FormNo']) if r['Rare'] else r['MonsNo'] % 100)
    return tr.material('Body', png, (br.GL_MIRROR, br.GL_REPEAT))


def report_of():
    return dict(missing_roles=['Faint'], materials=[dict(renderer='Body', material='Body', written='OPAQUE')], undrawn_submeshes=[])


def read_kind(romfs, r):
    """Today's reader: every look read whole."""
    sk, mesh, chosen = read_whole(r)
    return sk, [mesh], [picture(r)], chosen, report_of()


def read_kind_once(romfs, r, shared=None):
    """The same reader that takes the variant's shared dict, as bdsp_unity.read_kind does: the second look finds the first's skeleton, mesh and clips."""
    if shared is not None and 'whole' in shared and shared['key'] == r['FormNo']:
        sk, mesh, chosen = shared['whole']
    else:
        sk, mesh, chosen = read_whole(r)
        if shared is not None:
            shared.update(whole=(sk, mesh, chosen), key=r['FormNo'])
    return sk, [mesh], [picture(r)], chosen, report_of()


def read_motion_timing(romfs):
    return [ts.timing(k, 0, f, Buturi01=7 + k % 5) for k in (152, 153) for f in (0, 1)]


def catalog():
    rows = []
    for k in (152, 153):
        for form in (0, 1):
            for rare in (0, 1):
                rows.append(dict(ts.row(k, form, 0, rare), BattleScale=1.0, WalkSpeed=1.0, RunSpeed=2.0))
    return rows


def run(out, reader, monkeypatch):
    monkeypatch.setenv('FR3D_IMPORT_WORKERS', '1')
    for k in READS:
        READS[k] = 0
    real = bc.gltf_tracks

    def counted(*a, **kw):
        READS['tracks'] += 1
        return real(*a, **kw)
    monkeypatch.setattr(bc, 'gltf_tracks', counted)
    (out / 'models').mkdir(parents=True)
    (out / 'models' / 'slice-models.json').write_text(json.dumps([dict(key='pikachu', file='models/pikachu/pikachu.glb')]))
    stand_in = types.SimpleNamespace(read_kind=reader, read_motion_timing=read_motion_timing)
    code = bi.finish('romfs', str(out), [152, 153], catalog(), stand_in, NO_BALLS)
    report = json.loads((out / 'bdsp-report.json').read_text())
    report.pop('seconds')
    files = {os.path.relpath(os.path.join(d, f), out): open(os.path.join(d, f), 'rb').read() for d, _, fs in os.walk(out) for f in fs if f != 'bdsp-report.json'}
    return code, report, files, dict(READS)


def test_a_shiny_and_a_form_look_come_from_one_read_of_the_meshes_and_clips_and_the_files_are_todays(tmp_path, monkeypatch):
    assert 'shared' in inspect.signature(bu.read_kind).parameters, 'the real reader takes the variant\'s shared dict'
    today = run(tmp_path / 'today', read_kind, monkeypatch)
    once = run(tmp_path / 'once', read_kind_once, monkeypatch)
    assert today[0] == once[0] == 0
    assert today[3]['meshes'] == today[3]['clips'] == 4, 'today: 2 variants x 2 looks (normal, shiny), each read whole'
    assert once[3]['meshes'] == once[3]['clips'] == 2, 'one read of the meshes and clips for each variant: %s' % once[3]
    assert once[3]['tracks'] < today[3]['tracks'], 'the shiny\'s clips are sampled on the same skeleton once: %s %s' % (once[3], today[3])
    assert once[1] == today[1], 'the report'
    assert sorted(once[2]) == sorted(today[2]) and any('_shiny' in k for k in today[2])
    assert [k for k in once[2] if once[2][k] != today[2][k]] == [], 'every file, the manifest included, equal byte for byte'


# ---- bdsp_unity.read_kind and read_meshes on made-up bundles ----

class Obj:
    def __init__(self, cab, pid, kind, name=''):
        self.assets_file = types.SimpleNamespace(name='x/' + cab, externals=[])
        self.path_id = pid
        self.type = types.SimpleNamespace(name=kind)
        self.name = name


class FakeBundles:
    loaded = []      # every file a Bundles was made of, in order: a counter of the files read

    def __init__(self, files):
        FakeBundles.loaded += list(files)
        self.files = list(files)
        self.idx = {('cab-battle', 1): None}

    def named_cabs(self):
        return set()

    def of_type(self, name):
        if name == 'Animator':
            return [Obj('cab-battle', 1, 'Animator')]
        if name == 'AnimationClip':
            return [Obj('cab-clips', 7, 'AnimationClip', 'fi20_walk01')]
        return []

    def typetree(self, o):
        # `m_Name` is what read_kind takes the clips' names from before it decodes any (only the picked ones are decoded).
        return dict(name=o.name, m_Name=o.name)

    def missing_cabs(self):
        return set()


def stand(monkeypatch, tmp_path, trs):
    base = tmp_path / 'Pokemon Database' / 'pokemons'
    FakeBundles.loaded = []
    for k in ('battle/pm0152_00_00', 'battle/pm0152_00_01', 'field/pm0152_00_00', 'field/pm0152_00_01'):
        p = base.joinpath(*k.split('/'))
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(b'x')
    n = dict(clips=0, skeletons=0, meshes=0)
    clip = types.SimpleNamespace(name='fi20_walk01', sample=lambda t: {}, start=0.0)

    def make_clip(tt):
        n['clips'] += 1
        return types.SimpleNamespace(name=tt['name'], sample=lambda t: {}, start=0.0)

    def skeleton(t, scale):
        n['skeletons'] += 1
        return types.SimpleNamespace(node_of={})

    def meshes(B, cab, sk, ctx, report, geometry=None):
        n['meshes'] += 1
        return [dict(name='Body')], []
    monkeypatch.setattr(bu, 'pokemons_dir', lambda romfs: str(base))
    monkeypatch.setattr(bu, 'Bundles', FakeBundles)
    monkeypatch.setattr(bu, 'dependency_files', lambda *a, **k: [])
    monkeypatch.setattr(bu, 'declared_dependency_files', lambda *a, **k: [])
    monkeypatch.setattr(bu, 'bundle_cabs', lambda p: {'cab-battle'})
    monkeypatch.setattr(bu, 'transforms', lambda B, cab: trs())
    monkeypatch.setattr(bu, 'role_clips_elsewhere', lambda *a, **k: {})
    monkeypatch.setattr(bu, 'prefab_context', lambda *a, **k: {})
    monkeypatch.setattr(bu, 'read_meshes', meshes)
    monkeypatch.setattr(bc, 'Clip', make_clip)
    monkeypatch.setattr(bc, 'clip_code', lambda name: name)
    monkeypatch.setattr(bc, 'clip_owner', lambda name: 'pm0152_00_00')
    monkeypatch.setattr(bc, 'pick_roles', lambda codes: ({'Idle': ('fi20_walk01', list(codes.values())[0])}, ['Faint']))
    monkeypatch.setattr(br, 'Skeleton', skeleton)
    return n


def test_the_shiny_of_a_real_reader_takes_the_clips_and_skeleton_of_its_normal(tmp_path, monkeypatch):
    n = stand(monkeypatch, tmp_path, lambda: {1: dict(name='Origin')})
    shared = {}
    a = bu.read_kind('romfs', dict(MonsNo=152, AssetBundleName='pm0152_00_00'), shared=shared)
    b = bu.read_kind('romfs', dict(MonsNo=152, AssetBundleName='pm0152_00_01'), shared=shared)
    assert (n['clips'], n['skeletons']) == (1, 1), n
    assert a[0] is b[0] and a[3] is b[3], 'the same skeleton and the same chosen clips'
    assert n['meshes'] == 2, 'its meshes and materials are read again; the vertices are shared inside read_meshes'
    c = bu.read_kind('romfs', dict(MonsNo=152, AssetBundleName='pm0152_00_01'))     # no shared dict: today's path reads whole
    assert n['clips'] == 2 and c[0] is not a[0]


def test_only_the_clips_a_role_picks_are_decoded(tmp_path, monkeypatch):
    n = stand(monkeypatch, tmp_path, lambda: {1: dict(name='Origin')})
    monkeypatch.setattr(FakeBundles, 'of_type', lambda self, name: [Obj('cab-battle', 1, 'Animator')] if name == 'Animator' else [
        Obj('cab-clips', 7, 'AnimationClip', 'fi20_walk01'), Obj('cab-clips', 8, 'AnimationClip', 'ba99_other'), Obj('cab-clips', 9, 'AnimationClip', 'ba98_another')])
    a = bu.read_kind('romfs', dict(MonsNo=152, AssetBundleName='pm0152_00_00'))
    assert n['clips'] == 1, 'three clips are named, one is picked and decoded: %s' % n
    assert a[3]['Idle'][0] == 'fi20_walk01' and a[3]['Idle'][1].name == 'fi20_walk01'


def test_a_look_with_other_transforms_is_read_whole(tmp_path, monkeypatch):
    seq = iter([{1: dict(name='Origin')}, {1: dict(name='Other')}])
    n = stand(monkeypatch, tmp_path, lambda: next(seq))
    shared = {}
    a = bu.read_kind('romfs', dict(MonsNo=152, AssetBundleName='pm0152_00_00'), shared=shared)
    b = bu.read_kind('romfs', dict(MonsNo=152, AssetBundleName='pm0152_00_01'), shared=shared)
    assert (n['clips'], n['skeletons']) == (2, 2) and a[0] is not b[0], n


def test_the_vertices_of_a_mesh_are_turned_once_for_looks_that_share_the_skeleton(monkeypatch):
    calls = dict(process=0)

    class Handler:
        m_VertexCount = 1
        m_Normals = [(0, 0, 1)]
        m_UV0 = [(0, 0)]
        m_UV1 = None
        m_BoneIndices = [(0, 0, 0, 0)]
        m_BoneWeights = [(1.0, 0, 0, 0)]
        m_Vertices = [(0, 0, 0)]
        m_Use16BitIndices = True
        m_IndexBuffer = [0, 0, 0]

        def __init__(self, mesh):
            pass

        def process(self):
            calls['process'] += 1
    mesh = types.SimpleNamespace(m_SubMeshes=[types.SimpleNamespace(indexCount=3, firstByte=0, baseVertex=0)])
    monkeypatch.setattr(bu, '_unitypy', lambda: (None, Handler))
    monkeypatch.setattr(bu, '_material', lambda *a, **k: ({'name': 'm'}, None))
    monkeypatch.setattr(bu, 'submesh_draws', lambda rname, n, m: ([0], []))
    mo = Obj('cab-shape', 5, 'Mesh')
    mo.read = lambda: mesh
    ro = Obj('cab-battle', 2, 'SkinnedMeshRenderer')

    class B:
        def of_type(self, name):
            return [ro]

        def typetree(self, o):
            if o is mo:
                return dict(m_BindPose=[{'e%d%d' % (i, j): float(i == j) for i in range(4) for j in range(4)}])
            return dict(m_GameObject=1, m_Mesh=2, m_Bones=[{'m_PathID': 9}], m_Materials=[3], m_Name='Body')

        def ref(self, owner, p):
            return mo if p == 2 else types.SimpleNamespace()
    b = B()
    b.typetree_name = None
    orig = b.typetree
    b.typetree = lambda o: dict(m_Name='Body') if not isinstance(o, Obj) and False else orig(o)
    monkeypatch.setattr(B, 'ref', lambda self, owner, p: mo if p == 2 else Obj('cab-battle', 1, 'GameObject'))
    monkeypatch.setattr(B, 'typetree', lambda self, o: dict(m_BindPose=[{'e%d%d' % (i, j): float(i == j) for j in range(4) for i in range(4)}]) if o is mo
                        else (dict(m_Name='Body') if o.type.name == 'GameObject' else dict(m_GameObject=1, m_Mesh=2, m_Bones=[{'m_PathID': 9}], m_Materials=[3])))
    sk = types.SimpleNamespace(node_of={9: 4})
    ctx = dict(hidden=set())
    geometry = {}
    first = bu.read_meshes(b, 'cab-battle', sk, ctx, dict(materials=[], undrawn_submeshes=[]), geometry)
    second = bu.read_meshes(b, 'cab-battle', sk, ctx, dict(materials=[], undrawn_submeshes=[]), geometry)
    plain = bu.read_meshes(b, 'cab-battle', sk, ctx, dict(materials=[], undrawn_submeshes=[]))
    assert calls['process'] == 2, 'one read for the two looks that share, one for the look with no shared dict: %s' % calls
    assert first[0] == second[0] == plain[0]


def test_the_kinds_files_are_loaded_once_in_the_pass_that_looks_for_missing_bundles(tmp_path, monkeypatch):
    stand(monkeypatch, tmp_path, lambda: {1: dict(name='Origin')})
    bu.read_kind('romfs', dict(MonsNo=152, AssetBundleName='pm0152_00_00'))
    names = [os.path.basename(p) for p in FakeBundles.loaded]
    assert names == ['pm0152_00_00', 'pm0152_00_00'] and len(FakeBundles.loaded) == 2, \
        'the kind\'s files once and the field prefab once; today the files are read again together with the prefab: %s' % FakeBundles.loaded
    assert FakeBundles.loaded[0].replace('\\', '/').endswith('battle/pm0152_00_00') and FakeBundles.loaded[1].replace('\\', '/').endswith('field/pm0152_00_00')
