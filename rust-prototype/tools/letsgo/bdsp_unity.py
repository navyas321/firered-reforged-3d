"""The layer that fills bdsp_reader's structures from Brilliant Diamond's Unity bundles (0.18.0, design 0.18.0-bd-importer-start.md).

The only file of the Brilliant Diamond reader that imports UnityPy (1.24.2, MIT, pinned with its hash in the importer's
requirements) and Pillow; both are imported inside the functions, so the pure modules and their tests never need them.
Ported from the feasibility test's converter (the planning session's bdsp2glb.py, which converted five kinds), which
ran on the owner's files; THIS file has never run in the repository: every line of it is on the design's real-file
check list (section 4). It reads the skeleton, every renderer's mesh and skin, each material's colour picture, its eye layer and
resting material animation (bdsp_eyes.py), its shading pictures (bdsp_shading.py) and the nine clips.
"""
import importlib.util
import io
import os
import sys
import types

import bdsp_clips as bc
import bdsp_reader as br
import bdsp_eyes as ey
import bdsp_faces
import bdsp_shading as bs

POKEMON_DIR = ('Data', 'StreamingAssets', 'AssetAssistant', 'Pokemon Database', 'pokemons')
MASTERDATAS = ('Data', 'StreamingAssets', 'AssetAssistant', 'Dpr', 'masterdatas')


class _NoSound(types.ModuleType):
    """What `import fmod_toolkit` gives when it is not installed: UnityPy.export imports its audio converter (AudioClipConverter.py:5) with
    the picture converter, and fmod_toolkit carries FMOD's own libraries, which Setup does not ship (installer/requirements.txt). The
    importer reads no sound; any use of this module raises, named."""

    def __getattr__(self, name):
        raise ImportError('fmod_toolkit.%s: the Brilliant Diamond importer reads no sound, and FMOD is not installed' % name)


def _sound_stand_in():
    """Put the stand-in in place once when fmod_toolkit is not installed. A second call must not ask importlib again: find_spec
    raises ValueError for the stand-in already in sys.modules (its __spec__ is None), which stopped Setup's Brilliant Diamond
    import at its second UnityPy use (1.0.0 candidate, 12-17)."""
    if 'fmod_toolkit' in sys.modules:
        return
    try:
        spec = importlib.util.find_spec('fmod_toolkit')
    except ValueError:
        spec = None
    if spec is None:
        sys.modules['fmod_toolkit'] = _NoSound('fmod_toolkit')


def _unitypy():
    _sound_stand_in()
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

    def named_cabs(self):
        """The bundles this set names as externals."""
        need = set()
        seen = {}
        for o in self.env.objects:
            seen[id(o.assets_file)] = o.assets_file
        for f in seen.values():
            for e in getattr(f, 'externals', None) or []:
                need.add(cab_of(e.path))
        return need

    def missing_cabs(self):
        """The bundles the loaded ones name as externals and that are not loaded."""
        return missing_cabs_of(self)


def missing_cabs_of(*loaded):
    """The bundles that the loaded sets name as externals and none of them holds: what Bundles.missing_cabs says of one set holding all their objects."""
    have = set()
    need = set()
    for b in loaded:
        have |= {cab for cab, _ in b.idx}
        need |= b.named_cabs()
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
    return [p for p in declared_dependency_paths(assistant, names) if os.path.normcase(os.path.abspath(p)) not in done and need & bundle_cabs(p)]


_CABS = {}


def bundle_cabs(path):
    """The CAB names of the bundles a file holds (read once per run)."""
    if path not in _CABS:
        _CABS[path] = {cab for cab, _ in Bundles([path]).idx}
    return _CABS[path]


def kind_files(base, mons_no, loaded):
    """The kind's own files (`pmNNNN_*` in the KIND_FOLDERS) that are not among `loaded`, in folder and name order."""
    done = {os.path.normcase(os.path.abspath(f)) for f in loaded}
    out = []
    for sub in KIND_FOLDERS:
        folder = os.path.join(base, sub)
        if not os.path.isdir(folder):
            continue
        for name in sorted(os.listdir(folder)):
            path = os.path.join(folder, name)
            if name.startswith('pm%04d_' % mons_no) and os.path.isfile(path) and os.path.normcase(os.path.abspath(path)) not in done:
                out.append(path)
    return out


def dependency_files(base, mons_no, missing, loaded, cabs_of=bundle_cabs):
    """The files among a kind's own (`pmNNNN_*` in the KIND_FOLDERS) that hold a bundle in `missing` (CAB names), none already `loaded`.
    A file is told by the CABs it holds (cabs_of: the file opened as a bundle)."""
    if not missing:
        return []
    return [path for path in kind_files(base, mons_no, loaded) if cabs_of(path) & set(missing)]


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


def read_trainer_types(romfs):
    """TrainerTable.TrainerType of Dpr/masterdatas: the game's own table of each trainer class (its label and the model that draws it, 108 rows)."""
    UnityPy, _ = _unitypy()
    env = UnityPy.load(os.path.join(romfs, *MASTERDATAS))
    for o in env.objects:
        if o.type.name == 'MonoBehaviour':
            tt = o.read_typetree()
            if tt.get('m_Name') == 'TrainerTable':
                return tt['TrainerType']
    raise SystemExit('Dpr/masterdatas has no TrainerTable: not a Brilliant Diamond RomFS, or an update this reader was not made for')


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
    """{path id: dict(name, parent, t, q, s, children, go)} of the Transforms of one prefab, in Unity's own values (go: its GameObject's path id)."""
    trs = {}
    for o in B.of_type('Transform'):
        if cab_of(o.assets_file.name) != prefab_cab:
            continue
        t = B.typetree(o)
        go = B.ref(o, t['m_GameObject'])
        trs[o.path_id] = dict(name=B.typetree(go)['m_Name'], parent=t['m_Father']['m_PathID'] or None,
                              t=tuple(t['m_LocalPosition'][k] for k in 'xyz'), q=tuple(t['m_LocalRotation'][k] for k in 'xyzw'),
                              s=tuple(t['m_LocalScale'][k] for k in 'xyz'), children=[c['m_PathID'] for c in t['m_Children']], go=go.path_id)
    return trs


def _png(img):
    b = io.BytesIO()
    img.save(b, 'PNG', compress_level=6)
    return b.getvalue()


_SHADER_TABLES = {}


class ShaderInfo:
    """A shader of the shared `shaders` bundle: its name and its own property defaults (shader_defaults)."""

    def __init__(self, name, floats, colours):
        self.name, self.floats, self.colours = name, floats, colours


def shader_defaults(props):
    """({float property: default}, {colour or vector property: (r, g, b, a)}) of a shader's m_ParsedForm.m_PropInfo.m_Props (m_Type 0 colour,
    1 vector, 2 float, 3 range, 4 texture; a float's or range's default is m_DefValue[0]): what Unity draws a material with for a property the
    material does not store."""
    floats, colours = {}, {}
    for p in props:
        if p['m_Type'] in (2, 3):
            floats[p['m_Name']] = p['m_DefValue[0]']
        elif p['m_Type'] in (0, 1):
            colours[p['m_Name']] = tuple(p['m_DefValue[%d]' % k] for k in range(4))
    return floats, colours


def shader_table(romfs):
    """{(CAB name, path id): ShaderInfo} of the shared `shaders` bundle (AssetAssistant/Dpr/shaders) every Pokemon prefab declares, read once."""
    if romfs not in _SHADER_TABLES:
        UnityPy, _ = _unitypy()
        path = os.path.join(romfs, 'Data', 'StreamingAssets', 'AssetAssistant', 'Dpr', 'shaders')
        if not os.path.isfile(path):
            raise ValueError('the shared shaders bundle is not in the RomFS: %s' % path)
        table = {}
        for o in UnityPy.load(path).objects:
            if o.type.name == 'Shader':
                pf = o.read_typetree()['m_ParsedForm']
                table[(cab_of(o.assets_file.name), o.path_id)] = ShaderInfo(pf['m_Name'], *shader_defaults(pf['m_PropInfo']['m_Props']))
        _SHADER_TABLES[romfs] = table
    return _SHADER_TABLES[romfs]


def shader_of(table, mo, mt):
    """The ShaderInfo of the shader a material is drawn by: its m_Shader reference looked up in the shared shaders bundle (shader_table). Raises when
    it is not there: the alpha rule and the defaults are the shader's, so a material whose shader cannot be named is not decided."""
    p = mt['m_Shader']
    cab = cab_of(mo.assets_file.name) if p['m_FileID'] == 0 else cab_of(mo.assets_file.externals[p['m_FileID'] - 1].path)
    info = table.get((cab, p['m_PathID']))
    if info is None:
        raise ey.UndecidedMode('%s: its shader (%s, %d) is not in the shared shaders bundle' % (mt['m_Name'], cab, p['m_PathID']))
    return info


def _tex_env(mat_tt, slot):
    for k, v in mat_tt['m_SavedProperties']['m_TexEnvs']:
        if k == slot:
            return v
    return None


def _pic(tex, img):
    """A bdsp_eyes.Pic of a decoded Texture2D (its own wrap modes and filter, Unity's numbers)."""
    ts = tex.m_TextureSettings
    return ey.Pic(tex.m_Name, img.size[0], img.size[1], list(img.getdata()), (ts.m_WrapU, ts.m_WrapV), ts.m_FilterMode)


def _unity_wraps(tex):
    """A Texture2D's wrap modes, U and V (Unity's numbers: 0 repeat, 1 clamp, 2 mirror, as the game's compose numbers them)."""
    ts = tex.m_TextureSettings
    return [ts.m_WrapU, ts.m_WrapV]


def _gl_wrap(tex):
    ts = tex.m_TextureSettings
    for w in (ts.m_WrapU, ts.m_WrapV):
        if w not in br.UNITY_WRAP_TO_GL:
            raise ValueError('%s: wrap mode %r is none of Unity\'s four' % (tex.m_Name, w))
    return (br.UNITY_WRAP_TO_GL[ts.m_WrapU], br.UNITY_WRAP_TO_GL[ts.m_WrapV])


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


# The material properties the game animates through CusAnimMat nodes (mCustomNodeMaterials, a survey of kinds 152-386, 12-08) and what the importer
# does with each at rest (BD-21). Written: the colour picture's base and V scale, the eye layer's base and lerp, the constant alpha. Not carried:
# the emission mask, sphere map and constant colour strengths, which no written material holds (the file has no emission, sphere map or
# constant colour). The fire and smoke properties (Blend*, Mask*, Trans) are on the materials that are left out; on a written one they raise.
CN_WRITTEN = ('ColorUVTranslate', 'ColorUVScale', 'Layer1UVTranslate', 'Layer1OverLerpValue', 'ConstantAlpha')
CN_NOT_CARRIED = ('EmissionMaskVal', 'SphereMapColorVal', 'ConstantColorValue')


def material_animation(name, anim, idle0):
    """The resting values of a material's animated properties. anim: {property: (node hash, base (u, v), node's own position, pType)} from
    read_kind; idle0: the idle clip's first frame. Returns {property: value}: a (u, v) base for the UV translates, the V scale for ColorUVScale,
    a float for the others; the not-carried ones are left out. Raises for a property the importer does not know."""
    unknown = sorted(set(anim) - set(CN_WRITTEN) - set(CN_NOT_CARRIED))
    if unknown:
        raise ValueError('%s: the game animates %s, which the importer does not write' % (name, ', '.join(unknown)))
    out = {}
    for prop, (h, base, own_pos, ptype) in anim.items():
        pos = idle0.get(h, {}).get('pos', own_pos)       # a node the idle clip does not move rests where its own Transform puts it
        if prop in ('ColorUVTranslate', 'Layer1UVTranslate'):
            out[prop] = ey.rest_uv(pos, base)
        elif prop == 'ColorUVScale':
            # The one ColorUVScale node of the game (kind 346's BodyB, pType 1) keys only y: x is 0 in every frame of every clip, while the
            # material's U scale is 2, so the node drives the V scale alone (100 y, 1 at rest: the material's own V scale).
            if ptype != 1 or pos[0] != 0:
                raise ValueError('%s: ColorUVScale with pType %r at %r: only a V scale node (pType 1, x 0) is read' % (name, ptype, tuple(pos)))
            out[prop] = pos[1] * ey.UV_UNITS
        elif prop in CN_WRITTEN:
            out[prop] = ey.rest_scalar(pos)
    return out


UV_TRANSLATES = ('ColorUVTranslate', 'Layer1UVTranslate')


def reads_face(name, ctx):
    """Whether a material's cells are read from the motions: the pack steps eyes or mouths by a table clip, or the material is a mouth
    and the pack's roar is at hand."""
    return ctx.get('eye') is not None or ctx.get('mouth') is not None or ('mouth' in name.lower() and ctx.get('roar') is not None)


def material_blink(anim, eye, rest):
    """BD-26: the UV translates of a material at eye01's shut frame, those that differ from rest: {property: base (u, v)}, or None where it does
    not blink. anim and rest as material_animation's input and result; eye: the eye01 clip or None. The shut frame is the colour translate's
    third hold (the layer's where the colour's does not move), and every translate is read at that frame."""
    moving = [p for p in UV_TRANSLATES if p in anim]
    if eye is None or not moving:
        return None
    samples = [eye.sample(t) for t in eye.times()]
    at = {p: [s.get(anim[p][0], {}).get('pos', anim[p][2]) for s in samples] for p in moving}
    frame = next((f for f in (ey.shut_frame(at[p]) for p in moving) if f is not None), None)
    if frame is None:
        return None
    shut = {p: ey.rest_uv(at[p][frame], anim[p][1]) for p in moving}
    return {p: v for p, v in shut.items() if max(abs(a - b) for a, b in zip(v, rest[p])) > 1e-6} or None


def _material(B, owner, ref, cache, report, renderer, ctx, raw_uv, raw_uv1, raw_tris):
    """A glTF material and this primitive's glTF UVs from a Unity material, with the eyes, the alpha mode the material itself says and the shading
    pictures (0.20.0). ctx: dict(cn={(CAB, material path id): {property: (node hash, base, own position, pType)}}, idle0=the idle's first-frame
    sample, shaders=shader_table). raw_uv, raw_uv1: the mesh's Unity UV sets (v up; raw_uv1 None when the mesh has none); raw_tris: this
    submesh's triangles as vertex indices (before the winding turn). Returns (material, uvs) or None for a material that is left out (a flame or
    smoke mask, depth only, no colour picture: BD-8)."""
    mo = B.ref(owner, ref)
    if mo is None:
        raise ValueError('%s: its material is in a bundle that is not loaded' % renderer)
    mt = B.typetree(mo)
    col = _tex_env(mt, '_Col0Tex')
    masks = [s for s in ('_Blend0Tex', '_Blend1Tex', '_LerpTex', '_Mask0Tex', '_Mask1Tex') if (_tex_env(mt, s) or {}).get('m_Texture', {}).get('m_PathID')]
    name = mt['m_Name'].split('-', 1)[-1]
    if col is None and _tex_env(mt, '_MainTex') is not None:
        shader = shader_of(ctx['shaders'], mo, mt)
        if shader.name == DELPHIS_STANDARD:
            return _delphis_material(B, mo, mt, shader, name, cache, report, renderer, raw_uv)
    if masks or not col or not col['m_Texture']['m_PathID']:
        report.append(dict(renderer=renderer, material=name, written='left out (flame, smoke, depth or no colour picture)'))
        return None
    used = tuple(sorted({v for t in raw_tris for v in t}))
    key = (cab_of(mo.assets_file.name), mo.path_id, renderer, used)
    if key in cache:
        return cache[key]
    got = _read_tex(B, mo, mt, '_Col0Tex')
    if got is None:
        report.append(dict(renderer=renderer, material=name, written='left out (no colour picture)'))
        return None
    tex, img, te = got
    # A Unity material is drawn with its shader's own default for a property it does not store (m_PropInfo, shader_of); the blend floats are the
    # material's own (material_alpha_mode).
    shader = shader_of(ctx['shaders'], mo, mt)
    own = {k: v for k, v in mt['m_SavedProperties']['m_Floats']}
    flo = dict(shader.floats, **own)
    colours = dict(shader.colours, **{k: (v['r'], v['g'], v['b'], v['a']) for k, v in mt['m_SavedProperties']['m_Colors']})
    rest = material_animation(name, ctx['cn'].get(key[:2], {}), ctx['idle0'])
    cs = (te['m_Scale']['x'], rest.get('ColorUVScale', te['m_Scale']['y']))
    base = rest.get('ColorUVTranslate', (flo['_ColorBaseU'], flo['_ColorBaseV']))
    ct = (te['m_Offset']['x'] + base[0], te['m_Offset']['y'] + base[1])        # BD-22: the shader adds the base after the scale and offset
    if flo['_ColorMapUvIndex'] != 0:
        raise ValueError('%s: the colour picture reads UV set %r; every battle material reads the first' % (name, flo['_ColorMapUvIndex']))
    if flo['_CullMode'] not in (0.0, 2.0):
        raise ValueError('%s: _CullMode %r culls the front faces, which a glTF material cannot' % (name, flo['_CullMode']))
    alpha, blend, alpha_factor = ey.material_alpha_mode(mt['m_Name'], shader.name, own, rest.get('ConstantAlpha', flo['_ConstantAlpha']))
    keyword = 'USE_LAYER1' in (mt.get('m_ShaderKeywords') or '').split()
    if keyword != bool(flo['_Layer1Enable']):
        raise ValueError('%s: the USE_LAYER1 keyword (%s) and _Layer1Enable (%r) disagree' % (name, keyword, flo['_Layer1Enable']))
    rec = dict(renderer=renderer, material=name, shader=shader.name, picture=tex.m_Name, size=list(img.size), uv_scale=list(cs), uv_offset=list(ct),
               animated=sorted(rest))
    shade = {}
    anim = ctx['cn'].get(key[:2], {})
    shut = material_blink(anim, ctx.get('eye'), rest)
    faces, shifts = None, {}
    if 'ColorUVTranslate' in anim and reads_face(name, ctx):
        faces = bdsp_faces.values(anim['ColorUVTranslate'], ctx.get('clips', {}), ctx.get('eye'), ctx.get('mouth'),
                                  ctx.setdefault('sampled', {}),
                                  ctx.get('roar') if 'mouth' in name.lower() else None)      # no other part takes a cell from it
    iris = None
    closed, why = None, ('no eye clip' if ctx.get('eye') is None else 'clip does not move it' if not any(p in anim for p in UV_TRANSLATES)
                         else 'no shut cell, or it rests shut')
    if keyword:
        layer = _read_tex(B, mo, mt, '_L1Col0Tex')
        if layer is None:
            raise ValueError('%s: the eye layer is switched on (USE_LAYER1) but the material binds no picture for it' % name)
        if flo['_LayerCalcMulti'] != 0:
            raise ValueError('%s: _LayerCalcMulti %r: only the layer laid over (EY-2) or under (EY-1) is read' % (name, flo['_LayerCalcMulti']))
        if flo['_L1AddColor0Val'] != 0 and not (blend == 'add' and alpha_factor == 0):
            # the layer's add colour is not read; the only materials of the game that hold one are drawn adding nothing (add blend at alpha 0)
            raise ValueError('%s: _L1AddColor0Val %r on a material that is drawn: the layer\'s add colour is not read' % (name, flo['_L1AddColor0Val']))
        ltex, limg, lte = layer
        lbase = rest.get('Layer1UVTranslate', (flo['_Layer1BaseU'], flo['_Layer1BaseV']))
        lt = (lte['m_Offset']['x'] + lbase[0], lte['m_Offset']['y'] + lbase[1])
        if flo['_Layer1UvIndex'] == 0:
            layer_tris = None
        elif flo['_Layer1UvIndex'] == 1:
            if raw_uv1 is None:
                raise ValueError('%s: the layer reads the second UV set, which the mesh does not hold' % name)
            layer_tris = [[raw_uv1[v] for v in t] for t in raw_tris]
        else:
            raise ValueError('%s: the layer reads UV set %r' % (name, flo['_Layer1UvIndex']))
        over = rest.get('Layer1OverLerpValue', flo['_Layer1OverLerpValue'])
        bake = lambda at, lat, under=bool(flo['_SwitchPriority']), share=over: ey.bake_layer(
            _pic(tex, img), _pic(ltex, limg), cs, at, (lte['m_Scale']['x'], lte['m_Scale']['y']), lat,
            [[raw_uv[v] for v in t] for t in raw_tris], under, share, colours['_L1ConstantColor0'][:3], layer_tris)
        baked, cover = bake(ct, lt)
        uvs = [ey.baked_uv(uv, cover) for uv in raw_uv]
        # The other cells the material is asked to show (the shut one, and those its motions, blink and expressions name), one row each
        # under the resting one; a cell that draws as another shares its row.
        sb, sl = (shut.get('ColorUVTranslate', base), shut.get('Layer1UVTranslate', lbase)) if shut else (None, None)
        asked = dict(bdsp_faces.wanted(faces)) if faces else {}
        if shut:
            asked.setdefault(bdsp_faces.key(sb), sb)
        cells, row_of, places = [baked], {}, [(ct, lt)]
        for k, at in asked.items():
            lat = sl if shut and k == bdsp_faces.key(sb) else lbase
            if bdsp_faces.key(at) == bdsp_faces.key(base) and lat == lbase:
                row_of[k] = 0
                continue
            place = (te['m_Offset']['x'] + at[0], te['m_Offset']['y'] + at[1]), (lte['m_Offset']['x'] + lat[0], lte['m_Offset']['y'] + lat[1])
            try:
                cell, _ = bake(*place)
            except ValueError:
                continue        # a place the sheet cannot be baked at: the face stays at rest for it
            if (cell.W, cell.H) != (baked.W, baked.H):
                continue        # not a cell of this sheet: the face stays at rest for it
            row_of[k] = next((n for n, c in enumerate(cells) if c.px == cell.px), len(cells))
            if row_of[k] == len(cells):
                cells.append(cell)
                places.append(place)
        if shut and row_of.get(bdsp_faces.key(sb)) is None:
            why = 'cells differ'
        elif shut and row_of[bdsp_faces.key(sb)] == 0:
            why = 'the shut cell draws as the open one'
        if len(cells) > 1:
            uvs = [ey.stacked_uv(uv, baked.H, cells=len(cells)) for uv in uvs]
            baked, steps = ey.stack_rows(cells)
            shifts = {k: steps[n] for k, n in row_of.items()}
            if shut and row_of.get(bdsp_faces.key(sb)):
                closed = shifts[bdsp_faces.key(sb)]
        png, wrap = ey.png_bytes(baked), (br.GL_CLAMP, br.GL_CLAMP)
        # Faces, row 4: where a motion slides the layer, the game composes the eye again from the cells without it and the layer itself.
        # (A layer read through a second UV set is not composed: the game's compose reads one.)
        if 'Layer1UVTranslate' in anim and layer_tris is None:
            slid = bdsp_faces.iris_clips(bdsp_faces.values(anim['Layer1UVTranslate'], ctx.get('clips', {}), None, None,
                                                           ctx.setdefault('sampled', {})), lbase)
            if slid:
                bare = [bake(c, l, False, 0.0)[0] for c, l in places]
                sheet = ey.stack_rows(bare)[0] if len(bare) > 1 else bare[0]
                h = bare[0].H
                gap = ey.GUTTER if len(bare) > 1 else 0
                record = bdsp_faces.iris_record(cover, [raw_uv[v] for t in raw_tris for v in t], (lte['m_Scale']['x'], lte['m_Scale']['y']),
                                                lt, _unity_wraps(ltex), bool(flo['_SwitchPriority']), over, colours['_L1ConstantColor0'][:3],
                                                [(k * (h + gap), l) for k, (_, l) in enumerate(places)], h)
                iris = dict(record=dict(record, clips=slid), picture=ey.png_bytes(sheet), layer=_png(limg))
        rec.update(baked='EY-1' if flo['_SwitchPriority'] else 'EY-2', layer=ltex.m_Name, layer_uv_set=int(flo['_Layer1UvIndex']), layer_lerp=over,
                   baked_size=[baked.W, baked.H])
    else:
        png, wrap = _png(img), _gl_wrap(tex)
        uvs = [(u * cs[0] + ct[0], 1.0 - (v * cs[1] + ct[1])) for u, v in raw_uv]

        def reached(at):
            """The glTF step to a cell, None where it is not inside a clamped picture (its edge would be drawn)."""
            step = ey.closed_step(base, at) or (0.0, 0.0)
            moved = [uvs[v][k] + step[k] for t in raw_tris for v in t for k in (0, 1) if step[k] and wrap[k] == br.GL_CLAMP]
            return None if any(not 0.0 <= c <= 1.0 for c in moved) else step
        if faces:
            shifts = {k: s for k, s in ((k, reached(at)) for k, at in bdsp_faces.wanted(faces).items()) if s}
        if shut and 'ColorUVTranslate' in shut:
            # the shut cell is reached through the picture's repeat
            step = reached(shut['ColorUVTranslate'])
            if step is None:
                why = 'the shut cell lies outside the picture'
            elif any(step):
                closed = step
    for prop in bs.pictures_wanted()[1:]:
        extra = _read_tex(B, mo, mt, prop)
        if extra is not None:
            shade[prop] = (_png(extra[1]), _gl_wrap(extra[0]))
    rec.update(written=alpha, shading=sorted(shade), unity_render_queue=mt['m_CustomRenderQueue'], double_sided=flo['_CullMode'] == 0.0)
    if blend:
        rec['blend'] = blend
    if alpha_factor != 1.0:
        rec['alpha_factor'] = alpha_factor
    rec['blink'] = list(closed) if closed else 'no: ' + why
    report.append(rec)
    out = dict(name=(name if not rec.get('baked') else '%s__%s' % (name, renderer)) + ('__blend' if alpha == 'BLEND' else ''), png=png, wrap=wrap,
               double=flo['_CullMode'] == 0.0, alpha=alpha, blend=blend, alpha_factor=alpha_factor, shader=shader.name, colours=colours, shade_pngs=shade)
    if closed:
        out['eye_closed'] = tuple(closed)
    if faces:
        out['face'] = bdsp_faces.face(base, cs, faces, shifts)
    if iris:
        out['iris'] = iris
    cache[key] = (out, uvs)
    return cache[key]


DELPHIS_STANDARD = 'Delphis/Character/Standard'
# What a Delphis/Character/Standard material (the balls ob0205-ob0211) must hold to be written as its base picture alone; anything else raises,
# named. Read from the shader (shared `shaders` bundle, 12-08): pass 0 "Standard" blends [_SrcBlend] [_DstBlend], writes depth by [_ZWrite],
# culls back faces (culling 2); pass 1 is its ShadowCaster. With no keyword (no _ALPHATEST_ON, _ENVMAP_ON, _LIGHTING_ANISOTROPIC or
# _LIGHTING_HAIR) its fragment programs have no discard (bdsp_shader_facts.py "Delphis/Character/Standard": fragments 24 and 25, KIL 0).
DELPHIS_OPAQUE = {'_SrcBlend': 1.0, '_DstBlend': 0.0, '_ZWrite': 1.0, '_Mode': 0.0, '_AlphaClip': 0.0, '_Lighting': 0.0, '_ColorIntensity': 1.0,
                  '_EmissionColorIntensity': 0.0, '_EnvironmentMapEnable': 0.0, '_AnisotropicLightingEnable': 0.0}
DELPHIS_UNBOUND = ('_BumpTex', '_MaskTex')


def _delphis_material(B, mo, mt, shader, name, cache, report, renderer, raw_uv):
    """A glTF material and this primitive's glTF UVs from a Delphis/Character/Standard material (the balls): the base picture (_MainTex, times
    _Color, which must be white) through its scale and offset, opaque, back faces culled. Not carried, and recorded as such: _ComplexTex's
    specular (G) and ambient occlusion (B), whose emission (R) is off (_EmissionColorIntensity 0), and the rim (_RimColor black adds nothing).
    The shaded side has no tint of its own (the shader lights the picture, with no shadow colour), so the written shadow colour is white."""
    key = (cab_of(mo.assets_file.name), mo.path_id, renderer)
    if key in cache:
        return cache[key]
    own = {k: v for k, v in mt['m_SavedProperties']['m_Floats']}
    flo = dict(shader.floats, **own)
    colours = dict(shader.colours, **{k: (v['r'], v['g'], v['b'], v['a']) for k, v in mt['m_SavedProperties']['m_Colors']})
    keywords = (mt.get('m_ShaderKeywords') or '').split()
    if keywords:
        raise ValueError('%s: keywords %s: only the plain Standard pass (no keyword) is read' % (name, keywords))
    wrong = {k: flo.get(k) for k, want in DELPHIS_OPAQUE.items() if flo.get(k) != want}
    if wrong:
        raise ValueError('%s: %s: only an opaque, plainly lit material with no emission is read' % (name, wrong))
    for prop in DELPHIS_UNBOUND:
        if (_tex_env(mt, prop) or {}).get('m_Texture', {}).get('m_PathID'):
            raise ValueError('%s: it binds a %s picture, which is not read' % (name, prop))
    if tuple(colours['_Color']) != (1.0, 1.0, 1.0, 1.0):
        raise ValueError('%s: _Color %r: only white (the picture as it is) is read' % (name, colours['_Color']))
    if tuple(colours['_RimColor'][:3]) != (0.0, 0.0, 0.0):
        raise ValueError('%s: _RimColor %r: only black (no rim) is read' % (name, colours['_RimColor']))
    got = _read_tex(B, mo, mt, '_MainTex')
    if got is None:
        raise ValueError('%s: it binds no _MainTex picture' % name)
    tex, img, te = got
    cs, ct = (te['m_Scale']['x'], te['m_Scale']['y']), (te['m_Offset']['x'], te['m_Offset']['y'])
    uvs = [(u * cs[0] + ct[0], 1.0 - (v * cs[1] + ct[1])) for u, v in raw_uv]
    complex_bound = bool((_tex_env(mt, '_ComplexTex') or {}).get('m_Texture', {}).get('m_PathID'))
    report.append(dict(renderer=renderer, material=name, shader=shader.name, picture=tex.m_Name, size=list(img.size), uv_scale=list(cs),
                       uv_offset=list(ct), animated=[], written='OPAQUE', shading=[], unity_render_queue=mt['m_CustomRenderQueue'], double_sided=False,
                       not_carried=['_ComplexTex specular (G) and ambient occlusion (B)'] if complex_bound else []))
    lg_colours = dict(colours, _ConstantColorSd0=(1.0, 1.0, 1.0, 1.0))
    out = dict(name=name, png=_png(img), wrap=_gl_wrap(tex), double=False, alpha='OPAQUE', blend=None, alpha_factor=1.0, shader=shader.name,
               colours=lg_colours, shade_pngs={})
    cache[key] = (out, uvs)
    return cache[key]


KIND_FOLDERS = ('common', 'battle', 'field', os.path.join('battle', 'animations'), os.path.join('field', 'animations'))


def roles_in_files(clip_names, roles, owners):
    """{role: file} for each role in `roles` that has a clip (any of its codes, bdsp_clips.ROLES) among clip_names ({file: [clip names]}), the first
    file in order. Only clips made for one of `owners` (bdsp_clips.clip_owner, e.g. 'pm0351_12_00') count: the kind's other forms keep their own
    clips in the same folders (Castform's pm0351_11..14), and those are not this model's. Empty when no file holds one."""
    codes = {c: r for r, cs in bc.ROLES if r in roles for c in cs}
    found = {}
    for path in sorted(clip_names):
        for n in clip_names[path]:
            if bc.clip_owner(n) in owners and bc.clip_code(n) in codes:
                found.setdefault(codes[bc.clip_code(n)], path)
    return found


def role_clips_elsewhere(base, mons_no, loaded, roles, owners):
    """{role: file} for each role in `roles` whose clip, made for one of `owners`, is in one of the kind's own files (`pmNNNN_*` in the
    KIND_FOLDERS) that is not among `loaded`. Empty when the kind's files hold no such clip: the role is missing in the game's own files."""
    if not roles:
        return {}
    names = {os.path.relpath(p, base): clip_names_of(p) for p in kind_files(base, mons_no, loaded)}
    return roles_in_files(names, roles, owners)


_CLIP_NAMES = {}


def clip_names_of(path):
    """The names of the clips a file holds (read once per run: a look that lacks a clip asks every other file of its kind, and the next look asks again;
    Unown's 28 letters make 56 such looks)."""
    if path not in _CLIP_NAMES:
        _CLIP_NAMES[path] = [o.peek_name() for o in Bundles([path]).env.objects if o.type.name == 'AnimationClip']
    return _CLIP_NAMES[path]


def submesh_draws(renderer, submeshes, materials):
    """Unity draws submesh i with material i (Renderer.sharedMaterials). Returns (the submesh indices drawn, a note for each one not drawn: a submesh
    past the last material). A material past the last submesh draws the last submesh again over itself, a second pass the glTF cannot hold:
    that raises, named."""
    if materials > submeshes:
        raise ValueError('%s: %d materials on %d submeshes: Unity draws its last submesh again with the extra ones' % (renderer, materials, submeshes))
    return list(range(materials)), ['%s: submesh %d has no material, so Unity does not draw it' % (renderer, i) for i in range(materials, submeshes)]


def visibility_nodes(trs, idle0):
    """{renderer name: x of its CusAnimVis_<renderer> node at the idle's first frame}, for the nodes the idle clip keys. A node the idle does
    not key does not hide its renderer: GARDEVOIR (282) and ROSELIA (315) have every renderer's node at x -0.01 in its own Transform and none
    keyed by their idles, and the game draws them whole; read as hidden, they were written with nothing shown (0.20.0, the switch-on's
    measure found no shown mesh). Every such node of the game hangs straight under the prefab's root (a survey of kinds 152-386, 12-08); one
    anywhere else raises."""
    vis = {}
    for pid, t in trs.items():
        if not t['name'].startswith('CusAnimVis_'):
            continue
        parent = t['parent']
        if parent is None or trs[parent]['parent'] is not None:
            raise ValueError('%s: a visibility node that is not a child of the prefab\'s root' % br.tpath(trs, pid))
        keyed = idle0.get(bc.crc_path(t['name']), {}).get('pos')
        if keyed is not None:
            vis[t['name'][len('CusAnimVis_'):]] = keyed[0]
    return vis


def prefab_context(romfs, B, cab, trs, idle0):
    """What the materials and meshes of the prefab in bundle `cab` are read with (read_meshes' ctx), at the first frame of its resting clip
    `idle0`: cn (its material animation nodes), idle0, shaders (shader_table) and hidden (the renderers its visibility nodes hide)."""
    # The material animation at the idle's first frame (BD-21): each property's CusAnimMat node, named by its GameObject in the prefab's
    # mCustomNodeMaterials.
    tr_of_go = {t['go']: pid for pid, t in trs.items()}
    cn = {}
    for o in B.of_type('MonoBehaviour'):
        if cab_of(o.assets_file.name) != cab:
            continue
        for e in B.typetree(o).get('mCustomNodeMaterials') or []:
            mo_ = B.ref(o, e['mp']['mat'])
            if mo_ is None:
                raise ValueError('mCustomNodeMaterials names a material in a bundle that is not loaded')
            mname = B.typetree(mo_)['m_Name']
            for prop in e.get('cnProperties') or []:
                go = B.ref(o, prop['bone'])
                if go is None or go.type.name != 'GameObject' or cab_of(go.assets_file.name) != cab or go.path_id not in tr_of_go:
                    raise ValueError('%s: the node of its animated %s is not a GameObject of the prefab' % (mname, prop['propertyName']))
                pid = tr_of_go[go.path_id]
                cn.setdefault((cab_of(mo_.assets_file.name), mo_.path_id), {})[prop['propertyName']] = (
                    bc.crc_path(br.tpath(trs, pid)), (prop['baseUV']['x'], prop['baseUV']['y']), trs[pid]['t'], prop['pType'])
    hidden = ey.hidden_renderers(visibility_nodes(trs, idle0))
    return dict(cn=cn, idle0=idle0, shaders=shader_table(romfs), hidden=hidden)


def _geometry(B, mo, rname, bones, sk, MeshHandler):
    """One mesh object turned for the glTF: (mesh, handler, bone indices, bone weights, positions, normals, UVs, joints, weights, inverse bind).
    The part of read_meshes that does not depend on a look's pictures; it raises what read_meshes always raised."""
    mesh = mo.read()
    mtt = B.typetree(mo)
    h = MeshHandler(mesh)
    h.process()
    if any(b not in sk.node_of for b in bones):
        raise ValueError('%s: a bone outside the Origin tree' % rname)
    n = h.m_VertexCount
    lacking = [what for what, have in (('normals', h.m_Normals), ('UVs', h.m_UV0)) if n and not have]
    if lacking:
        raise ValueError('%s: the mesh holds no %s' % (rname, ', '.join(lacking)))
    if n and not h.m_BoneIndices:
        raise ValueError('%s: the mesh holds no bone indices' % rname)
    if n and not h.m_BoneWeights:
        # one bone index a vertex and no weight channel (HERACROSS's wings, the balls' halves): each vertex follows its bone in full
        bi, bw = one_bone_skin(rname, h.m_BoneIndices, len(bones))
    else:
        bi, bw = h.m_BoneIndices, h.m_BoneWeights
    pos = [br.convert_vertex(v) for v in h.m_Vertices]
    nrm = [br.convert_vertex(br.unit(v)) for v in h.m_Normals]
    uv = [(u[0], 1.0 - u[1]) for u in h.m_UV0]
    joints, weights = zip(*[br.normalise_weights(i, w) for i, w in zip(bi, bw)]) if n else ((), ())
    ib = [[[bp['e%d%d' % (i, j)] for j in range(4)] for i in range(4)] for bp in mtt['m_BindPose']]
    return mesh, h, bi, bw, pos, nrm, uv, joints, weights, ib


def read_meshes(B, cab, sk, ctx, report, geometry=None, material_reader=None):
    """The skinned meshes of the prefab in bundle `cab` and their materials, as bdsp_reader.write_model takes them: (meshes, materials).
    A Pokemon's (read_kind) and a ball's (bdsp_balls.read_ball) are read alike. ctx: cn (custom node materials), idle0 (the idle's first
    frame), shaders (shader_table), hidden (the renderers the idle hides). report: materials and undrawn_submeshes lists, added to.
    geometry: None, or a dict a kind's looks share (read_kind's `shared`): the vertices of a mesh object are turned once for all the looks that
    draw it with the same skeleton, and only the materials (the pictures) are read again for each look."""
    _, MeshHandler = _unitypy()
    cache, materials, mat_index = {}, [], {}
    meshes = []
    for ro in [o for o in B.of_type('SkinnedMeshRenderer') if cab_of(o.assets_file.name) == cab]:
        r = B.typetree(ro)
        rname = B.typetree(B.ref(ro, r['m_GameObject']))['m_Name']
        mo = B.ref(ro, r['m_Mesh'])
        if mo is None:
            raise ValueError('%s: its mesh is in a bundle that is not loaded' % rname)
        bones = [b['m_PathID'] for b in r['m_Bones']]
        gkey = (cab_of(mo.assets_file.name), mo.path_id, rname, tuple(bones))
        if geometry is not None and gkey in geometry:
            mesh, h, bi, bw, pos, nrm, uv, joints, weights, ib = geometry[gkey]
            n = h.m_VertexCount
        else:
            mesh, h, bi, bw, pos, nrm, uv, joints, weights, ib = _geometry(B, mo, rname, bones, sk, MeshHandler)
            n = h.m_VertexCount
            if geometry is not None:
                geometry[gkey] = (mesh, h, bi, bw, pos, nrm, uv, joints, weights, ib)
        raw_uv = list(h.m_UV0)
        raw_uv1 = list(h.m_UV1) if h.m_UV1 else None
        step = 2 if h.m_Use16BitIndices else 4
        prims = []
        refs = r['m_Materials']
        drawn, undrawn = submesh_draws(rname, len(mesh.m_SubMeshes), len(refs))
        report['undrawn_submeshes'] += undrawn
        for si in drawn:
            sm = mesh.m_SubMeshes[si]
            if sm.indexCount % 3:
                raise ValueError('%s: submesh %d holds %d indices, not whole triangles' % (rname, si, sm.indexCount))
            first = sm.firstByte // step
            idx = [h.m_IndexBuffer[first + k] + sm.baseVertex for k in range(sm.indexCount)]
            raw_tris = [(idx[k], idx[k + 1], idx[k + 2]) for k in range(0, len(idx) - 2, 3)]
            got = (material_reader or _material)(B, ro, refs[si], cache, report['materials'], rname, ctx, raw_uv, raw_uv1, raw_tris)
            if got is None:
                continue
            m, own = got
            if id(m) not in mat_index:
                mat_index[id(m)] = len(materials)
                materials.append(m)
            prims.append((br.convert_triangles(raw_tris), mat_index[id(m)], own))
        if not prims:
            continue
        meshes.append(dict(name=rname, pos=pos, nrm=nrm, uv=uv, joints=list(joints), weights=list(weights),
                           skin_nodes=[sk.node_of[b] for b in bones], ibm=ib, prims=prims, hidden=rname in ctx['hidden']))
    return meshes, materials


def one_bone_skin(rname, indices, nbones):
    """The skin of a mesh that holds one bone index per vertex and no bone weights (HERACROSS, pm0214: its four wing pieces, their four
    (Depth) copies and BodyBSkin). The mesh names each vertex's bone and nothing else: every wing vertex the piece's one feeler-C bone;
    BodyBSkin's 203 vertices of the left half its bone 0, LFeelerB, and its 203 of the right half and the middle line its bone 1, RFeelerB. The
    vertices are in the model's space at the rest pose, starting at those bones' rest positions (their inverse bind poses). So each vertex
    is held whole (weight 1) by the bone its index names, through that bone's bind pose. A vertex with more than one index (its weights
    unknown), or an index past the renderer's bones, stops the kind, named. Returns ([joints], [weights]) per vertex in the mesh's own form."""
    joints = []
    for v, ix in enumerate(indices):
        ix = tuple(ix)
        if len(ix) != 1:
            raise ValueError('%s: vertex %d names %d bones and the mesh holds no bone weights' % (rname, v, len(ix)))
        if not 0 <= ix[0] < nbones:
            raise ValueError('%s: vertex %d names bone %d of %d' % (rname, v, ix[0], nbones))
        joints.append((ix[0], 0, 0, 0))
    return joints, [(1.0, 0.0, 0.0, 0.0)] * len(joints)


def read_kind(romfs, row, shared=None):
    """Reads one kind (a catalog row) into (skeleton, meshes, materials, clips, report). See bdsp_reader.write_model.
    shared: None, or a dict that the looks of one variant hand to each other (bdsp_import.make_variant). A look that finds the same clip objects in
    the same files, and the same transforms in its prefab, takes the clips, the role choice and the skeleton of the look read before it, and the
    vertices of the meshes it draws with that skeleton; its pictures and materials are read again. A look that differs in any of these is read whole."""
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
    field = Bundles([paths['field']]) if os.path.exists(paths['field']) else None
    while True:      # until a pass finds no file that holds a missing bundle (dependency_files never returns a loaded file, so it ends)
        missing = missing_cabs_of(B, field) if field is not None else B.missing_cabs()      # the files and the field prefab, the prefab loaded once
        more = dependency_files(base, row['MonsNo'], missing, files) or declared_dependency_files(os.path.dirname(os.path.dirname(base)), B, files)
        if not more:
            break
        files += more
        B = Bundles(files)
    animators = {cab_of(o.assets_file.name) for o in B.of_type('Animator')} & bundle_cabs(paths['battle'])
    if len(animators) != 1:
        raise ValueError('%s: the battle prefab holds %d Animators' % (row['AssetBundleName'], len(animators)))
    battle_cab = animators.pop()
    trs = transforms(B, battle_cab)
    # The clips first: Origin's scale in them is the rest scale (BD-5).
    own = {paths[k] for k in ('battle', 'field', 'common_colour')}
    ckey = (tuple(sorted((cab_of(o.assets_file.name), o.path_id) for o in B.of_type('AnimationClip'))), tuple(sorted(f for f in files if f not in own)))
    hit = shared.get('clips') if shared is not None else None
    if hit is not None and hit['key'] == ckey and hit['trs'] == trs:
        chosen, missing, idle0, sk, eye, mouth, roar = hit['chosen'], hit['missing'], hit['idle0'], hit['sk'], hit['eye'], hit['mouth'], hit['roar']
        geometry = shared.setdefault('geometry', {})
    else:
        # The names first, then only the clips a role picks are decoded (about nine of a kind's many): the names come from the type tree, which
        # the reader holds already; the last clip of a code wins, as when all were decoded.
        codes = {}
        owners = set()
        for o in B.of_type('AnimationClip'):
            name = B.typetree(o)['m_Name']
            codes[bc.clip_code(name)] = o
            owners.add(bc.clip_owner(name))
        picked, missing = bc.pick_roles(codes)
        chosen = {role: (code, bc.Clip(B.typetree(o))) for role, (code, o) in picked.items()}
        eye = bc.Clip(B.typetree(codes['eye01'])) if 'eye01' in codes else None      # BD-26: which cell is the shut eye
        mouth = bc.Clip(B.typetree(codes['mouth01'])) if 'mouth01' in codes else None
        roar = bc.Clip(B.typetree(codes['ba02_roar01'])) if 'ba02_roar01' in codes else None      # the cry's mouth
        # A role with no clip is the game's own only if no file of the kind holds a clip of its codes made for this model: one that does is a clip
        # not found, and fails the kind. Another form's clip (same folders, another owner) is not this model's.
        elsewhere = role_clips_elsewhere(base, row['MonsNo'], files, missing, owners)
        if elsewhere:
            raise ValueError('clips for %s are in files that were not loaded: %s' % (', '.join(sorted(elsewhere)), '; '.join('%s in %s' % kv for kv in sorted(elsewhere.items()))))
        if 'Idle' not in chosen:
            raise ValueError('%s: no idle clip, the rest pose of the materials and visibility nodes' % row['AssetBundleName'])
        origin_hash = bc.crc_path(br.SKELETON_ROOT)
        idle = chosen['Idle'][1]
        idle0 = idle.sample(idle.start)
        sk = br.Skeleton(trs, idle0.get(origin_hash, {}).get('scale'))
        geometry = None
        if shared is not None:
            shared['clips'] = dict(key=ckey, trs=trs, chosen=chosen, missing=missing, idle0=idle0, sk=sk, eye=eye, mouth=mouth, roar=roar)
            shared['geometry'] = geometry = {}
    ctx = dict(prefab_context(romfs, B, battle_cab, trs, idle0), eye=eye, mouth=mouth, roar=roar,
               clips={role: clip for role, (code, clip) in chosen.items()})
    report = dict(kind=row['MonsNo'], bundle=row['AssetBundleName'], missing_roles=missing, materials=[], undrawn_submeshes=[])
    meshes, materials = read_meshes(B, battle_cab, sk, ctx, report, geometry)
    report['face_clips'] = face_clips(materials)
    return sk, meshes, materials, chosen, report


def face_clips(materials):
    """How many of a kind's motions move a face (the report's line)."""
    return len({clip for m in materials if m.get('face') for clip in m['face']['tracks']})
