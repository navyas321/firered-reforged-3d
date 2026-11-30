"""EB-2 offline (D-310 E1): an eye's two parts, as the import writes them into the glb (lg_eye: the eye picture and its
layer as the pack holds them, the material's numbers, the translate it rests at), composed at rest, give today's
baked picture texel for texel. Checked on every eye material of every imported Pokemon model in assets/models (skipped
when there are none: run the Pokemon import first). For each texel of the baked picture that the eye shows at rest
(its centre, taken back through the colour transform without a frame step, lies in one of the eye's triangles), the
eye picture's texel there and the layer's texel at that raw UV are mixed by the material's switches and tints; the
result must equal the baked texel. An eye without a layer must show the pack's own picture unchanged.
Run: python -m pytest tools/letsgo/test_eye_parts.py, or python tools/letsgo/test_eye_parts.py [models dir] to list."""
import io, json, os, struct, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from PIL import Image
import char2glb

MODELS = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), 'assets', 'models')


def _load(path):
    d = open(path, 'rb').read()
    n = struct.unpack_from('<I', d, 12)[0]
    j = json.loads(d[20:20 + n])
    return j, d[28 + n:]


def _image(j, b, tex):
    src = j['images'][j['textures'][tex]['source']]
    v = j['bufferViews'][src['bufferView']]
    o = v.get('byteOffset', 0)
    return np.asarray(Image.open(io.BytesIO(b[o:o + v['byteLength']])).convert('RGBA'))


def _acc(j, b, i):
    a = j['accessors'][i]
    v = j['bufferViews'][a['bufferView']]
    comps = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]
    fmt = {5126: 'f', 5125: 'I', 5123: 'H'}[a['componentType']]
    arr = np.array(struct.unpack_from('<%d%s' % (a['count'] * comps, fmt), b, v.get('byteOffset', 0) + a.get('byteOffset', 0)))
    return arr.reshape(a['count'], comps) if comps > 1 else arr


def _inside(tris, pts):
    ok = np.zeros(len(pts), bool)
    for a, b, c in tris:
        d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
        if abs(d) < 1e-12:
            continue
        w0 = ((b[1] - c[1]) * (pts[:, 0] - c[0]) + (c[0] - b[0]) * (pts[:, 1] - c[1])) / d
        w1 = ((c[1] - a[1]) * (pts[:, 0] - c[0]) + (a[0] - c[0]) * (pts[:, 1] - c[1])) / d
        ok |= (w0 >= -1e-6) & (w1 >= -1e-6) & (1 - w0 - w1 >= -1e-6)
    return ok


def check_material(j, b, mi, flip_v=True):
    """(texels compared, texels that differ, largest difference in a channel) for material mi."""
    mat = j['materials'][mi]
    e = mat['extras']['lg_eye']
    base = e['baked']['texture']
    baked = _image(j, b, base)
    if not e['baked']['is_bake']:
        own = _image(j, b, e['eye_picture']['texture'])
        same = own.shape == baked.shape and bool((own == baked).all())
        return baked.shape[0] * baked.shape[1], 0 if same else -1, 0
    col = _image(j, b, e['eye_picture']['texture']).astype(np.float32) / 255.0
    lay = _image(j, b, e['layer_picture']['texture']).astype(np.float32) / 255.0
    n = e['numbers']
    cs = (n.get('ColorUVScaleU', 1.0), n.get('ColorUVScaleV', 1.0))
    ct = e['rest']['written']
    ls = (n.get('Layer1UVScaleU', 1.0), n.get('Layer1UVScaleV', 1.0))
    lt = (n.get('Layer1UVTranslateU', 0.0), n.get('Layer1UVTranslateV', 0.0))
    cw, lw_ = e['eye_picture']['wrap'], e['layer_picture']['wrap']
    # The eye's triangles in raw UV, from the glb's own UVs (lg_eye.uv says how they were written).
    tris = []
    for mesh in j['meshes']:
        for p in mesh['primitives']:
            if p['material'] != mi:
                continue
            uv = _acc(j, b, p['attributes']['TEXCOORD_0'])
            raw = np.stack([(uv[:, 0] - ct[0]) / cs[0], ((1.0 - uv[:, 1]) if flip_v else uv[:, 1]) - ct[1]], 1)
            raw[:, 1] /= cs[1]
            tris.append(raw[_acc(j, b, p['indices']).astype(int).reshape(-1, 3)])
    if not tris:
        return 0, 0, 0
    tris = np.vstack(tris)
    H, W = col.shape[:2]
    lh, lwid = lay.shape[:2]
    lo, hi = tris.reshape(-1, 2).min(0), tris.reshape(-1, 2).max(0)
    tu = (np.arange(W) + 0.5) / W
    tv = (np.arange(H) + 0.5) / H
    if flip_v:
        tv = 1.0 - tv
    mu, mv = char2glb.EYE_MARGIN / W, char2glb.EYE_MARGIN / H
    cu = char2glb._unwrap(tu, cw[0], lo[0] * cs[0] + ct[0] - mu, hi[0] * cs[0] + ct[0] + mu)
    cv = char2glb._unwrap(tv, cw[1], lo[1] * cs[1] + ct[1] - mv, hi[1] * cs[1] + ct[1] + mv)
    raw_u, raw_v = (cu - ct[0]) / cs[0], (cv - ct[1]) / cs[1]
    ys, xs = np.nonzero(~np.isnan(raw_v)[:, None] & ~np.isnan(raw_u)[None, :])
    pts = np.stack([raw_u[xs], raw_v[ys]], 1)
    keep = _inside(tris, pts)
    ys, xs, pts = ys[keep], xs[keep], pts[keep]
    if not len(pts):
        return 0, 0, 0
    lu = char2glb._wrap(pts[:, 0] * ls[0] + lt[0], lw_[0])
    lv = char2glb._wrap(pts[:, 1] * ls[1] + lt[1], lw_[1])
    if flip_v:
        lv = 0.999999 - lv
    L = lay[(lv * lh).astype(int), (lu * lwid).astype(int)].copy()
    tint = e['colours'].get('L1ConstantColor0')
    if tint and tuple(round(x, 3) for x in tint) != (1.0, 1.0, 1.0):
        L[:, :3] *= np.array(tint, dtype=np.float32)
    add = e['colours'].get('L1AddColor0')
    if add and tuple(round(x, 3) for x in add) not in ((1.0, 1.0, 1.0), (0.0, 0.0, 0.0)):
        L[:, :3] = np.clip(L[:, :3] + np.array(add, dtype=np.float32), 0, 1)
    c = col[ys, xs]
    out = c.copy()
    a = c[:, 3:4]
    if e['switches'].get('SwitchPriority'):
        out[:, :3] = c[:, :3] * a + L[:, :3] * (1 - a)
        out[:, 3] = 1.0
    else:
        k = L[:, 3:4] * n.get('Layer1OverLerpValue', 1.0)
        out[:, :3] = c[:, :3] * (1 - k) + L[:, :3] * k
    got = (np.clip(out, 0, 1) * 255 + 0.5).astype(np.uint8)
    want = baked[ys, xs]
    diff = np.abs(got.astype(int) - want.astype(int)).max(-1)
    return int(len(pts)), int((diff > 0).sum()), int(diff.max())


def check_models(models=MODELS):
    rows = []
    if not os.path.isdir(models):
        return rows
    for key in sorted(os.listdir(models)):
        p = os.path.join(models, key, key + '.glb')
        if not os.path.exists(p):
            continue
        j, b = _load(p)
        if 'lg_motion' not in (j['scenes'][0].get('extras') or {}):
            continue
        for mi, mat in enumerate(j['materials']):
            if 'lg_eye' in (mat.get('extras') or {}):
                n, bad, worst = check_material(j, b, mi)
                rows.append((key, mat['name'], mat['extras']['lg_eye']['baked']['is_bake'], n, bad, worst))
    return rows


def test_eb2_two_parts_at_rest_equal_the_bake():
    rows = check_models()
    bad = [r for r in rows if r[4] != 0]
    assert not bad, bad


def test_eb2_check_sees_a_wrong_number():
    """The check is not empty: the iris moved by 0.37 of its picture no longer matches the bake."""
    for key in sorted(os.listdir(MODELS)) if os.path.isdir(MODELS) else []:
        p = os.path.join(MODELS, key, key + '.glb')
        if not os.path.exists(p):
            continue
        j, b = _load(p)
        for mi, mat in enumerate(j['materials']):
            e = (mat.get('extras') or {}).get('lg_eye')
            if e and e['baked']['is_bake']:
                e['numbers']['Layer1UVTranslateU'] = e['numbers'].get('Layer1UVTranslateU', 0.0) + 0.37
                n, bad, _ = check_material(j, b, mi)
                assert n and bad > 0, (key, mat['name'])
                return


if __name__ == '__main__':
    rows = check_models(sys.argv[1] if len(sys.argv) > 1 else MODELS)
    for r in rows:
        print('%-12s %-10s bake=%-5s compared %7d differ %5d worst %d' % r)
    print('materials', len(rows), 'baked', sum(r[2] for r in rows), 'all equal', sum(r[4] == 0 for r in rows),
          'differ', [r[:2] for r in rows if r[4] != 0])
