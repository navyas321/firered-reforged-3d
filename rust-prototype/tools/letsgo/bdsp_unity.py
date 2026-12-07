"""The layer that fills bdsp_reader's structures from Brilliant Diamond's Unity bundles (0.18.0, design 0.18.0-bd-importer-start.md).

The only file of the Brilliant Diamond reader that imports UnityPy (1.24.2, MIT, pinned with its hash in the importer's
requirements) and Pillow; both are imported inside the functions, so the pure modules and their tests never need them.
Ported from the feasibility test's converter (the planning session's bdsp2glb.py, which converted five kinds), which
ran on the owner's files; THIS file has never run in the repository: every line of it is on the design's real-file
check list (section 4). It reads only what 0.18.0 promises: the skeleton, every renderer's mesh and skin, each
material's colour picture, and the nine clips. Eyes, shading pictures, fire, forms, shiny and female looks are 0.20.0.
"""
import io
import os
import zlib

import bdsp_clips as bc
import bdsp_reader as br

POKEMON_DIR = ('Data', 'StreamingAssets', 'AssetAssistant', 'Pokemon Database', 'pokemons')
MASTERDATAS = ('Data', 'StreamingAssets', 'AssetAssistant', 'Dpr', 'masterdatas')


def _unitypy():
    try:
        import UnityPy
        from UnityPy.helpers.MeshHelper import MeshHandler
    except ImportError as e:
        raise SystemExit('Brilliant Diamond import needs UnityPy 1.24.2 (pip install UnityPy==1.24.2): %s' % e)
    return UnityPy, MeshHandler


def cab_of(path):
    p = path.replace('\\', '/').split('/')
    c = [x for x in p if x.lower().startswith('cab-')]
    return c[-1].lower() if c else p[-1].lower()


class Bundles:
    """Several bundles loaded together, so a prefab's references into its dependencies resolve."""

    def __init__(self, files):
        UnityPy, _ = _unitypy()
        self.env = UnityPy.load(*files)
        self.idx = {(cab_of(o.assets_file.name), o.path_id): o for o in self.env.objects}
        self._tt = {}

    def ref(self, owner, p):
        fid, pid = p['m_FileID'], p['m_PathID']
        if not pid:
            return None
        cab = cab_of(owner.assets_file.name) if fid == 0 else cab_of(owner.assets_file.externals[fid - 1].path)
        return self.idx.get((cab, pid))

    def typetree(self, o):
        k = (cab_of(o.assets_file.name), o.path_id)
        if k not in self._tt:
            self._tt[k] = o.read_typetree()
        return self._tt[k]

    def of_type(self, name):
        return [o for o in self.env.objects if o.type.name == name]


def pokemons_dir(romfs):
    return os.path.join(romfs, *POKEMON_DIR)


def read_catalog(romfs):
    """PokemonInfo.Catalog of Dpr/masterdatas: the game's own table of kind, form, sex, shiny and bundle name (1,959 rows)."""
    UnityPy, _ = _unitypy()
    env = UnityPy.load(os.path.join(romfs, *MASTERDATAS))
    for o in env.objects:
        if o.type.name == 'MonoBehaviour':
            tt = o.read_typetree()
            if tt.get('m_Name') == 'PokemonInfo':
                return tt['Catalog']
    raise SystemExit('Dpr/masterdatas has no PokemonInfo table: not a Brilliant Diamond RomFS, or an update this reader was not made for')


def read_table(romfs, name):
    """The rows of one of Dpr/masterdatas' tables by the MonoBehaviour's name (MotionTimingData...): the first list in its typetree, as dicts.
    Raises SystemExit naming the table's own fields when it holds no list, so a real run says what to look at (BD-19)."""
    UnityPy, _ = _unitypy()
    env = UnityPy.load(os.path.join(romfs, *MASTERDATAS))
    for o in env.objects:
        if o.type.name == 'MonoBehaviour':
            tt = o.read_typetree()
            if tt.get('m_Name') == name:
                lists = [v for v in tt.values() if isinstance(v, list) and v and isinstance(v[0], dict)]
                if not lists:
                    raise SystemExit('%s holds no list of rows (fields: %s)' % (name, ', '.join(sorted(tt))))
                return lists[0]
    raise SystemExit('Dpr/masterdatas has no %s table' % name)


def transforms(B, prefab_cab):
    """{path id: dict(name, parent, t, q, s, children)} of the Transforms of one prefab, in Unity's own values."""
    trs = {}
    for o in B.of_type('Transform'):
        if cab_of(o.assets_file.name) != prefab_cab:
            continue
        t = B.typetree(o)
        go = B.ref(o, t['m_GameObject'])
        trs[o.path_id] = dict(name=B.typetree(go)['m_Name'], parent=t['m_Father']['m_PathID'] or None,
                              t=tuple(t['m_LocalPosition'][k] for k in 'xyz'), q=tuple(t['m_LocalRotation'][k] for k in 'xyzw'),
                              s=tuple(t['m_LocalScale'][k] for k in 'xyz'), children=[c['m_PathID'] for c in t['m_Children']])
    return trs


def _png(img):
    b = io.BytesIO()
    img.save(b, 'PNG', compress_level=6)
    return b.getvalue()


def _tex_env(mat_tt, slot):
    for k, v in mat_tt['m_SavedProperties']['m_TexEnvs']:
        if k == slot:
            return v
    return None


def _material(B, owner, ref, cache, report, renderer):
    """A glTF material from a Unity material: its _Col0Tex colour picture as it is (BD-8). A material that binds no _Col0Tex, or
    binds the flame or smoke masks, is not read in 0.18.0 and returns None (it is listed in the report)."""
    from PIL import Image  # noqa: F401  (a texture's .image is a PIL image)
    mo = B.ref(owner, ref)
    if mo is None:
        return None
    mt = B.typetree(mo)
    col = _tex_env(mt, '_Col0Tex')
    masks = [s for s in ('_Blend0Tex', '_Blend1Tex', '_LerpTex', '_Mask0Tex', '_Mask1Tex') if (_tex_env(mt, s) or {}).get('m_Texture', {}).get('m_PathID')]
    name = mt['m_Name'].split('-', 1)[-1]
    if masks or not col or not col['m_Texture']['m_PathID']:
        report.append(dict(renderer=renderer, material=name, written='left out (flame, smoke, depth or no colour picture)'))
        return None
    key = (cab_of(mo.assets_file.name), mo.path_id)
    if key in cache:
        return cache[key]
    to = B.ref(mo, col['m_Texture'])
    tex = to.read()
    img = tex.image.convert('RGBA')
    ts = tex.m_TextureSettings
    wrap = (br.UNITY_WRAP_TO_GL.get(ts.m_WrapU, br.GL_REPEAT), br.UNITY_WRAP_TO_GL.get(ts.m_WrapV, br.GL_REPEAT))
    lo = img.getchannel('A').getextrema()[0]
    # BD-9 (a first rule, replaced by the clearness rule in 0.20.0): a picture with a clear texel is cut out at 0.5, else solid.
    alpha = 'MASK' if lo < 250 else 'OPAQUE'
    scale = (col['m_Scale']['x'], col['m_Scale']['y'])
    offset = (col['m_Offset']['x'], col['m_Offset']['y'])
    flo = {k: v for k, v in mt['m_SavedProperties']['m_Floats']}
    out = dict(name=name, png=_png(img), wrap=wrap, double=flo.get('_CullMode', 2.0) == 0.0 or alpha == 'MASK', alpha=alpha,
               uv_scale=scale, uv_offset=offset)
    report.append(dict(renderer=renderer, material=name, picture=tex.m_Name, size=list(img.size), wrap=list((ts.m_WrapU, ts.m_WrapV)),
                       uv_scale=list(scale), uv_offset=list(offset), written=alpha))
    cache[key] = out
    return out


def read_kind(romfs, row):
    """Reads one kind (a catalog row) into (skeleton, meshes, materials, clips, report). See bdsp_reader.write_model."""
    _, MeshHandler = _unitypy()
    names = br.bundle_names(row['AssetBundleName'])
    base = pokemons_dir(romfs)
    paths = {k: os.path.join(base, *v.split('/')) for k, v in names.items()}
    if not os.path.exists(paths['battle']):
        raise ValueError('%s: the battle prefab bundle is not in the RomFS' % row['AssetBundleName'])
    files = [paths[k] for k in ('battle', 'common_shape', 'common_colour', 'battle_clips', 'field_clips') if os.path.exists(paths[k])]
    B = Bundles(files)
    battle_cab = [cab_of(o.assets_file.name) for o in B.of_type('Animator')][0]
    trs = transforms(B, battle_cab)
    # The clips first: Origin's scale in them is the rest scale (BD-5).
    codes = {}
    for o in B.of_type('AnimationClip'):
        clip = bc.Clip(B.typetree(o))
        codes[bc.clip_code(clip.name)] = clip
    chosen, missing = bc.pick_roles(codes)
    origin_hash = bc.crc_path(br.SKELETON_ROOT)
    clip_scale = None
    if 'Idle' in chosen:
        clip_scale = chosen['Idle'][1].sample(chosen['Idle'][1].start).get(origin_hash, {}).get('scale')
    sk = br.Skeleton(trs, clip_scale)
    report = dict(kind=row['MonsNo'], bundle=row['AssetBundleName'], missing_roles=missing, materials=[], skipped_renderers=[])
    cache, materials, mat_index = {}, [], {}
    meshes = []
    for ro in [o for o in B.of_type('SkinnedMeshRenderer') if cab_of(o.assets_file.name) == battle_cab]:
        r = B.typetree(ro)
        rname = B.typetree(B.ref(ro, r['m_GameObject']))['m_Name']
        mo = B.ref(ro, r['m_Mesh'])
        mesh = mo.read()
        mtt = B.typetree(mo)
        h = MeshHandler(mesh)
        h.process()
        bones = [b['m_PathID'] for b in r['m_Bones']]
        if any(b not in sk.node_of for b in bones):
            report['skipped_renderers'].append('%s: a bone outside the Origin tree' % rname)
            continue
        n = h.m_VertexCount
        pos = [br.convert_vertex(v) for v in h.m_Vertices]
        nrm = [br.convert_vertex(br.unit(v)) for v in (h.m_Normals or [(0.0, 1.0, 0.0)] * n)]
        uv = [(u[0], 1.0 - u[1]) for u in (h.m_UV0 or [(0.0, 0.0)] * n)]
        bw = h.m_BoneWeights or [(1.0, 0, 0, 0)] * n
        bi = h.m_BoneIndices or [(0, 0, 0, 0)] * n
        joints, weights = zip(*[br.normalise_weights(i, w) for i, w in zip(bi, bw)]) if n else ((), ())
        ib = [[[bp['e%d%d' % (i, j)] for j in range(4)] for i in range(4)] for bp in mtt['m_BindPose']]
        step = 2 if h.m_Use16BitIndices else 4
        prims = []
        for si, sm in enumerate(mesh.m_SubMeshes):
            first = sm.firstByte // step
            idx = [h.m_IndexBuffer[first + k] + sm.baseVertex for k in range(sm.indexCount)]
            tris = br.convert_triangles([(idx[k], idx[k + 1], idx[k + 2]) for k in range(0, len(idx) - 2, 3)])
            refs = r['m_Materials']
            m = _material(B, ro, refs[min(si, len(refs) - 1)], cache, report['materials'], rname)
            if m is None:
                continue
            if id(m) not in mat_index:
                mat_index[id(m)] = len(materials)
                materials.append(m)
            sx, sy = m['uv_scale']
            ox, oy = m['uv_offset']
            # BD-8: the colour picture's own tiling and offset, in Unity's V-up space, then glTF's top-down V
            own = None if (sx, sy, ox, oy) == (1.0, 1.0, 0.0, 0.0) else [(u * sx + ox, 1.0 - (1.0 - v) * sy - oy) for u, v in uv]
            prims.append((tris, mat_index[id(m)], own))
        if not prims:
            continue
        meshes.append(dict(name=rname, pos=pos, nrm=nrm, uv=uv, joints=list(joints), weights=list(weights),
                           skin_nodes=[sk.node_of[b] for b in bones], ibm=ib, prims=prims, hidden=False))
    return sk, meshes, materials, chosen, report
