"""EB-2 at the shader (BL-3122 step E2): the two-part eye the game draws, at its rest values, equals today's baked picture.

shaders/letsgo_field.wgsl `eye_color` is written out here again, step for step, on numpy arrays: from a point of the eye's mesh
(its UV, as the glb holds it) the eye picture is read at the frame's translate and the iris layer at its place, each through
its own wrap mode, and mixed in the pictures' colour encoding as the bake mixes them (EY-1, EY-2, EY-5). The baked picture
the model draws today is read at the same point. Both are read at the nearest texel, so a difference is the formula's and
not the filter's. Every eye material of every imported Pokemon model is checked (the 201 of the facts; skipped when there
are no imported models), over a grid of points inside the eye's triangles.

Run: python -m pytest tools/letsgo/test_eye_shader.py, or python tools/letsgo/test_eye_shader.py [models dir] to list."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import test_eye_parts as tp

MODELS = tp.MODELS


def wrap(x, mode):
    """glTF sampler wrap: 0 repeat, 1 clamp, 2 mirror (as lg_eye.*.wrap writes it)."""
    if mode == 1:
        return np.clip(x, 0.0, 1.0)
    if mode == 2:
        m = np.mod(x, 2.0)
        return np.where(m > 1.0, 2.0 - m, m)
    return x - np.floor(x)


def nearest(img, u, v, wraps):
    h, w = img.shape[:2]
    u, v = wrap(u, wraps[0]), wrap(v, wraps[1])
    return img[np.minimum((v * h).astype(int), h - 1), np.minimum((u * w).astype(int), w - 1)].astype(np.float32) / 255.0


def encode(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.power(c, 1 / 2.4) - 0.055)


def eye_color_shader(e, col, lay, uv, cur=None):
    """The WGSL eye_color(uv), with the eye's own `cur` values (None: rest). Returns encoded rgba (the pictures' bytes / 255)."""
    n = e['numbers']
    rest_c = (n.get('ColorUVTranslateU', 0.0), n.get('ColorUVTranslateV', 0.0))
    cur = cur or (rest_c[0], rest_c[1], n.get('Layer1UVTranslateU', 0.0), n.get('Layer1UVTranslateV', 0.0))
    scale = (n.get('ColorUVScaleU', 1.0), n.get('ColorUVScaleV', 1.0), n.get('Layer1UVScaleU', 1.0), n.get('Layer1UVScaleV', 1.0))
    origin = e['rest']['written']
    ruv = ((uv[:, 0] - origin[0]) / scale[0], ((1.0 - uv[:, 1]) - origin[1]) / scale[1])
    fu, fv = uv[:, 0] + (cur[0] - rest_c[0]), uv[:, 1] - (cur[1] - rest_c[1])
    c = nearest(col, fu, fv, e['eye_picture']['wrap'])
    layered = e['switches'].get('Layer1Enable') and 'layer_picture' in e
    if not layered:
        return c
    lu, lv = ruv[0] * scale[2] + cur[2], 1.0 - (ruv[1] * scale[3] + cur[3])
    L = nearest(lay, lu, lv, e['layer_picture']['wrap'])
    tint = e['colours'].get('L1ConstantColor0') or [1, 1, 1]
    tint = tint if tuple(round(x, 3) for x in tint) != (1.0, 1.0, 1.0) else [1, 1, 1]
    add = e['colours'].get('L1AddColor0') or [0, 0, 0]
    add = add if tuple(round(x, 3) for x in add) not in ((1.0, 1.0, 1.0), (0.0, 0.0, 0.0)) else [0, 0, 0]
    le = np.clip(L[:, :3] * np.array(tint, np.float32) + np.array(add, np.float32), 0, 1)
    out = c.copy()
    if e['switches'].get('SwitchPriority'):
        out[:, :3] = c[:, :3] * c[:, 3:4] + le * (1 - c[:, 3:4])
        out[:, 3] = 1.0
    else:
        k = L[:, 3:4] * n.get('Layer1OverLerpValue', 1.0)
        out[:, :3] = c[:, :3] * (1 - k) + le * k
    return out


def points(j, b, mi, per_tri=40):
    """Points (u, v) inside the triangles of material mi, from the glb's own UVs (deterministic barycentric grid)."""
    pts = []
    for mesh in j['meshes']:
        for p in mesh['primitives']:
            if p['material'] != mi:
                continue
            uv = tp._acc(j, b, p['attributes']['TEXCOORD_0'])
            idx = tp._acc(j, b, p['indices']).astype(int).reshape(-1, 3)
            for t in idx:
                a, bb, c = uv[t]
                for i in range(1, 8):
                    for k in range(1, 8 - i):
                        w0, w1 = i / 8.0, k / 8.0
                        pts.append(a * w0 + bb * w1 + c * (1 - w0 - w1))
    return np.array(pts, dtype=np.float64).reshape(-1, 2)


def check_material(j, b, mi):
    """(points compared, points that differ, largest difference in a channel of 255) for material mi."""
    mat = j['materials'][mi]
    e = mat['extras']['lg_eye']
    pts = points(j, b, mi)
    if not len(pts):
        return 0, 0, 0
    baked_tex = e['baked']['texture']
    baked = tp._image(j, b, baked_tex)
    smp = j['textures'][baked_tex].get('sampler')
    modes = {10497: 0, 33071: 1, 33648: 2}
    bw = (0, 0)
    if smp is not None:
        s = j['samplers'][smp]
        bw = (modes.get(s.get('wrapS', 10497), 0), modes.get(s.get('wrapT', 10497), 0))
    col = tp._image(j, b, e['eye_picture']['texture'])
    lay = tp._image(j, b, e['layer_picture']['texture']) if 'layer_picture' in e else None
    got = eye_color_shader(e, col, lay, pts)
    want = nearest(baked, pts[:, 0], pts[:, 1], bw)
    diff = np.abs(np.round(got * 255) - np.round(want * 255)).max(-1)
    return len(pts), int((diff > 0).sum()), int(diff.max())


def check_models(models=MODELS):
    rows = []
    if not os.path.isdir(models):
        return rows
    for key in sorted(os.listdir(models)):
        p = os.path.join(models, key, key + '.glb')
        if not os.path.exists(p):
            continue
        j, b = tp._load(p)
        if 'lg_motion' not in (j['scenes'][0].get('extras') or {}):
            continue
        for mi, mat in enumerate(j['materials']):
            if 'lg_eye' in (mat.get('extras') or {}):
                rows.append((key, mat['name']) + check_material(j, b, mi))
    return rows


def test_the_shaders_two_parts_at_rest_equal_the_baked_picture():
    rows = check_models()
    bad = [r for r in rows if r[3] != 0]
    assert not bad, bad


def test_the_blink_changes_the_picture():
    """The check is not empty: the pack's shut frame (V translate 0.5 for a three-frame sheet) reads a different picture."""
    for key in sorted(os.listdir(MODELS)) if os.path.isdir(MODELS) else []:
        p = os.path.join(MODELS, key, key + '.glb')
        if not os.path.exists(p):
            continue
        j, b = tp._load(p)
        lm = (j['scenes'][0].get('extras') or {}).get('lg_motion') or {}
        if not (lm.get('blink') and lm['blink'].get('blink')):
            continue
        shut = max(lm['blink']['blink'], key=lambda s: sum(abs(v.get('ColorUVTranslateV', 0)) for v in s['values'].values()))
        for mn, vals in shut['values'].items():
            mi = next((i for i, m in enumerate(j['materials']) if m['name'] == mn and 'lg_eye' in (m.get('extras') or {})), None)
            if mi is None:
                continue
            e = j['materials'][mi]['extras']['lg_eye']
            pts = points(j, b, mi)
            col = tp._image(j, b, e['eye_picture']['texture'])
            lay = tp._image(j, b, e['layer_picture']['texture']) if 'layer_picture' in e else None
            rest = eye_color_shader(e, col, lay, pts)
            cur = (vals['ColorUVTranslateU'], vals['ColorUVTranslateV'], vals['Layer1UVTranslateU'], vals['Layer1UVTranslateV'])
            moved = eye_color_shader(e, col, lay, pts, cur)
            if np.abs(rest - moved).max() > 0.1:
                return
    assert not os.path.isdir(MODELS) or not os.listdir(MODELS), 'no kind has a blink that changes its eye'


if __name__ == '__main__':
    rows = check_models(sys.argv[1] if len(sys.argv) > 1 else MODELS)
    for r in rows:
        print('%-12s %-10s compared %6d differ %5d worst %d' % r)
    print('materials', len(rows), 'all equal', sum(r[3] == 0 for r in rows), 'differ', [r[:2] for r in rows if r[3] != 0])
