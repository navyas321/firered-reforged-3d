"""FireRed's own item pictures from the player's own FireRed file (0.19.0, D-592 step 3: Let's Go art first, FireRed's icon as the backup).

usage: python tools/import_item_icons.py          (Setup runs it with the file it copied to rom/firered_usa.gba)

FireRed draws an item with a 24 x 24 picture of 16 colours and a palette of its own: sItemIconTable[item] = {picture, palette} (item_icon_table.h),
the picture an LZ77 block of nine 4-bit tiles in a 3 x 3 row (item_icon.c CopyItemIconPicTo4x4Buffer), the palette an LZ77 block of 16 colours (a TM's
disc takes its move type's). The table, the symbol map Setup ships (data/symbols) and the file are all that is read. Each item's picture is written,
colour 0 clear, made four times larger without smoothing (a pixel picture stays crisp), to assets/items/icons/<key>.png, <key> the item's constant
lowercase without ITEM_ (ITEM_PARALYZE_HEAL -> paralyze_heal: the game's src/item_picture.rs key, and the `file` of tools/letsgo/item_twins.json), and
listed in assets/items/icons/icons.json. The Trainer Card's eight badges go to assets/items/badges (BUG-640ee246). The table's unused rows (ITEM_NONE, named "????????") have no picture here.
"""
import hashlib
import json
import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__import__('os').environ.get('FR3D_ROOT', Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parent / 'letsgo'))
import game_data  # noqa: E402
SCALE = 4
SIDE = 24
REVISIONS = {'41cb23d8dccc8ebd7c649cd8fbb58eeace6e2fdc': 'firered.tsv', 'dd5945db9b930750cb39d00c84da8571feebf417': 'firered_rev1.tsv'}


def key(constant):
    """The file an item's picture is written to and looked up by: its constant lowercase without ITEM_ (src/item_picture.rs key)."""
    assert constant.startswith('ITEM_') and constant != 'ITEM_NONE', constant
    return constant[len('ITEM_'):].lower()


def lz(rom, offset):
    """One LZ77 block (type 0x10) of the file at `offset`."""
    assert rom[offset] == 0x10, hex(offset)
    size = int.from_bytes(rom[offset + 1:offset + 4], 'little')
    offset += 4
    data = bytearray()
    while len(data) < size:
        flags = rom[offset]
        offset += 1
        for bit in range(7, -1, -1):
            if len(data) >= size:
                break
            if flags & (1 << bit):
                a, b = rom[offset:offset + 2]
                offset += 2
                length, back = (a >> 4) + 3, ((a & 15) << 8) + b + 1
                for _ in range(length):
                    data.append(data[-back])
            else:
                data.append(rom[offset])
                offset += 1
    return bytes(data[:size])


def decode(tiles, colours):
    """The 24 x 24 picture of nine 4-bit tiles (a 3 x 3 row of 8 x 8, the left pixel in the low nibble) in `colours` (16 RGB triples) as RGBA rows."""
    rows = []
    for y in range(SIDE):
        row = []
        for x in range(SIDE):
            tile = (y // 8) * 3 + x // 8
            byte = tiles[tile * 32 + (y % 8) * 4 + (x % 8) // 2]
            i = byte >> 4 if x % 2 else byte & 15
            row.append((0, 0, 0, 0) if i == 0 else colours[i] + (255,))
        rows.append(row)
    return rows


def colours_of(raw):
    """16 GBA colours (15-bit BGR, two bytes each) as RGB triples."""
    out = []
    for c in struct.unpack('<16H', raw[:32]):
        out.append(tuple(((c >> s) & 31) * 255 // 31 for s in (0, 5, 10)))
    return out


def png(rows):
    """RGBA rows as a PNG, every pixel made SCALE times larger."""
    big = []
    for row in rows:
        line = b''.join(bytes(p) * SCALE for p in row)
        big += [b'\0' + line] * SCALE
    w = len(rows[0]) * SCALE

    def chunk(kind, data):
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, len(big), 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(b''.join(big), 9)) + chunk(b'IEND', b'')


def plan(items):
    """{key: item number} for every item of the table but its unused rows (ITEM_NONE)."""
    out = {}
    for n, it in sorted(items.items(), key=lambda kv: int(kv[0])):
        if it['itemId'] != 'ITEM_NONE':
            assert key(it['itemId']) not in out, it['itemId']
            out[key(it['itemId'])] = int(n)
    return out


def run(rom, symbols, items, out):
    """The pictures of every named item written to `out`; {key: dict(item, picture, palette)}."""
    table = symbols['sItemIconTable']
    out.mkdir(parents=True, exist_ok=True)
    made = {}
    for k, n in sorted(plan(items).items()):
        pic, pal = struct.unpack_from('<II', rom, table + 8 * n)
        pic, pal = pic - 0x08000000, pal - 0x08000000
        tiles, colours = lz(rom, pic), colours_of(lz(rom, pal))
        assert len(tiles) == 9 * 32, (k, len(tiles))
        data = png(decode(tiles, colours))
        (out / (k + '.png')).write_bytes(data)
        made[k] = dict(item=items[str(n)]['itemId'], picture=hex(pic + 0x08000000), palette=hex(pal + 0x08000000), output_sha256=hashlib.sha256(data).hexdigest())
    (out / 'icons.json').write_text(json.dumps(dict(items=made, size=SIDE * SCALE), indent=1, sort_keys=True), encoding='utf-8')
    print('item icons: %d pictures written to %s' % (len(made), out))
    return made


# FireRed's card draws all eight in greys, in empty frames (badges.gbapal). The owner wants them in colour: each takes the main colour of its
# gym's crest (import_letsgo_rooms.GYM_BADGES) over FireRed's own shading; the Boulder badge is a grey stone and stays; the Rainbow badge has a
# colour to each side of its flower, as its crest does.
BADGE_COLOURS = (None, (56, 115, 217), (250, 204, 51), None, (237, 92, 158), (230, 173, 41), (230, 71, 31), (26, 133, 117))
PETALS = ((230, 77, 82), (89, 184, 97), (77, 140, 230), (242, 168, 56))      # top, right, bottom, left
HEART = (250, 235, 115)


def paint(badge, x, y, tone):
    """The colour of the pixel (x, y) of badge 0 to 7, whose own colour is `tone`: the greys darken or lighten the badge's colour."""
    colour = BADGE_COLOURS[badge]
    if badge == 3:
        dx, dy = x - 7.5, y - 7.5
        colour = HEART if dx * dx + dy * dy < 9 else PETALS[(2 if dy > 0 else 0) if abs(dy) >= abs(dx) else (1 if dx > 0 else 3)]
    light = sum(tone) / 3
    if colour is None or light < 40 or light > 245:      # the grey badge, the outline and the shine stay
        return tone
    if light <= 180:
        return tuple(int(c * light / 180) for c in colour)
    return tuple(int(c + (255 - c) * (light - 180) / 90) for c in colour)


def badges(rom, symbols, out):
    """The Trainer Card's eight badges (BUG-640ee246), <out>/1.png to 8.png, in the order they are won. FireRed keeps them in one sheet of 16 tiles a
    row, two rows (trainer_card.c DrawStarsAndBadgesOnCard): badge i is the tiles 2i, 2i + 1, 2i + 16 and 2i + 17, all in one palette."""
    tiles = lz(rom, symbols['sKantoTrainerCardBadges_Gfx'])
    assert len(tiles) == 32 * 32, len(tiles)
    colours = colours_of(rom[symbols['sKantoTrainerCardBadges_Pal']:])
    out.mkdir(parents=True, exist_ok=True)
    for i in range(8):
        rows = []
        for y in range(16):
            row = []
            for x in range(16):
                tile = 2 * i + x // 8 + (y // 8) * 16
                byte = tiles[tile * 32 + (y % 8) * 4 + (x % 8) // 2]
                n = byte >> 4 if x % 2 else byte & 15
                row.append((0, 0, 0, 0) if n == 0 else paint(i, x, y, colours[n]) + (255,))
            rows.append(row)
        (out / ('%d.png' % (i + 1))).write_bytes(png(rows))


def main():
    rom = (ROOT / 'rom/firered_usa.gba').read_bytes()  # the player's own file, copied here by Setup
    sha = hashlib.sha1(rom).hexdigest()
    assert sha in REVISIONS, sha
    symbols = {}
    for line in (ROOT / 'data/symbols' / REVISIONS[sha]).read_text().splitlines():
        f = line.split('\t')
        if len(f) >= 3 and not line.startswith('#'):
            symbols.setdefault(f[-1], int(f[0], 16) - 0x08000000)
    items = json.loads(Path(game_data.data_file('core.json', ROOT)).read_text(encoding='utf-8'))['items']
    run(rom, symbols, items, ROOT / 'assets/items/icons')
    badges(rom, symbols, ROOT / 'assets/items/badges')


if __name__ == '__main__':
    main()
