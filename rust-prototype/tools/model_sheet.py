"""Look report for the pictures `--model-sheet <dir>` saves (BL-2866 R5, roaming design section 15).

usage: python tools/model_sheet.py <pictures dir> [<assets/models dir>]

Writes into the pictures dir: report.txt (one line per kind), report.json, and contact sheets of 20
(sheet_01.jpg, ...). Pictures and reports stay local: never committed, never in CI.

Checks per kind (a kind passes when every check passes; "note" lines never fail it):
- loaded: the game loaded it (from _sheet-log.txt);
- size: drawn height within 15% of the catalogue height, measured against Red (1.75 m) in the same view;
- coverage: 2-60% of the framed front picture;
- texture: under 40% of its pixels in one flat colour (an untextured or missing-texture surface) and at
  least 40 distinct colours;
- floor: its lowest point within 2% of the picture height of Red's feet (higher is noted as airborne);
- idle: the front picture changes between idle moments 0.7 s apart;
- geometry: no large surface wound inside out (signed volume < 0 for a primitive of 300+ triangles);
- effects: materials drawn with a special Let's Go shader (fire, ...) are listed, and a character
  material without a texture fails.
"""
import json, os, struct, sys
import numpy as np
from PIL import Image, ImageDraw

RED_HEIGHT = 1.75


def load(path):
    return np.asarray(Image.open(path).convert('RGB')).astype(np.int16)


def palette(plate):
    """Background colours: every colour (5-bit) that covers more than 0.05% of the empty-floor plate."""
    q = (plate // 8).reshape(-1, 3)
    keys, counts = np.unique(q, axis=0, return_counts=True)
    return keys[counts > q.shape[0] * 0.0005]


def mask(img, pal):
    q = img // 8
    m = np.ones(img.shape[:2], bool)
    for k in pal:
        m &= np.abs(q - k).max(axis=2) > 1
    return m


def bbox(m):
    rows, cols = np.where(m)
    if rows.size == 0:
        return None
    return rows.min(), rows.max(), cols.min(), cols.max()


def glb_json(path):
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    return json.loads(b[20:20 + n]), b, 20 + n + 8


def glb_height(path):
    """Bind-pose height in metres: the position bounds times the root scale."""
    j, _, _ = glb_json(path)
    root = next((n for n in j['nodes'] if n.get('name') == 'letsgo_char'), {})
    ys = [v for mesh in j['meshes'] for p in mesh['primitives'] for v in (j['accessors'][p['attributes']['POSITION']]['min'][1], j['accessors'][p['attributes']['POSITION']]['max'][1])]
    return (max(ys) - min(ys)) * root.get('scale', [1, 1, 1])[1]


def geometry_and_effects(path):
    j, b, off = glb_json(path)
    effects, untextured, inside_out = [], [], []
    for mat in j.get('materials', []):
        lg = (mat.get('extras') or {}).get('lg') or {}
        kind = lg.get('kind')
        has_tex = 'baseColorTexture' in mat.get('pbrMetallicRoughness', {})
        if kind == 9:
            effects.append('fire' + ('' if has_tex else ' (no texture)'))
        elif kind not in (None, 8):
            effects.append('kind %s' % kind)
        if kind == 8 and not has_tex:
            untextured.append(mat.get('name', '?'))
    comp = {5121: ('B', 1), 5123: ('H', 2), 5125: ('I', 4)}
    for mesh in j.get('meshes', []):
        for p in mesh['primitives']:
            if 'indices' not in p:
                continue
            ia = j['accessors'][p['indices']]
            pa = j['accessors'][p['attributes']['POSITION']]
            if ia['count'] < 900:
                continue
            fmt, size = comp[ia['componentType']]
            iv = j['bufferViews'][ia['bufferView']]
            idx = np.frombuffer(b, dtype={1: np.uint8, 2: np.uint16, 4: np.uint32}[size], count=ia['count'],
                                offset=off + iv.get('byteOffset', 0) + ia.get('byteOffset', 0)).reshape(-1, 3)
            pv = j['bufferViews'][pa['bufferView']]
            stride = pv.get('byteStride', 12)
            raw = np.frombuffer(b, dtype=np.uint8, count=stride * pa['count'], offset=off + pv.get('byteOffset', 0) + pa.get('byteOffset', 0))
            pos = np.frombuffer(raw.reshape(-1, stride)[:, :12].tobytes(), dtype=np.float32).reshape(-1, 3)
            v = np.einsum('ij,ij->i', pos[idx[:, 0]], np.cross(pos[idx[:, 1]], pos[idx[:, 2]])).sum() / 6
            if v < 0:
                inside_out.append('%s (%d triangles)' % (mesh.get('name', '?'), len(idx)))
    return effects, untextured, inside_out


def main(pics, models):
    manifest = {e['key']: e for e in json.load(open(os.path.join(models, 'slice-models.json'), encoding='utf-8'))}
    kinds = sorted((e['dex'], k) for k, e in manifest.items() if e.get('dex'))
    log = {}
    logpath = os.path.join(pics, '_sheet-log.txt')
    if os.path.exists(logpath):
        for line in open(logpath, encoding='utf-8'):
            key, _, rest = line.partition(':')
            log[key.strip()] = rest.strip()
    plate = load(os.path.join(pics, '_plate.png'))
    pal = palette(plate)
    red = mask(load(os.path.join(pics, '_red_scale.png')), pal)
    rb = bbox(red)
    # Red's real drawn height, from his model (he stands in his bind pose in the scale picture).
    red_m = glb_height(os.path.join(models, manifest['red']['file'].split('/', 1)[1])) if 'red' in manifest else RED_HEIGHT
    ppm = (rb[1] - rb[0] + 1) / red_m if rb else None
    feet = rb[1] if rb else None
    rows, results = [], []
    for dex, key in kinds:
        e = manifest[key]
        r = dict(dex=dex, key=key, expected_m=e.get('height'), checks={}, notes=[])
        ok = lambda name, passed, text: r['checks'].__setitem__(name, dict(passed=bool(passed), detail=text))
        loaded = os.path.exists(os.path.join(pics, '%s_front_a.png' % key))
        ok('loaded', loaded, log.get(key, 'no pictures'))
        if loaded:
            scale = mask(load(os.path.join(pics, '%s_scale.png' % key)), pal)
            sb = bbox(scale)
            if sb and ppm:
                h = (sb[1] - sb[0] + 1) / ppm
                exp = e.get('height') or h
                ok('size', abs(h - exp) <= 0.15 * exp, '%.2f m drawn, %.2f m expected (%+.0f%%)' % (h, exp, 100 * (h - exp) / exp))
                drop = (sb[1] - feet) / scale.shape[0]
                if drop < -0.02:
                    r['notes'].append('airborne: lowest point %.0f%% of the picture above Red\'s feet' % (-100 * drop))
                # Sunk into the floor fails; above it is a note (flying and floating kinds).
                ok('floor', drop <= 0.02, 'lowest point %+.1f%% of picture height from the floor line' % (100 * drop))
            else:
                ok('size', False, 'nothing drawn in the scale view')
            front = load(os.path.join(pics, '%s_front_a.png' % key))
            fm = mask(front, pal)
            cover = fm.mean()
            ok('coverage', 0.02 <= cover <= 0.60, '%.1f%% of the picture' % (100 * cover))
            px = (front[fm] // 8)
            if px.size:
                keys_, counts = np.unique(px, axis=0, return_counts=True)
                flat = counts.max() / px.shape[0]
                ok('texture', flat < 0.40 and len(keys_) >= 40, '%d colours, largest flat colour %.0f%%' % (len(keys_), 100 * flat))
            else:
                ok('texture', False, 'no pixels')
            last = load(os.path.join(pics, '%s_front_c.png' % key))
            both = fm | mask(last, pal)
            change = (np.abs(front - last).max(axis=2) > 24)[both].mean() if both.any() else 0
            ok('idle', change > 0.01, '%.1f%% of its pixels change between idle moments' % (100 * change))
        glb = os.path.join(models, e['file'].split('/', 1)[1])
        if os.path.exists(glb):
            effects, untextured, inside_out = geometry_and_effects(glb)
            ok('geometry', not inside_out, 'inside out: ' + ', '.join(inside_out) if inside_out else 'ok')
            ok('effects', not untextured and not any('no texture' in x for x in effects),
               ('effects: ' + ', '.join(effects) if effects else 'no effects') + ('; untextured: ' + ', '.join(untextured) if untextured else ''))
        r['passed'] = all(c['passed'] for c in r['checks'].values())
        results.append(r)
        fails = [n for n, c in r['checks'].items() if not c['passed']]
        rows.append('%03d %-12s %s  %s%s' % (dex, key, 'PASS' if r['passed'] else 'FAIL ' + ','.join(fails),
                                             '; '.join(c['detail'] for c in r['checks'].values() if c['detail'] not in ('ok',)),
                                             ('  [' + '; '.join(r['notes']) + ']') if r['notes'] else ''))
    passed = sum(r['passed'] for r in results)
    # Drawn height: the tolerance and the three kinds furthest from it, so a regression shows here.
    sizes = []
    for r in results:
        d = r['checks'].get('size', {}).get('detail', '')
        if '(' in d and '%)' in d:
            sizes.append((abs(float(d.rsplit('(', 1)[1].rstrip('%)'))), r['key'], d))
    worst = '; '.join('%s %s' % (k, d) for _, k, d in sorted(sizes, reverse=True)[:3])
    head = ('Look report: %d of %d kinds pass (%.0f%%); Red measured %s px for his %.2f m\n'
            'Drawn height tolerance: within 15%% of the catalogue height. Furthest: %s') % (
        passed, len(results), 100 * passed / max(1, len(results)), (rb[1] - rb[0] + 1) if rb else '?', red_m, worst or '-')
    open(os.path.join(pics, 'report.txt'), 'w', encoding='utf-8').write(head + '\n\n' + '\n'.join(rows) + '\n')
    json.dump(dict(summary=head, kinds=results), open(os.path.join(pics, 'report.json'), 'w', encoding='utf-8'), indent=1)
    # Contact sheets of 20: front (framed) and three-quarter side by side, name and result underneath.
    cell = 220
    for s in range(0, len(results), 20):
        sheet = Image.new('RGB', (cell * 2 * 4, (cell + 34) * 5), (20, 24, 28))
        d = ImageDraw.Draw(sheet)
        for i, r in enumerate(results[s:s + 20]):
            x, y = (i % 4) * cell * 2, (i // 4) * (cell + 34)
            for j, view in enumerate(('front_a', 'three')):
                p = os.path.join(pics, '%s_%s.png' % (r['key'], view))
                if os.path.exists(p):
                    sheet.paste(Image.open(p).convert('RGB').resize((cell, cell)), (x + j * cell, y))
            d.text((x + 4, y + cell + 3), '%03d %s  %s' % (r['dex'], r['key'], 'PASS' if r['passed'] else 'FAIL'), fill=(255, 247, 215) if r['passed'] else (255, 120, 100))
            size = r['checks'].get('size', {}).get('detail', '')
            d.text((x + 4, y + cell + 17), size[:60], fill=(190, 200, 210))
        sheet.save(os.path.join(pics, 'sheet_%02d.jpg' % (s // 20 + 1)), quality=85)
    print(head)


if __name__ == '__main__':
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else os.path.join(here, 'output', 'assets', 'models'))
