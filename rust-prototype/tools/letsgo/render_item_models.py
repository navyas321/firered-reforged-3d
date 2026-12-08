"""Render Let's Go's own `ob` models to item pictures (0.19.0, D-592 step 1: "a Let's Go 3D model rendered to the icon where one exists").

usage: python render_item_models.py <assets dir>

Which items have a model: the balls (bin/archive/chara/data/ob, made into assets/models/ball_<kind>/ball_<kind>.glb by import_letsgo_balls.py)
and any further `ob` model listed in EXTRA below (name -> glb under assets/models). The pictures are made from those glb files, so this
step needs no Let's Go file of its own and runs after the importers that wrote the models.

A model is drawn with a small software rasteriser (numpy, Pillow; no window, no GPU, no Blender): in the view measured from Let's Go's own
Poke Ball icon (item_view.json, made by fit_item_view.py: camera angles and fill), the model fitted to the disc,
a z-buffer and its base colour (the material's factor, or its picture sampled at the triangle's UVs, by the sampler's wrap mode), unlit: the icons are painted, not lit, so no light is read off them. The picture is written to <assets>/letsgo_items/render/<name>.png (128 px, clear
background), <name> the item's name the way import_letsgo_items.norm keys it, and listed under "render" in <assets>/letsgo_items/items.json
(created when the 2D step has not run). The game takes a picture from there first (src/item_picture.rs).
"""
import json
import math
import os
import struct
import sys

import numpy as np

REPEAT, MIRRORED, CLAMP = 10497, 33648, 33071      # glTF sampler wrap modes
SIZE = 128
SS = 3   # supersampling: drawn at SS times the side, then reduced

# item name (as the game keys it) -> the glb under <assets>/models
BALLS = {
    'pokeball': 'ball_poke/ball_poke.glb',
    'masterball': 'ball_master/ball_master.glb',
    'ultraball': 'ball_ultra/ball_ultra.glb',
    'greatball': 'ball_great/ball_great.glb',
    'premierball': 'ball_premier/ball_premier.glb',
}
EXTRA = {}


def read_glb(path):
    """([(positions Nx3, uvs Nx2 or None, indices Mx3, material index)], json, binary start) in the file's world."""
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    j = json.loads(b[20:20 + n])
    start = 20 + n + 8
    dt = {5126: np.float32, 5125: np.uint32, 5123: np.uint16, 5121: np.uint8}
    ct = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}

    def acc(i):
        a = j['accessors'][i]
        v = j['bufferViews'][a['bufferView']]
        k = ct[a['type']]
        d = np.dtype(dt[a['componentType']])
        off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
        stride = v.get('byteStride', d.itemsize * k)
        raw = np.frombuffer(b, dtype=np.uint8, count=stride * (a['count'] - 1) + d.itemsize * k, offset=off)
        rows = np.lib.stride_tricks.as_strided(raw, shape=(a['count'], d.itemsize * k), strides=(stride, 1))
        return np.ascontiguousarray(rows).view(d).reshape(a['count'], k).astype(np.float64)

    def local(nd):
        if 'matrix' in nd:
            return np.array(nd['matrix'], dtype=np.float64).reshape(4, 4).T
        t, q, s = nd.get('translation', [0, 0, 0]), nd.get('rotation', [0, 0, 0, 1]), nd.get('scale', [1, 1, 1])
        x, y, z, w = q
        r = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                      [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                      [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
        m = np.eye(4)
        m[:3, :3] = r * np.array(s)
        m[:3, 3] = t
        return m

    out = []
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, np.eye(4)) for r in roots]
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = parent @ local(nd)
        if 'mesh' in nd:
            for p in j['meshes'][nd['mesh']]['primitives']:
                pos = acc(p['attributes']['POSITION'])
                pos = (np.c_[pos, np.ones(len(pos))] @ m.T)[:, :3]
                uv = acc(p['attributes']['TEXCOORD_0']) if 'TEXCOORD_0' in p['attributes'] else None
                idx = acc(p['indices'])[:, 0].astype(np.int64) if 'indices' in p else np.arange(len(pos))
                out.append((pos, uv, idx[:len(idx) // 3 * 3].reshape(-1, 3), p.get('material')))
        for c in nd.get('children', []):
            stack.append((c, m))
    return out, j, start, b


def base_colour(j, b, material):
    """((r, g, b, a) factor 0..1, picture HxWx4 uint8 or None, (wrapS, wrapT)) of a material's base colour; the wraps are the glTF sampler's (repeat when
    the texture names none, as glTF says)."""
    if material is None:
        raise ValueError('a ball model has a part with no material: nothing says what colour it is')
    mat = j['materials'][material].get('pbrMetallicRoughness', {})
    factor = tuple(mat.get('baseColorFactor', (1, 1, 1, 1)))
    tex = mat.get('baseColorTexture')
    if tex is None:
        return factor, None, (REPEAT, REPEAT)
    from PIL import Image
    import io
    texture = j['textures'][tex['index']]
    sampler = j['samplers'][texture['sampler']] if 'sampler' in texture else {}
    src = j['images'][texture['source']]
    v = j['bufferViews'][src['bufferView']]
    n = struct.unpack_from('<I', b, 12)[0]
    off = 20 + n + 8 + v.get('byteOffset', 0)
    return factor, np.asarray(Image.open(io.BytesIO(b[off:off + v['byteLength']])).convert('RGBA')), (sampler.get('wrapS', REPEAT), sampler.get('wrapT', REPEAT))


def wrapped(t, mode):
    """A texture coordinate 0..1 after the sampler's wrap mode: glTF's repeat, mirrored repeat or clamp to edge."""
    if mode == REPEAT:
        return t % 1.0
    if mode == MIRRORED:
        return 1.0 - np.abs(t % 2.0 - 1.0)
    if mode == CLAMP:
        return np.clip(t, 0.0, 1.0)
    raise ValueError('texture wrap mode %s is not a glTF one' % mode)


def fit(points):
    """(centre, scale) putting the model's bounding sphere in the unit disc."""
    lo, hi = points.min(axis=0), points.max(axis=0)
    c = (lo + hi) / 2
    return c, 1.0 / max(float(np.linalg.norm(points - c, axis=1).max()), 1e-9)


def load_view():
    """The view every ball is drawn in: the camera yaw and pitch (degrees) and the share of the picture the ball's disc spans, as measured from Let's Go's own Poke Ball icon by fit_item_view.py (item_view.json names its source)."""
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'item_view.json'), encoding='utf-8') as f:
        return json.load(f)


def render(path, size=SIZE, view=None, ss=SS):
    """The model at `path` as an RGBA picture (size x size, clear background): None when it has no triangles."""
    view = view or load_view()
    yaw, pitch = view['yaw'], view['pitch']
    from PIL import Image
    parts, j, start, b = read_glb(path)
    if not parts:
        return None
    allp = np.vstack([p[0] for p in parts])
    c, k = fit(allp)
    ya, pi = math.radians(yaw), math.radians(pitch)
    ry = np.array([[math.cos(ya), 0, math.sin(ya)], [0, 1, 0], [-math.sin(ya), 0, math.cos(ya)]])
    rx = np.array([[1, 0, 0], [0, math.cos(pi), -math.sin(pi)], [0, math.sin(pi), math.cos(pi)]])
    rot = rx @ ry
    n = size * ss
    img = np.zeros((n, n, 4), np.float64)
    zbuf = np.full((n, n), -1e9)
    half = n * 0.5 * view['fill']   # the unit disc spans this share of the picture
    for pos, uv, tris, material in parts:
        factor, tex, wrap = base_colour(j, b, material)
        v = ((pos - c) * k) @ rot.T
        sx, sy, sz = v[:, 0] * half + n / 2, n / 2 - v[:, 1] * half, v[:, 2]
        for t in tris:
            a, bb, cc = t
            x0, x1 = int(max(min(sx[t]).item(), 0)), int(min(max(sx[t]).item(), n - 1))
            y0, y1 = int(max(min(sy[t]).item(), 0)), int(min(max(sy[t]).item(), n - 1))
            if x1 < x0 or y1 < y0:
                continue
            d = (sy[bb] - sy[cc]) * (sx[a] - sx[cc]) + (sx[cc] - sx[bb]) * (sy[a] - sy[cc])
            if abs(d) < 1e-9:
                continue
            xs, ys = np.meshgrid(np.arange(x0, x1 + 1) + 0.5, np.arange(y0, y1 + 1) + 0.5)
            w0 = ((sy[bb] - sy[cc]) * (xs - sx[cc]) + (sx[cc] - sx[bb]) * (ys - sy[cc])) / d
            w1 = ((sy[cc] - sy[a]) * (xs - sx[cc]) + (sx[a] - sx[cc]) * (ys - sy[cc])) / d
            w2 = 1 - w0 - w1
            inside = (w0 >= -1e-6) & (w1 >= -1e-6) & (w2 >= -1e-6)
            if not inside.any():
                continue
            z = w0 * sz[a] + w1 * sz[bb] + w2 * sz[cc]
            win = inside & (z > zbuf[y0:y1 + 1, x0:x1 + 1])
            if not win.any():
                continue
            rgb = np.ones(win.shape + (4,)) * np.array(factor)
            if tex is not None and uv is not None:
                u = wrapped(w0 * uv[a, 0] + w1 * uv[bb, 0] + w2 * uv[cc, 0], wrap[0])
                w = wrapped(w0 * uv[a, 1] + w1 * uv[bb, 1] + w2 * uv[cc, 1], wrap[1])
                px = tex[np.clip((w * tex.shape[0]).astype(int), 0, tex.shape[0] - 1), np.clip((u * tex.shape[1]).astype(int), 0, tex.shape[1] - 1)] / 255.0
                rgb = rgb * px
            zbuf[y0:y1 + 1, x0:x1 + 1][win] = z[win]
            img[y0:y1 + 1, x0:x1 + 1][win] = rgb[win]
    out = Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8), 'RGBA').resize((size, size), Image.LANCZOS)
    return out


def run(assets):
    models = os.path.join(assets, 'models')
    folder = os.path.join(assets, 'letsgo_items')
    os.makedirs(os.path.join(folder, 'render'), exist_ok=True)
    listing = {}
    for name, rel in sorted({**BALLS, **EXTRA}.items()):
        path = os.path.join(models, rel)
        if not os.path.exists(path):
            print('render: no model for %s (%s); the 2D picture is used' % (name, rel))
            continue
        im = render(path)
        if im is None:
            print('render: %s has no triangles' % name)
            continue
        im.save(os.path.join(folder, 'render', name + '.png'))
        listing[name] = 'letsgo_items/render/%s.png' % name
    jp = os.path.join(folder, 'items.json')
    doc = json.load(open(jp, encoding='utf-8')) if os.path.exists(jp) else {'items': {}, 'size': SIZE}
    doc['render'] = listing
    with open(jp, 'w', encoding='utf-8') as f:
        json.dump(doc, f, indent=1, sort_keys=True)
    print('render: %d model pictures written to %s' % (len(listing), os.path.join(folder, 'render')))
    return listing


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    run(sys.argv[1])
