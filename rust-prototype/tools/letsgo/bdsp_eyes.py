"""Brilliant Diamond: the eyes, the resting material animation and the alpha mode of a material (0.20.0; rules BD-11, BD-9 replaced by BD-21 to BD-24).

Pure Python, standard library only. Ported from the feasibility converter's proven code (bdsp2glb.py of the planning work: the five kinds'
look pictures) into functions that take plain inputs, so they run on made-up pictures. bdsp_unity.py builds a `Pic` from a Texture2D and calls these.
Everything about what the game's own script does is INFERRED from values, not read (bdsp-m1-m4-facts.md section 5), and is checked by the
real-file run (design 0.18.0-bd-importer-start.md R10).

BD-21  The resting UV translate of a material property is the position of its CusAnimMat_* node at the idle clip's first frame x 100
       (the eye frames step 0.0025 and 0.005, a quarter and a half of the picture), plus the material's own offset (rest_translate).
BD-22  EY-4: when the material has a ColorBase and the translate alone leaves the used UV range straddling two frames of the sheet while the
       translate plus the base puts it inside one, the base is added (eye_translate).
BD-23  The eye is baked once at rest into one picture covering only the UV area its triangles use (up to 256 px a side, never under 32):
       EY-1 (the material's _SwitchPriority on): the layer under the eye picture, shown through its clear texels; EY-2 (off): the layer over
       the picture by its own alpha times _Layer1OverLerpValue (bake_layer). The layer's tint is _L1ConstantColor0.
BD-24  A node CusAnimVis_<renderer> at the idle's first frame with x under -0.005 hides that renderer's mesh (written lg_hidden); 0 shows it.
BD-9'' The alpha mode of a material is read from the material itself, as Unity draws it (material_alpha_mode): the blend state the material holds
       (_SrcBlend, _DstBlend, with _BlendMode as a cross-check) and, for a cut-out material, its keyword or _Mode. No picture's pixels decide it.
       Eye blinking, the eye01 clip and _blinkProcess are not made: the eyes stay at their resting frame (as Let's Go's importer's first release).
"""
import math
import struct
import zlib

GL_REPEAT, GL_CLAMP, GL_MIRROR = 10497, 33071, 33648
UNITY_WRAP = {0: 'repeat', 1: 'clamp', 2: 'mirror', 3: 'mirror'}    # Texture2D m_WrapU / V: 0 repeat, 1 clamp, 2 mirror, 3 mirror-once


class Pic:
    """A decoded picture: size, rows top-down of (r, g, b, a) ints, and the picture's own wrap modes (Unity's numbers)."""

    def __init__(self, name, w, h, pixels, wrap=(0, 0)):
        if len(pixels) != w * h:
            raise ValueError('picture %s: %d pixels for %d x %d' % (name, len(pixels), w, h))
        self.name, self.W, self.H, self.px, self.wrap = name, w, h, pixels, tuple(wrap)

    def at(self, x, y):
        return self.px[y * self.W + x]

    def min_alpha(self):
        return min(p[3] for p in self.px)


def wrap1(c, mode):
    """A coordinate through one of Unity's wrap modes; clamp stays just inside, mirror folds every second tile."""
    if mode == 1:
        return min(max(c, 0.0), 0.999999)
    if mode in (2, 3):
        f = c % 2.0
        return (2.0 - f if f > 1.0 else f) * 0.999999
    return c % 1.0


def sample_pic(p, u, v):
    """Unity UV (v up) through the picture's own wrap, nearest texel."""
    uu, vv = wrap1(u, p.wrap[0]), wrap1(v, p.wrap[1])
    return p.at(min(p.W - 1, int(uu * p.W)), min(p.H - 1, int((1.0 - vv) * p.H)))


def gl_sample(p, u, v, wrap_s, wrap_t):
    """glTF UV (v down) through a sampler's GL wrap modes, nearest texel: the way the written file will be read."""
    def w(c, m):
        if m == GL_MIRROR:
            f = c % 2.0
            return 2.0 - f if f > 1.0 else f
        if m == GL_CLAMP:
            return min(max(c, 0.0), 1.0)
        return c % 1.0
    return p.at(min(p.W - 1, max(0, int(w(u, wrap_s) * p.W))), min(p.H - 1, max(0, int(w(v, wrap_t) * p.H))))


# ---- BD-21, BD-22: where the picture rests ----

def rest_translate(node_pos, base=(0.0, 0.0)):
    """The UV translate at rest: the CusAnimMat node's idle position x 100 plus the property's own base. node_pos None: no node, the base."""
    if node_pos is None:
        return (float(base[0]), float(base[1]))
    return (node_pos[0] * 100.0 + base[0], node_pos[1] * 100.0 + base[1])


def eye_translate(rest, scale, color_base, raw_uv_range):
    """EY-4: [u, v] translate with the ColorBase added in an axis when that puts the used raw UV range inside one frame of the sheet and the
    translate alone does not. raw_uv_range: ((u_lo, u_hi), (v_lo, v_hi)) of the triangles' raw UVs; scale: the picture's m_Scale."""
    ct = [rest[0], rest[1]]
    if not any(color_base):
        return ct
    for k in (0, 1):
        s_, b_ = scale[k], color_base[k]
        cells = max(1, int(round(abs(s_))))
        lo, hi = raw_uv_range[k]

        def inside(tt):
            a1, a2 = sorted(((lo * s_ + tt) * cells, (hi * s_ + tt) * cells))
            return math.floor(a1 + 1e-6) == math.floor(a2 - 1e-6)
        if b_ and inside(ct[k] + b_) and not inside(ct[k]):
            ct[k] += b_
    return ct


# ---- BD-23: the bake ----

# Output-encoding choices of the glTF the importer writes. The game's data holds no value for any of them (a picture's size on screen, how much
# of the surround a baked eye keeps are decisions about the file, not facts of the game), so each
# is named once here with what it does; none changes what a Pokemon looks like beyond the file's size.
BAKE_MARGIN = 0.02         # the share of the used UV box kept around it, so a bilinear read at the box's edge stays inside the baked picture
BAKE_MIN_PX, BAKE_MAX_PX = 32, 256       # the baked picture's side: never a smear below 32, never more than the eye's own picture needs


def bake_layer(colour, layer, scale, translate, layer_scale, layer_translate, uvs, switch_priority, over=1.0, tint=(1.0, 1.0, 1.0)):
    """The one picture an eye (or any USE_LAYER1 material) is written as. colour, layer: Pic. uvs: the raw (u, v) of the vertices the material's
    triangles use. Returns (Pic baked, covering (u0, du, v1, dv)): a vertex's new UV is ((u - u0) / du, (v1 - v) / dv), clamp-wrapped."""
    us, vs = [u for u, _ in uvs], [v for _, v in uvs]
    u0, u1, v0, v1 = min(us), max(us), min(vs), max(vs)
    du, dv = (u1 - u0) or 1e-3, (v1 - v0) or 1e-3
    u0 -= du * BAKE_MARGIN
    u1 += du * BAKE_MARGIN
    v0 -= dv * BAKE_MARGIN
    v1 += dv * BAKE_MARGIN
    du, dv = u1 - u0, v1 - v0
    wo = max(BAKE_MIN_PX, min(BAKE_MAX_PX, int(math.ceil(du * abs(scale[0]) * colour.W))))
    ho = max(BAKE_MIN_PX, min(BAKE_MAX_PX, int(math.ceil(dv * abs(scale[1]) * colour.H))))
    out = []
    for y in range(ho):
        rv = v1 - (y + 0.5) / ho * dv
        for x in range(wo):
            ru = u0 + (x + 0.5) / wo * du
            c = sample_pic(colour, ru * scale[0] + translate[0], rv * scale[1] + translate[1])
            lc = sample_pic(layer, ru * layer_scale[0] + layer_translate[0], rv * layer_scale[1] + layer_translate[1])
            lr = [lc[k] * tint[k] for k in range(3)]
            if switch_priority:        # EY-1: the layer under the eye picture, through its clear texels
                a = c[3] / 255.0
                rgb, al = [c[k] * a + lr[k] * (1 - a) for k in range(3)], 255
            else:                      # EY-2: the layer over the picture by its own alpha
                k_ = lc[3] / 255.0 * over
                rgb, al = [c[k] * (1 - k_) + lr[k] * k_ for k in range(3)], c[3]
            out.append((int(rgb[0] + 0.5), int(rgb[1] + 0.5), int(rgb[2] + 0.5), al))
    return Pic(colour.name + '__' + layer.name, wo, ho, out, (1, 1)), (u0, du, v1, dv)


def baked_uv(uv, covering):
    u0, du, v1, dv = covering
    return ((uv[0] - u0) / du, (v1 - uv[1]) / dv)


# ---- BD-24: hidden meshes ----

class UndecidedVisibility(ValueError):
    """A visibility node holds a value the game's two states do not: the kind fails, named."""


# A CusAnimVis_<renderer> node is a flag the game's clips set by its local x. The battle prefabs of kinds 152-386 hold every such node's own
# Transform at exactly -0.01 (the renderer hidden) or 0 (shown), and those are the two values the clips move it between
# (a survey of every CusAnimVis node of those kinds, 12-08). The importer reads the node at the idle's first frame and takes only those two values, compared as the
# 32-bit floats the file stores; any other value is not decided by the file and fails the kind, never a cut between the two.
VIS_HIDDEN_X = struct.unpack('<f', struct.pack('<f', -0.01))[0]
VIS_SHOWN_X = 0.0


def hidden_renderers(vis_nodes):
    """vis_nodes: {renderer name: x of its CusAnimVis node at the idle's first frame} -> the set of renderers written hidden.
    Raises UndecidedVisibility for an x that is neither of the game's two values."""
    hidden = set()
    for name, x in vis_nodes.items():
        x32 = struct.unpack('<f', struct.pack('<f', x))[0]
        if x32 == VIS_HIDDEN_X:
            hidden.add(name)
        elif x32 != VIS_SHOWN_X:
            raise UndecidedVisibility('%s: its CusAnimVis node is at x %r at the idle\'s first frame: neither -0.01 (hidden) nor 0 (shown)' % (name, x))
    return hidden


# ---- BD-9'': the alpha mode of a material ----

class UndecidedMode(ValueError):
    """The material's own fields do not say how the game draws it: the kind fails, named."""


# Every material the importer writes (the ones with a colour picture, _Col0Tex) is drawn by the shader Mitake/MitakeStandardBumpShader of the shared
# `shaders` bundle. What that shader does with a material's floats, read from the shader itself (its pass state and its fragment programs,
# printed by tools/letsgo/bdsp_shader_facts.py):
#   - its ForwardBase pass blends with `Blend [_SrcBlend] [_DstBlend]` (rtBlend0 names the two properties), alpha-to-coverage off: the
#     material's own two floats are the blend state (UnityEngine.Rendering.BlendMode numbers: Zero 0, One 1, SrcAlpha 5, OneMinusSrcAlpha 10);
#   - none of its 16 fragment programs has a discard (KIL): no pixel is ever cut, whatever _DiscardValue holds;
#   - the alpha it writes is the picture's alpha for _BlendMode 0, that alpha times _ConstantAlpha for _BlendMode 1, 2 and 3, and
#     (alpha * _ConstantAlpha >= _DiscardValue ? 1 : 0) for _BlendMode 4 (the only use of _DiscardValue). The battle materials of the game use
#     _BlendMode 0, 1 and 2 only (a survey of every battle material, 12-08): a material with 4 raises, since its _DiscardValue would decide the alpha.
ANALYSED_SHADER = 'Mitake/MitakeStandardBumpShader'
# blend state -> (glTF alphaMode, the blend the game builds the material with: extras.lg.blend). glTF has no additive or premultiplied mode, so
# the file says BLEND and extras.lg.blend says which: src/letsgo_material.rs builds AlphaMode::Add for 'add' (SrcAlpha, One), AlphaMode::Premultiplied
# for 'premultiplied' (One, OneMinusSrcAlpha), and AlphaMode::Premultiplied with alpha 0 for 'add_one' (One, One: the colour added whole).
BLEND_STATES = {(1, 0): ('OPAQUE', None), (5, 10): ('BLEND', None), (1, 10): ('BLEND', 'premultiplied'), (5, 1): ('BLEND', 'add'), (1, 1): ('BLEND', 'add_one')}
BLENDS = ('add', 'premultiplied', 'add_one')
# The game's own switch _BlendMode and the blend states its materials pair it with: a material whose two disagree is not decided by either.
BLEND_MODE_STATE = {0: [(1, 0)], 1: [(5, 10)], 2: [(5, 1), (1, 1)]}
# _BlendMode values whose written alpha is the picture's alpha times _ConstantAlpha (the shader's FMUL by _ConstantAlpha under P0).
CONSTANT_ALPHA_MODES = (1.0, 2.0, 3.0)


def material_alpha_mode(name, shader, floats):
    """(glTF alpha mode, blend or None, alpha factor) of a battle material, from its shader's name and its own saved floats, the way the shader
    draws it (see above). blend: one of BLENDS, written to extras.lg.blend. alpha factor: what the shader multiplies the picture's alpha by
    (_ConstantAlpha under _BlendMode 1, 2 and 3, else 1), written as baseColorFactor's alpha. Raises UndecidedMode when the material leaves it open."""
    if shader != ANALYSED_SHADER:
        raise UndecidedMode('%s: drawn by %r, not %s, whose blend and alpha rules are the ones read' % (name, shader, ANALYSED_SHADER))
    if '_SrcBlend' not in floats or '_DstBlend' not in floats:
        raise UndecidedMode('%s: no _SrcBlend/_DstBlend: the pass blend state the shader reads is not in the material' % name)
    state = (int(floats['_SrcBlend']), int(floats['_DstBlend']))
    if state not in BLEND_STATES:
        raise UndecidedMode('%s: blend state _SrcBlend %d, _DstBlend %d is none of the states the battle materials use' % ((name,) + state))
    own = floats.get('_BlendMode')
    if own == 4.0:
        raise UndecidedMode('%s: _BlendMode 4: the shader writes alpha as a step at _DiscardValue %r, which no battle material uses' % (name, floats.get('_DiscardValue')))
    if own is not None and state not in BLEND_MODE_STATE.get(own, []):
        raise UndecidedMode('%s: _BlendMode %r and the blend state %s disagree' % (name, own, state))
    factor = 1.0
    if own in CONSTANT_ALPHA_MODES:
        if '_ConstantAlpha' not in floats:
            raise UndecidedMode('%s: _BlendMode %r multiplies the alpha by _ConstantAlpha, which the material does not hold' % (name, own))
        factor = float(floats['_ConstantAlpha'])
    mode, blend = BLEND_STATES[state]
    return mode, blend, factor


# ---- a picture to PNG bytes, standard library only ----

def png_bytes(pic):
    raw = b''.join(b'\x00' + b''.join(bytes(p) for p in pic.px[y * pic.W:(y + 1) * pic.W]) for y in range(pic.H))

    def chunk(t, d):
        return struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', pic.W, pic.H, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')
