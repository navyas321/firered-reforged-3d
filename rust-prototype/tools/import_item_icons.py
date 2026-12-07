"""FireRed's own item pictures from the decompilation (0.19.0, D-592 step 3: Let's Go art first, FireRed's icon as the backup).

usage: python tools/import_item_icons.py [assets dir]      (default: assets)

FireRed draws an item with a 24 x 24 picture of 16 colours and a palette of its own (src/data/item_icon_table.h: sItemIconTable[item] =
{picture, palette}; the files are graphics/items/icons/<name>.png and graphics/items/icon_palettes/<name>.pal, the .pal a JASC palette). Each
item's picture is written, recoloured with ITS palette (a TM's disc takes its move type's), colour 0 clear, made larger four times without
smoothing (a pixel picture stays crisp), to <assets>/items/icons/<key>.png, <key> the item's English name with letters and digits lowercased
and the rest left out (the game's src/item_picture.rs key). An item whose name is the placeholder ("?") has no picture here. The items that
share a name (none in FireRed's list) would go to the first.
"""
import json
import os
import re
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(os.environ.get('FR3D_ROOT', Path(__file__).resolve().parents[1]))
REF = ROOT / 'reference' / 'pokefirered'
SCALE = 4


def key(name):
    """An item's name as the game keys it (src/item_picture.rs key)."""
    return re.sub(r'[^a-z0-9]+', '', name.replace('\u00e9', 'e').replace('\u00c9', 'e').replace('\ufffd', 'e').lower())


def symbols(ref=REF):
    """({picture symbol: file stem}, {palette symbol: file stem}) from src/data/graphics/items.h."""
    text = (ref / 'src/data/graphics/items.h').read_text(encoding='utf-8')
    pics = dict(re.findall(r'const u32 (gItemIcon_\w+)\[\]\s*= INCBIN_U32\("graphics/items/icons/(\w+)\.4bpp\.lz"\);', text))
    pals = dict(re.findall(r'const u32 (gItemIconPalette_\w+)\[\]\s*= INCBIN_U32\("graphics/items/icon_palettes/(\w+)\.gbapal\.lz"\);', text))
    return pics, pals


def table(ref=REF):
    """{ITEM_ constant: (picture file stem, palette file stem)} from sItemIconTable."""
    pics, pals = symbols(ref)
    text = (ref / 'src/data/item_icon_table.h').read_text(encoding='utf-8')
    out = {}
    for const, pic, pal in re.findall(r'\[(ITEM_\w+)\]\s*=\s*\{(gItemIcon_\w+),\s*(gItemIconPalette_\w+)\}', text):
        out[const] = (pics[pic], pals[pal])
    return out


def palette(path):
    """The 16 colours of a JASC-PAL file."""
    lines = Path(path).read_text(encoding='ascii').split()
    assert lines[0] == 'JASC-PAL' and lines[2] == '16', path
    nums = list(map(int, lines[3:3 + 48]))
    return [tuple(nums[i:i + 3]) for i in range(0, 48, 3)]


def picture(ref, pic, pal):
    """The icon `pic` drawn in the colours of `pal`: RGBA, colour 0 clear, SCALE times larger."""
    src = Image.open(ref / 'graphics/items/icons' / (pic + '.png'))
    assert src.mode == 'P' and src.size == (24, 24), (pic, src.mode, src.size)
    colours = palette(ref / 'graphics/items/icon_palettes' / (pal + '.pal'))
    im = Image.new('RGBA', src.size)
    px = im.load()
    for y in range(24):
        for x in range(24):
            i = src.getpixel((x, y))
            px[x, y] = (0, 0, 0, 0) if i == 0 else colours[i] + (255,)
    return im.resize((24 * SCALE, 24 * SCALE), Image.NEAREST)


def plan(items, ref=REF):
    """{key: (ITEM_ constant, picture stem, palette stem)} for every item that has a name and a table row."""
    rows = table(ref)
    out = {}
    for it in items.values():
        k = key(it['english'])
        if not k or it['itemId'] not in rows:
            continue
        out.setdefault(k, (it['itemId'],) + rows[it['itemId']])
    return out


def run(assets, ref=REF, items=None):
    items = items or json.loads((ROOT / 'data/core.json').read_text(encoding='utf-8'))['items']
    folder = Path(assets) / 'items' / 'icons'
    folder.mkdir(parents=True, exist_ok=True)
    chosen = plan(items, ref)
    for k, (const, pic, pal) in sorted(chosen.items()):
        picture(ref, pic, pal).save(folder / (k + '.png'))
    (folder / 'icons.json').write_text(json.dumps({'items': {k: v[0] for k, v in sorted(chosen.items())}, 'size': 24 * SCALE}, indent=1, sort_keys=True), encoding='utf-8')
    print('item icons: %d pictures written to %s' % (len(chosen), folder))
    return chosen


if __name__ == '__main__':
    run(sys.argv[1] if len(sys.argv) > 1 else ROOT / 'assets')
