"""Let's Go trainer pack (bin/archive/chara/data/tr/*.gfpak) -> skinned .glb with real clips.

usage: char2glb.py <pack.gfpak> <out.glb> [--scale 0.01]
Clips Idle / Walk / Run are found by motion: Walk/Run are the field loops whose
Origin travels forward (Run the faster), Idle is the still loop stored just before
Walk. Forward root travel is removed so the slice moves the character itself.
"""
import sys, os, math, struct, json, re
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfpak, gfbmdl, gfbanm, bntx, eye_steps, flame_mask
import lg_motion
import face_filler
import lg_iris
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

def flame_extras(g, m, mat, texdir, tex_of):
    """The flame of a masked flame model (flame_mask.is_masked_flame), made from its FireMask material: kind 9 with the core's two pictures in slots 0
    and 1 (and its shape picture in 2, unused here), the two mask pictures as grey cut pictures in slots 4 and 5, the core's colours, the core's
    picture scales in scroll[0:4] and the masks' slide a second in scroll[4:8] (U, V of mask 0, U, V of mask 1; V's sign follows the flip)."""
    core = flame_mask.linked_core(m, mat)
    if core is None:
        raise ValueError('%s: the flame mask %s has no fire core material to fill it' % (CURRENT_PACK, mat['name']))
    def cut(sampler, required):
        name = tex_name(m, mat, sampler)
        if not name and not required:
            return -1
        path = flame_mask.cut_picture(texdir, name, CURRENT_PACK, mat['name'])
        return g.wrapped(g.image(path), mat.get('wraps', {}).get(sampler))
    c, v = core['colors'], core['values']
    u0, v0, u1, v1 = CURRENT_SLIDE.get(mat['name'], [0.0, 0.0, 0.0, 0.0])
    sign = -1.0 if CURRENT_FLIP_V else 1.0
    return dict(kind=KIND_FIRE, shader=mat['shader'], tex=[tex_of(core, 'Blend0Tex'), tex_of(core, 'Blend1Tex'), tex_of(core, 'LerpTex'), -1, cut('Mask0Texture', True), cut('Mask1Texture', False)],
                cloud=-1, discard=0.0, blend5=False, side_uv=0, rim=[0, 0, 0], shadow=[1, 1, 1], rim_color=[0, 0, 0],
                base_color=list(c.get('BaseColor0', (1, 0.1, 0))), deep_color=list(c.get('LayerColor0', (1, 0.6, 0))),
                scroll=[v.get('Blend0UVScaleU', 1.0), v.get('Blend0UVScaleV', 1.0), v.get('Blend1UVScaleU', 1.0), v.get('Blend1UVScaleV', 1.0),
                        u0, sign * v0, u1, sign * v1])


def flame_shell(m, core, flip_v):
    """The core shell a mask's UV is carried from: the rest-pose positions, UVs (as the glTF writes them) and faces of every group that draws `core`."""
    pos, uv, faces = [], [], []
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        polys = [q for q in mesh['polys'] if m['materials'][q['material']] is core]
        if not polys:
            continue
        n, cols = decode_vertices(mesh)
        base = len(pos)
        pos += [tuple(x[:3]) for x in cols[0]]
        uv += [(u[0], 1.0 - u[1] if flip_v else u[1]) for u in cols.get(3, [(0, 0)] * n)]
        for q in polys:
            faces += [base + i for i in q['faces']]
    return pos, uv, faces


def write_flame_mask(g, mat, m, texdir, ex, poly, pos, nrm, uv, joints, weights, flip_v):
    """The mask primitive of a masked flame: un-indexed (one vertex per corner), with the core's UV carried onto each corner as TEXCOORD_1. Returns the
    primitive's attributes."""
    core = flame_mask.linked_core(m, mat)
    spos, suv, sfaces = flame_shell(m, core, flip_v)
    wraps = core.get('wraps', {}).get('Blend0Tex') or (0, 0)
    uv1 = flame_mask.carry_core_uv(pos, poly['faces'], spos, suv, sfaces, wraps[0] == 0, wraps[1] == 0)
    # No index list on purpose, not a fault: the core's UV is carried per CORNER (whole numbers are added per triangle at its seam, so a shared vertex would need two values), so each corner is
    # written as its own vertex, a plain triangle list. The source mesh has its index list; every reader of a made model must take both forms.
    idx = list(poly['faces'])
    attrs = dict(POSITION=g.acc([pos[i] for i in idx], 'VEC3', minmax=True), NORMAL=g.acc([nrm[i] for i in idx], 'VEC3'),
                 TEXCOORD_0=g.acc([uv[i] for i in idx], 'VEC2'), TEXCOORD_1=g.acc(uv1, 'VEC2'))
    if joints is not None:
        jb = struct.pack('<%dH' % (4 * len(idx)), *[x for i in idx for x in joints[i]])
        g.j['accessors'].append(dict(bufferView=g.view(jb, 34962), componentType=5123, count=len(idx), type='VEC4'))
        attrs['JOINTS_0'] = len(g.j['accessors']) - 1
        wb = struct.pack('<%df' % (4 * len(idx)), *[x for i in idx for x in weights[i]])
        g.j['accessors'].append(dict(bufferView=g.view(wb, 34962), componentType=5126, count=len(idx), type='VEC4'))
        attrs['WEIGHTS_0'] = len(g.j['accessors']) - 1
    return attrs


def is_floor_pool(mat):
    """Mega Gengar's pack holds a ground shadow pool beside its body: a material named Yuka (floor) on the default shader,
    in no other of the 209 Pokemon packs. It is a part of the stage, never drawn with the Pokemon or measured with it."""
    return (mat.get('name') or '') == 'Yuka' and (mat.get('shader') or '').startswith('PokeDefault')


def srgb_byte(v):
    """A linear share (0..1) as an sRGB picture stores it."""
    v = min(max(v, 0.0), 1.0)
    return round(255 * (12.92 * v if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055))


def shade_table(g, m, mat, texdir):
    """(shaded side's picture, band picture) of an effect model's part shaded by a table of its own (`ShadowToonTable`), or None.
    The table is a ramp by how squarely a face meets the light (white: lit, black: shade, where `Shadow_Color` multiplies the part's
    colour: the reading already used for tree crowns). The player's character shading reads bands the other way round (red lit,
    green shade, at how far the face is turned from the light), and takes the shaded colour from a picture."""
    from PIL import Image
    name = tex_name(m, mat, 'ShadowToonTable')
    path = name and os.path.join(texdir, name + '.png')
    if not (mat['shader'] or '').startswith('Fx') or not path or not os.path.exists(path):
        return None
    with Image.open(path) as img:
        ramp = img.convert('L').transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    bands = Image.merge('RGB', [ramp, ramp.point(lambda v: 255 - v), Image.new('L', ramp.size, 0)])
    colours = mat['colors']
    shaded = tuple(srgb_byte(a * b) for a, b in zip(colours.get('ConstantColor01', (1, 1, 1)), colours.get('Shadow_Color', (1, 1, 1))))
    out = []
    for stem, picture in (('%s-bands' % name, bands), ('shaded-%02x%02x%02x' % shaded, Image.new('RGB', (4, 4), shaded))):
        made = os.path.join(texdir, stem + '.png')
        picture.save(made)
        out.append(g.image(made))
    return out[1], out[0]


def fx_alpha(mat):
    """The alpha an effect model's material is blended at, where its file says BlendMode 5 (alpha blending, as the world's maker
    reads it): its `Tex01_Alpha` where it gives one, over the picture's own alpha; None for every other material (drawn as before)."""
    if not (mat['shader'] or '').startswith('Fx') or mat['values'].get('BlendMode', 0) != 5:
        return None
    return mat['values'].get('Tex01_Alpha', 1.0)


def fx_solid(mat, picture):
    """Whether an alpha-blended effect part has nothing to blend: alpha one, no `picture` of its own, its edge's alpha not
    switched on, and it writes depth. It is drawn solid, so that it hides its own far faces (a reading)."""
    switches = mat.get('switches', {})
    return fx_alpha(mat) == 1.0 and not picture and bool(switches.get('DepthWrite')) and not switches.get('FresnelAlpha_Enable')


def char_extras(g, m, mat, texdir, base_tex):
    """Let's Go character / Pokemon shading for src/letsgo_material.rs (None = skip the primitive)."""
    shader = mat['shader'] or ''
    if is_floor_pool(mat):
        return None   # the floor's shadow pool (Mega Gengar's "Yuka"), not part of the Pokemon (look report: it sat 1.6 m under it)
    def tex_of(mm, sampler):
        t = tex_name(m, mm, sampler)
        if not t or t.startswith('dummy'): return -1
        path = os.path.join(texdir, t + '.png')
        return g.wrapped(g.image(path), mm.get('wraps', {}).get(sampler)) if os.path.exists(path) else -1
    tex = lambda sampler: tex_of(mat, sampler)
    gas_model = any((x['shader'] or '').startswith('PokeSmokeMask') for x in m['materials'])
    if shader.startswith('PokeSmokeMask'):
        return gas_extras(g, m, mat, texdir, tex_of)
    masked_flame = flame_mask.is_masked_flame(m)
    if shader.startswith('PokeFireMask'):
        # A flame's mask pass: the flame's shape. It is drawn as the flame itself (flame_extras), the core shell left out (BUG-3e9810ab).
        return flame_extras(g, m, mat, texdir, tex_of) if masked_flame else None
    if shader.startswith('PokeFireCore') and (gas_model or masked_flame):
        # The gas's fill pass: drawn through the mask mesh instead (gas_extras); the masked flame's likewise (flame_extras).
        return None
    c = mat['colors']
    if shader.startswith('PokeFireCore'):
        return dict(kind=KIND_FIRE, shader=shader, tex=[tex('Blend0Tex'), tex('Blend1Tex'), tex('LerpTex'), -1, -1, -1], cloud=-1,
                    discard=0.0, blend5=True, side_uv=0, rim=[0, 0, 0], shadow=[1, 1, 1], rim_color=[0, 0, 0],
                    base_color=list(c.get('BaseColor0', (1, 0.1, 0))), deep_color=list(c.get('LayerColor0', (1, 0.6, 0))), scroll=[0] * 8)
    base = g.image(os.path.join(texdir, base_tex + '.png')) if base_tex and os.path.exists(os.path.join(texdir, base_tex + '.png')) else -1
    base = g.wrapped(base, mat.get('wraps', {}).get('L0ColTex') or mat.get('wraps', {}).get('Col0Tex'))
    shade = tex('ColSdw0Tex')
    if base_tex in SHADE_OF:
        # The layer baked into the colour picture is baked into its shadow picture too (eye_shade_layered): the shaded side shows the eye whole.
        path = os.path.join(texdir, SHADE_OF[base_tex] + '.png')
        shade = g.wrapped(g.image(path), mat.get('wraps', {}).get('ColSdw0Tex'))
    light, rim = tex('LightTblTex'), [0.55, 1.0, 0.35]
    table = shade_table(g, m, mat, texdir) if base < 0 else None
    if table:
        shade, light = table
        if not mat['switches'].get('FresnelEnable'):
            rim = [0.0, 0.0, 0.0]        # the Pokemon's edge light is not this part's: it switches none on
    return dict(kind=KIND_CHAR, shader=shader, tex=[base, shade, tex('AmbientTex'), light, -1, -1], cloud=-1,
                discard=0.0, blend5=False, side_uv=0, rim=rim, shadow=list(c.get('ShadowColor', (0.5, 0.5, 0.5))),
                rim_color=list(c.get('RimColor', (1, 1, 1))), base_color=[1, 1, 1],
                deep_color=list(c.get('DeepShadowColor', (0.49, 0.52, 0.7))), scroll=[0] * 8)

def by_facing(mat):
    """An Fx material whose first picture is looked up by how the surface faces the eye (`Tex01_UVW` 1) and picks between two
    constants (`SubColor_Tex1Enable`): ConstantColor01 where it is white, ConstantColor02 where it is black."""
    switches = mat['switches']
    return bool((mat.get('shader') or '').startswith('Fx') and switches.get('Tex01Enable') and switches.get('SubColor_Tex1Enable')
                and (mat.get('values') or {}).get('Tex01_UVW') == 1 and mat['colors'].get('ConstantColor02'))


def own_tint(mat, cols):
    """(r, g, b, 1) by point of an effect material that says it holds its own colour by point (`VertexColorEnable`), else None.
    Its alpha is left out: what thins a part is read elsewhere."""
    if not (mat.get('shader') or '').startswith('FxDefault') or not (mat.get('switches') or {}).get('VertexColorEnable') or 7 not in cols:
        return None
    return [(c[0] / 255, c[1] / 255, c[2] / 255, 1.0) for c in cols[7]]


def fx_colour(m, mat, texdir):
    """Let's Go's effect shaders (FxDefault01, FxMulti01 ...) keep a piece's colour where the character reader does not look, so the effect
    models came out white. In this order: the colour constant ConstantColor01 where it is not white (the whips, the hands, the tail, the
    egg); else the picture in the Tex01 slot where it is not plain white (the coins, the shells), times Tex01_Multiply_Color; else that colour alone where
    the picture is plain white (the scissors, the bone); else
    ConstantColor02 (the beams). Where the material names its source (`Tex01_Color_Choice`, with Tex01 on) that decides: 1 the
    constant, 0 the picture. Returns (picture name or None, colour or None)."""
    if not (mat['shader'] or '').startswith('Fx'):
        return None, None
    def constant(key):
        c = mat['colors'].get(key)
        return tuple(c[:3]) if c and min(c[:3]) < 0.99 else None
    if by_facing(mat):      # the second constant is the body; the first is the glint the game lays on (`made.look_of`)
        return None, tuple(mat['colors']['ConstantColor02'][:3])
    choice = (mat.get('values') or {}).get('Tex01_Color_Choice') if mat['switches'].get('Tex01Enable') else None
    first = constant('ConstantColor01')
    if choice == 1:      # the file names the constant, white too
        c = mat['colors'].get('ConstantColor01')
        return None, tuple(c[:3]) if c else first
    if first and choice != 0:
        return None, first
    if mat['switches'].get('Tex01Enable'):
        slot = next((s for s, _ in mat['maps'] if s.startswith('Tex01')), None)
        name = tex_name(m, mat, slot) if slot else None
        path = os.path.join(texdir, name + '.png') if name else None
        if path and os.path.exists(path):
            from PIL import Image
            with Image.open(path) as img:
                if min(low for low, _ in img.convert('RGB').getextrema()) < 250:
                    return name, mat['colors'].get('Tex01_Multiply_Color')
            # A plain white picture: what multiplies it is the colour (the scissors, the bone).
            if constant('Tex01_Multiply_Color'):
                return None, constant('Tex01_Multiply_Color')
    return None, constant('ConstantColor02')


def fx_tile(mat, drawn):
    """How many times across and down an effect material's first picture is laid (`Tex01ScaleU`, `Tex01ScaleV`), where that picture
    is the one drawn (`drawn`); else None. One laid by the mesh's second coordinates (`Tex01UvIndex` 1) is not read."""
    values = mat.get('values') or {}
    if not drawn or not (mat.get('shader') or '').startswith('Fx') or not mat['switches'].get('Tex01Enable') or values.get('Tex01UvIndex'):
        return None
    tile = values.get('Tex01ScaleU', 1.0), values.get('Tex01ScaleV', 1.0)
    return tile if tile != (1.0, 1.0) and min(tile) > 0 else None


def fx_shape(m, mat, texdir):
    """The shape of an effect card drawn in one colour: its Tex01 picture's alpha (a two-channel picture's is its second channel),
    where the material takes its clearness from it (R0_A1_Tex01_Alpha 1). Written beside the picture as white with that alpha; its
    path, or None."""
    if not ((mat['shader'] or '').startswith('Fx') and mat['switches'].get('Tex01Enable') and mat['values'].get('R0_A1_Tex01_Alpha') == 1):
        return None
    slot = next((s for s, _ in mat['maps'] if s.startswith('Tex01')), None)
    name = tex_name(m, mat, slot) if slot else None
    path = os.path.join(texdir, name + '.png') if name else None
    if not (path and os.path.exists(path)):
        return None
    from PIL import Image
    with Image.open(path) as img:
        r, g, b, a = img.convert('RGBA').split()
    if a.getextrema()[0] < 250:
        shape = a
    elif b.getextrema()[1] == 0 and g.getextrema()[0] < 250:
        shape = g
    else:
        return None
    white = Image.new('L', shape.size, 255)
    out = os.path.join(texdir, name + '__shape.png')
    Image.merge('RGBA', (white, white, white, shape)).save(out)
    return out


def fx_two(m, mat, texdir):
    """A piece whose picture picks between the two constants at its own places (`SubColor_Tex1Enable` with the constants as its
    colour, `Tex01_Color_Choice` 1: a leaf's veins and darker rim): ConstantColor01 where the picture's first channel is white,
    ConstantColor02 where it is black, written beside the picture with the card's shape as its alpha (`fx_shape`'s), else whole;
    its path, or None."""
    values, colours = mat.get('values') or {}, mat['colors']
    one, two = colours.get('ConstantColor01'), colours.get('ConstantColor02')
    if not ((mat['shader'] or '').startswith('Fx') and mat['switches'].get('Tex01Enable') and mat['switches'].get('SubColor_Tex1Enable')
            and values.get('Tex01_Color_Choice') == 1 and values.get('Tex01_UVW') != 1 and one and two and list(one[:3]) != list(two[:3])):
        return None
    slot = next((s for s, _ in mat['maps'] if s.startswith('Tex01')), None)
    name = tex_name(m, mat, slot) if slot else None
    path = os.path.join(texdir, name + '.png') if name else None
    if not (path and os.path.exists(path)):
        return None
    from PIL import Image
    with Image.open(path) as img:
        pick = img.convert('RGBA').split()[0]
    if pick.getextrema()[0] >= 250:      # white all over: the first constant alone
        return None

    def stored(linear):      # a colour constant as a picture holds it (sRGB)
        linear = min(max(linear, 0.0), 1.0)
        return 255 * (12.92 * linear if linear <= 0.0031308 else 1.055 * linear ** (1 / 2.4) - 0.055)
    bands = [pick.point([round(stored(b + (a - b) * v / 255)) for v in range(256)]) for a, b in zip(one[:3], two[:3])]
    shaped = fx_shape(m, mat, texdir)
    if shaped:
        with Image.open(shaped) as img:
            alpha = img.convert('RGBA').split()[3]
    else:
        alpha = Image.new('L', pick.size, 255)
    # One picture a material: two that bake one source differ in their constants or their shape, and the .glb holds a picture once per path.
    out = os.path.join(texdir, '%s__%s__two.png' % (name, mat.get('name', 'card')))
    Image.merge('RGBA', (*bands, alpha)).save(out)
    return out


def fx_streak(m, mat, texdir):
    """A streak the file colours from two constants by its Tex01 picture (FxMulti01 with `Texure_Choice` 1, `Color_Math_Choice` 3
    and `Alpha_Choice` 1; a reading of the names, the files hold no table): ConstantColor02 to 03 along the picture's red, which is
    its clearness too (what moves over it, Tex02, is not drawn). The baked picture's path, or None. The constants are linear."""
    values, colours = mat.get('values') or {}, mat['colors']
    one, two = colours.get('ConstantColor02'), colours.get('ConstantColor03')
    if not (mat['shader'] == 'FxMulti01' and mat['switches'].get('Tex01Enable') and one and two
            and (values.get('Texure_Choice'), values.get('Color_Math_Choice'), values.get('Alpha_Choice')) == (1, 3, 1)):
        return None
    slot = next((s for s, _ in mat['maps'] if s.startswith('Tex01')), None)
    name = tex_name(m, mat, slot) if slot else None
    path = os.path.join(texdir, name + '.png') if name else None
    if not (path and os.path.exists(path)):
        return None
    from PIL import Image
    with Image.open(path) as img:
        red = img.convert('RGBA').split()[0]

    def stored(linear):      # a colour constant as a picture holds it (sRGB)
        linear = min(max(linear, 0.0), 1.0)
        return 255 * (12.92 * linear if linear <= 0.0031308 else 1.055 * linear ** (1 / 2.4) - 0.055)
    bands = [red.point([round(stored(a + (b - a) * v / 255)) for v in range(256)]) for a, b in zip(one[:3], two[:3])]
    out = os.path.join(texdir, '%s__%s__streak.png' % (name, mat.get('name', 'card')))
    Image.merge('RGBA', (*bands, red)).save(out)
    return out


def fx_multi(m, mat, texdir):
    """The cover of a card or piece whose material lays several pictures (FxMulti01): their first channels laid over one
    another, written as white with that alpha beside the first; its path, or None. A first picture that holds a colour (not
    grey) keeps it, and the others alone are the cover: EARTHQUAKE's rock rim was drawn in the pale colour constant without
    its own dark brown. (A reading: one set of coordinates for all of them, no scroll and no scale.)"""
    if mat['shader'] != 'FxMulti01':
        return None
    from PIL import Image, ImageChops
    cover, first, colour = None, None, None
    for slot, _ in mat['maps']:
        if 'Table' in slot:
            continue
        name = tex_name(m, mat, slot)
        path = os.path.join(texdir, name + '.png') if name else None
        if not (path and os.path.exists(path)):
            continue
        with Image.open(path) as img:
            whole = img.convert('RGB')
        if first is None:
            first = name
            bands = whole.split()
            if any(ImageChops.difference(bands[0], b).getextrema()[1] > 8 for b in bands[1:]):
                colour = whole
                continue
        one = whole.split()[0]
        cover = one if cover is None else ImageChops.multiply(cover, one.resize(cover.size))
    if first is None:
        return None
    if colour is None:
        colour = Image.new('RGB', cover.size, (255, 255, 255))
    elif cover is None:
        cover = Image.new('L', colour.size, 255)
    out = os.path.join(texdir, '%s__%s__multi.png' % (first, mat.get('name', 'card')))
    Image.merge('RGBA', (*colour.resize(cover.size).split(), cover)).save(out)
    return out


def char_extras_drawn(mat, m):
    """Whether char_extras draws this material at all (a stencil-only pass and gas are left out)."""
    shader = mat['shader'] or ''
    if shader.startswith('PokeFireMask') or shader.startswith('PokeSmokeMask'):
        return False
    if is_floor_pool(mat):
        return False
    return not (shader.startswith('PokeFireCore') and any((x['shader'] or '').startswith('PokeSmokeMask') for x in m['materials']))


def flame_pixels(streak, fade, outer, inner):
    """BL-3275: the colour and clearness of a flame's picture, from Let's Go's three flame pictures (each 0 to 1, same size).
    `streak`: the noise of the flame's tongues (Blend0Tex and Blend1Tex together); `fade`: the vertical profile (LerpTex): 0 at the
    flame's tip (the top row of the picture, where the mesh's v is 0), 1 at its base, in every Pokemon that has a flame. Let's Go
    scrolls both over the flame; a still picture cannot, so no part of the flame may be clear: the noise alone left black holes through
    the middle of it (it looked like a missing picture). The flame is clearer toward its tip, never gone: the tongues brighten it and
    turn it from the outer colour to the inner one, hotter at the base. Returns (rgb, alpha), both 0 to 1."""
    import numpy as np
    streak = np.clip(streak, 0.0, 1.0)
    fade = np.clip(fade, 0.0, 1.0)
    rise = 0.4 + 0.6 * np.sqrt(fade)                       # 0.4 at the tip, 1 at the base
    alpha = np.clip(rise * (0.6 + 0.7 * streak), 0.0, 1.0)
    heat = np.clip(0.25 * fade + 0.75 * streak, 0.0, 1.0)
    rgb = np.asarray(outer, dtype=np.float32)[None, None, :] * (1.0 - heat[..., None]) + np.asarray(inner, dtype=np.float32)[None, None, :] * heat[..., None]
    return np.clip(rgb, 0.0, 1.0), alpha


def flame_texture(m, mat, texdir):
    """Let's Go draws a Pokemon's flame (Charmander's tail and the like) with a fire shader over grey pictures that the game has no
    counterpart for, so the flame mesh came out as a flat white shape (BL-2920). Bake them into a flame picture instead (flame_pixels):
    the material's outer colour at the edge, its inner colour in the tongues, and a clearness that fades toward the tip, never to
    holes (BL-3275). Returns the PNG path or None."""
    from PIL import Image
    names = [tex_name(m, mat, s) for s in ('Blend0Tex', 'Blend1Tex', 'LerpTex')]
    names = [n if n and not n.startswith('dummy') and os.path.exists(os.path.join(texdir, n + '.png')) else None for n in names]
    mask_name = next((n for n in names if n), None)
    if not mask_name:
        return None
    path = os.path.join(texdir, mask_name + '__flame.png')
    if not os.path.exists(path):
        c = mat['colors']
        outer = c.get('BaseColor0', (1.0, 0.25, 0.0))[:3]
        inner = c.get('LayerColor0', (1.0, 0.8, 0.2))[:3]
        first = Image.open(os.path.join(texdir, mask_name + '.png')).convert('L')
        def grey(name):
            if not name:
                return None
            return np.asarray(Image.open(os.path.join(texdir, name + '.png')).convert('L').resize(first.size), dtype=np.float32) / 255.0
        blend0, blend1, lerp = (grey(n) for n in names)
        streak = sum(x for x in (blend0, blend1) if x is not None)
        fade = lerp if lerp is not None else np.ones(first.size[::-1], dtype=np.float32)
        rgb, alpha = flame_pixels(streak, fade, outer, inner)
        Image.fromarray((np.dstack([rgb, alpha]) * 255).astype(np.uint8), 'RGBA').save(path)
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

def skin_matrices(bones, bind, ibm, anim, frame=None):
    """Every joint's skinning matrix (its world matrix at `frame` of `anim` times its inverse bind matrix): the part of `posed` that
    does not depend on the mesh, so a model's meshes at one frame share it (`posed`'s `skin`)."""
    world = world_matrices(bones, pose_locals(bones, bind, anim, frame))
    return np.stack([world[i] @ ibm[i] for i in range(len(bones))])


def posed(pos, cols, bones, bind, ibm, skin_list, anim, frame=None, skin=None):
    """Vertex positions skinned to `frame` of `anim` (its first key when None; bones the clip does not
    move keep their bind transform), with the same joints, weights and inverse bind matrices the GLB gets."""
    if skin is None:
        skin = skin_matrices(bones, bind, ibm, anim, frame)
    joints = np.array([[skin_list[k] if k < len(skin_list) else 0 for k in ids] for ids in cols[11]])
    weights = np.array(cols[12], dtype=np.float64)
    weights /= np.maximum(weights.sum(axis=1, keepdims=True), 1e-9)
    homog = np.hstack([pos, np.ones((len(pos), 1))])
    out = np.zeros_like(homog)
    for k in range(joints.shape[1]):
        out += weights[:, k, None] * np.einsum('nij,nj->ni', skin[joints[:, k]], homog)
    return out[:, :3]

# The name suffix of the helper node under a scaled joint (BL-3241): never a joint, whatever picks joints by name.
HELPER_SUFFIX = '__scale'


def scaled_joints(bones, clips):
    """The joints with children and a scale other than one in their bind pose or in any clip the model keeps (BL-3241). A
    joint without children hands its scale to nothing: it keeps its scale on its own node, as before."""
    names = {b['name']: i for i, b in enumerate(bones)}
    out = {i for i, b in enumerate(bones) if any(abs(float(s) - 1.0) > 1e-4 for s in b['scale'])}
    for a, _ in clips.values():
        for bname, tr in a['bones'].items():
            if bname in names and tr['scale'] and any(abs(float(x) - 1.0) > 1e-4 for _, v in tr['scale'] for x in v):
                out.add(names[bname])
    parents = {b['parent'] for b in bones}
    return {i for i in out if i in parents}


def moved_bones(bones, clips):
    """The bones a clip moves: those with a track in any clip, and every bone under one."""
    named = {name for c in clips.values() for name in c[0]['bones']}
    out = {i for i, b in enumerate(bones) if b['name'] in named}
    while True:
        under = {i for i, b in enumerate(bones) if b['parent'] in out and i not in out}
        if not under:
            return out
        out |= under


def ridden(count, bone):
    """The joints and weights of `count` points that go wholly with `bone`."""
    return [(bone, 0, 0, 0)] * count, [(1.0, 0.0, 0.0, 0.0)] * count


def in_bone_space(points, normals, rest):
    """The points and normals of a mesh without weights, taken from its own bone's space (where the file holds them) to the model's by the
    bone's rest matrix: eight equal eighths on eight turned bones make SHARPEN's one ball."""
    turn = np.linalg.inv(rest[:3, :3]).T
    out = [tuple(float(v) for v in rest[:3, :3] @ np.array(p, dtype=float) + rest[:3, 3]) for p in points]
    faced = []
    for n in normals:
        v = turn @ np.array(n, dtype=float)
        faced.append(tuple(float(x) for x in v / (np.linalg.norm(v) or 1.0)))
    return out, faced


def pose_locals(bones, bind, anim, frame):
    """Every joint's local (translation, rotation, scale) at `frame` of `anim` (bones the clip does not move keep their
    bind transform)."""
    out = []
    for i, b in enumerate(bones):
        t, q, sc = bind[i]
        tr = anim['bones'].get(b['name']) if anim else None
        if tr:
            t, q, sc = sample(tr['trans'], frame) or t, sample(tr['rot'], frame) or q, sample(tr['scale'], frame) or sc
        out.append((t, q, sc))
    return out


def world_matrices(bones, locs):
    """Every joint's world matrix from its local (translation, rotation, scale), the way Let's Go's rigs are authored
    (Maya's segment scale compensate, which Let's Go's joints use: a joint's scale is not handed down to the own size of a
    child that holds it back). Such a child's linear part is its parent's without the parent's own scale, times its own
    turn times its own scale; a child that does not (`own_scale` False, BUG-5e1a7c13) takes the parent's whole. A child's
    offset from its parent is scaled by the parent's scale either way (BL-3241). With no scale on any joint this is
    the plain product of the local matrices."""
    n = len(bones)
    done = {}
    def w(i):
        if i not in done:
            t, q, s = locs[i]
            turn = trs_matrix((0, 0, 0), q, (1, 1, 1))[:3, :3]
            par = bones[i]['parent']
            if 0 <= par < n and par != i:
                lin_p, base_p, pos_p = w(par)
                pos = pos_p + lin_p @ np.array(t, dtype=float)
                turn = (base_p if bones[i].get('own_scale', True) else lin_p) @ turn
            else:
                pos = np.array(t, dtype=float)
            done[i] = (turn * np.array(s, dtype=float)[None, :], turn, pos)
        return done[i]
    out = []
    for i in range(n):
        lin, _, pos = w(i)
        m = np.eye(4)
        m[:3, :3] = lin
        m[:3, 3] = pos
        out.append(m)
    return out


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

# A few texels round what an eye's triangles use: filtering at the eye's edge reads them too.
EYE_MARGIN = 4


def _unwrap(t, mode, lo, hi):
    """For every texel coordinate t (an array in [0, 1)), the first coordinate c in [lo, hi] that the sampler's
    wrap mode (0 repeat, 1 clamp, 2 mirror) brings to t; NaN where there is none."""
    import numpy as np
    out = np.full(t.shape, np.nan)
    if mode == 1:
        ok = (t >= lo) & (t <= hi)
        out[ok] = t[ok]
        return out
    for k in range(int(np.floor(lo)) - 1, int(np.ceil(hi)) + 1):
        c = (k + 1 - t) if (mode == 2 and k % 2) else (k + t)
        ok = np.isnan(out) & (c >= lo - 1e-6) & (c <= hi + 1e-6)
        out[ok] = c[ok]
    return out


def _wrap(c, mode):
    import numpy as np
    if mode == 1:
        return np.clip(c, 0.0, 0.999999)
    if mode == 2:
        f = np.mod(c, 2.0)
        return np.where(f > 1.0, 2.0 - f, f) * 0.999999
    return np.mod(c, 1.0)


# The pack being converted (its file name without .gfpak), for the fine-tune table's rows (D-278).
CURRENT_PACK = None
# The pack's closed-eye steps by eye material name (eye_steps.py): written into each eye material's extras for the sleeping look.
CURRENT_EYE_STEPS = {}
CURRENT_EYE_CLOSED = {}      # the clip's own closed translate by eye material name (Pokemon; eye_steps.shut_step)
# The pack's masked flames' slide by mask material name (flame_mask.slide_rates), and whether the pictures' V is flipped (the translate's sign follows).
CURRENT_SLIDE = {}
CURRENT_FLIP_V = True


def written_uv(raw, scale, translate, flip_v):
    """The picture coordinates written into the glb: raw x scale + translate, V flipped where the pictures' is."""
    uv = [(u[0] * scale[0] + translate[0], u[1] * scale[1] + translate[1]) for u in raw]
    return [(u, 1.0 - v) for u, v in uv] if flip_v else uv


FACE_NAME = re.compile('eye|mouth', re.I)


def lays_faces():
    """EY-11 is a Pokemon's rule, as the row that makes the sets again is: a person or a prop is written as before (its own translate).
    No pack named (a rule asked by itself) reads as a Pokemon's."""
    return CURRENT_PACK is None or CURRENT_PACK.startswith('pm')


def laid_translate(translate, scale):
    """EY-11: along an axis a face sheet is laid more than once, Let's Go adds the translate before the scale, (raw + translate)
    x scale, as its eye clips' cells and the shut step (eye_steps.shut_step) do; so the written translate is translate x scale."""
    return translate * scale if scale >= 1.5 and lays_faces() else translate


def face_translate(mat):
    """The translate an eye or a mouth with no rule of its own is written at (EY-11); any other picture's own."""
    v = mat['values']
    own = (v.get('ColorUVTranslateU', 0.0), v.get('ColorUVTranslateV', 0.0))
    if not FACE_NAME.search(mat['name']):
        return own
    return tuple(laid_translate(t, v.get('ColorUVScale' + a, 1.0)) for t, a in zip(own, 'UV'))


def file_rest(mat):
    """R-1 (face cells, BUG-5e1a7bca): the translate a listed face part is written with, so that raw x scale + it is Let's Go's own place,
    (raw - (ColorUVTranslate + ColorBase)) x ColorUVScale. The pair's mirror image comes of it by itself: neither EY-4 nor EY-10 is asked."""
    v = mat['values']
    return tuple(-(v.get('ColorUVTranslate' + a, 0.0) + v.get('ColorBase' + a, 0.0)) * v.get('ColorUVScale' + a, 1.0) + 0.0 for a in 'UV')


def face_offsets(mat, table):
    """The (dU, dV) of every cell the pack's eye table steps this material through, ten frames a cell, from where it is written (R-3)."""
    if not table or mat['name'] not in table.get('mats', {}):
        return None
    v = mat['values']
    rest = [v.get(k, 0.0) for k in FACE_KEYS]
    scale = [v.get('ColorUVScale' + a, 1.0) for a in 'UV']
    return [eye_steps.face_shift(lg_motion._value(table, mat['name'], f, rest), rest, scale) for f in range(0, table['frames'] - 1, 10)]


def closed_step(mat, closed):
    """(dU, dV), in the sheet's own units, from where an eye material was written to the closed cell its clip holds."""
    v = mat['values']
    own = (v.get('ColorUVTranslateU', 0.0), v.get('ColorUVTranslateV', 0.0))
    sheet = (v.get('ColorUVScaleU', 1.0), v.get('ColorUVScaleV', 1.0))
    if lays_faces():
        return eye_steps.face_shift(closed, own, sheet)
    return tuple(round(c * s - t if s >= 1.5 else c - t, 4) for c, t, s in zip(closed, own, sheet))      # written unlaid


def eye_rest_translate(mat, raw_uv):
    """The colour translate an eye rests at (EY-4, MODELS-import-faults-and-fixes.md section 3): per axis, the
    material's ColorUVTranslate, or that plus ColorBase, whichever puts the eye's raw UV range inside one frame of
    its sheet (no frame boundary and no mirror edge crossed); the translate itself when both or neither do.
    Layer1Base is not used at rest. An inference from the files over all 122 iris eyes (the eye inside one frame
    for 115, the iris shown for 85, against 85/61 without the base and 113/84 always with it), not the shader read.
    A row of the fine-tune table (model_tuning.json, FT-7) for this pack's eye replaces the rule's choice."""
    import model_tuning
    row = model_tuning.find(CURRENT_PACK, mat['name'], 'eye_rest_translate') if CURRENT_PACK else None
    if row is not None:      # a row names the translate, as the material would
        return tuple(laid_translate(t, mat['values'].get('ColorUVScale' + a, 1.0)) for t, a in zip(row, 'UV'))
    return eye_rest_translate_by_rule(mat, raw_uv)


def eye_rest_translate_by_rule(mat, raw_uv):
    """EY-4's rule alone, without the fine-tune table."""
    v = mat['values']
    out = []
    for k, (sk, tk, bk) in enumerate((('ColorUVScaleU', 'ColorUVTranslateU', 'ColorBaseU'), ('ColorUVScaleV', 'ColorUVTranslateV', 'ColorBaseV'))):
        s, t, b = v.get(sk, 1.0), v.get(tk, 0.0), v.get(bk, 0.0)
        cells = max(1, int(round(s)))
        lo, hi = min(uv[k] for uv in raw_uv), max(uv[k] for uv in raw_uv)
        inside = lambda tt: math.floor((lo * s + tt) * cells + 1e-6) == math.floor((hi * s + tt) * cells - 1e-6)
        own, based = laid_translate(t, s), laid_translate(t + b, s)
        # A sheet laid more than once rests a whole cell over: half a cell mirrors a pair's eyes into a column each (BUG-5e1a7b7d).
        half = s >= 1.5 and lays_faces() and abs(own - round(own)) > 1e-6 and abs(based - round(based)) < 1e-6
        out.append(based if (b and (half or inside(based) and not inside(own))) else own)
    return tuple(out)


def alpha_in_use(texpath, mat, poly, cols, flip_v, ct=None):
    """D-284: how clear the texels are that this material's triangles read (every corner, centre and edge middle,
    through its colour UV transform and wrap mode; ct, when given, is the translate the model is written at): (share
    clear, alpha under a half; share partly clear)."""
    import numpy as np
    from PIL import Image
    if not texpath or not os.path.exists(texpath) or 3 not in cols:
        return 0.0, 0.0
    img = np.asarray(Image.open(texpath).convert('RGBA'))
    if img[..., 3].min() >= 250:
        return 0.0, 0.0
    H, W = img.shape[:2]
    v = mat['values']
    cs = (v.get('ColorUVScaleU', 1.0), v.get('ColorUVScaleV', 1.0))
    if ct is None:
        ct = (v.get('ColorUVTranslateU', 0.0), v.get('ColorUVTranslateV', 0.0))
    w = mat.get('wraps', {})
    cw = w.get('L0ColTex') or w.get('Col0Tex') or (0, 0)
    f = poly['faces']
    pts = []
    for t in range(0, len(f) - 2, 3):
        a, b, c = (np.array(cols[3][f[t + k]][:2]) for k in range(3))
        pts += [a, b, c, (a + b + c) / 3, (a + b) / 2, (b + c) / 2, (a + c) / 2]
    if not pts:
        return 0.0, 0.0
    pts = np.array(pts)
    u = _wrap(pts[:, 0] * cs[0] + ct[0], cw[0])
    vv = _wrap(pts[:, 1] * cs[1] + ct[1], cw[1])
    if flip_v:
        vv = 1.0 - vv
    al = img[np.clip((vv * H).astype(int), 0, H - 1), np.clip((u * W).astype(int), 0, W - 1), 3] / 255.0
    return float((al < 0.5).mean()), float(((al > 0.02) & (al < 0.98)).mean())


def eye_layered(texdir, base, layer, mat, raw_uv, flip_v, ct=None, steps=None):
    """A Pokemon's eye with its second picture (LyCol0Tex), by the files' own switches (BL-2947, D-259; rules EY-1 to
    EY-7 of MODELS-import-faults-and-fixes.md section 3), baked into this material's own copy of the eye sheet:
    - Layer1Enable off: no layer (EY-3); the caller does not ask.
    - Layer1Enable with SwitchPriority: the layer lies under the eye picture, which shows it through its clear
      texels and covers it where solid, mixed by the eye picture's alpha; the result is solid (EY-1). This is the
      iris case (Bulbasaur, Koffing, Meowth, Gastly...).
    - Layer1Enable without it: the layer over the eye picture by the layer's alpha times Layer1OverLerpValue (EY-2).
    - Where the layer is read: the eye's raw UV through the layer's own transform (Layer1UVScale, Layer1UVTranslate)
      and the layer sampler's wrap mode, as the eye picture is read through its own (EY-4). The two base values
      (ColorBase, Layer1Base) are the eye animations' resting offsets and are not used: without them the iris
      sits centred in the eye for Bulbasaur, Koffing, Meowth and Gastly alike, with them two of the four lose it.
    - The tints L1ConstantColor0 (times) and L1AddColor0 (plus) apply where they are not plain (EY-5).
    - Every frame of the sheet gets the layer at the same place in its frame (EY-6): a texel is mapped back to the
      eye's raw UV through every step of the colour translate by whole frames; a listed face part through `steps`, the cells its
      pack's eye table holds (R-3).
    - Nothing is searched for or centred by guess (EY-7).
    ct, when given, is the colour translate the eye rests at (EY-10 moves a left and right pair together); else EY-4's."""
    import numpy as np
    from PIL import Image
    v, sw = mat['values'], mat['switches']
    name = '%s__%s__%s' % (base, layer, mat['name'])
    path = os.path.join(texdir, name + '.png')
    col = np.asarray(Image.open(os.path.join(texdir, base + '.png')).convert('RGBA'), dtype=np.float32) / 255.0
    lay = np.asarray(Image.open(os.path.join(texdir, layer + '.png')).convert('RGBA'), dtype=np.float32) / 255.0
    H, W = col.shape[:2]
    lh, lw = lay.shape[:2]
    cs = (v.get('ColorUVScaleU', 1.0), v.get('ColorUVScaleV', 1.0))
    if ct is None:
        ct = eye_rest_translate(mat, raw_uv)
    ls = (v.get('Layer1UVScaleU', 1.0), v.get('Layer1UVScaleV', 1.0))
    lt = (v.get('Layer1UVTranslateU', 0.0), v.get('Layer1UVTranslateV', 0.0))
    wraps = mat.get('wraps', {})
    cw = wraps.get('L0ColTex') or wraps.get('Col0Tex') or (0, 0)
    lwr = wraps.get('LyCol0Tex') or (0, 0)
    lo = [min(uv[k] for uv in raw_uv) for k in (0, 1)]
    hi = [max(uv[k] for uv in raw_uv) for k in (0, 1)]
    # The sheet's frames: square cells as wide as one colour repeat (W / cells across).
    cells_u = max(1, int(round(cs[0])))
    side = max(1, W // cells_u)
    cells_v = max(1, H // side)
    tu = (np.arange(W) + 0.5) / W
    tv = (np.arange(H) + 0.5) / H
    if flip_v:
        tv = 1.0 - tv
    mu, mv = EYE_MARGIN / W, EYE_MARGIN / H
    raw_u = np.full(W, np.nan)
    raw_v = np.full(H, np.nan)
    # U and V are independent: the texel's raw U from any frame step across, its raw V from any step down. The
    # eye's own frame first, then the nearest steps: through a mirror wrap a texel of the eye's own frame can also
    # be reached through a neighbouring step, which would put it at the wrong place in the eye.
    across = sorted({0.0} | {d for d, _ in steps}, key=abs) if steps else [f / cells_u for f in sorted(range(-cells_u + 1, cells_u), key=abs)]
    down = sorted({0.0} | {d for _, d in steps}, key=abs) if steps else [f / cells_v for f in sorted(range(-cells_v + 1, cells_v), key=abs)]
    for du in across:
        c = _unwrap(tu, cw[0], lo[0] * cs[0] + ct[0] + du - mu, hi[0] * cs[0] + ct[0] + du + mu)
        r = (c - ct[0] - du) / cs[0]
        raw_u = np.where(np.isnan(raw_u), r, raw_u)
    for dv in down:
        c = _unwrap(tv, cw[1], lo[1] * cs[1] + ct[1] + dv - mv, hi[1] * cs[1] + ct[1] + dv + mv)
        r = (c - ct[1] - dv) / cs[1]
        raw_v = np.where(np.isnan(raw_v), r, raw_v)
    hit = ~np.isnan(raw_v)[:, None] & ~np.isnan(raw_u)[None, :]
    lu = _wrap(np.nan_to_num(raw_u) * ls[0] + lt[0], lwr[0])
    lv = _wrap(np.nan_to_num(raw_v) * ls[1] + lt[1], lwr[1])
    # The layer is read in the same V direction as the eye picture: flipped when the model's V runs bottom-up.
    if flip_v:
        lv = 0.999999 - lv
    L = lay[(lv * lh).astype(int)[:, None], (lu * lw).astype(int)[None, :]].copy()
    cc = mat['colors']
    tint = cc.get('L1ConstantColor0')
    if tint and tuple(round(x, 3) for x in tint) != (1.0, 1.0, 1.0):
        L[..., :3] *= np.array(tint, dtype=np.float32)
    add = cc.get('L1AddColor0')
    if add and tuple(round(x, 3) for x in add) not in ((1.0, 1.0, 1.0), (0.0, 0.0, 0.0)):
        L[..., :3] = np.clip(L[..., :3] + np.array(add, dtype=np.float32), 0, 1)
    out = col.copy()
    a = col[..., 3:4]
    if sw.get('SwitchPriority'):
        mixed = col[..., :3] * a + L[..., :3] * (1 - a)
        out[..., :3] = np.where(hit[..., None], mixed, col[..., :3])
        out[..., 3] = np.where(hit, 1.0, col[..., 3])
    else:
        k = L[..., 3:4] * v.get('Layer1OverLerpValue', 1.0)
        over = col[..., :3] * (1 - k) + L[..., :3] * k
        out[..., :3] = np.where(hit[..., None], over, col[..., :3])
    Image.fromarray((np.clip(out, 0, 1) * 255 + 0.5).astype(np.uint8), 'RGBA').save(path)
    return name


def iris_baked_073(texdir, base, iris, mat, raw_uv, flip_v):
    """The second picture as v0.7.3 baked it (kept for models that are not Pokemon, MR-8): the iris layer
    (LyCol0Tex, opaque on white) multiplied over the white of every frame of the eye's colour map. Not used by any
    model the importer makes today (no person's pack has a layer picture); kept so a model that is not a Pokemon is
    made exactly as v0.7.3 made it."""
    from PIL import Image
    v = mat['values']
    cs = (v.get('ColorUVScaleU', 1.0), v.get('ColorUVScaleV', 1.0))
    name = '%s__%s__%s' % (base, iris, mat['name'])
    path = os.path.join(texdir, name + '.png')
    col = Image.open(os.path.join(texdir, base + '.png')).convert('RGBA')
    lay = Image.open(os.path.join(texdir, iris + '.png')).convert('RGBA')
    W, H = col.size
    lw, lh = lay.size
    cpx, lpx = col.load(), lay.load()
    ink = [(x, y) for y in range(lh) for x in range(lw) if min(lpx[x, y][:3]) < 230]
    if ink:
        ix0, ix1 = min(x for x, _ in ink), max(x for x, _ in ink)
        iy0, iy1 = min(y for _, y in ink), max(y for _, y in ink)
        icx, icy = (ix0 + ix1) / 2, (iy0 + iy1) / 2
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


# MR-8: a rule of the importer runs only on the kinds of model it was counted and looked at for. The eye rules
# (EY-1 to EY-7, with EY-4's resting translate) and the clearness rule (D-284, MF-13) were counted over Pokemon packs
# only, so they run only on a Pokemon model; every other model (the player, the rival, every person) is made exactly
# as v0.7.3 made it until someone counts and looks at it.
POKEMON_ONLY_RULES = ('eye layer by its switches (EY-1 to EY-7)', 'eye resting translate (EY-4)',
                      'drawn by the clearness of the texels read (D-284, MF-13)',
                      'eye pair shows one frame, mirrored (EY-10)')


def is_pokemon_model(m):
    """What the pack is, read from the model itself: a Pokemon model is drawn only with Let's Go's Pokemon shaders
    (every material's shader name starts "Poke": PokeDefaultShader, PokeFireCoreShader1, PokeSmokeMaskShader1...);
    a person's is drawn with the character shaders (CharaDefaultShader, CharaEyeShader). Checked over the 209 Pokemon
    packs (all Poke*) and the 11 people's packs (all Chara*)."""
    shaders = [x['shader'] or '' for x in m['materials']]
    return bool(shaders) and all(s.startswith('Poke') for s in shaders)


def rules_for(m):
    """The importer's model rules that run on this model (MR-8): the Pokemon-only rules for a Pokemon model, none of
    them for any other."""
    return POKEMON_ONLY_RULES if is_pokemon_model(m) else ()


# EY-10 (D-306, MF-14): a left and right eye pair shows one frame, mirrored.
# Mirror-equal is measured on the region of the shared picture each eye reads: of the points of the right eye's
# triangles whose mirror image lies in the left eye's triangles, at most PAIR_SHARE may read a texel more than PAIR_TEXELS
# away (on either axis) from the texel the left eye reads at the mirror image. Measured on where the eyes read, not on
# the colours there: two eyes reading two different flat parts of a picture are not the same frame (GASTLY: both flat
# lavender, from different frames).
PAIR_TEXELS = 1
PAIR_SHARE = 0.02
PAIR_RES = 64
_SIDE = re.compile(r'^(?:(?P<a>[LR])(?P<rest1>.*eye.*)|(?P<rest2>.*eye.*?)(?P<b>[LR]))$', re.I)


def _side(name):
    """('L' or 'R', the name without its side) for a material named as one eye of a pair (EyeL, LEye, ...), else None.
    Only a capital L or R at the very start or end counts, and the rest must name an eye."""
    m = _SIDE.match(name or '')
    if not m:
        return None
    s = m.group('a') or m.group('b')
    if s not in ('L', 'R'):
        return None
    return s, (m.group('rest1') if m.group('a') else m.group('rest2')).lower()


def eye_pairs(m, decoded):
    """EY-10's pairs, read from the pack itself: two materials named as the left and the right one of the same eye
    (EyeL and EyeR, LEye and REye), with the same colour picture and the same colour scale, whose raw UV ranges lie
    side by side, apart, along an axis the colour picture mirrors across (wrap mode 2), each as wide as the other within
    a tenth. decoded: {mesh index: (n, cols)}. Returns a list of dicts: left, right (material indices), axis, raw
    (material index -> list of raw UVs), tris (material index -> (T, 3, 2) raw UV triangles)."""
    raw, tris = {}, {}
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        n, cols = decoded[grp['mesh']]
        if 3 not in cols:
            continue
        uv = np.array([c[:2] for c in cols[3]], dtype=np.float64)
        for poly in mesh['polys']:
            k = poly['material']
            raw.setdefault(k, []).extend(cols[3][vx] for vx in set(poly['faces']))
            tris.setdefault(k, []).append(uv[np.array(poly['faces']).reshape(-1, 3)])
    sides = {}
    for k, mat in enumerate(m['materials']):
        s = _side(mat['name'])
        if s and k in raw:
            sides.setdefault(s[1], {})[s[0]] = k
    out = []
    for key in sorted(sides):
        if set(sides[key]) != {'L', 'R'}:
            continue
        kl, kr = sides[key]['L'], sides[key]['R']
        ml, mr = m['materials'][kl], m['materials'][kr]
        pic = lambda x: tex_name(m, x, 'L0ColTex') or tex_name(m, x, 'Col0Tex')
        if not pic(ml) or pic(ml) != pic(mr):
            continue
        scale = lambda x: (x['values'].get('ColorUVScaleU', 1.0), x['values'].get('ColorUVScaleV', 1.0))
        if scale(ml) != scale(mr):
            continue
        wrap = ml['wraps'].get('L0ColTex') or ml['wraps'].get('Col0Tex') or (0, 0)
        for axis in (0, 1):
            lo_l, hi_l = min(u[axis] for u in raw[kl]), max(u[axis] for u in raw[kl])
            lo_r, hi_r = min(u[axis] for u in raw[kr]), max(u[axis] for u in raw[kr])
            apart = hi_l <= lo_r + 1e-6 or hi_r <= lo_l + 1e-6
            wl, wr = hi_l - lo_l, hi_r - lo_r
            if wrap[axis] == 2 and apart and abs(wl - wr) <= 0.1 * max(wl, wr, 1e-9):
                out.append(dict(left=kl, right=kr, axis=axis, raw=raw, tris={kl: np.vstack(tris[kl]), kr: np.vstack(tris[kr])}))
                break
    return out


def _inside(tri, pts):
    """Which points (N, 2) lie in any of the triangles (T, 3, 2)."""
    ok = np.zeros(len(pts), bool)
    for a, b, c in tri:
        d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
        if abs(d) < 1e-12:
            continue
        w0 = ((b[1] - c[1]) * (pts[:, 0] - c[0]) + (c[0] - b[0]) * (pts[:, 1] - c[1])) / d
        w1 = ((c[1] - a[1]) * (pts[:, 0] - c[0]) + (a[0] - c[0]) * (pts[:, 1] - c[1])) / d
        ok |= (w0 >= -1e-9) & (w1 >= -1e-9) & (1 - w0 - w1 >= -1e-9)
    return ok


def texels_read(mat, pts, ct, flip_v, size):
    """The texel (column, row) of a picture of `size` (W, H) the eye reads at raw UVs pts: raw * ColorUVScale + ct
    through the colour sampler's wrap, V flipped as written (the glb's own reading)."""
    v = mat['values']
    w = mat['wraps'].get('L0ColTex') or mat['wraps'].get('Col0Tex') or (0, 0)
    u = _wrap(pts[:, 0] * v.get('ColorUVScaleU', 1.0) + ct[0], w[0])
    vv = _wrap(pts[:, 1] * v.get('ColorUVScaleV', 1.0) + ct[1], w[1])
    if flip_v:
        vv = 1.0 - vv
    W, H = size
    return np.stack([np.clip((u * W).astype(int), 0, W - 1), np.clip((vv * H).astype(int), 0, H - 1)], 1)


def mirror_mismatch(m, texdir, pair, rests, flip_v):
    """EY-10's measure: the share of the right eye's points whose mirror image in the left eye reads a texel of the
    shared picture more than PAIR_TEXELS away from the one the right eye reads, the two eyes resting at rests
    {material: (tu, tv)}; and how many points were compared. The mirror is across the pair's centre on the pair's
    axis, in raw UV."""
    from PIL import Image
    kl, kr, ax = pair['left'], pair['right'], pair['axis']
    raw = pair['raw']
    allu = [u[ax] for u in raw[kl] + raw[kr]]
    centre = (min(allu) + max(allu)) / 2
    tri_r, tri_l = pair['tris'][kr], pair['tris'][kl]
    lo, hi = tri_r.reshape(-1, 2).min(0), tri_r.reshape(-1, 2).max(0)
    gx, gy = np.meshgrid((np.arange(PAIR_RES) + 0.5) / PAIR_RES, (np.arange(PAIR_RES) + 0.5) / PAIR_RES)
    pts = np.stack([lo[0] + gx.ravel() * (hi[0] - lo[0]), lo[1] + gy.ravel() * (hi[1] - lo[1])], 1)
    pts = pts[_inside(tri_r, pts)]
    mir = pts.copy()
    mir[:, ax] = 2 * centre - mir[:, ax]
    keep = _inside(tri_l, mir)
    pts, mir = pts[keep], mir[keep]
    if not len(pts):
        return 1.0, 0
    mat_r = m['materials'][kr]
    size = Image.open(os.path.join(texdir, (tex_name(m, mat_r, 'L0ColTex') or tex_name(m, mat_r, 'Col0Tex')) + '.png')).size
    a = texels_read(mat_r, pts, rests[kr], flip_v, size)
    b = texels_read(m['materials'][kl], mir, rests[kl], flip_v, size)
    return float((np.abs(a - b).max(-1) > PAIR_TEXELS).mean()), int(len(pts))


def rest_of(mat, raw):
    """The colour translate an eye rests at before EY-10: EY-4's for an eye with a layer, else its own translate."""
    if mat['switches'].get('Layer1Enable'):
        return tuple(eye_rest_translate(mat, raw))
    return face_translate(mat)


def frames_read(m, texdir, pair, k, rest, flip_v):
    """Which frames of the shared picture, along the pair's axis, eye k reads when it rests at rest: the picture is
    round(ColorUVScale) frames across that axis; a frame is counted when at least 2% of the eye's points read it."""
    from PIL import Image
    mat, ax = m['materials'][k], pair['axis']
    s = (mat['values'].get('ColorUVScaleU', 1.0), mat['values'].get('ColorUVScaleV', 1.0))[ax]
    cells = max(1, int(round(s)))
    size = Image.open(os.path.join(texdir, (tex_name(m, mat, 'L0ColTex') or tex_name(m, mat, 'Col0Tex')) + '.png')).size
    tri = pair['tris'][k]
    lo, hi = tri.reshape(-1, 2).min(0), tri.reshape(-1, 2).max(0)
    gx, gy = np.meshgrid((np.arange(PAIR_RES) + 0.5) / PAIR_RES, (np.arange(PAIR_RES) + 0.5) / PAIR_RES)
    pts = np.stack([lo[0] + gx.ravel() * (hi[0] - lo[0]), lo[1] + gy.ravel() * (hi[1] - lo[1])], 1)
    pts = pts[_inside(tri, pts)]
    if not len(pts):
        return frozenset()
    t = texels_read(mat, pts, rest, flip_v, size)[:, ax]
    f = np.minimum(t * cells // size[ax], cells - 1).astype(int)
    vals, counts = np.unique(f, return_counts=True)
    return frozenset(int(x) for x, c in zip(vals, counts) if c >= 0.02 * len(f))


# How near (in the colour coordinate, a share of the picture) an eye pair's span must come to the picture's half lines.
HALF_LINE = 0.03


def two_drawn_eyes(m, pair):
    """EY-10's "one picture, two drawn eyes" (D-313): as the materials' own numbers place them (raw * ColorUVScale +
    ColorUVTranslate, the same scale and translate for both eyes), the pair spans a stretch of the picture whose two
    ends lie on the picture's half lines (multiples of half the picture, within HALF_LINE), and each eye lies in its own
    half of that stretch: the picture holds the two eyes side by side, each drawn in place. KOFFING: [1.0, 2.0], one eye
    in each half of the picture; JIGGLYPUFF and WIGGLYTUFF: [1.0, 1.5], one eye in each quarter."""
    kl, kr, ax = pair['left'], pair['right'], pair['axis']
    ml, mr = m['materials'][kl], m['materials'][kr]
    keys = (('ColorUVScaleU', 'ColorUVTranslateU'), ('ColorUVScaleV', 'ColorUVTranslateV'))[ax]
    own = lambda x: (x['values'].get(keys[0], 1.0), face_translate(x)[ax])
    if own(ml) != own(mr):
        return False
    s, t = own(ml)
    span = {k: (min(u[ax] for u in pair['raw'][k]) * s + t, max(u[ax] for u in pair['raw'][k]) * s + t) for k in (kl, kr)}
    lo, hi = min(a for a, _ in span.values()), max(b for _, b in span.values())
    ends = [round(lo * 2) / 2, round(hi * 2) / 2]
    if abs(lo - ends[0]) > HALF_LINE or abs(hi - ends[1]) > HALF_LINE or ends[1] - ends[0] < 0.5 - 1e-9:
        return False
    mid = (ends[0] + ends[1]) / 2
    first, second = sorted(span.values())
    return first[1] <= mid + HALF_LINE and second[0] >= mid - HALF_LINE


def eye_pair_rests(m, texdir, flip_v, decoded=None, pack=None):
    """EY-10 over a Pokemon model (D-306, as ruled): {material index: (tu, tv)} for the eyes of every pair the rule
    moves, and a report (one dict per pair with its numbers and its state):
    - 'equal': mirror-equal at EY-4's rest; left alone, byte for byte.
    - 'one picture, two drawn eyes': not mirror-equal, because the picture holds the two eyes side by side, each drawn
      in place (two_drawn_eyes: JIGGLYPUFF, WIGGLYTUFF, KOFFING, D-313); left alone.
    - 'one frame': not mirror-equal, but the picture is one frame across the pair's axis (colour scale under 2 there);
      left alone and listed.
    - 'same frame': not mirror-equal, yet both eyes read the same frames; left alone and listed.
    - 'moved': the two eyes read different frames; both move by the one smallest step that puts the pair's written
      centre on a mirror edge (an integer of the colour coordinate), and the pair is then mirror-equal (GASTLY, MEOWTH).
    - 'tie': two steps are as small (MEOWTH: centre 2.5); the rule does not choose. A fine-tune row (eye_pair_step,
      part "<left>/<right>") names the step, which must be one of the tied steps ('moved by row'); without a row the
      pair is left alone and waits for one.
    - 'listed': the step does not make the pair mirror-equal; left alone, for the fine-tune table (FT-1)."""
    import model_tuning
    if decoded is None:
        decoded = {grp['mesh']: decode_vertices(m['meshes'][grp['mesh']]) for grp in m['groups']}
    pack = pack or CURRENT_PACK
    out, report = {}, []
    for pair in eye_pairs(m, decoded):
        kl, kr, ax = pair['left'], pair['right'], pair['axis']
        ml, mr = m['materials'][kl], m['materials'][kr]
        rests = {kl: rest_of(ml, pair['raw'][kl]), kr: rest_of(mr, pair['raw'][kr])}
        s = (ml['values'].get('ColorUVScaleU', 1.0), ml['values'].get('ColorUVScaleV', 1.0))[ax]
        written = [u[ax] * s + rests[k][ax] for k in (kl, kr) for u in pair['raw'][k]]
        centre = (min(written) + max(written)) / 2
        before, n = mirror_mismatch(m, texdir, pair, rests, flip_v)
        rec = dict(left=ml['name'], right=mr['name'], axis=ax, scale=s, rest=[list(rests[kl]), list(rests[kr])],
                   written_centre=round(centre, 4), mismatch_before=round(before, 4), compared=n)
        report.append(rec)
        if before <= PAIR_SHARE:
            rec['state'] = 'equal'
            continue
        if two_drawn_eyes(m, pair):
            rec['state'] = 'one picture, two drawn eyes'
            continue
        if int(round(s)) < 2:
            rec['state'] = 'one frame'
            continue
        fl, fr = frames_read(m, texdir, pair, kl, rests[kl], flip_v), frames_read(m, texdir, pair, kr, rests[kr], flip_v)
        rec['frames'] = [sorted(fl), sorted(fr)]
        if fl == fr:
            rec['state'] = 'same frame'
            continue
        lo_e, hi_e = math.floor(centre), math.ceil(centre)
        steps = sorted({lo_e - centre, hi_e - centre}, key=lambda d: (abs(d), d))
        tied = len(steps) == 2 and abs(abs(steps[0]) - abs(steps[1])) < 1e-6
        rec['steps'] = [round(d, 4) for d in (steps if tied else steps[:1])]
        if tied:
            row = model_tuning.find(pack, '%s/%s' % (ml['name'], mr['name']), 'eye_pair_step') if pack else None
            if row is None:
                rec['state'] = 'tie'
                continue
            match = [d for d in steps if abs(d - float(row)) < 1e-4]
            if not match:
                raise ValueError('model_tuning: %s %s/%s eye_pair_step %r is not one of the tied steps %s'
                                 % (pack, ml['name'], mr['name'], row, rec['steps']))
            step, state = match[0], 'moved by row'
        else:
            step, state = steps[0], 'moved'
        moved = {k: tuple(r + (step if i == ax else 0.0) for i, r in enumerate(rests[k])) for k in (kl, kr)}
        after, _ = mirror_mismatch(m, texdir, pair, moved, flip_v)
        rec.update(step=round(step, 4), mismatch_after=round(after, 4))
        if after <= PAIR_SHARE:
            out.update(moved)
            rec.update(state=state, rest_after=[list(moved[kl]), list(moved[kr])])
        else:
            rec['state'] = 'listed'
    return out, report


SHADE_OF = {}   # a baked colour picture's name -> the name of its shadow picture baked with the same layer (eye_shade_layered)


def eye_shade_layered(m, mat, texdir, tn, layer, raw, flip_v, rest, steps=None):
    """The shadow picture (ColSdw0Tex) of a material whose colour picture got its layer baked (`eye_layered`): the same layer, the same way,
    into the shadow picture. The shader draws the shaded side from the shadow picture, and that has the same clear texels where the layer
    shows through: unbaked, the shaded side of such an eye showed the colour of what lay under the clear texels (a dark hole in NIDORAN M's
    eye in the shade; the census over every pack: research/nido-eyes-census). Left alone where the pack has no shadow picture of the
    colour picture's size. Records it for `char_extras`."""
    sdw = tex_name(m, mat, 'ColSdw0Tex')
    if not sdw or sdw.startswith('dummy') or not os.path.exists(os.path.join(texdir, sdw + '.png')):
        return
    from PIL import Image
    base = tex_name(m, mat, 'L0ColTex') or tex_name(m, mat, 'Col0Tex')
    with Image.open(os.path.join(texdir, sdw + '.png')) as a, Image.open(os.path.join(texdir, base + '.png')) as b:
        if a.size != b.size:
            return
    SHADE_OF[tn] = eye_layered(texdir, sdw, layer, mat, raw, flip_v, rest, steps)


def material_rules(m, mat, texdir, tn, poly, cols, flip_v, rest=None, steps=None):
    """The colour map, the colour translate, and whether the material is cut out or blended, by the rules that run on
    this model (MR-8). rest: the translate EY-10 moved this eye to (a Pokemon's eye pair), else None.
    Returns (tn, (tu, tv), cut, blend)."""
    sw, v = mat['switches'], mat['values']
    layer = tex_name(m, mat, 'LyCol0Tex')
    has_layer = bool(tn and layer and not layer.startswith('dummy') and os.path.exists(os.path.join(texdir, layer + '.png')) and 3 in cols)
    cut = sw.get('TextureAlphaTestEnable', False) or sw.get('DiscardEnable', False)
    if not is_pokemon_model(m):
        # v0.7.3, unchanged: the layer baked whenever it is named, the material's own translate, cut out only by switch.
        if has_layer:
            tn = iris_baked_073(texdir, tn, layer, mat, [cols[3][vx] for vx in set(poly['faces'])], flip_v)
        return tn, (v.get('ColorUVTranslateU', 0.0), v.get('ColorUVTranslateV', 0.0)), cut, False
    raw = [cols[3][vx] for vx in set(poly['faces'])] if 3 in cols else []
    # The eye's second picture by its own switches and UV transform (EY-1 to EY-7): baked into this eye's own
    # copy of the colour map. Without Layer1Enable there is no layer, whatever the sampler names (EY-3).
    if has_layer and sw.get('Layer1Enable'):
        tn = eye_layered(texdir, tn, layer, mat, raw, flip_v, rest, steps)
        eye_shade_layered(m, mat, texdir, tn, layer, raw, flip_v, rest, steps)
    # An eye with a second picture rests at EY-4's translate, the same one its picture was baked for; an eye of a pair
    # EY-10 moved rests where it was moved to (its picture baked there too).
    if rest is not None:
        tu, tv = rest
    else:
        tu, tv = (eye_rest_translate(mat, raw) if 3 in cols and sw.get('Layer1Enable')
                  else face_translate(mat))
    # D-284: a material no switch marks is drawn with the clearness of the texels it reads: blended where they are
    # mostly partly clear (SCYTHER's wings), cut out where some are clear (PARAS's eye cover, all clear), never solid
    # over clear texels. Read after the eye bake, so a baked eye is solid.
    blend = False
    if not cut:
        clear, partly = alpha_in_use(os.path.join(texdir, tn + '.png') if tn else None, mat, poly, cols, flip_v, (tu, tv))
        blend = partly >= 0.5
        cut = not blend and clear > 0
    return tn, (tu, tv), cut, blend


def face_joint(bones):
    """The joint FT-8 measures the face by: the head ('Head', else the shortest other name with 'head' in it that is not
    an effect locator or a mesh bone), else the waist ('Waist'), else the root. Returns (index, 'head' | 'waist' | 'root')."""
    names = [b['name'] for b in bones]
    if 'Head' in names:
        return names.index('Head'), 'head'
    heads = [n for n in names if 'head' in n.lower() and not n.lower().startswith('eff') and 'Skin' not in n]
    if heads:
        return names.index(sorted(heads, key=len)[0]), 'head'
    if 'Waist' in names:
        return names.index('Waist'), 'waist'
    return 0, 'root'


def joint_worlds(bones, bind, anim, frame):
    """Every joint's world matrix at `frame` of `anim` (bones the clip does not move keep their bind transform), as
    posed() builds them for the vertices."""
    return world_matrices(bones, pose_locals(bones, bind, anim, frame))


# FT-8: a clip whose face turns less than this (degrees, highest against lowest) keeps its first frame.
LEVEL_STILL_DEG = 0.5


def face_pitch(rest, posed_world):
    """The face's angle off level (degrees, + up, - down): the model's forward (+z) carried by the joint's turn away
    from its rest pose, so the rest pose counts as level (research/gastly-facts.md section 7 (d))."""
    def rot(mtx):
        r = mtx[:3, :3]
        return r / np.cbrt(abs(np.linalg.det(r)) or 1.0)
    d = rot(posed_world) @ rot(rest).T @ np.array([0.0, 0.0, 1.0])
    d /= np.linalg.norm(d) or 1.0
    return math.degrees(math.asin(max(-1.0, min(1.0, d[1]))))


def most_level_moment(bones, bind, idle):
    """FT-8: the moment of the Idle clip (seconds) at which the face joint is closest to its rest direction, every frame
    of the clip looked at, the earliest of equals. A clip whose face turns less than LEVEL_STILL_DEG keeps 0.
    Returns dict(t, joint, joint_kind, pitch_t0, pitch).
    """
    ji, kind = face_joint(bones)
    rest = joint_worlds(bones, bind, None, None)[ji]
    last = max(0, int(idle['frames']) - 1)
    fps = float(idle['fps']) or 30.0
    pitches = [face_pitch(rest, joint_worlds(bones, bind, idle, f)[ji]) for f in range(last + 1)]
    best = min(range(len(pitches)), key=lambda f: (abs(pitches[f]), f))
    if max(pitches) - min(pitches) < LEVEL_STILL_DEG:
        best = 0
    return dict(t=round(best / fps, 4), joint=bones[ji]['name'], joint_kind=kind, pitch_t0=round(pitches[0], 1), pitch=round(pitches[best], 1))


def portrait_moment(m, bones, bind, idle):
    """FT-8, a Pokemon-only rule (MR-8): the moment of the idle a portrait holds, for a Pokemon model; None for any other
    (a person's import is unchanged). Nothing in the model file changes; the importer writes it to the manifest."""
    return most_level_moment(bones, bind, idle) if is_pokemon_model(m) else None


def in_place(clip):
    """A clip as the model file plays it: the Origin joint's travel across the ground taken out (its x and z), as the
    clips are written into the file."""
    o = clip['bones'].get('Origin')
    if not o or not o.get('trans'):
        return clip
    trans = [(f, (0.0, v[1], 0.0)) for f, v in o['trans']]
    return dict(clip, bones=dict(clip['bones'], Origin=dict(o, trans=trans)))


def turn_envelope(shapes, scale, lift):
    """FT-9: the cylinder a model turning about its own vertical axis stays inside over its idle: from every frame's
    posed vertices (model units, the model's origin on the axis), the largest distance from the axis and the lowest
    and highest point, in metres as the model is drawn (times `scale`, raised by `lift`)."""
    if not shapes:
        return None
    pts = np.vstack(shapes)
    return dict(radius_m=round(float(np.hypot(pts[:, 0], pts[:, 2]).max()) * scale, 4),
                low_m=round(float(pts[:, 1].min()) * scale + lift, 4),
                high_m=round(float(pts[:, 1].max()) * scale + lift, 4))


# The bones a throw is read from: the locator the ball sits at in the hand (Let's Go's own place for a held ball), else
# the hand; and the shoulder of the same arm, for how far the arm reaches.
THROW_HAND = ('loc_ob_ball', 'RHand')
THROW_SHOULDER = ('RShoulder', 'RArm')
# The arm counts as extended when the hand is at least this fraction of its furthest reach from the shoulder.
THROW_REACH = 0.7


def throw_release(bones, anim):
    """The moment (seconds into the clip) a trainer's hand lets the ball go, from the throw clip's own data and by
    one rule for every pack: of the frames where the arm is extended (the hand at least THROW_REACH of its furthest
    reach from the shoulder), the one where the hand moves fastest forward (+Z, the way a model faces). None when the
    pack has no hand bone, the clip is shorter than three frames or its hand never moves forward."""
    index = {b['name']: i for i, b in enumerate(bones)}
    hand = next((index[n] for n in THROW_HAND if n in index), None)
    shoulder = next((index[n] for n in THROW_SHOULDER if n in index), None)
    frames = int(anim['frames'])
    if hand is None or frames < 3:
        return None
    def world(f):
        locs = []
        for b in bones:
            t, q, s = tuple(b['trans']), quat_xyz(*b['rot']), tuple(b['scale'])
            tr = anim['bones'].get(b['name'])
            if tr:
                tt, qq, ss = sample(tr['trans'], f), sample(tr['rot'], f), sample(tr['scale'], f)
                t, q, s = tt or t, qq or q, ss or s
                if b['name'] == 'Origin' and tt:
                    t = (0.0, tt[1], 0.0)   # in-place, as the model file plays it
            locs.append((t, q, s))
        mats = world_matrices(bones, locs)
        return mats[hand][:3, 3].copy(), (mats[shoulder][:3, 3].copy() if shoulder is not None else None)
    marks = [world(f) for f in range(frames)]
    pos = np.array([h for h, _ in marks])
    forward = np.gradient(pos[:, 2])
    if shoulder is not None:
        reach = np.array([np.linalg.norm(h - s) for h, s in marks])
        candidates = np.where(reach >= THROW_REACH * reach.max())[0]
    else:
        candidates = np.arange(frames)
    best = int(candidates[np.argmax(forward[candidates])])
    if forward[best] <= 0:
        return None
    return round(best / float(anim['fps']), 4)


def travel_speed(a):
    tr = (a['bones'].get('Origin') or {}).get('trans')
    if not tr or len(tr) < 2: return 0.0
    (x0, _, z0), (x1, _, z1) = tr[0][1], tr[-1][1]
    return math.hypot(x1 - x0, z1 - z0) / max(1, a['frames'] - 1) * a['fps']

# A person's or a thing's usual lowest point within this of its origin counts as on the floor: over the 62 people and
# things of the 0.7.6 people table their feet sit 0 to 4 mm off their origin, which is how far a foot moves in a
# standing clip; the faults were 4 cm (the item ball, centred on its origin), 10 cm (the old man lying in his sleep
# clip) and 28 cm (the board).
STAND_TOLERANCE_M = 0.005


def usual_lowest(groups, bones, bind, ibm, skin_list, clip):
    """The usual lowest point of the drawn meshes (native units): the median over the clip (every frame, or about 60 of
    a long one) of each moment's lowest vertex; the bind pose's lowest vertex for a model with no clip. groups: [(pos
    array, cols)] of the meshes the model draws."""
    if clip is None:
        return float(min(pos[:, 1].min() for pos, _ in groups))
    last = max(0, int(clip['frames']) - 1)
    step = max(1, -(-last // 60))
    lows = []
    for f in range(0, last + 1, step):
        skin = skin_matrices(bones, bind, ibm, clip, f) if any(11 in cols and 12 in cols for _, cols in groups) else None   # once for all the meshes
        lows.append(min(float((posed(pos, cols, bones, bind, ibm, skin_list, clip, f, skin) if (11 in cols and 12 in cols) else pos)[:, 1].min())
                        for pos, cols in groups))
    return float(np.median(lows))


# The parts and faces of a model follow Let's Go's standing clip of where it stands (reports/model-parts-census). The default hidden set
# is the Idle clip's; a part another place's standing clip shows otherwise is marked for that place (the field: FieldIdle, a battle:
# BattleIdle) and the game takes the mark there.
STANDING_WAITS = ('fi01_wait', 'ba10_waitA', 'ba10_wait')
FACE_KEYS = ('ColorUVTranslateU', 'ColorUVTranslateV')


def part_shows(name, hidden, clips):
    """{clip: [[seconds, shown]]}: where any clip shows or hides the part `name` otherwise than it stands (hidden where it is in
    `hidden`), every clip that names it says so: a key where it changes, the first at the clip's start (what a part stands as differs
    with the place: field, battle). A clip that names no such part leaves it as it stands."""
    out, stands = {}, name not in hidden
    for clip, (a, _) in (clips or {}).items():
        keys = (a.get('shows') or {}).get(name) or ([(0, a['visible'][name])] if name in a.get('visible', {}) else [])
        changes = [[round(f / float(a['fps']), 4), bool(shown)] for i, (f, shown) in enumerate(keys) if not i or shown != keys[i - 1][1]]
        if changes:
            out[clip] = changes
    return out if any(shown != stands for changes in out.values() for _, shown in changes) else {}


def part_extras(name, hidden, worn_off, field, battle, clips=None):
    """A mesh node's extras. hidden: the parts not drawn by default; worn_off: parts never drawn; field / battle: the visibility
    {part: shown} of the FieldIdle / BattleIdle clip, None where the model has none; clips: {name: (clip, speed)} the model holds,
    whose own showing and hiding of the part is written as lg_shows (part_shows)."""
    out = dict(lg_hidden=True) if name in hidden else {}
    if name not in worn_off:
        for key, shown in (('lg_hidden_field', field), ('lg_hidden_battle', battle)):
            if shown is not None and (shown.get(name, True) is False) != (name in hidden):
                out[key] = name not in hidden
        shows = part_shows(name, hidden, clips)
        if shows:
            out['lg_shows'] = shows
    return out


def standing_translates(files, hashes):
    """{material: {FACE_KEY: value}} the pack's standing clip holds still; {} for a pack with no such clip or no material table."""
    import anim_names
    import material_anim
    index = anim_names.file_indexes(files, hashes)
    name = next((n for want in STANDING_WAITS for n in sorted(index) if n.startswith(want)), None)
    if name is None:
        return {}
    data = files[index[name]][1]
    root = gfbanm.T(data, struct.unpack_from('<I', data, 0)[0])
    frames, table = root.table(0).scalar(1, 'I'), root.table(2)
    out = {}
    for entry in (table.tables(0) if table else []):
        if not entry.off(2):
            continue
        for track in entry.tables(2):
            if track.string(0) in FACE_KEYS:
                values = {v for _, v in material_anim._keys(track.scalar(1, 'B'), track.table(2), 1, frames)}
                if len(values) == 1:
                    out.setdefault(entry.string(0), {})[track.string(0)] = values.pop()
    return out


def rest_as_standing(materials, standing):
    """Sets each eye's and mouth's resting translate to the standing clip's where the material's own differs; returns what changed."""
    changed = []
    for mat in materials:
        if not FACE_NAME.search(mat['name']):
            continue
        for key, value in standing.get(mat['name'], {}).items():
            own = mat['values'].get(key)
            if own is not None and abs(own - value) > 1e-4:
                changed.append((mat['name'], key, own, value))
                mat['values'][key] = value
    return changed


def convert(pack, out, scale=0.01, texdir=None, clips=None, target_height=None, flip_v=True, size_rule=None, walk_floor_pct=None,
            stand=False, battle_clips=None, shiny=False, max_raise_m=0.10, files=None, shiny_out=None, measured=None, travels=False, hide=(),
            ride=False, programs=None, hand_down=False):
    """stand: a person or a thing (the people's import, PM-2): the model is raised or lowered so its usual lowest point in
    its standing clip (Idle; the bind pose for a thing with no clip) is on the floor, when it is more than
    STAND_TOLERANCE_M off it (D-318). Not used for a Pokemon (MR-8), whose floor is set by the height rules below."""
    """clips: optional {glTF clip name: parsed gfbanm}; default finds trainer Idle/Walk/Run.
    target_height: optional height in tiles; overrides scale (used for battle previews).
    size_rule: optional function from the native height (metres at `scale`, first Idle frame, whole
    body) to the height to draw; overrides target_height (decision D-33).
    walk_floor_pct: optional percentile for the walk's lowest point instead of the single lowest vertex,
    for a kind on the override list (D-38: Grimer hides its slime drips under the floor while walking).
    max_raise_m: the most a kind that usually stands below the floor is raised onto it (10 cm; a kind on the importer's list more).
    shiny_out: also write the shiny model there, from this one call (the pack read, its pictures unpacked and the model measured once);
    a failure in it is returned as `shiny_error`, the plain model standing. measured: what the plain model's measuring gave ({shape, scale,
    lift}), for the call that writes the shiny one: taken when the shiny model is of the same shape, else it is measured itself."""
    global CURRENT_PACK, CURRENT_EYE_STEPS, CURRENT_EYE_CLOSED, CURRENT_SLIDE, CURRENT_FLIP_V
    given = dict(scale=scale, texdir=texdir, clips=clips, target_height=target_height, flip_v=flip_v, size_rule=size_rule,
                 walk_floor_pct=walk_floor_pct, stand=stand, battle_clips=battle_clips, max_raise_m=max_raise_m, hide=hide, ride=ride,
                 hand_down=hand_down)
    CURRENT_PACK = os.path.basename(pack)[:-6]
    # files: the pack's files when the caller has read them already (a kind's three conversions read its pack once); read here otherwise
    files = gfpak.read(pack) if files is None else files
    CURRENT_EYE_STEPS = eye_steps.closed_steps(files, gfpak.name_hashes(pack), people=os.path.basename(pack).startswith('tr')) if os.path.basename(pack).startswith(('pm', 'tr')) else {}
    CURRENT_EYE_CLOSED = eye_steps.closed_steps(files, gfpak.name_hashes(pack), absolute=True) if os.path.basename(pack).startswith('pm') else {}
    CURRENT_SLIDE = flame_mask.slide_rates(files, gfpak.name_hashes(pack)) if os.path.basename(pack).startswith('pm') else {}
    CURRENT_FLIP_V = flip_v
    texdir = texdir or os.path.join(os.path.dirname(os.path.abspath(__file__)), 'work', 'tex', os.path.basename(pack)[:-6])
    bntx.export_once([d for _, d in files], texdir)
    # Pokemon packs hold the normal and the shiny (_rare) model: take the normal one (shiny=True: the shiny one).
    cands = [gfbmdl.load(d) for _, d in files if d[:4] == b'\x20\x00\x00\x00']
    m = min(cands, key=lambda c: ((-1 if shiny else 1) * sum('_rare' in n for n in c['textures']), -len(c['meshes'])))
    if os.path.basename(pack).startswith('pm') and is_pokemon_model(m):
        for change in rest_as_standing(m['materials'], standing_translates(files, gfpak.name_hashes(pack))):
            print('  %s: %s %s %g -> %g, as its standing clip holds it' % ((CURRENT_PACK,) + change))
    anims = []
    for i, (_, d) in enumerate(files):
        if d[:4] == b'\x04\x00\x00\x00' and gfbanm.is_gfbanm(d):
            anims.append((i, gfbanm.load(d)))
    if clips is None:
        clips = find_clips(anims)
    else:
        clips = {k: (a, travel_speed(a)) for k, a in clips.items() if a is not None}
    # A person's battle clips (BattleIdle, Throw, LoseStart, Lose), kept beside the field clips for every pack that has them.
    clips.update({k: (a, 0.0) for k, a in (battle_clips or {}).items() if a is not None})
    # "Has a Throw" means "can throw": a pack whose throw has no hand to read a release from keeps no Throw clip.
    release = throw_release(m['bones'], clips['Throw'][0]) if 'Throw' in clips else None
    if release is None:
        clips.pop('Throw', None)
    g = GLB()
    bones = m['bones']
    # A move's model gets its scales as its file says, joint by joint. A Pokemon's and a person's joints all hold them back,
    # as they are drawn today: their unflagged ones are places that effects are tied to.
    if not hand_down:
        bones = [dict(b, own_scale=True) for b in bones]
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
    # BL-3241: a joint with a scale (bind or in any clip) keeps its scale on a helper node under it, and the vertices are
    # skinned to the helper; its children hang from the joint itself, so they do not inherit the scale (their offset is
    # scaled by it in their own translation track). glTF hands every scale down to the children; Let's Go's joints do not.
    scaled = scaled_joints(bones, clips)
    helper = {}
    for i in sorted(scaled):
        g.j['nodes'].append(dict(name=bones[i]['name'] + HELPER_SUFFIX, scale=list(bones[i]['scale'])))
        helper[i] = len(g.j['nodes']) - 1
        g.j['nodes'][i]['scale'] = [1.0, 1.0, 1.0]
        g.j['nodes'][i].setdefault('children', []).append(helper[i])
    for i, b in enumerate(bones):
        p = b['parent']
        if 0 <= p < len(bones) and p != i and p in scaled:
            if b.get('own_scale', True):
                g.j['nodes'][i]['translation'] = [float(s) * float(v) for s, v in zip(bones[p]['scale'], b['trans'])]
            else:       # it takes the scale: it hangs from the node that has it
                g.j['nodes'][p]['children'].remove(i)
                g.j['nodes'][helper[p]].setdefault('children', []).append(i)
    ibm = [np.linalg.inv(x) for x in world_matrices(bones, bind)]
    flat = [v for mtx in ibm for v in mtx.T.flatten()]   # column-major
    ibm_view = g.view(struct.pack('<%df' % len(flat), *flat))
    g.j['accessors'].append(dict(bufferView=ibm_view, componentType=5126, count=len(bones), type='MAT4'))
    g.j['skins'] = [dict(joints=[helper.get(i, i) for i in range(len(bones))], inverseBindMatrices=len(g.j['accessors']) - 1, skeleton=roots[0])]
    skin_list = [i for i, b in enumerate(bones) if not b['rigid']]
    # Meshes Let's Go hides while idling are parts for special moves (Bulbasaur's vine whips, a second
    # set of wings for Pidgeotto and Pidgeot, Sandslash's rolled-up ball, Gengar's mask). The game does
    # not play visibility tracks yet: they stay in the file marked hidden (node extras lg_hidden), so a
    # later attack clip can show them, and are left out of every measure; drawn, Sandslash's ball sat
    # 0.6 m under the floor (D-36).
    idle_anim = (clips.get('Idle') or (None,))[0]
    hidden = {k for k, shown in (idle_anim or {}).get('visible', {}).items() if not shown} | set(hide)
    field, battle = (None if key not in clips else clips[key][0].get('visible', {}) for key in ('FieldIdle', 'BattleIdle'))
    def kept(grp):
        return bones[grp['bone']]['name'] not in hidden
    # ride: a mesh without weights goes with its own bone where a clip moves it (an effect model's pieces: SHARPEN's cube).
    moving = moved_bones(bones, clips) if ride and clips else set()
    mesh_nodes = []
    # What the size and the floor are measured from: the skeleton, the meshes and each material's name and shader (not its pictures or colours).
    shape = (m['bones'], m['groups'], m['meshes'], [(x.get('name'), x.get('shader')) for x in m['materials']])
    known = measured if measured is not None and measured['shape'] == shape else None
    # EY-10: a Pokemon's left and right eye pair shows one frame, mirrored (a Pokemon-only rule, MR-8).
    pair_rests, pair_report = eye_pair_rests(m, texdir, flip_v) if is_pokemon_model(m) else ({}, [])
    iris_written, iris_raws = {}, {}
    face_seen = {}      # each face part as written, for the filler rule (face_filler)
    # The face parts a layer's mask lists, and the eye table: written by Let's Go's own place (file_rest).
    face_motion = lg_motion.collect(files, gfpak.name_hashes(pack)) if CURRENT_PACK.startswith('pm') and is_pokemon_model(m) else None
    face_parts = lg_motion.listed(face_motion['layers']) if face_motion else set()
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        pos = [tuple(v[:3]) for v in cols[0]]
        nrm = []
        for v in cols.get(1, [(0, 1, 0)] * n):
            l = math.sqrt(v[0] ** 2 + v[1] ** 2 + v[2] ** 2) or 1
            nrm.append((v[0] / l, v[1] / l, v[2] / l))
        if ride and not (11 in cols and 12 in cols):     # an effect model's weightless mesh
            pos, nrm = in_bone_space(pos, nrm, world_matrices(bones, bind)[grp['bone']])
        uv = [(u[0], 1.0 - u[1] if flip_v else u[1]) for u in cols.get(3, [(0, 0)] * n)]   # trainer V runs bottom-up
        attrs = dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc(nrm, 'VEC3'), TEXCOORD_0=g.acc(uv, 'VEC2'))
        joints = weights = None
        if 11 in cols and 12 in cols:
            joints, weights = [], []
            for ids, ws in zip(cols[11], cols[12]):
                ws = [x / 255.0 for x in ws]
                tot = sum(ws) or 1.0
                joints.append(tuple(skin_list[k] if k < len(skin_list) else 0 for k in ids))
                weights.append(tuple(x / tot for x in ws))
        elif grp['bone'] in moving:
            joints, weights = ridden(n, grp['bone'])
        if joints is not None:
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
            # The eye, translate and clearness rules run only on the kinds of model they were counted for (MR-8).
            listed = mat['name'] in face_parts
            tn, (tu, tv), cut, blend = material_rules(m, mat, texdir, tn, poly, cols, flip_v,
                                                      file_rest(mat) if listed else pair_rests.get(poly['material']),
                                                      face_offsets(mat, face_motion['tables'].get('eye01')) if listed else None)
            if programs and mat['name'] in programs:
                # The player draws this part with the material's own program: the mesh keeps what that reads, no picture is baked.
                # (a program turns v over itself, so its coordinates are the file's own)
                extra = dict(attrs, TEXCOORD_0=g.acc([(u[0], u[1]) for u in cols.get(3, [(0, 0)] * n)], 'VEC2'))
                if 4 in cols:
                    extra['TEXCOORD_1'] = g.acc([(u[0], u[1]) for u in cols[4]], 'VEC2')
                if 5 in cols:       # a third set of places (a mask's): the loader takes it by this name (made_material.rs)
                    extra['_UV2'] = g.acc([(u[0], u[1]) for u in cols[5]], 'VEC2')
                if 7 in cols:
                    extra['COLOR_0'] = g.acc([tuple(x / 255.0 for x in c[:4]) for c in cols[7]], 'VEC4')
                mid = g.material(mat['name'], None, False, True, None, char_extras(g, m, mat, texdir, None))
                if programs[mat['name']] != 'solid':
                    g.j['materials'][mid]['alphaMode'] = 'BLEND'
                prims.append(dict(attributes=extra, indices=g.acc(poly['faces'], 'SCALAR', comp=5125, target=34963), material=mid))
                continue
            card = None
            fx_picture, fx_factor = (None, None) if tn else fx_colour(m, mat, texdir)
            tn = tn or fx_picture
            ex = char_extras(g, m, mat, texdir, tn)
            if ex is None:
                continue
            step = CURRENT_EYE_STEPS.get(mat['name'])      # a Pokemon's and a person's: the game blinks both
            closed = CURRENT_EYE_CLOSED.get(mat['name'])
            if closed:      # from where the material was written to the clip's closed cell
                step = closed_step(mat, closed)
            if step and any(step) and ex['kind'] == KIND_CHAR:
                # Sleep look: the eye's colour cell moves by the eye clip's closed step. The glTF's v runs down where Let's
                # Go's translate runs the other way (the UVs below are written 1 - v when flipped).
                ex['eye_closed'] = [step[0], -step[1] if flip_v else step[1]]
            if ex['kind'] == KIND_GAS:
                # See-through, both faces, no colour map of its own (the shader samples the mask and smoke).
                mid = g.material(mat['name'], None, False, True, None, ex)
                g.j['materials'][mid]['alphaMode'] = 'BLEND'
            elif ex['kind'] == KIND_FIRE and ex['tex'][4] >= 0:
                # A masked flame (BUG-3e9810ab): the mask mesh IS the flame, cut by its two mask pictures in the game, coloured from the core's pictures.
                mid = g.material(mat['name'], None, True, True, None, ex)
                fm = g.j['materials'][mid]
                fm['emissiveFactor'] = [1.0, 0.85, 0.6]
                fa = write_flame_mask(g, mat, m, texdir, ex, poly, pos, nrm, uv, joints, weights, flip_v)
                prims.append(dict(attributes=fa, material=mid))
                continue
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
                # opaque, the slime layer's clear texels covered the body almost black (look report, D-34). `cut` and
                # `blend` come from material_rules: the switches for every model, the clearness rule for Pokemon only.
                # A card drawn in one colour keeps its picture's shape (a leaf, not a square board).
                two = fx_two(m, mat, texdir) if fx_factor and not tn else None
                if two:
                    fx_factor = (1.0, 1.0, 1.0)      # the colours are in the picture
                streak = None if two else fx_streak(m, mat, texdir)
                if streak:
                    tn, fx_factor = None, None       # the colours are in the picture
                card = two or streak or ((fx_shape(m, mat, texdir) or fx_multi(m, mat, texdir)) if fx_factor and not tn else None)
                if card:
                    ex['tex'][0] = g.wrapped(g.image(card), None)
                mid = g.material(mat['name'] + ('__blend' if blend else ''), card or (os.path.join(texdir, tn + '.png') if tn else None),
                                 cut or bool(card), cut or bool(card), [*fx_factor[:3], 1.0] if fx_factor else None, ex)
                if blend:
                    g.j['materials'][mid]['alphaMode'] = 'BLEND'
                alpha = fx_alpha(mat)
                if alpha is not None and not fx_solid(mat, 'baseColorTexture' in g.j['materials'][mid]['pbrMetallicRoughness']):
                    blended = g.j['materials'][mid]
                    blended['alphaMode'] = 'BLEND'
                    blended.pop('alphaCutoff', None)
                    factor = blended['pbrMetallicRoughness'].get('baseColorFactor', [1.0, 1.0, 1.0, 1.0])
                    blended['pbrMetallicRoughness']['baseColorFactor'] = factor[:3] + [round(float(alpha), 4)]
                # The colour map's own wrap mode: Pokemon bodies mirror it across U (BL-2920).
                pbr = g.j['materials'][mid]['pbrMetallicRoughness']
                if 'baseColorTexture' in pbr:
                    wrap = mat.get('wraps', {}).get('L0ColTex') or mat.get('wraps', {}).get('Col0Tex')
                    pbr['baseColorTexture']['index'] = g.wrapped(pbr['baseColorTexture']['index'], wrap)
            pa = attrs
            su, sv = mat['values'].get('ColorUVScaleU', 1.0), mat['values'].get('ColorUVScaleV', 1.0)
            su, sv = fx_tile(mat, (fx_picture is not None and tn == fx_picture) or (card or '').endswith('__shape.png')) or (su, sv)
            # (what a sliding iris is composed by: the translate written and the eye's own coordinates)
            iris_written[mat['name']] = (tu, tv)
            iris_raws.setdefault(mat['name'], []).extend(cols[3][vx] for vx in set(poly['faces']) if 3 in cols)
            if (su, sv, tu, tv) != (1.0, 1.0, 0.0, 0.0):
                # Pokemon eyes select an atlas cell with a per-material UV transform (uv * scale + translate)
                raw = cols.get(3, [(0, 0)] * n)
                tuv = written_uv(raw, (su, sv), (tu, tv), flip_v)
                pa = dict(attrs, TEXCOORD_0=g.acc(tuv, 'VEC2'))
            if CURRENT_PACK.startswith('pm') and ex['kind'] == KIND_CHAR and tn:
                wraps = mat.get('wraps', {})
                face_seen.setdefault(mat['name'], []).append((tuv if (su, sv, tu, tv) != (1.0, 1.0, 0.0, 0.0) else uv, poly['faces'],
                                                             os.path.join(texdir, tn + '.png'), wraps.get('L0ColTex') or wraps.get('Col0Tex') or (0, 0)))
            tint = own_tint(mat, cols)
            if tint:
                pa = dict(pa, COLOR_0=g.acc(tint, 'VEC4'))
            prims.append(dict(attributes=pa, indices=g.acc(poly['faces'], 'SCALAR', comp=5125, target=34963), material=mid))
        g.j['meshes'].append(dict(name=bones[grp['bone']]['name'], primitives=prims))
        node = dict(name='mesh_' + bones[grp['bone']]['name'], mesh=len(g.j['meshes']) - 1)
        extras = part_extras(bones[grp['bone']]['name'], hidden, set(hide), field, battle, clips)
        if extras:
            node['extras'] = extras
        if 'JOINTS_0' in attrs: node['skin'] = 0
        g.j['nodes'].append(node)
        mesh_nodes.append(len(g.j['nodes']) - 1)
    native_m = None
    lift = 0.0
    unraised = 0.0
    walk_low = None
    walk_touch = None
    ride_low = None
    ride_top = None
    field_low = None
    idle_s = None
    float_m = 0.0
    check_m = []
    portrait = None
    envelope = None
    if known is None and clips.get('Idle') is not None:
        a = clips['Idle'][0]
        idle_s = round(max(1, a['frames'] - 1) / float(a['fps']), 4)
        portrait = portrait_moment(m, bones, bind, a)
    if known is not None:
        scale, lift = known['scale'], known['lift']      # measured when the plain model was written
    elif target_height or size_rule:
        # One height measure everywhere (D-34): the whole Pokemon (every PokeDefault mesh, not a flame,
        # gas or other effect; the largest mesh alone is not always the body) posed at every frame of
        # its Idle clip, and the median of those heights. The bind pose can be far off (Bulbasaur's vines
        # stand upright in it), one frame catches fliers at one point of the wing beat, and a few evenly
        # spaced frames can all land on the same phase (Golbat beats its wings four times per clip).
        idle = clips.get('Idle')
        def drawn(mat):
            sh = mat['shader'] or ''
            if sh.startswith('PokeFireMask') or sh.startswith('PokeSmokeMask') or is_floor_pool(mat):
                return False
            gas = sh.startswith('PokeFireCore') and any((x['shader'] or '').startswith('PokeSmokeMask') for x in m['materials'])
            return not gas
        groups = []
        for grp in m['groups']:
            if not kept(grp):
                continue
            mesh = m['meshes'][grp['mesh']]
            mats = [m['materials'][q['material']] for q in mesh['polys']]
            # Mega Gengar's body has its own shader (PokeMegaGangarShader); its floor pool does not count as a body.
            body = any((x['shader'] or '').startswith(('PokeDefault', 'PokeMegaGangar')) and not is_floor_pool(x) for x in mats)
            shown = any(drawn(x) for x in mats)
            if not (body or shown):
                continue
            _, cols = decode_vertices(mesh)
            groups.append((np.array([v[:3] for v in cols[0]], dtype=np.float64), cols, body, shown))
        def pose(f):
            parts, every = [], []
            skin = skin_matrices(bones, bind, ibm, idle[0], f) if idle is not None and any(11 in cols and 12 in cols for _, cols, _, _ in groups) else None
            for pos, cols, body, shown in groups:
                if idle is not None and 11 in cols and 12 in cols:
                    pos = posed(pos, cols, bones, bind, ibm, skin_list, idle[0], f, skin)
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
            if -usual * scale <= max_raise_m:
                lift = -usual * scale
            else:
                unraised = round(-usual * scale, 3)
        # How high it usually floats (0 for kinds on the ground), for framing the look report's pictures.
        float_m = round(max(0.0, usual * scale + lift), 3)
        # The field clips with the same raise (D-36): the usual lowest point of the walk and of the field
        # idle, metres above the floor (negative is under). Roaming Pokemon play these; feet sinking or
        # floating while roaming is where a player sees it.
        def usual_high(clip):
            last_f = max(0, int(clip['frames']) - 1)
            fstep = max(1, -(-last_f // 60))
            found = []
            for f in range(0, last_f + 1, fstep):
                skin = skin_matrices(bones, bind, ibm, clip, f) if any(11 in cols and 12 in cols for _, cols, body, _ in groups if body) else None
                parts = [posed(pos, cols, bones, bind, ibm, skin_list, clip, f, skin) if (11 in cols and 12 in cols) else pos for pos, cols, body, _ in groups if body]
                if parts:
                    found.append(float(np.vstack(parts)[:, 1].max()))
            return round(float(np.median(found)) * scale + lift, 3) if found else 0.0
        def usual_low(clip, touch=False, pct=None):
            last_f = max(0, int(clip['frames']) - 1)
            fstep = max(1, -(-last_f // 60))
            found = []
            for f in range(0, last_f + 1, fstep):
                parts = []
                skin = skin_matrices(bones, bind, ibm, clip, f) if any(11 in cols and 12 in cols for _, cols, body, _ in groups if body) else None
                for pos, cols, body, _ in groups:
                    if body:
                        parts.append(posed(pos, cols, bones, bind, ibm, skin_list, clip, f, skin) if (11 in cols and 12 in cols) else pos)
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
        # Where the ride pose usually stands against the floor (metres at the size drawn: a flier hovers, a swimmer sinks).
        if clips.get('RideIdle') is not None:
            ride_low = usual_low(clips['RideIdle'][0])
            # How high the ride pose reaches (metres at the size drawn): the camera keeps the rider in view by it.
            ride_top = max(usual_high(clips[k][0]) for k in ('RideIdle', 'RideWalk') if clips.get(k) is not None)
        # The look report's check (D-34): everything the game draws (flames too), at nine moments an
        # eighth of the Idle clip apart; the sheet holds the pose at the same moments.
        for i in range(9):
            _, every = pose(i * last / 8 if idle is not None else None)
            check_m.append(round(float(every[:, 1].max() - every[:, 1].min()) * scale, 3))
        # FT-9, a Pokemon-only rule (MR-8): the turning envelope of the idle the POKeDEX page plays, every frame of it,
        # posed as the model file plays it (the root's travel across the ground taken out, as the clips are written).
        if is_pokemon_model(m):
            clip = in_place(idle[0]) if idle is not None else None
            shapes = []
            for f in (range(0, last + 1) if idle is not None else [None]):
                skin = skin_matrices(bones, bind, ibm, clip, f) if clip is not None and any(11 in cols and 12 in cols for _, cols, _, shown in groups if shown) else None
                every = [posed(pos, cols, bones, bind, ibm, skin_list, clip, f, skin) if (clip is not None and 11 in cols and 12 in cols) else pos
                         for pos, cols, _, shown in groups if shown]
                if every:
                    shapes.append(np.vstack(every))
            envelope = turn_envelope(shapes, scale, lift)
    if known is None and stand and not (target_height or size_rule):
        # D-318: a person or a thing stands its usual lowest point on the floor (the game stands its origin there).
        drawn_groups = []
        for grp in m['groups']:
            if not kept(grp):
                continue
            mesh = m['meshes'][grp['mesh']]
            if not any(char_extras_drawn(m['materials'][q['material']], m) for q in mesh['polys']):
                continue
            _, cols = decode_vertices(mesh)
            drawn_groups.append((np.array([v[:3] for v in cols[0]], dtype=np.float64), cols))
        if drawn_groups:
            usual = usual_lowest(drawn_groups, bones, bind, ibm, skin_list, idle_anim)
            if abs(usual * scale) > STAND_TOLERANCE_M:
                lift = round(-usual * scale, 4)
    root = dict(name='letsgo_char', scale=[scale] * 3, children=roots + mesh_nodes)
    if lift != 0:
        root['translation'] = [0.0, lift, 0.0]
    g.j['nodes'].append(root)
    g.j['scenes'][0]['nodes'] = [len(g.j['nodes']) - 1]
    index = {b['name']: i for i, b in enumerate(bones)}
    g.j['animations'] = []
    written = {}
    for name, (a, _) in clips.items():
        # One motion under two names (Attack is also ba20_buturi01) is stored once: the second name's channels use the
        # first one's accessors (BL-3241).
        twin = written.get(id(a))
        if twin is not None:
            g.j['animations'].append(dict(name=name, channels=[dict(c, target=dict(c['target'])) for c in twin[0]], samplers=[dict(s) for s in twin[1]]))
            continue
        chans, samps = [], []
        fps = float(a['fps'])
        frames = int(a['frames'])
        # Children of a scaled joint whose offset must follow the joint's scale in this clip, though the clip does not
        # move them (BL-3241).
        names = list(a['bones'])
        for i, b in enumerate(bones):
            p = b['parent']
            if b['name'] not in a['bones'] and b.get('own_scale', True) and 0 <= p < len(bones) and p != i and p in scaled and (a['bones'].get(bones[p]['name']) or {}).get('scale'):
                names.append(b['name'])
        for bname in names:
            if bname not in index: continue
            ni = index[bname]
            tr = a['bones'].get(bname) or dict(trans=None, rot=None, scale=None)
            par = bones[ni]['parent']
            psc = (a['bones'].get(bones[par]['name']) or {}).get('scale') if 0 <= par < len(bones) and par != ni and par in scaled else None
            for path, keys in (('translation', tr['trans']), ('rotation', tr['rot']), ('scale', tr['scale'])):
                target = helper[ni] if (path == 'scale' and ni in helper) else ni
                if path == 'translation' and bname == 'Origin' and keys and not travels:   # a scene's own motion says where its person goes
                    keys = [(f, (0.0, v[1], 0.0)) for f, v in keys]   # in-place locomotion
                if path == 'translation' and bones[ni].get('own_scale', True) and par in scaled and 0 <= par < len(bones) and par != ni:
                    # The offset is scaled by the parent's scale (its track, else its bind scale), every frame.
                    pb = bones[par]
                    if psc:
                        keys = [(f, tuple(float(x) * float(y) for x, y in zip(sample(psc, f), sample(keys, f) or bones[ni]['trans']))) for f in range(frames)]
                    elif keys and any(abs(float(s) - 1.0) > 1e-6 for s in pb['scale']):
                        keys = [(f, tuple(float(s) * float(x) for s, x in zip(pb['scale'], v))) for f, v in keys]
                if not keys: continue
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
                chans.append(dict(sampler=len(samps) - 1, target=dict(node=target, path=path)))
        written[id(a)] = (chans, samps)
        g.j['animations'].append(dict(name=name, channels=chans, samplers=samps))
    face_report = None
    if CURRENT_PACK.startswith('pm') and is_pokemon_model(m):
        # The motions' own faces, the blink and the expressions, as data beside the model (lg_motion).
        block, face_report = lg_motion.faces(m['materials'], face_motion, {name: a for name, (a, _) in clips.items()}, flip_v)
        for part, shift in face_filler.prune(g.j['materials'], block, face_seen):
            print('  %s: %s: the face cell at %s lies on the sheet\'s filler, not written' % (CURRENT_PACK, part, shift))
        if block:
            g.j['scenes'][0].setdefault('extras', {})['lg_faces'] = block

            def picture_path(mm, sampler):
                t = tex_name(m, mm, sampler)
                path = t and not t.startswith('dummy') and os.path.join(texdir, t + '.png')
                return path if path and os.path.exists(path) else None
            lg_iris.attach(g, m['materials'], {name: a for name, (a, _) in clips.items()}, picture_path, iris_written, iris_raws, flip_v)
    for k in ('textures', 'images'):
        if not g.j[k]: del g.j[k]
    g.save(out)
    shiny_error = None
    if shiny_out:
        try:
            convert(pack, shiny_out, files=files, shiny=True, measured=dict(shape=shape, scale=scale, lift=lift), **given)
        except MemoryError:      # the whole kind is made again alone, never left without its shiny model
            raise
        except Exception as e:
            shiny_error = e
    speeds = {k: round(v[1] * scale, 3) for k, v in clips.items()}
    info_scale = scale
    return dict(throw_release=release, bones=len(bones), meshes=len(g.j['meshes']), clips=list(clips), native_speed=speeds, scale=round(info_scale, 5),
                native_m=native_m, height=target_height, idle_s=idle_s, lift_m=round(lift, 4), float_m=float_m,
                check_m=check_m, hidden=sorted(hidden), unraised_m=unraised, walk_low_m=walk_low,
                walk_touch_m=walk_touch, field_low_m=field_low, ride_low_m=ride_low, ride_top_m=ride_top, portrait=portrait, envelope=envelope, eye_pairs=pair_report, faces=face_report,
                shiny_error=shiny_error)

if __name__ == '__main__':
    a = sys.argv[1:]
    sc = float(a[a.index('--scale') + 1]) if '--scale' in a else 0.01
    print(json.dumps(convert(a[0], a[1], sc)))
