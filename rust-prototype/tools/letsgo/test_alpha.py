"""D-284 / MF-13: over every Pokemon kind, no material whose triangles read clear texels is written out solid. It
reads the imported models (assets/models/<kind>/<kind>.glb, every kind the manifest lists, so a kind added later is
covered) and, for each material written OPAQUE, samples the texels its primitives read from the picture the model
carries, through the sampler's own wrap mode (the eyes mirror across U); any clear texel (alpha under a half) fails. Skipped when no models have been imported.
Run: python -m pytest tools/letsgo/test_alpha.py (or run the file)."""
import json, os, struct, sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mips

HERE = os.path.dirname(os.path.abspath(__file__))
MODELS = os.path.normpath(os.path.join(HERE, '..', '..', 'assets', 'models'))


def glb(path):
    d = open(path, 'rb').read()
    n = struct.unpack_from('<I', d, 12)[0]
    j = json.loads(d[20:20 + n])
    m = struct.unpack_from('<I', d, 20 + n)[0]
    return j, d[28 + n:28 + n + m]


def accessor(j, binary, i, comps):
    a = j['accessors'][i]
    v = j['bufferViews'][a['bufferView']]
    off = v.get('byteOffset', 0) + a.get('byteOffset', 0)
    fmt = {5126: 'f', 5125: 'I', 5123: 'H'}[a['componentType']]
    n = a['count'] * comps
    return np.array(struct.unpack_from('<%d%s' % (n, fmt), binary, off)).reshape(a['count'], comps) if comps > 1 else np.array(struct.unpack_from('<%d%s' % (n, fmt), binary, off))


def image(j, binary, tex):
    src = j['images'][j['textures'][tex]['source']]
    v = j['bufferViews'][src['bufferView']]
    return mips.rgba(binary[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']])


def wrap(x, mode):
    """The sampler's own wrap mode: repeat (10497), mirrored repeat (33648) or clamp (33071)."""
    if mode == 33648:
        m = np.mod(x, 2.0)
        return np.where(m > 1.0, 2.0 - m, m)
    if mode == 33071:
        return np.clip(x, 0.0, 1.0)
    return np.mod(x, 1.0)


def solid_over_clear(path):
    j, binary = glb(path)
    bad = []
    for mesh in j.get('meshes', []):
        for p in mesh['primitives']:
            mat = j['materials'][p['material']]
            tex = mat.get('pbrMetallicRoughness', {}).get('baseColorTexture')
            if mat.get('alphaMode', 'OPAQUE') != 'OPAQUE' or tex is None or 'TEXCOORD_0' not in p['attributes']:
                continue
            img = image(j, binary, tex['index'])
            if img[..., 3].min() >= 128:
                continue
            uv = accessor(j, binary, p['attributes']['TEXCOORD_0'], 2)
            idx = accessor(j, binary, p['indices'], 1)
            tri = uv[idx].reshape(-1, 3, 2)
            pts = np.concatenate([tri.reshape(-1, 2), tri.mean(axis=1)])
            H, W = img.shape[:2]
            smp = j['samplers'][j['textures'][tex['index']]['sampler']] if 'sampler' in j['textures'][tex['index']] else {}
            u, v = wrap(pts[:, 0], smp.get('wrapS', 10497)), wrap(pts[:, 1], smp.get('wrapT', 10497))
            a = img[np.clip((v * H).astype(int), 0, H - 1), np.clip((u * W).astype(int), 0, W - 1), 3]
            if (a < 128).any():
                bad.append('%s: %s written solid over %d clear texels of %d read' % (os.path.basename(path), mat['name'], int((a < 128).sum()), len(a)))
    return bad


def test_no_material_is_solid_over_clear_texels():
    man = os.path.join(MODELS, 'slice-models.json')
    if not os.path.exists(man):
        print('skipped: no imported models')
        return
    kinds = [e['key'] for e in json.load(open(man, encoding='utf-8')) if e.get('dex')]
    bad = []
    for k in kinds:
        path = os.path.join(MODELS, k, k + '.glb')
        if os.path.exists(path):
            bad += solid_over_clear(path)
    assert not bad, '\n'.join(bad)


if __name__ == '__main__':
    test_no_material_is_solid_over_clear_texels()
    print('ok')
