"""Import Let's Go's own item pictures, from the player's local Let's Go RomFS (0.19.0, D-578: "Use Let's Go 3D models and FireRed images only as backup").

usage: python import_letsgo_items.py <Let's Go RomFS root> <assets dir>

What Let's Go has: its bag, shop and summary draw each item as a picture of its own: bin/app/icon_item/itemdummy.arc is a SARC of a
layout and ONE combined BNTX holding 180 textures `item_NNNN^j` (32 x 32), NNNN the item's number, whose name is line NNNN of
bin/message/English/common/itemname.dat. Let's Go has no 3D model of an item as such: the models under bin/archive/chara/data/ob are
the balls (ob02xx, drawn by import_letsgo_balls.py), the berries and a few things; so an item is shown by its Let's Go picture, and the
balls and berries by their models where the game has them.

Each picture is written, made larger with a smooth filter so the disc does not show its 32 pixels, to <assets>/letsgo_items/<name>.png,
<name> the item's English name with every letter and digit lowercased and the rest left out ("Pok\u00e9 Ball" -> "pokeball", "X Sp. Atk" ->
"xspatk"), and listed in <assets>/letsgo_items/items.json: {"items": {name: {"file", "lg_id", "lg_name"}}, "size": N}. The game looks an
item up by the same name of FireRed's English item name, and falls back, item by item, to FireRed's own icon from the ROM, and only with
neither to the drawn family picture (bag_draw::icon_for). A Let's Go item with no FireRed twin is written too (nothing looks it up).

Let's Go's files are read in place and only the pictures made here are written; nothing of the game is copied or printed.
"""
import json
import os
import re
import struct
import sys
import unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

SIZE = 128   # the picture's side, in pixels: four times Let's Go's 32


def norm(name):
    """An item's name as the game keys it: letters and digits, lowercase, a letter with an accent being its plain letter (Unicode decomposition: the
    e of "Poké Ball" is U+00E9, the message file's own code for it, which decomposes to e and an accent mark that is dropped)."""
    plain = ''.join(c for c in unicodedata.normalize('NFKD', name) if not unicodedata.combining(c))
    return re.sub(r'[^a-z0-9]+', '', plain.lower())


def sarc_files(d):
    """{name: bytes} of a SARC archive (the names are paths)."""
    end = '<' if d[6:8] == b'\xff\xfe' else '>'
    hdr, = struct.unpack(end + 'H', d[4:6])
    data_off, = struct.unpack(end + 'I', d[0x0c:0x10])
    assert d[hdr:hdr + 4] == b'SFAT'
    count, = struct.unpack(end + 'H', d[hdr + 6:hdr + 8])
    sfnt = hdr + 12 + count * 16
    names = d[sfnt + 8:data_off]
    out = {}
    for i in range(count):
        _, attr, s, e = struct.unpack(end + 'IIII', d[hdr + 12 + i * 16:hdr + 28 + i * 16])
        at = (attr & 0xffffff) * 4
        out[names[at:names.index(b'\0', at)].decode()] = d[data_off + s:data_off + e]
    return out


def item_number(texture):
    """The item number of a texture named item_NNNN^j (None for item_dummy and anything else)."""
    m = re.fullmatch(r'item_(\d+)(\^.)?', texture)
    return int(m.group(1)) if m else None


def plan(item_names, texture_names):
    """{norm(name): (lg_id, lg_name, texture)} for every texture that is an item whose number is a line of the names; a name two
    items share (a blank, a repeat) goes to the first number."""
    out = {}
    for t in texture_names:
        n = item_number(t)
        if n is None or n >= len(item_names) or not norm(item_names[n]):
            continue
        out.setdefault(norm(item_names[n]), (n, item_names[n], t))
    return out


def run(romfs, assets):
    from PIL import Image
    import bntx
    from import_letsgo_masters import messages
    names = messages(os.path.join(romfs, 'bin', 'message', 'English', 'common', 'itemname.dat'))
    files = sarc_files(open(os.path.join(romfs, 'bin', 'app', 'icon_item', 'itemdummy.arc'), 'rb').read())
    blob = next(v for k, v in files.items() if k.endswith('.bntx'))
    textures = {t['name']: t for t in bntx.textures(blob)}
    chosen = plan(names, list(textures))
    out = os.path.join(assets, 'letsgo_items')
    os.makedirs(out, exist_ok=True)
    listing = {}
    for key, (n, lg_name, tex) in sorted(chosen.items()):
        im = bntx.to_image(textures[tex]).convert('RGBA').resize((SIZE, SIZE), Image.LANCZOS)
        im.save(os.path.join(out, key + '.png'))
        listing[key] = dict(file='letsgo_items/%s.png' % key, lg_id=n, lg_name=lg_name)
    with open(os.path.join(out, 'items.json'), 'w', encoding='utf-8') as f:
        json.dump(dict(items=listing, size=SIZE), f, indent=1, sort_keys=True)
    print('items: %d pictures of %d textures written to %s' % (len(listing), len(textures), out))
    return listing


if __name__ == '__main__':
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    run(sys.argv[1], sys.argv[2])
