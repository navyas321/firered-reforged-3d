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
import bdsp_eyes as ey
import bdsp_shading as bs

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

    def unresolved_material_cabs(self):
        """The bundles that a renderer's material points into and that are not loaded."""
        out = set()
        for o in self.env.objects:
            if o.type.name in ('SkinnedMeshRenderer', 'MeshRenderer'):
                for m in self.typetree(o).get('m_Materials') or []:
                    if m['m_PathID'] and m['m_FileID'] and self.ref(o, m) is None:
                        out.add(cab_of(o.assets_file.externals[m['m_FileID'] - 1].path))
        return out

    def missing_cabs(self):
        """The bundles the loaded ones name as externals and that are not loaded."""
        have = {cab for cab, _ in self.idx}
        need = set()
        seen = {}
        for o in self.env.objects:
            seen[id(o.assets_file)] = o.assets_file
        for f in seen.values():
            for e in getattr(f, 'externals', None) or []:
                need.add(cab_of(e.path))
        return need - have


def declared_dependency_paths(assistant, names):
    """The files of the bundles a prefab's own AssetBundle object lists as dependencies (m_Dependencies: 'pokemons/common/pm0165_00', 'shaders'), by
    the name the game gives them: relative to AssetAssistant's `Pokemon Database` folder or its `Dpr` folder. Only files that exist are returned."""
    found = []
    for name in names:
        for folder in ('Pokemon Database', 'Dpr'):
            path = os.path.join(assistant, folder, *name.split('/'))
            if os.path.isfile(path) and path not in found:
                found.append(path)
    return found


def declared_dependency_files(assistant, B, loaded):
    """The files, among the bundles B's prefab declares as dependencies, that hold a bundle a renderer's material points into and that is not loaded
    (the (Depth) renderers' materials are in the shared `shaders` bundle). Files already in `loaded` are never returned."""
    need = B.unresolved_material_cabs()
    if not need:
        return []
    names = [d for o in B.of_type('AssetBundle') for d in B.typetree(o).get('m_Dependencies') or []]
    done = {os.path.normcase(os.path.abspath(f)) for f in loaded}
    return [p for p in declared_dependency_paths(assistant, names) if os.path.normcase(os.path.abspath(p)) not in done and need & {cab for cab, _ in Bundles([p]).idx}]


def dependency_files(base, mons_no, missing, loaded):
    """The files among a kind's own (`pmNNNN_*` in battle, common, field and their animations folders) that hold a bundle in `missing` (CAB names), none already `loaded`.
    A bundle's own CAB name is plain text in its first bytes, so a file is told by reading the head, not by opening it."""
    if not missing:
        return []
    wanted = [m.replace('cab-', '').encode() for m in missing]
    done = {os.path.normcase(os.path.abspath(f)) for f in loaded}
    found, rest = [], []
    for sub in ('common', 'battle', 'field', os.path.join('battle', 'animations'), os.path.join('field', 'animations')):
        folder = os.path.join(base, sub)
        if not os.path.isdir(folder):
            continue
        for name in sorted(os.listdir(folder)):
            path = os.path.join(folder, name)
            if not name.startswith('pm%04d_' % mons_no) or not os.path.isfile(path) or os.path.normcase(os.path.abspath(path)) in done:
                continue
            with open(path, 'rb') as f:
                head = f.read(8192).lower()
            if any(w in head for w in wanted):
                found.append(path)
            else:
                rest.append(path)
    # A bundle whose header is compressed (the field animations of some kinds) does not show its CAB name in plain text: the files not told by their
    # head are opened, for the CAB names the missing ones were not matched to, and told by the CABs they hold.
    matched = {w for path in found for w in wanted if w in open(path, 'rb').read(8192).lower()}
    left = {m for m, w in zip(missing, wanted) if w not in matched}
    for path in rest if left else []:
        if left & {cab for cab, _ in Bundles([path]).idx}:
            found.append(path)
    return found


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


def read_motion_timing(romfs):
    """MotionTimingData: an array inside the BattleDataTable MonoBehaviour of Battle/battle_masterdatas (bdsp-m0b-facts.md: 1,008 rows, the
    hit frame per kind and form in each attack motion). Raises SystemExit naming what it found when the array is not there."""
    UnityPy, _ = _unitypy()
    env = UnityPy.load(os.path.join(romfs, 'Data', 'StreamingAssets', 'AssetAssistant', 'Battle', 'battle_masterdatas'))
    for o in env.objects:
        if o.type.name == 'MonoBehaviour':
            tt = o.read_typetree()
            if isinstance(tt.get('MotionTimingData'), list):
                return tt['MotionTimingData']
    raise SystemExit('Battle/battle_masterdatas holds no MotionTimingData array')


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


_SHADER_TABLES = {}


def shader_table(romfs):
    """{(CAB name, path id): shader name} of the shared `shaders` bundle (AssetAssistant/Dpr/shaders) every Pokemon prefab declares, read once."""
    if romfs not in _SHADER_TABLES:
        UnityPy, _ = _unitypy()
        path = os.path.join(romfs, 'Data', 'StreamingAssets', 'AssetAssistant', 'Dpr', 'shaders')
        if not os.path.isfile(path):
            raise ValueError('the shared shaders bundle is not in the RomFS: %s' % path)
        _SHADER_TABLES[romfs] = {(cab_of(o.assets_file.name), o.path_id): o.read_typetree()['m_ParsedForm']['m_Name']
                                 for o in UnityPy.load(path).objects if o.type.name == 'Shader'}
    return _SHADER_TABLES[romfs]


def shader_name(table, mo, mt):
    """The name of the shader a material is drawn by: its m_Shader reference looked up in the shared shaders bundle (shader_table). Raises when it is
    not there: the alpha rule is the shader's, so a material whose shader cannot be named is not decided."""
    p = mt['m_Shader']
    cab = cab_of(mo.assets_file.name) if p['m_FileID'] == 0 else cab_of(mo.assets_file.externals[p['m_FileID'] - 1].path)
    name = table.get((cab, p['m_PathID']))
    if name is None:
        raise ey.UndecidedMode('%s: its shader (%s, %d) is not in the shared shaders bundle' % (mt['m_Name'], cab, p['m_PathID']))
    return name


def _tex_env(mat_tt, slot):
    for k, v in mat_tt['m_SavedProperties']['m_TexEnvs']:
        if k == slot:
            return v
    return None


def _pic(tex, img):
    """A bdsp_eyes.Pic of a decoded Texture2D (its own wrap modes, Unity's numbers)."""
    ts = tex.m_TextureSettings
    return ey.Pic(tex.m_Name, img.size[0], img.size[1], list(img.getdata()), (ts.m_WrapU, ts.m_WrapV))


def _gl_wrap(tex):
    ts = tex.m_TextureSettings
    return (br.UNITY_WRAP_TO_GL.get(ts.m_WrapU, br.GL_REPEAT), br.UNITY_WRAP_TO_GL.get(ts.m_WrapV, br.GL_REPEAT))


def _read_tex(B, mo, mt, slot):
    """(Texture2D, RGBA image, tex env) of a material's picture in `slot`, or None when it binds none (or a 'dummy')."""
    te = _tex_env(mt, slot)
    if not te or not te['m_Texture']['m_PathID']:
        return None
    to = B.ref(mo, te['m_Texture'])
    if to is None:
        raise ValueError('%s: its picture (%s) is in a bundle that is not loaded' % (mt['m_Name'], slot))
    tex = to.read()
    if tex.m_Name.lower().startswith('dummy'):
        return None
    return tex, tex.image.convert('RGBA'), te


def _material(B, owner, ref, cache, report, renderer, ctx, raw_uv, used, tris):
    """A glTF material and this primitive's glTF UVs from a Unity material, with the eyes, the alpha mode the material itself says and the shading pictures
    (0.20.0). ctx: dict(cn=material path id -> {property: (node hash, base)}, idle0=the idle's first-frame sample). raw_uv: the mesh's Unity UVs
    (v up); used: the vertex indices this submesh reads; tris: its triangles (after the winding turn). Returns (material, uvs) or None for a
    material that is left out (a flame or smoke mask, depth only, no colour picture: BD-8)."""
    mo = B.ref(owner, ref)
    if mo is None:
        raise ValueError('%s: its material is in a bundle that is not loaded' % renderer)
    mt = B.typetree(mo)
    col = _tex_env(mt, '_Col0Tex')
    masks = [s for s in ('_Blend0Tex', '_Blend1Tex', '_LerpTex', '_Mask0Tex', '_Mask1Tex') if (_tex_env(mt, s) or {}).get('m_Texture', {}).get('m_PathID')]
    name = mt['m_Name'].split('-', 1)[-1]
    if masks or not col or not col['m_Texture']['m_PathID']:
        report.append(dict(renderer=renderer, material=name, written='left out (flame, smoke, depth or no colour picture)'))
        return None
    flo = {k: v for k, v in mt['m_SavedProperties']['m_Floats']}
    colours = {k: (v['r'], v['g'], v['b'], v['a']) for k, v in mt['m_SavedProperties']['m_Colors']}
    got = _read_tex(B, mo, mt, '_Col0Tex')
    if got is None:
        report.append(dict(renderer=renderer, material=name, written='left out (no colour picture)'))
        return None
    tex, img, te = got
    cs = (te['m_Scale']['x'], te['m_Scale']['y'])
    off = (te['m_Offset']['x'], te['m_Offset']['y'])
    notes = ctx['cn'].get(mo.path_id, {})

    def rest(prop):
        e = notes.get(prop)
        if not e:
            return ey.rest_translate(None)
        h, base, own = e
        return ey.rest_translate(ctx['idle0'].get(h, {}).get('pos', own), base)     # a node the idle clip does not move rests where its Transform puts it
    rt = rest('ColorUVTranslate')
    ct = ey.eye_translate((off[0] + rt[0], off[1] + rt[1]), cs, (flo.get('_ColorBaseU', 0.0), flo.get('_ColorBaseV', 0.0)),
                          ((min(raw_uv[v][0] for v in used), max(raw_uv[v][0] for v in used)), (min(raw_uv[v][1] for v in used), max(raw_uv[v][1] for v in used)))) if used else [off[0] + rt[0], off[1] + rt[1]]
    layer = None
    if flo.get('_Layer1Enable') and 'USE_LAYER1' in (mt.get('m_ShaderKeywords') or ''):
        layer = _read_tex(B, mo, mt, '_L1Col0Tex')
        if layer is None:
            raise ValueError('%s: the eye layer is switched on (_Layer1Enable, USE_LAYER1) but the material binds no picture for it' % name)
    key = (cab_of(mo.assets_file.name), mo.path_id, renderer, tuple(sorted(used)))
    if key in cache:
        return cache[key]
    rec = dict(renderer=renderer, material=name, picture=tex.m_Name, size=list(img.size), uv_scale=list(cs), uv_offset=list(ct))
    # A Unity material stores only what differs from its shader's own default: _CullMode 2 (back faces culled), _Layer1OverLerpValue 1, _ColorBase 0, a
    # white _L1ConstantColor0 are those defaults, so a property that is absent is read as the shader reads it, not as a stand-in for missing data.
    cullback = flo.get('_CullMode', 2.0) == 0.0
    shade = {}
    if layer is not None and used:
        ltex, limg, lte = layer
        lrt = rest('Layer1UVTranslate')
        lt = (lte['m_Offset']['x'] + lrt[0], lte['m_Offset']['y'] + lrt[1])
        tint = colours.get('_L1ConstantColor0', (1, 1, 1, 1))[:3]
        baked, cover = ey.bake_layer(_pic(tex, img), _pic(ltex, limg), cs, ct, (lte['m_Scale']['x'], lte['m_Scale']['y']), lt,
                                     [raw_uv[v] for v in sorted(used)], bool(flo.get('_SwitchPriority')), flo.get('_Layer1OverLerpValue', 1.0), tint)
        png, wrap = ey.png_bytes(baked), (br.GL_CLAMP, br.GL_CLAMP)
        uvs = [ey.baked_uv(uv, cover) for uv in raw_uv]
        rec['baked'] = 'EY-1' if flo.get('_SwitchPriority') else 'EY-2'
        rec['layer'] = ltex.m_Name
    else:
        png, wrap = _png(img), _gl_wrap(tex)
        uvs = [(u * cs[0] + ct[0], 1.0 - (v * cs[1] + ct[1])) for u, v in raw_uv]
    # The alpha mode is the material's own (BD-9''): its blend state and cut-out keyword, never the picture's pixels; the render queue only orders
    # the draw and is recorded. A material the file leaves open raises, and the kind fails, named.
    alpha, blend, alpha_factor = ey.material_alpha_mode(mt['m_Name'], shader_name(ctx['shaders'], mo, mt), flo)
    for prop in bs.pictures_wanted()[1:]:
        extra = _read_tex(B, mo, mt, prop)
        if extra is not None:
            shade[prop] = (_png(extra[1]), _gl_wrap(extra[0]))
    rec.update(written=alpha, shading=sorted(shade), unity_render_queue=mt.get('m_CustomRenderQueue', -1))
    if blend:
        rec['blend'] = blend
    if alpha_factor != 1.0:
        rec['alpha_factor'] = alpha_factor
    report.append(rec)
    out = dict(name=(name if not rec.get('baked') else '%s__%s' % (name, renderer)) + ('__blend' if alpha == 'BLEND' else ''), png=png, wrap=wrap, double=cullback, alpha=alpha,
               blend=blend, alpha_factor=alpha_factor, shader='Standard', colours=colours, shade_pngs=shade)
    cache[key] = (out, uvs)
    return cache[key]


KIND_FOLDERS = ('common', 'battle', 'field', os.path.join('battle', 'animations'), os.path.join('field', 'animations'))


def role_clips_elsewhere(base, mons_no, loaded, roles):
    """{role: file} for each role in `roles` whose clip (any of its codes, bdsp_clips.ROLES) is in one of the kind's own files (`pmNNNN_*` in the
    five folders) that is not among `loaded`. Empty when the kind's files hold no such clip: the role is missing in the game's own files."""
    if not roles:
        return {}
    codes = {c: r for r, cs in bc.ROLES if r in roles for c in cs}
    done = {os.path.normcase(os.path.abspath(f)) for f in loaded}
    found = {}
    for sub in KIND_FOLDERS:
        folder = os.path.join(base, sub)
        if not os.path.isdir(folder):
            continue
        for name in sorted(os.listdir(folder)):
            path = os.path.join(folder, name)
            if not name.startswith('pm%04d_' % mons_no) or not os.path.isfile(path) or os.path.normcase(os.path.abspath(path)) in done:
                continue
            for o in Bundles([path]).env.objects:
                if o.type.name == 'AnimationClip' and bc.clip_code(o.peek_name()) in codes:
                    found.setdefault(codes[bc.clip_code(o.peek_name())], os.path.join(sub, name))
    return found


def read_meshes(B, cab, sk, ctx, report):
    """The skinned meshes of the prefab in bundle `cab` and their materials, as bdsp_reader.write_model takes them: (meshes, materials).
    A Pokemon's (read_kind) and a ball's (bdsp_balls.read_ball) are read alike. ctx: cn (custom node materials), idle0 (the idle's first
    frame), shaders (shader_table), hidden (the renderers the idle hides)."""
    _, MeshHandler = _unitypy()
    cache, materials, mat_index = {}, [], {}
    meshes = []
    for ro in [o for o in B.of_type('SkinnedMeshRenderer') if cab_of(o.assets_file.name) == cab]:
        r = B.typetree(ro)
        rname = B.typetree(B.ref(ro, r['m_GameObject']))['m_Name']
        mo = B.ref(ro, r['m_Mesh'])
        if mo is None:
            report['skipped_renderers'].append('%s: its mesh is in a bundle that is not loaded' % rname)
            continue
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
        raw_uv = list(h.m_UV0 or [(0.0, 0.0)] * n)
        uv = [(u[0], 1.0 - u[1]) for u in raw_uv]
        bw = h.m_BoneWeights or [(1.0, 0, 0, 0)] * n
        bi = h.m_BoneIndices or [(0, 0, 0, 0)] * n
        joints, weights = zip(*[br.normalise_weights(i, w) for i, w in zip(bi, bw)]) if n else ((), ())
        ib = [[[bp['e%d%d' % (i, j)] for j in range(4)] for i in range(4)] for bp in mtt['m_BindPose']]
        step = 2 if h.m_Use16BitIndices else 4
        prims = []
        refs = r['m_Materials']
        # Unity draws submesh i with material i. A submesh past the last material is not drawn; a material past the last submesh draws the last
        # submesh again over itself (Renderer.sharedMaterials), a second pass the glTF cannot hold: that renderer fails the kind, named.
        if len(refs) > len(mesh.m_SubMeshes):
            raise ValueError('%s: %d materials on %d submeshes: Unity draws its last submesh again with the extra ones' % (rname, len(refs), len(mesh.m_SubMeshes)))
        for si, sm in enumerate(mesh.m_SubMeshes):
            if si >= len(refs):
                report['undrawn_submeshes'].append('%s: submesh %d has no material, so Unity does not draw it' % (rname, si))
                continue
            first = sm.firstByte // step
            idx = [h.m_IndexBuffer[first + k] + sm.baseVertex for k in range(sm.indexCount)]
            raw_tris = [(idx[k], idx[k + 1], idx[k + 2]) for k in range(0, len(idx) - 2, 3)]
            tris = br.convert_triangles(raw_tris)
            got = _material(B, ro, refs[si], cache, report['materials'], rname, ctx, raw_uv, {v for t in raw_tris for v in t}, tris)
            if got is None:
                continue
            m, own = got
            if id(m) not in mat_index:
                mat_index[id(m)] = len(materials)
                materials.append(m)
            prims.append((tris, mat_index[id(m)], own))
        if not prims:
            continue
        meshes.append(dict(name=rname, pos=pos, nrm=nrm, uv=uv, joints=list(joints), weights=list(weights),
                           skin_nodes=[sk.node_of[b] for b in bones], ibm=ib, prims=prims, hidden=rname in ctx['hidden']))
    return meshes, materials


def read_kind(romfs, row):
    """Reads one kind (a catalog row) into (skeleton, meshes, materials, clips, report). See bdsp_reader.write_model."""
    names = br.bundle_names(row['AssetBundleName'])
    base = pokemons_dir(romfs)
    paths = {k: os.path.join(base, *v.split('/')) for k, v in names.items()}
    if not os.path.exists(paths['battle']):
        raise ValueError('%s: the battle prefab bundle is not in the RomFS' % row['AssetBundleName'])
    files = [paths[k] for k in ('battle', 'common_shape', 'common_colour', 'battle_clips', 'field_clips') if os.path.exists(paths[k])]
    B = Bundles(files)
    # A form that shares another form's picture (UNOWN's letters: the colour picture is the first form's, `common/pm0201_11_00`) names its
    # bundle only as an external of its materials: the bundle holding it is found among the kind's own files, and loaded with the rest.
    # A female model (`pm0154_01_00`) has no shape, colour or clip bundle of its own: its prefab names the male's (`pm0154_00`...) as externals,
    # and the files holding them are found the same way, the clips' folders included, until nothing is missing that the kind's files hold.
    # The field prefab is only read for the bundles it names (the field clips: Run, Walk...), never for its meshes.
    while True:      # until a pass finds no file that holds a missing bundle (dependency_files never returns a loaded file, so it ends)
        probe = Bundles(files + [paths['field']]) if os.path.exists(paths['field']) else B
        more = dependency_files(base, row['MonsNo'], probe.missing_cabs(), files) or declared_dependency_files(os.path.dirname(os.path.dirname(base)), B, files)
        if not more:
            break
        files += more
        B = Bundles(files)
    battle_cab = [cab_of(o.assets_file.name) for o in B.of_type('Animator')][0]
    trs = transforms(B, battle_cab)
    # The clips first: Origin's scale in them is the rest scale (BD-5).
    codes = {}
    for o in B.of_type('AnimationClip'):
        clip = bc.Clip(B.typetree(o))
        codes[bc.clip_code(clip.name)] = clip
    chosen, missing = bc.pick_roles(codes)
    # A role with no clip is the game's own only if no file of the kind holds a clip of its codes: one that does is a clip not found, and fails the kind.
    elsewhere = role_clips_elsewhere(base, row['MonsNo'], files, missing)
    if elsewhere:
        raise ValueError('clips for %s are in files that were not loaded: %s' % (', '.join(sorted(elsewhere)), '; '.join('%s in %s' % kv for kv in sorted(elsewhere.items()))))
    origin_hash = bc.crc_path(br.SKELETON_ROOT)
    clip_scale = None
    if 'Idle' in chosen:
        clip_scale = chosen['Idle'][1].sample(chosen['Idle'][1].start).get(origin_hash, {}).get('scale')
    sk = br.Skeleton(trs, clip_scale)
    # The material animation at the idle's first frame (BD-21, BD-24): which node moves which material property, and the visibility nodes.
    idle0 = chosen['Idle'][1].sample(chosen['Idle'][1].start) if 'Idle' in chosen else {}
    cn = {}
    for o in B.of_type('MonoBehaviour'):
        tt = B.typetree(o)
        for e in tt.get('mCustomNodeMaterials') or []:
            mo_ = B.ref(o, e['mp']['mat'])
            for prop in e.get('cnProperties') or []:
                bo = B.ref(o, prop['bone'])
                if mo_ is None or bo is None or bo.path_id not in trs:
                    continue
                cn.setdefault(mo_.path_id, {})[prop['propertyName']] = (bc.crc_path(br.tpath(trs, bo.path_id)), (prop['baseUV']['x'], prop['baseUV']['y']), trs[bo.path_id]['t'])
    vis = {}
    for pid in trs:
        path = br.tpath(trs, pid)
        if path.startswith('CusAnimVis_'):
            vis[path[len('CusAnimVis_'):]] = idle0.get(bc.crc_path(path), {}).get('pos', trs[pid]['t'])[0]     # not moved by the idle: its own Transform's x
    hidden = ey.hidden_renderers(vis)
    ctx = dict(cn=cn, idle0=idle0, shaders=shader_table(romfs), hidden=hidden)
    report = dict(kind=row['MonsNo'], bundle=row['AssetBundleName'], missing_roles=missing, materials=[], skipped_renderers=[], undrawn_submeshes=[])
    meshes, materials = read_meshes(B, battle_cab, sk, ctx, report)
    return sk, meshes, materials, chosen, report
