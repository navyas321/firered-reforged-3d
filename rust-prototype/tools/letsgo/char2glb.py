"""Let's Go trainer pack (bin/archive/chara/data/tr/*.gfpak) -> skinned .glb with real clips.

usage: char2glb.py <pack.gfpak> <out.glb> [--scale 0.01]
Clips Idle / Walk / Run are found by motion: Walk/Run are the field loops whose
Origin travels forward (Run the faster), Idle is the still loop stored just before
Walk. Forward root travel is removed so the slice moves the character itself.
"""
import sys, os, math, struct, json
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfpak, gfbmdl, gfbanm, bntx
from gf2glb import GLB, quat_xyz, decode_vertices, tex_name

KIND_CHAR, KIND_FIRE, KIND_GAS = 8, 9, 10

def gas_extras(g, m, mat, texdir, tex_of):
    """The gas of Gastly, Koffing and Weezing (BL-2931 E2, D-82 X-1 to X-3). Let's Go draws it in two
    passes: a smoke-mask mesh (PokeSmokeMaskShader1) alpha-tests its mask atlas of wisps or puffs into a
    stencil, and a fire-core mesh (PokeFireCoreShader1, the same MatLinkID) fills that stencil with two
    smoke textures between a base and a layer colour. The game draws the mask mesh itself in the gas
    style (src/letsgo_material.rs, KIND_GAS): the mask as soft see-through edges, the fill's smoke
    texture in two layers at its two UV scales, its colours. The fill meshes stay out (they only fill
    the stencil). None when no fill material goes with it."""
    link = mat['values'].get('MatLinkID')
    cores = [x for x in m['materials'] if (x['shader'] or '').startswith('PokeFireCore')]
    core = next((x for x in cores if x['values'].get('MatLinkID') == link), cores[0] if cores else None)
    if core is None:
        return None
    c, v = core['colors'], core['values']
    col = lambda k, d: list(c.get(k, d))
    return dict(kind=KIND_GAS, shader=mat['shader'], tex=[-1, -1, tex_of(mat, 'Mask0Texture'), -1, tex_of(core, 'Blend0Tex'), tex_of(core, 'Blend1Tex')],
                cloud=-1, discard=0.0, blend5=False, side_uv=0, rim=[0, 0, 0],
                # base/deep: the first colour pair (BaseColor0, LayerColor0); shadow/rim_color carry the second.
                base_color=col('BaseColor0', (0.2, 0.1, 0.25)), deep_color=col('LayerColor0', (0.3, 0.2, 0.35)),
                shadow=col('BaseColor1', (0.2, 0.1, 0.25)), rim_color=col('LayerColor1', (0.3, 0.2, 0.35)),
                scroll=[v.get('Blend0UVScaleU', 2.0), v.get('Blend0UVScaleV', 1.0), v.get('Blend1UVScaleU', 4.0), v.get('Blend1UVScaleV', 2.0), 0, 0, 0, 0])

def char_extras(g, m, mat, texdir, base_tex):
    """Let's Go character / Pokemon shading for src/letsgo_material.rs (None = skip the primitive)."""
    shader = mat['shader'] or ''
    def tex_of(mm, sampler):
        t = tex_name(m, mm, sampler)
        if not t or t.startswith('dummy'): return -1
        path = os.path.join(texdir, t + '.png')
        return g.wrapped(g.image(path), mm.get('wraps', {}).get(sampler)) if os.path.exists(path) else -1
    tex = lambda sampler: tex_of(mat, sampler)
    gas_model = any((x['shader'] or '').startswith('PokeSmokeMask') for x in m['materials'])
    if shader.startswith('PokeSmokeMask'):
        return gas_extras(g, m, mat, texdir, tex_of)
    if shader.startswith('PokeFireMask'):
        return None   # a flame's stencil-only pass
    if shader.startswith('PokeFireCore') and gas_model:
        # The gas's fill pass: drawn through the mask mesh instead (gas_extras).
        return None
    c = mat['colors']
    if shader.startswith('PokeFireCore'):
        return dict(kind=KIND_FIRE, shader=shader, tex=[tex('Blend0Tex'), tex('Blend1Tex'), tex('LerpTex'), -1, -1, -1], cloud=-1,
                    discard=0.0, blend5=True, side_uv=0, rim=[0, 0, 0], shadow=[1, 1, 1], rim_color=[0, 0, 0],
                    base_color=list(c.get('BaseColor0', (1, 0.1, 0))), deep_color=list(c.get('LayerColor0', (1, 0.6, 0))), scroll=[0] * 8)
    base = g.image(os.path.join(texdir, base_tex + '.png')) if base_tex and os.path.exists(os.path.join(texdir, base_tex + '.png')) else -1
    base = g.wrapped(base, mat.get('wraps', {}).get('L0ColTex') or mat.get('wraps', {}).get('Col0Tex'))
    return dict(kind=KIND_CHAR, shader=shader, tex=[base, tex('ColSdw0Tex'), tex('AmbientTex'), tex('LightTblTex'), -1, -1], cloud=-1,
                discard=0.0, blend5=False, side_uv=0, rim=[0.55, 1.0, 0.35], shadow=list(c.get('ShadowColor', (0.5, 0.5, 0.5))),
                rim_color=list(c.get('RimColor', (1, 1, 1))), base_color=[1, 1, 1],
                deep_color=list(c.get('DeepShadowColor', (0.49, 0.52, 0.7))), scroll=[0] * 8)

def flame_texture(m, mat, texdir):
    """Let's Go draws a Pokemon's flame (Charmander's tail and the like) with a fire shader over a
    grey mask that the game has no counterpart for, so the flame mesh came out as a flat white
    shape (BL-2920). Bake the mask into a flame picture instead: the material's outer colour at the
    edge, its inner colour toward the core, the mask as transparency. Returns the PNG path or None."""
    from PIL import Image
    mask_name = next((tex_name(m, mat, s) for s in ('Blend0Tex', 'Blend1Tex', 'LerpTex') if tex_name(m, mat, s)), None)
    if not mask_name or mask_name.startswith('dummy'):
        return None
    src = os.path.join(texdir, mask_name + '.png')
    if not os.path.exists(src):
        return None
    path = os.path.join(texdir, mask_name + '__flame.png')
    if not os.path.exists(path):
        c = mat['colors']
        outer = np.array(c.get('BaseColor0', (1.0, 0.25, 0.0))[:3], dtype=np.float32)
        inner = np.array(c.get('LayerColor0', (1.0, 0.8, 0.2))[:3], dtype=np.float32)
        a = np.asarray(Image.open(src).convert('L'), dtype=np.float32) / 255.0
        rgb = outer[None, None, :] * (1.0 - a[..., None]) + inner[None, None, :] * a[..., None]
        rgba = np.dstack([np.clip(rgb, 0, 1), np.clip(a * 1.15, 0, 1)])
        Image.fromarray((rgba * 255).astype(np.uint8), 'RGBA').save(path)
    return path

def sample(keys, frame):
    """A clip channel at `frame`: the first key when frame is None, else linear between the keys
    around it (rotations renormalised), held before the first and after the last key."""
    if not keys:
        return None
    keys = sorted(keys, key=lambda k: k[0])
    if frame is None or frame <= keys[0][0]:
        return tuple(keys[0][1])
    for (f0, v0), (f1, v1) in zip(keys, keys[1:]):
        if f0 <= frame <= f1:
            t = 0.0 if f1 == f0 else (frame - f0) / (f1 - f0)
            v = [a + (b - a) * t for a, b in zip(v0, v1)]
            if len(v) == 4:
                if sum(a * b for a, b in zip(v0, v1)) < 0:   # shortest way round
                    v = [a - (b + a) * t for a, b in zip(v0, v1)]
                l = math.sqrt(sum(x * x for x in v)) or 1.0
                v = [x / l for x in v]
            return tuple(v)
    return tuple(keys[-1][1])

def posed(pos, cols, bones, bind, ibm, skin_list, anim, frame=None):
    """Vertex positions skinned to `frame` of `anim` (its first key when None; bones the clip does not
    move keep their bind transform), with the same joints, weights and inverse bind matrices the GLB gets."""
    local = []
    for i, b in enumerate(bones):
        t, q, sc = bind[i]
        tr = anim['bones'].get(b['name'])
        if tr:
            t, q, sc = sample(tr['trans'], frame) or t, sample(tr['rot'], frame) or q, sample(tr['scale'], frame) or sc
        local.append(trs_matrix(t, q, sc))
    world = [None] * len(bones)
    def w(i):
        if world[i] is None:
            par = bones[i]['parent']
            world[i] = (w(par) @ local[i]) if 0 <= par < len(bones) and par != i else local[i]
        return world[i]
    skin = np.stack([w(i) @ ibm[i] for i in range(len(bones))])
    joints = np.array([[skin_list[k] if k < len(skin_list) else 0 for k in ids] for ids in cols[11]])
    weights = np.array(cols[12], dtype=np.float64)
    weights /= np.maximum(weights.sum(axis=1, keepdims=True), 1e-9)
    homog = np.hstack([pos, np.ones((len(pos), 1))])
    out = np.zeros_like(homog)
    for k in range(joints.shape[1]):
        out += weights[:, k, None] * np.einsum('nij,nj->ni', skin[joints[:, k]], homog)
    return out[:, :3]

def trs_matrix(t, q, s):
    x, y, z, w = q
    r = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                  [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                  [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
    m = np.eye(4)
    m[:3, :3] = r * np.array(s)[None, :]
    m[:3, 3] = t
    return m

def find_clips(anims):
    """anims: [(file index, parsed)] -> dict Idle/Walk/Run -> parsed."""
    def travel(a):
        tr = (a['bones'].get('Origin') or {}).get('trans')
        if not tr or len(tr) < 2: return 0.0
        (x0, _, z0), (x1, _, z1) = tr[0][1], tr[-1][1]
        return math.hypot(x1 - x0, z1 - z0) / max(1, a['frames'] - 1) * a['fps']
    moving = [(travel(a), i, a) for i, a in anims if travel(a) > 1.0]
    moving.sort(key=lambda v: v[0])
    if len(moving) < 2:
        raise ValueError('no walk/run loops found')
    walk, run = moving[0], moving[-1]
    before = [(i, a) for i, a in anims if i < walk[1] and travel(a) < 1.0 and a['frames'] >= 40]
    idle = max(before, key=lambda v: v[0])[1] if before else anims[0][1]
    return dict(Idle=(idle, 0.0), Walk=(walk[2], walk[0]), Run=(run[2], run[0]))

def layered(texdir, base, top):
    """Pokemon eyes: the iris layer (LyCol0Tex) sits over the sclera colour map."""
    from PIL import Image
    name = '%s__%s' % (base, top)
    path = os.path.join(texdir, name + '.png')
    if not os.path.exists(path):
        b = Image.open(os.path.join(texdir, base + '.png')).convert('RGBA')
        l = Image.open(os.path.join(texdir, top + '.png')).convert('RGBA').resize(b.size)
        Image.alpha_composite(b, l).save(path)
    return name

def iris_baked(texdir, base, iris, mat, raw_uv, flip_v):
    """Pokemon eyes (owner, 0.7.0: "why doesn't bulbasaur have eyes"): Let's Go multiplies the iris layer
    (LyCol0Tex, opaque on white) over the eye's colour map, at its own UV transform of the same UVs
    (Layer1UVScale / Layer1UVTranslate). Baked here into this material's own copy of the colour map, over
    the texels its eye triangles use, so the eye is drawn with its iris without a second texture layer."""
    from PIL import Image
    v = mat['values']
    cs = (v.get('ColorUVScaleU', 1.0), v.get('ColorUVScaleV', 1.0))
    ct = (v.get('ColorUVTranslateU', 0.0), v.get('ColorUVTranslateV', 0.0))
    ls = (v.get('Layer1UVScaleU', 1.0), v.get('Layer1UVScaleV', 1.0))
    lt = (v.get('Layer1UVTranslateU', 0.0), v.get('Layer1UVTranslateV', 0.0))
    name = '%s__%s__%s' % (base, iris, mat['name'])
    path = os.path.join(texdir, name + '.png')
    col = Image.open(os.path.join(texdir, base + '.png')).convert('RGBA')
    lay = Image.open(os.path.join(texdir, iris + '.png')).convert('RGBA')
    W, H = col.size
    lw, lh = lay.size
    lo = [min(uv[k] for uv in raw_uv) for k in (0, 1)]
    hi = [max(uv[k] for uv in raw_uv) for k in (0, 1)]
    cpx, lpx = col.load(), lay.load()

    def raws(a, k):
        # Every raw coordinate inside this eye's range that the colour map's repeat brings to `a`.
        out = []
        for i in range(-16, 17):
            r = (a + i - ct[k]) / cs[k]
            if lo[k] - 1e-3 <= r <= hi[k] + 1e-3:
                out.append(r)
        return out[:1]
    # The iris itself in its layer: what is not white there.
    ink = [(x, y) for y in range(lh) for x in range(lw) if min(lpx[x, y][:3]) < 230]
    if ink:
        ix0, ix1 = min(x for x, _ in ink), max(x for x, _ in ink)
        iy0, iy1 = min(y for _, y in ink), max(y for _, y in ink)
        icx, icy = (ix0 + ix1) / 2, (iy0 + iy1) / 2
        # Every frame of the eye atlas (square cells, as many across as the colour transform repeats): Let's Go
        # moves the iris by an animated offset and picks the frame by animation, so each frame with an open
        # eye gets the iris in the middle of its white, as tall as the white, multiplied over the white only.
        side = max(1, int(round(W / max(1.0, cs[0]))))
        for cy0 in range(0, H, side):
            for cx0 in range(0, W, side):
                white = [(x, y) for y in range(cy0, min(H, cy0 + side)) for x in range(cx0, min(W, cx0 + side))
                         if min(cpx[x, y][:3]) > 215]
                if len(white) < 20:
                    continue
                wx0, wx1 = min(x for x, _ in white), max(x for x, _ in white)
                wy0, wy1 = min(y for _, y in white), max(y for _, y in white)
                k = (wy1 - wy0 + 1) / (iy1 - iy0 + 1)
                cx, cy = (wx0 + wx1) / 2, (wy0 + wy1) / 2
                for x, y in white:
                    lx, ly = int(icx + (x - cx) / k), int(icy + (y - cy) / k)
                    if 0 <= lx < lw and 0 <= ly < lh:
                        ir, ig, ib, _ = lpx[lx, ly]
                        r, g_, b_, a_ = cpx[x, y]
                        cpx[x, y] = (r * ir // 255, g_ * ig // 255, b_ * ib // 255, a_)
    col.save(path)
    return name

def travel_speed(a):
    tr = (a['bones'].get('Origin') or {}).get('trans')
    if not tr or len(tr) < 2: return 0.0
    (x0, _, z0), (x1, _, z1) = tr[0][1], tr[-1][1]
    return math.hypot(x1 - x0, z1 - z0) / max(1, a['frames'] - 1) * a['fps']

def convert(pack, out, scale=0.01, texdir=None, clips=None, target_height=None, flip_v=True, size_rule=None, walk_floor_pct=None):
    """clips: optional {glTF clip name: parsed gfbanm}; default finds trainer Idle/Walk/Run.
    target_height: optional height in tiles; overrides scale (used for battle previews).
    size_rule: optional function from the native height (metres at `scale`, first Idle frame, whole
    body) to the height to draw; overrides target_height (decision D-33).
    walk_floor_pct: optional percentile for the walk's lowest point instead of the single lowest vertex,
    for a kind on the override list (D-38: Grimer hides its slime drips under the floor while walking)."""
    files = gfpak.read(pack)
    texdir = texdir or os.path.join(os.path.dirname(os.path.abspath(__file__)), 'work', 'tex', os.path.basename(pack)[:-6])
    if not os.path.isdir(texdir):
        for _, d in files:
            if d[:4] == b'BNTX': bntx.export(d, texdir)
    # Pokemon packs hold the normal and the shiny (_rare) model: take the normal one.
    cands = [gfbmdl.load(d) for _, d in files if d[:4] == b'\x20\x00\x00\x00']
    m = min(cands, key=lambda c: (sum('_rare' in n for n in c['textures']), -len(c['meshes'])))
    anims = []
    for i, (_, d) in enumerate(files):
        if d[:4] == b'\x04\x00\x00\x00' and gfbanm.is_gfbanm(d):
            anims.append((i, gfbanm.load(d)))
    if clips is None:
        clips = find_clips(anims)
    else:
        clips = {k: (a, travel_speed(a)) for k, a in clips.items() if a is not None}
    g = GLB()
    bones = m['bones']
    bind = []
    for b in bones:
        q = quat_xyz(*b['rot'])
        node = dict(name=b['name'], translation=list(b['trans']), rotation=q, scale=list(b['scale']))
        g.j['nodes'].append(node)
        bind.append((tuple(b['trans']), tuple(q), tuple(b['scale'])))
    roots = []
    for i, b in enumerate(bones):
        p = b['parent']
        if 0 <= p < len(bones) and p != i:
            g.j['nodes'][p].setdefault('children', []).append(i)
        else:
            roots.append(i)
    world = [None] * len(bones)
    def w(i):
        if world[i] is None:
            loc = trs_matrix(*bind[i])
            p = bones[i]['parent']
            world[i] = (w(p) @ loc) if 0 <= p < len(bones) and p != i else loc
        return world[i]
    ibm = [np.linalg.inv(w(i)) for i in range(len(bones))]
    flat = [v for mtx in ibm for v in mtx.T.flatten()]   # column-major
    ibm_view = g.view(struct.pack('<%df' % len(flat), *flat))
    g.j['accessors'].append(dict(bufferView=ibm_view, componentType=5126, count=len(bones), type='MAT4'))
    g.j['skins'] = [dict(joints=list(range(len(bones))), inverseBindMatrices=len(g.j['accessors']) - 1, skeleton=roots[0])]
    skin_list = [i for i, b in enumerate(bones) if not b['rigid']]
    # Meshes Let's Go hides while idling are parts for special moves (Bulbasaur's vine whips, a second
    # set of wings for Pidgeotto and Pidgeot, Sandslash's rolled-up ball, Gengar's mask). The game does
    # not play visibility tracks yet: they stay in the file marked hidden (node extras lg_hidden), so a
    # later attack clip can show them, and are left out of every measure; drawn, Sandslash's ball sat
    # 0.6 m under the floor (D-36).
    idle_anim = (clips.get('Idle') or (None,))[0]
    hidden = {k for k, shown in (idle_anim or {}).get('visible', {}).items() if not shown}
    def kept(grp):
        return bones[grp['bone']]['name'] not in hidden
    mesh_nodes = []
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        pos = [tuple(v[:3]) for v in cols[0]]
        nrm = []
        for v in cols.get(1, [(0, 1, 0)] * n):
            l = math.sqrt(v[0] ** 2 + v[1] ** 2 + v[2] ** 2) or 1
            nrm.append((v[0] / l, v[1] / l, v[2] / l))
        uv = [(u[0], 1.0 - u[1] if flip_v else u[1]) for u in cols.get(3, [(0, 0)] * n)]   # trainer V runs bottom-up
        attrs = dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc(nrm, 'VEC3'), TEXCOORD_0=g.acc(uv, 'VEC2'))
        if 11 in cols and 12 in cols:
            joints, weights = [], []
            for ids, ws in zip(cols[11], cols[12]):
                ws = [x / 255.0 for x in ws]
                tot = sum(ws) or 1.0
                joints.append(tuple(skin_list[k] if k < len(skin_list) else 0 for k in ids))
                weights.append(tuple(x / tot for x in ws))
            jb = struct.pack('<%dH' % (4 * n), *[x for j in joints for x in j])
            jv = g.view(jb, 34962)
            g.j['accessors'].append(dict(bufferView=jv, componentType=5123, count=n, type='VEC4'))
            attrs['JOINTS_0'] = len(g.j['accessors']) - 1
            wb = struct.pack('<%df' % (4 * n), *[x for wt in weights for x in wt])
            wv = g.view(wb, 34962)
            g.j['accessors'].append(dict(bufferView=wv, componentType=5126, count=n, type='VEC4'))
            attrs['WEIGHTS_0'] = len(g.j['accessors']) - 1
        prims = []
        for poly in mesh['polys']:
            mat = m['materials'][poly['material']]
            tn = tex_name(m, mat, 'L0ColTex') or tex_name(m, mat, 'Col0Tex')
            layer = tex_name(m, mat, 'LyCol0Tex')
            # The iris layer has its own UV transform: baked into this eye's own copy of the colour map.
            if tn and layer and not layer.startswith('dummy') and os.path.exists(os.path.join(texdir, layer + '.png')) and 3 in cols:
                tn = iris_baked(texdir, tn, layer, mat, [cols[3][vx] for vx in set(poly['faces'])], flip_v)
            ex = char_extras(g, m, mat, texdir, tn)
            if ex is None:
                continue
            if ex['kind'] == KIND_GAS:
                # See-through, both faces, no colour map of its own (the shader samples the mask and smoke).
                mid = g.material(mat['name'], None, False, True, None, ex)
                g.j['materials'][mid]['alphaMode'] = 'BLEND'
            elif ex['kind'] == KIND_FIRE:
                flame = flame_texture(m, mat, texdir)
                if flame is None:
                    continue  # no mask to shape it: leave the flame out rather than draw a white shape
                mid = g.material(mat['name'], flame, False, True, None, ex)
                fm = g.j['materials'][mid]
                fm['alphaMode'] = 'BLEND'
                fm['emissiveFactor'] = [1.0, 0.85, 0.6]
                fm['emissiveTexture'] = fm['pbrMetallicRoughness']['baseColorTexture']
            else:
                # Cut-out surfaces (Grimer's and Muk's slime, Muk's eyes): Let's Go alpha-tests them. Drawn
                # opaque, the slime layer's clear texels covered the body almost black (look report, D-34).
                cut = mat['switches'].get('TextureAlphaTestEnable', False) or mat['switches'].get('DiscardEnable', False)
                mid = g.material(mat['name'], os.path.join(texdir, tn + '.png') if tn else None, cut, cut, None, ex)
                # The colour map's own wrap mode: Pokemon bodies mirror it across U (BL-2920).
                pbr = g.j['materials'][mid]['pbrMetallicRoughness']
                if 'baseColorTexture' in pbr:
                    wrap = mat.get('wraps', {}).get('L0ColTex') or mat.get('wraps', {}).get('Col0Tex')
                    pbr['baseColorTexture']['index'] = g.wrapped(pbr['baseColorTexture']['index'], wrap)
            pa = attrs
            su, sv = mat['values'].get('ColorUVScaleU', 1.0), mat['values'].get('ColorUVScaleV', 1.0)
            tu, tv = mat['values'].get('ColorUVTranslateU', 0.0), mat['values'].get('ColorUVTranslateV', 0.0)
            if (su, sv, tu, tv) != (1.0, 1.0, 0.0, 0.0):
                # Pokemon eyes select an atlas cell with a per-material UV transform (uv * scale + translate)
                raw = cols.get(3, [(0, 0)] * n)
                tuv = [(u[0] * su + tu, (u[1] * sv + tv)) for u in raw]
                tuv = [(u, 1.0 - v if flip_v else v) for u, v in tuv]
                pa = dict(attrs, TEXCOORD_0=g.acc(tuv, 'VEC2'))
            prims.append(dict(attributes=pa, indices=g.acc(poly['faces'], 'SCALAR', comp=5125, target=34963), material=mid))
        g.j['meshes'].append(dict(name=bones[grp['bone']]['name'], primitives=prims))
        node = dict(name='mesh_' + bones[grp['bone']]['name'], mesh=len(g.j['meshes']) - 1)
        if not kept(grp):
            node['extras'] = dict(lg_hidden=True)
        if 'JOINTS_0' in attrs: node['skin'] = 0
        g.j['nodes'].append(node)
        mesh_nodes.append(len(g.j['nodes']) - 1)
    native_m = None
    lift = 0.0
    unraised = 0.0
    walk_low = None
    walk_touch = None
    field_low = None
    idle_s = None
    float_m = 0.0
    check_m = []
    if clips.get('Idle') is not None:
        a = clips['Idle'][0]
        idle_s = round(max(1, a['frames'] - 1) / float(a['fps']), 4)
    if target_height or size_rule:
        # One height measure everywhere (D-34): the whole Pokemon (every PokeDefault mesh, not a flame,
        # gas or other effect; the largest mesh alone is not always the body) posed at every frame of
        # its Idle clip, and the median of those heights. The bind pose can be far off (Bulbasaur's vines
        # stand upright in it), one frame catches fliers at one point of the wing beat, and a few evenly
        # spaced frames can all land on the same phase (Golbat beats its wings four times per clip).
        idle = clips.get('Idle')
        def drawn(mat):
            sh = mat['shader'] or ''
            if sh.startswith('PokeFireMask') or sh.startswith('PokeSmokeMask'):
                return False
            gas = sh.startswith('PokeFireCore') and any((x['shader'] or '').startswith('PokeSmokeMask') for x in m['materials'])
            return not gas
        groups = []
        for grp in m['groups']:
            if not kept(grp):
                continue
            mesh = m['meshes'][grp['mesh']]
            mats = [m['materials'][q['material']] for q in mesh['polys']]
            body = any((x['shader'] or '').startswith('PokeDefault') for x in mats)
            shown = any(drawn(x) for x in mats)
            if not (body or shown):
                continue
            _, cols = decode_vertices(mesh)
            groups.append((np.array([v[:3] for v in cols[0]], dtype=np.float64), cols, body, shown))
        def pose(f):
            parts, every = [], []
            for pos, cols, body, shown in groups:
                if idle is not None and 11 in cols and 12 in cols:
                    pos = posed(pos, cols, bones, bind, ibm, skin_list, idle[0], f)
                if body:
                    parts.append(pos)
                if shown:
                    every.append(pos)
            body_pos = np.vstack(parts) if parts else np.zeros((1, 3))
            all_pos = np.vstack(every) if every else body_pos
            return body_pos, all_pos
        last = max(0, int(idle[0]['frames']) - 1) if idle is not None else 0
        step = max(1, -(-last // 90))   # every frame, or about 90 of a long clip
        frames = list(range(0, last + 1, step)) if idle is not None else [None]
        heights, lows = [], []
        for f in frames:
            pos, _ = pose(f)
            lo, hi = np.percentile(pos[:, 1], 0.5), np.percentile(pos[:, 1], 99.5)   # ignore stray verts
            heights.append(hi - lo)
            lows.append(pos[:, 1].min())   # the real lowest point, for the ground
        h = float(np.median(heights))
        native_m = h * scale
        if size_rule:
            target_height = size_rule(native_m)
        scale = target_height / max(1e-3, h)
        # Feet on the ground (D-34, D-36): a kind that usually stands below the floor (Persian's and
        # Arcanine's crouch) is raised so its usual lowest point (the median over the clip) is on it. Not
        # by the deepest moment: Muk squashes 18 cm into the floor for a moment of its idle, and raised by
        # that it hovered 22 cm the rest of the time. Raise only, and at most 10 cm: a part deeper than
        # that is usually meant to be underground, so the kind is left as it is and named in the report.
        # Kinds that stay above it (fliers, floaters) keep their Let's Go height.
        usual = float(np.median(lows))
        unraised = 0.0
        if usual < 0:
            if -usual * scale <= 0.10:
                lift = -usual * scale
            else:
                unraised = round(-usual * scale, 3)
        # How high it usually floats (0 for kinds on the ground), for framing the look report's pictures.
        float_m = round(max(0.0, usual * scale + lift), 3)
        # The field clips with the same raise (D-36): the usual lowest point of the walk and of the field
        # idle, metres above the floor (negative is under). Roaming Pokemon play these; feet sinking or
        # floating while roaming is where a player sees it.
        def usual_low(clip, touch=False, pct=None):
            last_f = max(0, int(clip['frames']) - 1)
            fstep = max(1, -(-last_f // 60))
            found = []
            for f in range(0, last_f + 1, fstep):
                parts = []
                for pos, cols, body, _ in groups:
                    if body:
                        parts.append(posed(pos, cols, bones, bind, ibm, skin_list, clip, f) if (11 in cols and 12 in cols) else pos)
                if parts:
                    ys = np.vstack(parts)[:, 1]
                    found.append(np.percentile(ys, pct) if pct else ys.min())
            if not found:
                return None
            return round(float(min(found) if touch else np.median(found)) * scale + lift, 3)
        if clips.get('Walk') is not None:
            walk_low = usual_low(clips['Walk'][0], pct=walk_floor_pct)
            walk_touch = usual_low(clips['Walk'][0], touch=True, pct=walk_floor_pct)
        if clips.get('FieldIdle') is not None:
            field_low = usual_low(clips['FieldIdle'][0])
        # The look report's check (D-34): everything the game draws (flames too), at nine moments an
        # eighth of the Idle clip apart; the sheet holds the pose at the same moments.
        for i in range(9):
            _, every = pose(i * last / 8 if idle is not None else None)
            check_m.append(round(float(every[:, 1].max() - every[:, 1].min()) * scale, 3))
    root = dict(name='letsgo_char', scale=[scale] * 3, children=roots + mesh_nodes)
    if lift > 0:
        root['translation'] = [0.0, lift, 0.0]
    g.j['nodes'].append(root)
    g.j['scenes'][0]['nodes'] = [len(g.j['nodes']) - 1]
    index = {b['name']: i for i, b in enumerate(bones)}
    g.j['animations'] = []
    for name, (a, _) in clips.items():
        chans, samps = [], []
        fps = float(a['fps'])
        for bname, tr in a['bones'].items():
            if bname not in index: continue
            ni = index[bname]
            for path, keys in (('translation', tr['trans']), ('rotation', tr['rot']), ('scale', tr['scale'])):
                if not keys: continue
                if path == 'translation' and bname == 'Origin':
                    keys = [(f, (0.0, v[1], 0.0)) for f, v in keys]   # in-place locomotion
                times = [f / fps for f, _ in keys]
                ia = g.acc(times, 'SCALAR', comp=5126, target=None, minmax=True)
                kind = 'VEC4' if path == 'rotation' else 'VEC3'
                vals = [tuple(v) for _, v in keys]
                if kind == 'VEC4':
                    flatv = [x for v in vals for x in v]
                    vv = g.view(struct.pack('<%df' % len(flatv), *flatv))
                    g.j['accessors'].append(dict(bufferView=vv, componentType=5126, count=len(vals), type='VEC4'))
                    oa = len(g.j['accessors']) - 1
                else:
                    oa = g.acc(vals, 'VEC3', target=None)
                samps.append(dict(input=ia, output=oa, interpolation='LINEAR'))
                chans.append(dict(sampler=len(samps) - 1, target=dict(node=ni, path=path)))
        g.j['animations'].append(dict(name=name, channels=chans, samplers=samps))
    for k in ('textures', 'images'):
        if not g.j[k]: del g.j[k]
    g.save(out)
    speeds = {k: round(v[1] * scale, 3) for k, v in clips.items()}
    info_scale = scale
    return dict(bones=len(bones), meshes=len(g.j['meshes']), clips=list(clips), native_speed=speeds, scale=round(info_scale, 5),
                native_m=native_m, height=target_height, idle_s=idle_s, lift_m=round(lift, 4), float_m=float_m,
                check_m=check_m, hidden=sorted(hidden), unraised_m=unraised, walk_low_m=walk_low,
                walk_touch_m=walk_touch, field_low_m=field_low)

if __name__ == '__main__':
    a = sys.argv[1:]
    sc = float(a[a.index('--scale') + 1]) if '--scale' in a else 0.01
    print(json.dumps(convert(a[0], a[1], sc)))
