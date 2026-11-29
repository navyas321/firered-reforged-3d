"""Before/after sheet of the character shading (BL-2946, decision D-46) from two `--look-sheet` folders.

usage: python tools/look_sheet.py <before dir> <after dir> <out.png>

Each row is one kind: on the field before and after, then on the battle stage before and after, each a
square around the kind cut from the same place in both pictures (same camera and light). Pictures and
sheets stay local: never committed, never in CI.
"""
import json, os, sys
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


def main(before, after, out):
    b, b_notes = pictures(before)
    a, a_notes = pictures(after)
    keys = []
    for key, _ in list(b) + list(a):
        if key not in keys:
            keys.append(key)
    columns = [('field', before, b, 'field, before'), ('field', after, a, 'field, after'),
               ('battle', before, b, 'battle, before'), ('battle', after, a, 'battle, after')]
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
    for n in b_notes + a_notes:
        print('note:', n)
    print('sheet:', out, '%d kinds' % len(keys))


if __name__ == '__main__':
    if len(sys.argv) != 4:
        raise SystemExit(__doc__)
    main(*sys.argv[1:])
