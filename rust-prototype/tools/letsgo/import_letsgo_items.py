"""Import Let's Go's own item pictures, from the player's local Let's Go RomFS (0.19.0, D-578: "Use Let's Go 3D models and FireRed images only as backup").

usage: python import_letsgo_items.py <Let's Go RomFS root> <assets dir>

What Let's Go has: its bag, shop and summary draw each item as a picture of its own: bin/app/icon_item/itemdummy.arc is a SARC of a
layout and ONE combined BNTX holding 180 textures `item_NNNN^j` (32 x 32), NNNN the item's number, whose name is line NNNN of
bin/message/English/common/itemname.dat. Let's Go has no 3D model of an item as such: the models under bin/archive/chara/data/ob are
the balls (ob02xx, made into glb files by import_letsgo_balls.py), the berries and a few things; so an item is shown by its Let's Go
picture, and a ball by its model, which the game draws itself (src/item_picture.rs).

Which FireRed item each picture is: item_twins.json beside this file (tools/make_item_twins.py; the game's item constant, Let's Go's number
and name), never the English name at run time: Let's Go renamed some items (X SPECIAL is its X Sp. Atk). Each line of the table is checked
against the file read here (its number names the same item, or the run stops). Each twin's picture is written, made larger with a smooth
filter so the disc does not show its 32 pixels, to <assets>/letsgo_items/<file>.png, <file> the constant's lowercase without ITEM_
(ITEM_PARALYZE_HEAL -> paralyze_heal: the game's src/item_picture.rs key), and listed in <assets>/letsgo_items/items.json:
{"items": {file: {"file", "item", "lg_id", "lg_name"}}, "size": N, "ball_view": ...}. A twin Let's Go draws no picture of is left to
FireRed's own icon (import_item_icons.py), and only with neither to the drawn family picture (bag_draw::icon_for).

The five balls with a model are drawn by the game from that model (src/item_balls.rs), in the view `ball_view` reads off Let's Go:
the camera of its catch's first shake (a ball at rest on the ground), filling the share of the picture Let's Go's own icons fill.

Let's Go's files are read in place and only the pictures made here are written; nothing of the game is copied or printed.
"""
import json
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import stopped
import model_records  # noqa: E402

SIZE = 128   # the picture's side, in pixels: four times Let's Go's 32
# Let's Go's camera on a ball lying on the ground: the catch's first shake (bin/archive/capture/capture_game.gfpak).
SHAKE_CAMERA = 'cap_cam_02_yure01'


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


def twins():
    """The table of FireRed items that are Let's Go items (item_twins.json)."""
    with open(os.path.join(HERE, 'item_twins.json'), encoding='utf-8') as f:
        return json.load(f)['items']


def plan(item_names, texture_names, rows):
    """{file: (row, texture)} for every twin Let's Go draws a picture of; stops when a twin's number names another item in this file."""
    by_number = {item_number(t): t for t in texture_names if item_number(t) is not None}
    out = {}
    for r in rows:
        n = r['letsgo']
        if n >= len(item_names) or item_names[n] != r['letsgo_name']:
            raise SystemExit("letsgo items: Let's Go item %d is %r here, not %r (item_twins.json)"
                             % (n, item_names[n] if n < len(item_names) else None, r['letsgo_name']))
        if n in by_number:
            out[r['file']] = (r, by_number[n])
    stopped.left_out('items', [r['file'] for r in rows], out)
    return out


def ball_view(romfs, textures):
    """How the game draws the five balls' models as their pictures (D-592: the model first; reviewer on #705: Let's Go's own view):
    {rotation, fov, fill, source}. The camera is Let's Go's own on a ball at rest, the catch's first shake (SHAKE_CAMERA's animation
    file): its turn (x, y, z, w; the same on every frame, the shake's camera only coming closer along its line, or the run stops) and its
    field of view in radians. `fill` is the share of the picture Let's Go's own icons of the five balls span: their opaque pixels, the
    same square in the middle of all five (or the run stops), over the icon's side. `balls`: {the picture's file: the model's key} of
    the five balls import_letsgo_balls.py makes a model of (BALLS: kind `poke` is ITEM_POKE_BALL's `poke_ball`, model `ball_poke`),
    each one's icon found by item_twins.json."""
    import bntx
    import gfpak
    from import_letsgo_balls import BALLS
    from import_letsgo_trade import camera_of
    balls = {kind + '_ball': 'ball_' + kind for kind, _pack in BALLS}
    numbers = {r['file']: r['letsgo'] for r in twins() if r['file'] in balls}
    if sorted(numbers) != sorted(balls):
        raise SystemExit("letsgo items: item_twins.json has no Let's Go item for %s" % sorted(set(balls) - set(numbers)))
    pack = os.path.join(romfs, 'bin', 'archive', 'capture', 'capture_game.gfpak')
    index = gfpak.name_hashes(pack)[gfpak.fnv1a64(SHAKE_CAMERA + '.gfbcama')]
    cam = camera_of(gfpak.read(pack)[index][1], SHAKE_CAMERA)
    turns = {tuple(q) for q in cam['rotation']}
    if len(turns) != 1 or isinstance(cam['fov'], list):
        raise SystemExit("letsgo items: %s turns or zooms (%d turns): no one view of the ball" % (SHAKE_CAMERA, len(turns)))
    boxes = set()
    for item, n in sorted(numbers.items()):
        im = bntx.to_image(textures['item_%04d^j' % n]).convert('RGBA')
        boxes.add((im.getchannel('A').getbbox(), im.size))
    if len(boxes) != 1:
        raise SystemExit("letsgo items: the five balls' icons do not span one square: %r" % sorted(boxes))
    (x0, y0, x1, y1), (w, h) = boxes.pop()
    if x1 - x0 != y1 - y0 or w != h or x0 + x1 != w or y0 + y1 != h:
        raise SystemExit("letsgo items: the balls' icons do not span a square in their middle: %r of %r" % ((x0, y0, x1, y1), (w, h)))
    return dict(rotation=list(turns.pop()), fov=cam['fov'], fill=(x1 - x0) / w, balls=balls,
                source="Let's Go bin/archive/capture/capture_game.gfpak %s.gfbcama; bin/app/icon_item/itemdummy.arc items %s"
                % (SHAKE_CAMERA, ', '.join(str(numbers[k]) for k in sorted(numbers))))


def _icon(texture, path):
    from PIL import Image
    import bntx
    bntx.to_image(texture).convert('RGBA').resize((SIZE, SIZE), Image.LANCZOS).save(path)


def run(romfs, assets):
    from PIL import Image
    import bntx
    from import_letsgo_masters import messages
    names = messages(os.path.join(romfs, 'bin', 'message', 'English', 'common', 'itemname.dat'))
    files = sarc_files(open(os.path.join(romfs, 'bin', 'app', 'icon_item', 'itemdummy.arc'), 'rb').read())
    blob = next(v for k, v in files.items() if k.endswith('.bntx'))
    textures = {t['name']: t for t in bntx.textures(blob)}
    chosen = plan(names, list(textures), twins())
    out = os.path.join(assets, 'letsgo_items')
    os.makedirs(out, exist_ok=True)
    listing = {}
    for key, (row, tex) in sorted(chosen.items()):
        if not model_records.kept(out, 'lg-' + key):
            model_records.alone('item ' + key, _icon, textures[tex], os.path.join(out, key + '.png'))
            model_records.keep(out, 'lg-' + key, True, [key + '.png'])
        listing[key] = dict(file='letsgo_items/%s.png' % key, item=row['firered'], lg_id=row['letsgo'], lg_name=row['letsgo_name'])
    with open(os.path.join(out, 'items.json'), 'w', encoding='utf-8') as f:
        json.dump(dict(items=listing, size=SIZE, ball_view=ball_view(romfs, textures)), f, indent=1, sort_keys=True)
    print('items: %d pictures of %d textures written to %s' % (len(listing), len(textures), out))
    return listing


if __name__ == '__main__':
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    run(sys.argv[1], sys.argv[2])
