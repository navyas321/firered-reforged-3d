"""Makes data/teachy_tv.json: the TEACHY TV's own screen as FireRed draws it, read from the pinned decompilation's pictures.

source: `graphics/teachy_tv/tiles.png` (gTeachyTv_Gfx, 16 x 15 tiles of 8 x 8, 4 bits a pixel), `palettes.pal` (gTeachyTv_Pal, 4 palettes of 16),
`screen.bin` (gTeachyTvScreen_Tilemap, BG1: the TV's frame) and `title.bin` (gTeachyTvTitle_Tilemap), both 32 x 32 entries of 16 bits: bits 0-9 the tile,
bit 10 flipped across, bit 11 flipped down, bits 12-15 the palette (teachy_tv.c TeachyTvLoadGraphic). The screen shows 30 x 20 of them (240 x 160 pixels).

Output: `colors` the 64 colours (palette * 16 + index); `screen` and `title` each 160 strings of 240 characters, a pixel being one character of
`ALPHABET` (the colour's number in `colors`) or '.' where the tile's pixel is index 0 (clear: what lies behind shows). Nothing is typed in; the BG3 picture
behind the frame (a piece of Route 1, TeachyTvLoadBg3Map) and the sprites (the POKe DUDE host, the tall grass) are not in this file."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'
ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
WIDTH, HEIGHT = 240, 160


def read_palettes(text):
    """A JASC palette file's colours, in order."""
    lines = text.split()
    assert lines[0] == 'JASC-PAL' and lines[1] == '0100', lines[:2]
    n = int(lines[2])
    return [[int(v) for v in lines[3 + 3 * i:6 + 3 * i]] for i in range(n)]


def compose(tilemap, tile_pixels, columns=16):
    """The picture a 32 x 32 tilemap (little-endian 16-bit entries) makes of the tiles `tile_pixels(tile, x, y)` gives (a palette index 0-15 at x, y of the tile
    0-7): 160 strings of 240 characters, ALPHABET[palette * 16 + index] or '.' for index 0."""
    assert len(tilemap) == 2048, len(tilemap)
    rows = []
    for py in range(HEIGHT):
        row = []
        for px in range(WIDTH):
            entry = tilemap[2 * ((py // 8) * 32 + px // 8)] | (tilemap[2 * ((py // 8) * 32 + px // 8) + 1] << 8)
            tile, hflip, vflip, pal = entry & 0x3FF, entry >> 10 & 1, entry >> 11 & 1, entry >> 12
            x, y = px % 8, py % 8
            idx = tile_pixels(tile, 7 - x if hflip else x, 7 - y if vflip else y)
            row.append('.' if idx == 0 else ALPHABET[pal * 16 + idx])
        rows.append(''.join(row))
    return rows


def main():
    from PIL import Image
    sources = {}

    def raw(path):
        b = (REF / path).read_bytes()
        sources[path] = hashlib.sha256(b).hexdigest()
        return b
    colors = read_palettes(raw('graphics/teachy_tv/palettes.pal').decode('ascii'))
    assert len(colors) == 64, len(colors)
    tiles = Image.open(REF / 'graphics/teachy_tv/tiles.png')
    sources['graphics/teachy_tv/tiles.png'] = hashlib.sha256((REF / 'graphics/teachy_tv/tiles.png').read_bytes()).hexdigest()
    assert tiles.mode == 'P' and tiles.size == (128, 120), (tiles.mode, tiles.size)
    pixel = lambda tile, x, y: tiles.getpixel(((tile % 16) * 8 + x, (tile // 16) * 8 + y))
    out = dict(revision=REV, alphabet=ALPHABET, colors=colors, screen=compose(raw('graphics/teachy_tv/screen.bin'), pixel),
               title=compose(raw('graphics/teachy_tv/title.bin'), pixel))
    (ROOT / 'data/teachy_tv.json').write_text(json.dumps(out, indent=1) + '\n', encoding='utf-8')
    (ROOT / 'data/teachy_tv-provenance.json').write_text(json.dumps(dict(revision=REV, sources=sources), indent=2) + '\n', encoding='utf-8')
    print('Teachy TV: frame and title composed,', sum(c != '.' for r in out['screen'] for c in r), 'frame pixels')


if __name__ == '__main__':
    main()
