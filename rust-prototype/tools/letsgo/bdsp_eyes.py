"""Brilliant Diamond: the eyes, the resting material animation and the alpha mode of a material (0.20.0; rules BD-11, BD-9 replaced by BD-21 to BD-24).

Pure Python, standard library only. Ported from the feasibility converter's proven code (bdsp2glb.py of the planning work: the five kinds'
look pictures) into functions that take plain inputs, so they run on made-up pictures. bdsp_unity.py builds a `Pic` from a Texture2D and calls these.

BD-21  A material property the game animates is driven by a CusAnimMat_<material>_<F|UV>_<property> node (the prefab's mCustomNodeMaterials
       names the node's GameObject and the property); the importer reads the node's local position at the idle clip's first frame (its own
       Transform's when the idle does not key it). The value is the position in hundredths with x negated, as the exporter's handedness turn
       leaves it: a float property is -100 x (rest_scalar). The material files show it: every float node that rests away from 0 rests at the
       value its material holds (ConstantAlpha 0.5 at x -0.005 on kinds 218 and 219, 1.0 at -0.01 on 239, EmissionMaskVal 0.9 at -0.009 on 219,
       0.4 at -0.004 on 355, 1.0 at -0.01 on 197). A UV translate is (-100 x, 100 y) added to the node's base, which is the material's own
       _ColorBase / _Layer1Base in all 1,140 such nodes of kinds 152-386 (rest_uv).
BD-22  The shader adds the base after the picture's scale and offset: its vertex programs read _Col0Tex_ST and add _ColorBaseU / V (and the
       layer's _Layer1BaseU / V) to the UV (bdsp_shader_facts.py --uv). So a picture rests at offset + base, always.
BD-23  A USE_LAYER1 material is baked at rest into one picture: the colour picture's own texels over the area its triangles read (with the
       texels a bilinear read at the area's edge touches), texel for texel, never resampled, with the layer read at each texel's centre:
       EY-1 (_SwitchPriority on): the layer under the picture, shown through its clear texels; EY-2 (off): the layer over the picture by its own
       alpha times _Layer1OverLerpValue (bake_layer). The layer's tint is _L1ConstantColor0. A layer on the second UV set (_Layer1UvIndex 1)
       is read through the triangle each texel lies in.
BD-24  A node CusAnimVis_<renderer> at the idle's first frame with x -0.01 hides that renderer's mesh (written lg_hidden); 0 shows it.
BD-9'' The alpha mode of a material is read from the material itself, as Unity draws it (material_alpha_mode): the blend state the material holds
       (_SrcBlend, _DstBlend, with _BlendMode as a cross-check). No picture's pixels decide it.
BD-26  A material blinks if and only if BD's own eye01 clip moves a UV translate node of it to a shut cell that differs from its rest. eye01
       steps an eye sheet through its cells (two columns, four rows), ten frames each with one in-between frame: open, half, shut, ... The third
       hold is the shut one (kinds 152 to 386, 218 eye materials: two rows from the open one). The step is written as lg.eye_closed; a baked
       eye (BD-23) is baked a second time at the shut translates and stacked under the open one. The rhythm is the game's (_blinkProcess is not
       read).
"""
import math
import struct
import zlib

UV_UNITS = 100.0       # a CusAnimMat node's position is its property's value in hundredths (BD-21)


class Pic:
    """A decoded picture: size, rows top-down of (r, g, b, a) ints, the picture's own wrap modes and filter (Unity's numbers: Texture2D
    m_WrapU / m_WrapV 0 repeat, 1 clamp, 2 mirror, 3 mirror once; m_FilterMode 0 point, 1 bilinear, 2 trilinear)."""

    def __init__(self, name, w, h, pixels, wrap=(0, 0), filt=1):
        if len(pixels) != w * h:
            raise ValueError('picture %s: %d pixels for %d x %d' % (name, len(pixels), w, h))
        if filt not in (0, 1, 2):
            raise ValueError('picture %s: filter mode %r is none of Unity\'s three' % (name, filt))
        self.name, self.W, self.H, self.px, self.wrap, self.filt = name, w, h, pixels, tuple(wrap), filt

    def at(self, x, y):
        return self.px[y * self.W + x]


def wrap_index(i, n, mode):
    """A texel index through one of Unity's wrap modes (TextureWrapMode): 0 repeat, 1 clamp, 2 mirror, 3 mirror once (mirrored about 0, then clamped)."""
    if mode == 0:
        return i % n
    if mode == 1:
        return min(max(i, 0), n - 1)
    if mode == 2:
        m = i % (2 * n)
        return m if m < n else 2 * n - 1 - m
    if mode == 3:
        return min(i if i >= 0 else -i - 1, n - 1)
    raise ValueError('wrap mode %r is none of Unity\'s four' % (mode,))


def texel(p, i, j):
    """The texel in column i and row j counted from the bottom (Unity's v up), through the picture's own wrap."""
    return p.at(wrap_index(i, p.W, p.wrap[0]), p.H - 1 - wrap_index(j, p.H, p.wrap[1]))


def read(p, s, t):
    """The picture read at texture coordinate (s, t) (v up) as the GPU reads it with the picture's own filter: the texel s, t falls in for point
    filtering, the four nearest texels weighted for bilinear (trilinear reads the full-size level the same way). Floats 0-255."""
    if p.filt == 0:
        return tuple(float(c) for c in texel(p, math.floor(s * p.W), math.floor(t * p.H)))
    x, y = s * p.W - 0.5, t * p.H - 0.5
    i, j = math.floor(x), math.floor(y)
    fx, fy = x - i, y - j
    a, b, c, d = texel(p, i, j), texel(p, i + 1, j), texel(p, i, j + 1), texel(p, i + 1, j + 1)
    return tuple(a[k] * (1 - fx) * (1 - fy) + b[k] * fx * (1 - fy) + c[k] * (1 - fx) * fy + d[k] * fx * fy for k in range(4))


# ---- BD-21: the resting value of an animated property ----

def rest_scalar(node_pos):
    """A float property's value at rest from its CusAnimMat node's local position: -100 x."""
    return -node_pos[0] * UV_UNITS


def rest_uv(node_pos, base):
    """A UV translate's base at rest: the node's base plus (-100 x, 100 y)."""
    return (base[0] - node_pos[0] * UV_UNITS, base[1] + node_pos[1] * UV_UNITS)


# ---- BD-26: the blink ----

BD_SHUT_HOLD = 2      # the eye01 clip holds open, half, shut (as Let's Go's does): the third hold is the shut cell
GUTTER = 4            # rows between the open and the shut cell of a baked eye, so a smaller mip level of one takes none of the other's colour


def shut_frame(frames):
    """The first frame of eye01 at which a node holds the shut eye: `frames` is its local position at every frame; None where it holds fewer
    than three values."""
    holds = []      # [value, first frame, frames]
    for i, v in enumerate(frames):
        key = tuple(round(c, 6) for c in v)
        if not holds or holds[-1][0] != key:
            holds.append([key, i, 1])
        else:
            holds[-1][2] += 1
    held = [first for _, first, n in holds if n > 1]      # a single frame is the step from one cell to the next, not a cell
    return held[BD_SHUT_HOLD] if len(held) > BD_SHUT_HOLD else None


def shut_hold(frames):
    """A node's value at the shut eye (shut_frame), or None."""
    i = shut_frame(frames)
    return None if i is None else frames[i]


def closed_step(rest, shut):
    """The glTF UV shift from the open picture to the shut one, of a sheet eye's UV translate at rest and at the shut hold (both as rest_uv
    gives them; glTF v runs down, so V turns); None where the two are one."""
    du, dv = shut[0] - rest[0], shut[1] - rest[1]
    return None if abs(du) < 1e-6 and abs(dv) < 1e-6 else (du, -dv + 0.0)


def stacked_uv(uv, height, gutter=GUTTER, cells=2):
    """A glTF UV of the first cell, in the stacked picture of `cells` cells `height` rows high."""
    return (uv[0], uv[1] * height / (cells * height + (cells - 1) * gutter))


def stack_rows(cells, gutter=GUTTER):
    """(the picture holding `cells` one under another with `gutter` rows between them, each half repeating its own cell's edge row; for
    each cell the glTF UV step from a texel of the first to the same one of it)."""
    first = cells[0]
    for c in cells[1:]:
        if (first.W, first.H) != (c.W, c.H):
            raise ValueError('%s: cells differ: %d x %d open, %d x %d other' % (first.name, first.W, first.H, c.W, c.H))
    W, H = first.W, first.H
    above, below = gutter // 2, gutter - gutter // 2
    px = list(first.px)
    for before, c in zip(cells, cells[1:]):
        px += list(before.px[-W:]) * above + list(c.px[:W]) * below + list(c.px)
    total = len(cells) * H + (len(cells) - 1) * gutter
    return Pic(first.name, W, total, px, (1, 1), first.filt), [(0.0, k * (H + gutter) / total) for k in range(len(cells))]


def stack_cells(open_, shut, gutter=GUTTER):
    """(the picture holding `open_` above `shut`, the glTF UV step from a texel of the open cell to the same one of the shut)."""
    pic, steps = stack_rows([open_, shut], gutter)
    return pic, steps[1]


# ---- BD-23: the bake ----

def _bary(p, a, b, c):
    """Barycentric weights of point p in the triangle a, b, c (2D); None for a triangle with no area."""
    d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
    if d == 0:
        return None
    w0 = ((b[1] - c[1]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[1])) / d
    w1 = ((c[1] - a[1]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[1])) / d
    return w0, w1, 1.0 - w0 - w1


def _outside(w):
    """How far barycentric weights lie outside their triangle (0 inside): the most negative weight, as a positive number."""
    return max(0.0, -min(w))


def bake_layer(colour, layer, scale, translate, layer_scale, layer_translate, tris, switch_priority, over, tint, layer_tris=None):
    """The one picture an eye (or any USE_LAYER1 material) is written as. colour, layer: Pic. tris: the material's triangles as three raw
    (u, v) each of the colour's UV set; layer_tris: the same triangles in the layer's UV set when that is another set (_Layer1UvIndex 1), else None.
    The baked picture is the colour picture's own texels over the area the triangles read, plus the texels a bilinear read at its edge touches,
    texel for texel. Returns (Pic, covering): a vertex's new glTF UV is baked_uv((u, v), covering), clamp-wrapped."""
    if not scale[0] or not scale[1]:
        raise ValueError('%s: picture scale %r: a zero scale draws one texel stretched over the mesh' % (colour.name, tuple(scale)))
    if not tris:
        raise ValueError('%s: no triangles to bake' % colour.name)
    W, H = colour.W, colour.H
    to_tex = lambda uv: ((uv[0] * scale[0] + translate[0]) * W, (uv[1] * scale[1] + translate[1]) * H)   # texel units, v up
    pts = [to_tex(uv) for t in tris for uv in t]
    x0 = math.floor(min(x for x, _ in pts) - 0.5)
    x1 = math.floor(max(x for x, _ in pts) - 0.5) + 2
    y0 = math.floor(min(y for _, y in pts) - 0.5)
    y1 = math.floor(max(y for _, y in pts) - 0.5) + 2
    wo, ho = x1 - x0, y1 - y0
    best = {}
    if layer_tris is not None:
        # Each texel a bilinear read inside a triangle can touch (centre within one texel of the triangle's box) takes the triangle its centre
        # lies in, or the one it lies least outside of, and that triangle's weights carry it to the layer's UVs.
        for k, t in enumerate(tris):
            tt = [to_tex(uv) for uv in t]
            xs, ys = [x for x, _ in tt], [y for _, y in tt]
            for j in range(math.floor(min(ys) - 1.5) + 1, math.ceil(max(ys) + 0.5)):
                for i in range(math.floor(min(xs) - 1.5) + 1, math.ceil(max(xs) + 0.5)):
                    w = _bary((i + 0.5, j + 0.5), *tt)
                    if w is not None and ((i, j) not in best or _outside(w) < _outside(best[(i, j)][1])):
                        best[(i, j)] = (k, w)
        if not best:
            raise ValueError('%s: every triangle of the layer has no area in the colour picture' % colour.name)
    out = []
    for row in range(ho):
        j = y1 - 1 - row                   # the baked rows run top-down; j is the colour picture's row from the bottom
        for col in range(wo):
            i = x0 + col
            c = texel(colour, i, j)
            if layer_tris is None:
                ru, rv = (((i + 0.5) / W - translate[0]) / scale[0], ((j + 0.5) / H - translate[1]) / scale[1])
            elif (i, j) in best:
                k, w = best[(i, j)]
                ru = sum(w[n] * layer_tris[k][n][0] for n in range(3))
                rv = sum(w[n] * layer_tris[k][n][1] for n in range(3))
            else:
                out.append(tuple(c))       # a texel no read of the mesh reaches: never drawn, the colour texel as it is
                continue
            lc = read(layer, ru * layer_scale[0] + layer_translate[0], rv * layer_scale[1] + layer_translate[1])
            lr = [lc[k] * tint[k] for k in range(3)]
            if switch_priority:        # EY-1: the layer under the eye picture, through its clear texels
                a = c[3] / 255.0
                rgb, al = [c[k] * a + lr[k] * (1 - a) for k in range(3)], 255
            else:                      # EY-2: the layer over the picture by its own alpha
                k_ = lc[3] / 255.0 * over
                rgb, al = [c[k] * (1 - k_) + lr[k] * k_ for k in range(3)], c[3]
            out.append((int(rgb[0] + 0.5), int(rgb[1] + 0.5), int(rgb[2] + 0.5), al))
    covering = (scale[0] * W / wo, (translate[0] * W - x0) / wo, -scale[1] * H / ho, (y1 - translate[1] * H) / ho)
    return Pic(colour.name + '__' + layer.name, wo, ho, out, (1, 1), colour.filt), covering


def baked_uv(uv, covering):
    """A raw (u, v) of the colour's UV set to the glTF UV (v down) of the baked picture."""
    au, bu, av, bv = covering
    return (au * uv[0] + bu, av * uv[1] + bv)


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
# `shaders` bundle. What that shader does with a material's floats, read from the shader itself (its passes and its fragment programs,
# printed by tools/letsgo/bdsp_shader_facts.py):
#   - pass 0 (ForwardBase) blends with `Blend [_SrcBlend] [_DstBlend]` (rtBlend0 names the two properties), alpha-to-coverage off: the
#     material's own two floats are the blend state (UnityEngine.Rendering.BlendMode numbers: Zero 0, One 1, SrcAlpha 5, OneMinusSrcAlpha 10);
#     pass 1 is `UsePass Legacy Shaders/VertexLit/SHADOWCASTER`, the shadow caster, with no programs of its own: it draws no colour;
#   - none of pass 0's 16 fragment programs has a discard (KIL): no pixel is ever cut, whatever _DiscardValue holds;
#   - the alpha it writes is the picture's alpha for _BlendMode 0, that alpha times _ConstantAlpha for _BlendMode 1, 2 and 3, and
#     (alpha * _ConstantAlpha >= _DiscardValue ? 1 : 0) for _BlendMode 4 (the only use of _DiscardValue).
# The battle materials of kinds 152-386 hold _BlendMode, _SrcBlend and _DstBlend, every one, in four pairings only (a survey of every battle
# material, 12-08): _BlendMode 0 with (One, Zero), 1 with (SrcAlpha, OneMinusSrcAlpha), 2 with (SrcAlpha, One) or (One, One). A material that
# lacks one of the three, or pairs them otherwise (_BlendMode 4 included, whose _DiscardValue would decide the alpha), raises.
ANALYSED_SHADER = 'Mitake/MitakeStandardBumpShader'
# blend state -> (glTF alphaMode, the blend the game builds the material with: extras.lg.blend). glTF has no additive mode, so the file says
# BLEND and extras.lg.blend says which: src/letsgo_material.rs builds AlphaMode::Add for 'add' (SrcAlpha, One) and AlphaMode::Premultiplied
# with alpha 0 for 'add_one' (One, One: the colour added whole).
BLEND_STATES = {(1, 0): ('OPAQUE', None), (5, 10): ('BLEND', None), (5, 1): ('BLEND', 'add'), (1, 1): ('BLEND', 'add_one')}
BLENDS = ('add', 'add_one')
# The game's own switch _BlendMode and the blend states its materials pair it with.
BLEND_MODE_STATE = {0: [(1, 0)], 1: [(5, 10)], 2: [(5, 1), (1, 1)]}
# _BlendMode values whose written alpha is the picture's alpha times _ConstantAlpha (the shader's FMUL by _ConstantAlpha under P0).
CONSTANT_ALPHA_MODES = (1.0, 2.0, 3.0)
BLEND_FLOATS = ('_SrcBlend', '_DstBlend', '_BlendMode')


def material_alpha_mode(name, shader, floats, constant_alpha):
    """(glTF alpha mode, blend or None, alpha factor) of a battle material, from its shader's name and its own saved floats, the way the shader
    draws it (see above). floats: the material's own saved floats (not the shader's defaults: the three blend floats must be the material's).
    constant_alpha: the _ConstantAlpha the material is drawn with at rest. blend: one of BLENDS, written to extras.lg.blend. alpha factor: what
    the shader multiplies the picture's alpha by (constant_alpha under _BlendMode 1, 2 and 3, else 1), written as baseColorFactor's alpha.
    Raises UndecidedMode when the material leaves it open."""
    if shader != ANALYSED_SHADER:
        raise UndecidedMode('%s: drawn by %r, not %s, whose blend and alpha rules are the ones read' % (name, shader, ANALYSED_SHADER))
    lacking = [f for f in BLEND_FLOATS if f not in floats]
    if lacking:
        raise UndecidedMode('%s: no %s in the material: the blend the shader draws it with is not held' % (name, ', '.join(lacking)))
    state = (int(floats['_SrcBlend']), int(floats['_DstBlend']))
    own = floats['_BlendMode']
    if state not in BLEND_STATES or state not in BLEND_MODE_STATE.get(own, []):
        raise UndecidedMode('%s: _BlendMode %r with blend state _SrcBlend %d, _DstBlend %d is none of the pairings the battle materials use'
                            % ((name, own) + state))
    mode, blend = BLEND_STATES[state]
    return mode, blend, float(constant_alpha) if own in CONSTANT_ALPHA_MODES else 1.0


# ---- a picture to PNG bytes, standard library only ----

def png_bytes(pic):
    raw = b''.join(b'\x00' + b''.join(bytes(p) for p in pic.px[y * pic.W:(y + 1) * pic.W]) for y in range(pic.H))

    def chunk(t, d):
        return struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', pic.W, pic.H, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')
