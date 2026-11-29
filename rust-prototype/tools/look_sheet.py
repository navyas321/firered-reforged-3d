"""Before/after sheet of the character shading (BL-2946, BL-2954) from two `--look-sheet` folders.

usage: python tools/look_sheet.py <before dir> <after dir> <out.png> [<before name> <after name>]

Each row is one kind: on the field before and after, then on the battle stage before and after, each a
square around the kind cut from the same place in both pictures (same camera and light).

When the folders also hold each view's `-albedo` and `-light` pictures (the kind held still, drawn as its
colour texture alone and as how much each pixel faces the sun), it also measures the kind's lit side
(0.5 + 0.5 N.L of at least 0.8), shaded side (at most 0.4) and outline (its outer 3 pixels, where the rim
light shows) in both: CIELAB lightness, saturation
(chroma over lightness) against the colour texture under the same pixels, and the hue shift from that
texture (pixel by pixel, the median weighted by the texture's chroma). They go to <out>.json and are printed. Pictures and sheets stay local: never committed, never
in CI.
"""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw

CELL = 300
LABEL = 22


def pictures(folder):
    data = json.load(open(os.path.join(folder, 'look-sheet.json'), encoding='utf-8'))
    return {(p['key'], p['view']): p for p in data['pictures']}, data.get('notes', [])


def cut(folder, p, box):
    img = Image.open(os.path.join(folder, p['file'])).convert('RGB')
    x, y, half = box
    return img.crop((int(x - half), int(y - half), int(x + half), int(y + half))).resize((CELL, CELL), Image.LANCZOS)


def lin(a):
    a = a / 255.0
    return np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)


def lab(px):
    """CIELAB L, a, b of sRGB pixels (N x 3, 0-255), D65."""
    xyz = lin(px) @ np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]]).T
    xyz = xyz / np.array([0.95047, 1.0, 1.08883])
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return 116 * f[:, 1] - 16, 500 * (f[:, 0] - f[:, 1]), 200 * (f[:, 1] - f[:, 2])


def measure(folder, pics, key, view):
    """The kind's lit and shaded sides in one view: {side: (L*, saturation against texture, hue shift)}."""
    p, pa, pl = pics.get((key, view)), pics.get((key, view + '-albedo')), pics.get((key, view + '-light'))
    if not (p and pa and pl and p.get('half')):
        return None
    load = lambda q: np.asarray(Image.open(os.path.join(folder, q['file'])).convert('RGB')).astype(float)
    shown, albedo, light = load(p), load(pa), load(pl)
    h, w = shown.shape[:2]
    x0, x1 = max(0, int(p['x'] - p['half'])), min(w, int(p['x'] + p['half']))
    y0, y1 = max(0, int(p['y'] - p['half'])), min(h, int(p['y'] + p['half']))
    box = np.zeros((h, w), bool)
    box[y0:y1, x0:x1] = True
    # Only the kind changes between the three pictures.
    mine = box & ((np.abs(albedo - shown).max(axis=2) > 6) | (np.abs(light - shown).max(axis=2) > 6))
    facing = lin(light[..., 0])
    # The outline band (the outer 3 pixels of the kind), where the rim light shows.
    inner = mine.copy()
    for _ in range(3):
        inner = inner & np.roll(inner, 1, 0) & np.roll(inner, -1, 0) & np.roll(inner, 1, 1) & np.roll(inner, -1, 1)
    out = {}
    for side, sel in (('lit', mine & (facing >= 0.8)), ('shaded', mine & (facing <= 0.4)), ('edge', mine & ~inner)):
        if sel.sum() < 80:
            continue
        ls, as_, bs = lab(shown[sel])
        la, aa, ba = lab(albedo[sel])
        cs, ca = np.hypot(as_, bs), np.hypot(aa, ba)
        sat = (cs.mean() / max(ls.mean(), 1)) / max(ca.mean() / max(la.mean(), 1), 1e-6)
        # Hue shift pixel by pixel, the median weighted by the texture's chroma; pixels whose texture is
        # nearly grey (chroma under 5) have no hue to keep and are left out.
        d = (np.degrees(np.arctan2(bs, as_)) - np.degrees(np.arctan2(ba, aa)) + 180) % 360 - 180
        keep = ca >= 5
        if keep.any():
            order = np.argsort(d[keep])
            cum = np.cumsum(ca[keep][order])
            shift = d[keep][order][np.searchsorted(cum, cum[-1] / 2)]
        else:
            shift = 0.0
        out[side] = dict(L=round(float(ls.mean()), 1), saturation=round(float(sat), 2), hue_shift=round(float(shift), 1),
                         grey_texture=bool(ca.mean() / max(la.mean(), 1) < 0.08), pixels=int(sel.sum()))
    return out


def main(before, after, out, before_name='before', after_name='after'):
    b, b_notes = pictures(before)
    a, a_notes = pictures(after)
    keys = []
    for key, _ in list(b) + list(a):
        if key not in keys:
            keys.append(key)
    columns = [('field', before, b, 'field, ' + before_name), ('field', after, a, 'field, ' + after_name),
               ('battle', before, b, 'battle, ' + before_name), ('battle', after, a, 'battle, ' + after_name)]
    sheet = Image.new('RGB', (CELL * 4 + 120, LABEL + len(keys) * CELL), (20, 24, 28))
    d = ImageDraw.Draw(sheet)
    for i, (_, _, _, title) in enumerate(columns):
        d.text((120 + i * CELL + 8, 4), title, fill=(255, 247, 215))
    for row, key in enumerate(keys):
        y = LABEL + row * CELL
        d.text((8, y + CELL // 2 - 6), key, fill=(255, 247, 215))
        for i, (view, folder, pics, _) in enumerate(columns):
            p = pics.get((key, view))
            # The same square in both pictures: the before picture's, or this one's without it.
            ref = b.get((key, view)) or p
            if p is None or ref is None or not ref.get('half'):
                d.text((120 + i * CELL + 8, y + CELL // 2 - 6), 'no picture', fill=(255, 120, 100))
                continue
            sheet.paste(cut(folder, p, (ref['x'], ref['y'], ref['half'])), (120 + i * CELL, y))
    sheet.save(out)
    for n in sorted(set(b_notes + a_notes)):
        print('note:', n)
    print('sheet:', out, '%d kinds' % len(keys))
    numbers = {}
    for key in keys:
        for view in ('field', 'battle'):
            mb, ma = measure(before, b, key, view), measure(after, a, key, view)
            if mb is None or ma is None:
                continue
            numbers['%s %s' % (key, view)] = dict(before=mb, after=ma)
            for side in ('lit', 'shaded', 'edge'):
                if side in mb and side in ma:
                    x, y = mb[side], ma[side]
                    print('%-10s %-6s %-6s L* %5.1f -> %5.1f (%+.1f)  saturation x%.2f -> x%.2f  hue shift %+5.1f -> %+5.1f%s' % (
                        key, view, side, x['L'], y['L'], y['L'] - x['L'], x['saturation'], y['saturation'], x['hue_shift'], y['hue_shift'],
                        '  (grey texture)' if y['grey_texture'] else ''))
    if numbers:
        json.dump(numbers, open(os.path.splitext(out)[0] + '.json', 'w', encoding='utf-8'), indent=1)


if __name__ == '__main__':
    if len(sys.argv) not in (4, 6):
        raise SystemExit(__doc__)
    main(*sys.argv[1:])
