"""Look report for the pictures `--model-sheet <dir>` saves (BL-2866 R5, roaming design section 15).

usage: python tools/model_sheet.py <pictures dir> [<assets/models dir>]

Writes into the pictures dir: report.txt (one line per kind), report.json, and contact sheets of 20
(sheet_01.jpg, ...). Pictures and reports stay local: never committed, never in CI.

Checks per kind (a kind passes when every check passes; "note" lines never fail it). Decision D-34:
- loaded: the game loaded it (from _sheet-log.txt);
- size: the height drawn in nine pictures with the Idle pose held an eighth of the clip apart, each
  measured against Red (his model's own height) in the same orthographic, level view (picture rows are
  metres) and compared with the importer's height of everything drawn at that same moment (check_m);
  the median of the nine ratios within 15%. (Older imports without check_m: against the catalogue
  height.) The importer's catalogue height is the median over the whole clip (D-34);
- coverage: 1.5-60% of the front picture (framed in proportion to the kind's size);
- texture: under 40% of its pixels in one flat colour (an untextured or missing-texture surface) and at
  least 40 distinct colours;
- floor: its usual lowest point (the median of the nine scale pictures) no more than 5 cm below Red's
  feet; a single moment deeper than that is noted (Muk squashes into the floor for a moment of its
  idle); more than 10 cm above at every moment is noted as airborne;
- idle: the front picture changes between idle moments (0, 0.13 and 0.41 of the clip; the largest
  change of the three pairs); under 1% is noted as "still idle", nothing at all fails;
- geometry: no large surface wound inside out (most of its triangles facing against their own normals,
  for a primitive of 300+ triangles); see-through and two-sided surfaces, and parts hidden outside
  special moves, are left out;
- field: for a kind that roams with its field idle, the field picture gets the coverage, texture and
  colour checks (D-38); a field idle standing more than 5 cm off the battle idle is listed at the end;
- walk: the importer's usual lowest point of the walk clip with the idle raise (D-36, D-37): more than
  10 cm under the floor fails, 5-10 cm is a note (tail tips); a kind that stands on the ground in the
  idle it roams with (field_idle) walks within 5 cm above it, or touches down each step (a hop: a
  note); an airborne kind bobs while flying, so only sinking counts. A kind that roams on its idle
  (moves "hop") is still checked and named;
- colour: a kind whose body colour (the game data's) is not black must not be mostly near-black
  (Muk was drawn almost black when its slime layer covered the body), unless its colour texture alone is
  nearly as dark (Mega Gengar: dark by Let's Go's own texture; the gap between the two is 40 points or less);
- effects: materials drawn with a special Let's Go shader (fire, ...) are listed, and a character
  material without a texture fails;
Failing a kind (the colour pop): the lit side of a coloured kind is at least 2 percent more saturated than its colour texture (check 'pop').
Measured, never failing a kind (D-48: the owner kept the classic look, whose shaded side this flags):
- look (BL-2946, D-46; pictures `<key>_look*.png`, the same held pose drawn three ways): the side facing
  the light (0.5 + 0.5 N.L of at least 0.8) is drawn at its colour texture's lightness (CIELAB L*, within
  8) and saturation (chroma over lightness, 0.85-1.25 times), not washed out; the side facing away (at
  most 0.4) is at least 5 L* darker than its colour texture and not less saturated, against that texture,
  than the lit side is. Saturation is judged only where the texture has colour (chroma over lightness of
  at least 0.08: not for white, grey or black kinds). Fewer than 150 pixels on a side is a note, not a
  failure.
"""
import json, os, struct, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'letsgo'))
import game_data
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


COLOURS = ['red', 'blue', 'yellow', 'green', 'black', 'brown', 'purple', 'gray', 'white', 'pink']


LOOK_LIGHTNESS = 8.0
LOOK_SATURATION = (0.85, 1.25)
# The colour pop (the Pokemon colour rule): the side facing the light is at least 2 percent more saturated than Let's Go's colour
# texture, as the game draws it under the neutral look light; a Pokemon drawn paler than its texture fails the 'pop' check.
POP_MIN = 1.02
LOOK_DARKER = 5.0
LOOK_GREY = 0.08
LOOK_MIN_PX = 150


def lab(px):
    """CIELAB lightness and chroma of sRGB pixels (N x 3, 0-255), D65."""
    c = px.astype(np.float64) / 255
    c = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    xyz = c @ np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]]).T
    xyz = xyz / np.array([0.95047, 1.0, 1.08883])
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return 116 * f[:, 1] - 16, np.hypot(500 * (f[:, 0] - f[:, 1]), 200 * (f[:, 1] - f[:, 2]))


def look_check(pics, key, pal):
    """The look check (BL-2946): (passed, detail, notes) or None without the look pictures."""
    paths = [os.path.join(pics, '%s_%s.png' % (key, v)) for v in ('look', 'look_albedo', 'look_light')]
    if not all(os.path.exists(p) for p in paths):
        return None
    shown, albedo, light = (load(p) for p in paths)
    m = mask(shown, pal)
    # The light picture's grey is 0.5 + 0.5 N.L in linear light, stored sRGB-encoded.
    g = light[..., 0].astype(np.float64) / 255
    facing = np.where(g <= 0.04045, g / 12.92, ((g + 0.055) / 1.055) ** 2.4)
    notes, fails, parts = [], [], []

    def side(sel):
        ls, cs = lab(shown[sel])
        la, ca = lab(albedo[sel])
        sat_s, sat_a = cs.mean() / max(ls.mean(), 1.0), ca.mean() / max(la.mean(), 1.0)
        return ls.mean(), la.mean(), (sat_s / sat_a) if sat_a >= LOOK_GREY else None

    lit, shade = m & (facing >= 0.8), m & (facing <= 0.4)
    ratio_lit = None
    if lit.sum() >= LOOK_MIN_PX:
        ls, la, ratio_lit = side(lit)
        parts.append('lit side L* %.0f against its texture %.0f%s' % (ls, la, ', saturation x%.2f' % ratio_lit if ratio_lit else ''))
        if abs(ls - la) > LOOK_LIGHTNESS:
            fails.append('lit side %s by %.0f L*' % ('lighter' if ls > la else 'darker', abs(ls - la)))
        if ratio_lit is not None and not LOOK_SATURATION[0] <= ratio_lit <= LOOK_SATURATION[1]:
            fails.append('lit side %s' % ('washed out' if ratio_lit < 1 else 'oversaturated'))
    else:
        notes.append('look: only %d lit pixels' % lit.sum())
    if shade.sum() >= LOOK_MIN_PX:
        ls, la, ratio = side(shade)
        parts.append('shaded side L* %.0f against %.0f%s' % (ls, la, ', saturation x%.2f' % ratio if ratio else ''))
        if ls - la > -LOOK_DARKER:
            fails.append('shaded side not darker than its texture')
        if ratio is not None and ratio_lit is not None and ratio < ratio_lit:
            fails.append('shaded side less saturated than the lit side')
    else:
        notes.append('look: only %d shaded pixels' % shade.sum())
    return not fails, '; '.join(fails + parts), notes, ratio_lit


def near_black(px):
    """Share of pixels (RGB 0-255) whose brightest channel is under 30%."""
    return float((px.max(axis=1) < 0.3 * 255).mean()) if len(px) else 0.0


def geometry_and_effects(path):
    j, b, off = glb_json(path)
    effects, untextured, inside_out = [], [], []
    see_through = {i for i, mat in enumerate(j.get('materials', []))
                   if mat.get('doubleSided') or mat.get('alphaMode') in ('MASK', 'BLEND')}
    hidden_meshes = {nd['mesh'] for nd in j.get('nodes', []) if 'mesh' in nd and (nd.get('extras') or {}).get('lg_hidden')}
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
    for mi, mesh in enumerate(j.get('meshes', [])):
        if mi in hidden_meshes:
            continue
        for p in mesh['primitives']:
            if 'indices' not in p or p.get('material') in see_through:
                continue
            ia = j['accessors'][p['indices']]
            pa = j['accessors'][p['attributes']['POSITION']]
            if ia['count'] < 900:
                continue
            fmt, size = comp[ia['componentType']]
            iv = j['bufferViews'][ia['bufferView']]
            idx = np.frombuffer(b, dtype={1: np.uint8, 2: np.uint16, 4: np.uint32}[size], count=ia['count'],
                                offset=off + iv.get('byteOffset', 0) + ia.get('byteOffset', 0)).reshape(-1, 3)
            def vec3(acc):
                v = j['bufferViews'][acc['bufferView']]
                stride = v.get('byteStride', 12)
                raw = np.frombuffer(b, dtype=np.uint8, count=stride * acc['count'], offset=off + v.get('byteOffset', 0) + acc.get('byteOffset', 0))
                return np.frombuffer(raw.reshape(-1, stride)[:, :12].tobytes(), dtype=np.float32).reshape(-1, 3)
            pos = vec3(pa)
            # Wound inside out: the winding (which side the GPU culls) disagrees with the surface's own
            # normals on most triangles. Works for open surfaces (wings, fins), where a signed volume
            # means nothing.
            face = np.cross(pos[idx[:, 1]] - pos[idx[:, 0]], pos[idx[:, 2]] - pos[idx[:, 0]])
            if 'NORMAL' in p['attributes']:
                nrm = vec3(j['accessors'][p['attributes']['NORMAL']])
                against = float((np.einsum('ij,ij->i', face, nrm[idx].sum(axis=1)) < 0).mean())
            else:
                against = float(np.einsum('ij,ij->i', pos[idx[:, 0]], np.cross(pos[idx[:, 1]], pos[idx[:, 2]])).sum() < 0)
            if against > 0.5:
                inside_out.append('%s (%d triangles, %.0f%% facing against their normals)' % (mesh.get('name', '?'), len(idx), 100 * against))
    return effects, untextured, inside_out


def main(pics, models):
    manifest = {e['key']: e for e in json.load(open(os.path.join(models, 'slice-models.json'), encoding='utf-8'))}
    core_path = game_data.data_file('core.json', os.path.dirname(os.path.dirname(os.path.abspath(models))))
    species = json.load(open(core_path, encoding='utf-8'))['species'] if os.path.exists(core_path) else {}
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
        dark_tex = 0.0   # the share of near-black pixels with the colour texture alone (set where the colour is checked)
        loaded = os.path.exists(os.path.join(pics, '%s_front_a.png' % key))
        ok('loaded', loaded, log.get(key, 'no pictures'))
        if loaded:
            boxes = []
            for moment in range(9):
                p = os.path.join(pics, '%s_scale_%d.png' % (key, moment))
                if os.path.exists(p):
                    scale = mask(load(p), pal)
                    sb = bbox(scale)
                    boxes.append((sb, scale.shape[0]) if sb else None)
            check = e.get('check_m') or []
            if boxes and all(boxes) and ppm:
                drawn = [(sb[1] - sb[0] + 1) / ppm for sb, _ in boxes]
                h = float(np.median(drawn))
                if len(check) == len(drawn) and all(c > 0 for c in check):
                    ratio = float(np.median([d / c for d, c in zip(drawn, check)]))
                    exp = float(np.median(check))
                    ok('size', abs(ratio - 1) <= 0.15, '%.2f m drawn, %.2f m expected at the same moments (%+.0f%%)' % (h, exp, 100 * (ratio - 1)))
                else:
                    exp = e.get('height') or h
                    ok('size', abs(h - exp) <= 0.15 * exp, '%.2f m drawn, %.2f m expected (%+.0f%%)' % (h, exp, 100 * (h - exp) / exp))
                boxes = [b for b in boxes if b]
                drops = [(sb[1] - feet) / ppm for sb, _ in boxes]
                drop, deepest = float(np.median(drops)), max(drops)
                if deepest < -0.10:
                    r['notes'].append('airborne: lowest point %.2f m above the floor' % -deepest)
                if deepest > 0.05 >= drop:
                    r['notes'].append('dips %.0f cm into the floor at one moment of its idle' % (100 * deepest))
                # Usually sunk into the floor fails; above it is a note (fliers, floaters).
                ok('floor', drop <= 0.05, 'usual lowest point %+.0f cm from the floor (+ is below)' % (100 * drop))
            else:
                ok('size', False, 'nothing drawn in the scale view')
            front = load(os.path.join(pics, '%s_front_a.png' % key))
            fm = mask(front, pal)
            cover = fm.mean()
            ok('coverage', 0.015 <= cover <= 0.60, '%.1f%% of the picture' % (100 * cover))
            body = species.get(str(dex), {}).get('fields', {}).get('bodyColor')
            if body is not None and str(body).isdigit() and int(body) < len(COLOURS):
                colour = COLOURS[int(body)]
                dark = near_black(front[fm].astype(np.int32))
                # Dark by its own texture (Mega Gengar) is not the fault the check hunts (shading or a layer blackening a
                # lighter body): the same picture drawn with the colour texture alone must be much lighter.
                alb = os.path.join(pics, '%s_look_albedo.png' % key)
                if os.path.exists(alb):
                    ai = load(alb)
                    am = mask(ai, pal)
                    dark_tex = near_black(ai[am].astype(np.int32))
                else:
                    dark_tex = 0.0
                ok('colour', colour == 'black' or dark <= 0.5 or dark - dark_tex <= 0.40,
                   'body colour %s; %.0f%% of its pixels near black%s' % (colour, 100 * dark, ('; its colour texture alone %.0f%%' % (100 * dark_tex)) if dark > 0.5 else ''))
            px = (front[fm] // 8)
            if px.size:
                keys_, counts = np.unique(px, axis=0, return_counts=True)
                flat = counts.max() / px.shape[0]
                ok('texture', flat < 0.40 and len(keys_) >= 40, '%d colours, largest flat colour %.0f%%' % (len(keys_), 100 * flat))
            else:
                ok('texture', False, 'no pixels')
            # The largest change of the three pairs (a loop can repeat within the clip).
            pics_abc = [(front, fm)]
            for moment in ('b', 'c'):
                im = load(os.path.join(pics, '%s_front_%s.png' % (key, moment)))
                pics_abc.append((im, mask(im, pal)))
            change = 0.0
            for (i1, m1), (i2, m2) in ((pics_abc[0], pics_abc[1]), (pics_abc[1], pics_abc[2]), (pics_abc[0], pics_abc[2])):
                both = m1 | m2
                if both.any():
                    change = max(change, float((np.abs(i1 - i2).max(axis=2) > 24)[both].mean()))
            if 0.0005 < change <= 0.01:
                r['notes'].append('still idle: %.2f%% of its pixels change' % (100 * change))
            ok('idle', change > 0.0005, '%.1f%% of its pixels change between idle moments' % (100 * change))
            look = look_check(pics, key, pal)
            if look is not None:
                r['look'] = dict(within=bool(look[0]), detail=look[1])
                r['notes'].extend(look[2])
                if look[3] is not None:
                    ok('pop', look[3] >= POP_MIN, 'lit side saturation x%.2f of its colour texture (at least x%.2f)' % (look[3], POP_MIN))
        fpath = os.path.join(pics, '%s_field.png' % key)
        if os.path.exists(fpath):
            fimg = load(fpath)
            fmask = mask(fimg, pal)
            fpx = fimg[fmask]
            fcover = fmask.mean()
            fkeys, fcounts = np.unique(fpx // 8, axis=0, return_counts=True) if len(fpx) else (np.zeros((0, 3)), np.zeros(0))
            fflat = fcounts.max() / len(fpx) if len(fpx) else 1.0
            fbody = species.get(str(dex), {}).get('fields', {}).get('bodyColor')
            fdark = near_black(fpx.astype(np.int32))
            fcolour_ok = fbody is None or not str(fbody).isdigit() or int(fbody) >= len(COLOURS) or COLOURS[int(fbody)] == 'black' or fdark <= 0.5
            fcolour_ok = fcolour_ok or fdark - dark_tex <= 0.40
            ok('field', 0.015 <= fcover <= 0.60 and fflat < 0.40 and len(fkeys) >= 40 and fcolour_ok,
               'field idle picture: %.1f%% of the picture, %d colours, %.0f%% near black' % (100 * fcover, len(fkeys), 100 * fdark))
        if e.get('unraised_m'):
            r['notes'].append('not raised: its usual lowest point is %.0f cm under the floor (over the 10 cm limit, D-36); see %s_scale_0.png' % (100 * e['unraised_m'], key))
        wl = e.get('walk_low_m')
        if wl is not None:
            stand = e.get('field_low_m') if e.get('field_idle') else e.get('float_m')
            stand = max(0.0, stand or 0.0)
            grounded = stand <= 0.05
            touch = e.get('walk_touch_m')
            hops = grounded and wl - stand > 0.05 and touch is not None and touch <= stand + 0.03
            if -0.10 <= wl < -0.05:
                r['notes'].append('walking, %.0f cm dips under the floor (tail tips)' % (-100 * wl))
            if hops:
                r['notes'].append('walks by hopping: usually %.0f cm up, touching down each step' % (100 * wl))
            if e.get('moves') == 'hop':
                r['notes'].append('roams on its idle (moves "hop")')
            if e.get('walk_floor'):
                r['notes'].append('walk measured on its override (%s)' % e['walk_floor'])
            ok('walk', wl >= -0.10 and (not grounded or wl - stand <= 0.05 or hops),
               'walking: usual lowest point %+.0f cm from the floor (- is below), standing %+.0f cm' % (100 * wl, 100 * stand))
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
    looks = [r['look'] for r in results if 'look' in r]
    look_line = ('\nLook measurement (not a check, D-48): %d of %d kinds draw their lit side at their texture and '
                 'their shaded side darker and as saturated' % (sum(x['within'] for x in looks), len(looks))) if looks else ''
    # Drawn height: the tolerance and the three kinds furthest from it, so a regression shows here.
    sizes = []
    for r in results:
        d = r['checks'].get('size', {}).get('detail', '')
        if '(' in d and '%)' in d:
            sizes.append((abs(float(d.rsplit('(', 1)[1].rstrip('%)'))), r['key'], d))
    worst = '; '.join('%s %s' % (k, d) for _, k, d in sorted(sizes, reverse=True)[:3])
    head = ('Look report: %d of %d kinds pass (%.0f%%); Red measured %s px for his %.2f m\n'
            'Drawn height tolerance: within 15%% of the catalogue height. Furthest: %s') % (
        passed, len(results), 100 * passed / max(1, len(results)), (rb[1] - rb[0] + 1) if rb else '?', red_m, worst or '-') + look_line
    # Every kind the size rule touches (D-33): scaled up below 0.7 m, clamped above 2.2 m.
    touched = []
    for dex, key in kinds:
        e = manifest[key]
        native, drawn = e.get('native_m'), e.get('height')
        if native and drawn and (native < 0.7 or native > 2.2):
            touched.append('%03d %-12s %s  native %.2f m, drawn %.2f m' % (dex, key, 'clamped' if native > 2.2 else 'scaled up', native, drawn))
    size_rule = 'Size rule (D-33), %d kinds touched:\n' % len(touched) + '\n'.join(touched)
    # Field idle standing more than 5 cm off the battle idle (D-38: looked at first at the release review).
    apart = []
    for dex, key in kinds:
        e = manifest[key]
        if e.get('field_idle') and e.get('field_low_m') is not None:
            diff = max(0.0, e['field_low_m']) - (e.get('float_m') or 0.0)
            if abs(diff) > 0.05:
                apart.append('%03d %-12s field idle %+.2f m from the battle idle (see %s_field.png)' % (dex, key, diff, key))
    size_rule += '\n\nField idle stands apart from the battle idle (D-38), %d kinds:\n' % len(apart) + '\n'.join(apart)
    open(os.path.join(pics, 'report.txt'), 'w', encoding='utf-8').write(head + '\n\n' + '\n'.join(rows) + '\n\n' + size_rule + '\n')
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
