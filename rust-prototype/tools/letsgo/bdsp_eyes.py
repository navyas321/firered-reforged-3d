"""Brilliant Diamond: the eyes, the resting material animation and the clearness rule (0.20.0; rules BD-11, BD-9 replaced by BD-21 to BD-24).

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
BD-9'  Clearness (D-284), replacing BD-9: a picture is drawn by the clearness of the texels its triangles read (corners, centres, edge middles):
       BLEND where at least half are partly clear, MASK (cut out at 0.5, double-sided) where some are clear, else OPAQUE (clearness).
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
# of the surround a baked eye keeps, which glTF alpha mode a picture is written with are decisions about the file, not facts of the game), so each
# is named once here with what it does; none changes what a Pokemon looks like beyond the file's size and the alpha mode.
BAKE_MARGIN = 0.02         # the share of the used UV box kept around it, so a bilinear read at the box's edge stays inside the baked picture
BAKE_MIN_PX, BAKE_MAX_PX = 32, 256       # the baked picture's side: never a smear below 32, never more than the eye's own picture needs
HIDDEN_BELOW_X = -0.005    # a visibility node (CusAnimVis_*) the idle moves left of the origin by more than rounding noise hides its renderer
OPAQUE_ALPHA = 250         # a picture whose smallest alpha is this high (of 255) is written OPAQUE
CLEAR_BELOW, PARTLY_BETWEEN, BLEND_SHARE = 0.5, (0.02, 0.98), 0.5   # the alpha mode follows what the triangles read: mostly in-between = BLEND, any clear = MASK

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

def unity_alpha_mode(render_queue):
    """The alpha mode a Unity material's own render queue says (custom queue; -1 = the shader's, which the material does not hold): Geometry (below
    2450) OPAQUE, AlphaTest (2450 to 2999) MASK, Transparent (3000 and over) BLEND. None when the material holds no queue."""
    if render_queue is None or render_queue < 0:
        return None
    return 'OPAQUE' if render_queue < 2450 else 'MASK' if render_queue < 3000 else 'BLEND'


def hidden_renderers(vis_nodes):
    """vis_nodes: {renderer name: x of its CusAnimVis node at the idle's first frame} -> the set of renderers written hidden."""
    return {name for name, x in vis_nodes.items() if x is not None and x < HIDDEN_BELOW_X}


# ---- BD-9': clearness ----

def sample_points(uvs, tris):
    """The UV points a triangle list reads: the three corners, the centre and the three edge middles of every triangle."""
    pts = []
    for a_, b_, c_ in tris:
        a, b, c = uvs[a_], uvs[b_], uvs[c_]
        pts += [a, b, c, ((a[0] + b[0] + c[0]) / 3, (a[1] + b[1] + c[1]) / 3), ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2),
                ((b[0] + c[0]) / 2, (b[1] + c[1]) / 2), ((a[0] + c[0]) / 2, (a[1] + c[1]) / 2)]
    return pts


def clearness(pic, wrap, uvs, tris):
    """(alpha mode, double-sided, shares) for a picture and the glTF UVs (v down) of the triangles that read it. A picture whose every texel is
    at least 250 alpha is OPAQUE without a look at the triangles."""
    if pic.min_alpha() >= OPAQUE_ALPHA:
        return 'OPAQUE', False, dict(clear=0.0, partly=0.0)
    al = [gl_sample(pic, u, v, wrap[0], wrap[1])[3] / 255.0 for u, v in sample_points(uvs, tris)]
    n = max(1, len(al))
    clear = sum(1 for a in al if a < CLEAR_BELOW) / n
    partly = sum(1 for a in al if PARTLY_BETWEEN[0] < a < PARTLY_BETWEEN[1]) / n
    shares = dict(clear=round(clear, 4), partly=round(partly, 4))
    if partly >= BLEND_SHARE:
        return 'BLEND', False, shares
    if clear > 0:
        return 'MASK', True, shares
    return 'OPAQUE', False, shares


# ---- a picture to PNG bytes, standard library only ----

def png_bytes(pic):
    raw = b''.join(b'\x00' + b''.join(bytes(p) for p in pic.px[y * pic.W:(y + 1) * pic.W]) for y in range(pic.H))

    def chunk(t, d):
        return struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', pic.W, pic.H, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')
