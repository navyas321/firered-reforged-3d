"""Makes data/teachy_tv.json: the TEACHY TV's own screen as FireRed draws it, read from the pinned decompilation's pictures.

source: `graphics/teachy_tv/tiles.png` (gTeachyTv_Gfx, 16 x 15 tiles of 8 x 8, 4 bits a pixel), `palettes.pal` (gTeachyTv_Pal, 4 palettes of 16),
`screen.bin` (gTeachyTvScreen_Tilemap, BG1: the TV's frame) and `title.bin` (gTeachyTvTitle_Tilemap), both 32 x 32 entries of 16 bits: bits 0-9 the tile,
bit 10 flipped across, bit 11 flipped down, bits 12-15 the palette (teachy_tv.c TeachyTvLoadGraphic). The screen shows 30 x 20 of them (240 x 160 pixels).

Output: `colors` the 64 colours (palette * 16 + index); `screen` and `title` each 160 strings of 240 characters, a pixel being one character of
`ALPHABET` (the colour's number in `colors`) or '.' where the tile's pixel is index 0 (clear: what lies behind shows). `route1` is the picture BG3 holds
behind the frame (teachy_tv.c TeachyTvLoadBg3Map: Route1_Layout's blocks, columns 8 to 23 of rows 6 to 14, each block drawn from its metatile of the General
and Pallet Town tilesets, bottom layer then top layer): `width` x `height` pixels (256 x 144), `colors` its colours and `rows` one string a row of two hex
digits a pixel (the colour's number; clear pixels are the backdrop's black, colour 0), `scroll` the BG's offset as the C sets it (ChangeBgX(3, 0x1000, 2) and
ChangeBgY(3, 0x2800, 1): x taken away, y added, in pixels). `noise` is the static's tile (8 strings of 8 characters, as `screen`); `sprites` holds the POKe DUDE host's sheet (teachy_tv_host.png, 9 frames of 16 x 32, the npc_white palette), the tall grass's (tall_grass.png, 5 frames of
16 x 16, general_1.pal): `colors` the 16 colours, `rows` a hex digit a pixel ('.' clear), and `grass_pattern` sGrassAnimArray's 144 cells."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'
ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
WIDTH, HEIGHT = 240, 160
NOISE_TILE, NOISE_PALETTE = 0x1F, 3
# sBg1EndGraphic (teachy_tv.c): 8 x 2 tiles of BG1 at (20, 10), palette 0 (CopyToBgTilemapBufferRect_ChangePalette(.., 0x11) keeps the entries' own)
END_CARD_TILES = [[0xD1 + i for i in range(8)], [0xE1 + i for i in range(8)]]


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
            # (tiles.png keeps palette * 16 + index in each pixel, its own 64-colour palette: the console's 4 bits are the low ones; the map's entry picks the palette)
            idx = tile_pixels(tile, 7 - x if hflip else x, 7 - y if vflip else y) & 15
            row.append('.' if idx == 0 else ALPHABET[pal * 16 + idx])
        rows.append(''.join(row))
    return rows


BLOCKS_WIDE, BLOCKS_HIGH = 16, 9      # the blocks TeachyTvLoadBg3Map reads: layout->map[8 + (i + 6) * width + j], i < 9, j < 16
FIRST_COLUMN, FIRST_ROW = 8, 6
NUM_TILES_IN_PRIMARY, NUM_PALS_IN_PRIMARY, NUM_METATILES_IN_PRIMARY = 640, 7, 640


class Tileset:
    """One tileset: `tile(tile_id, x, y)` its 4-bit pixel, `palette(n)` its palette n (16 RGB triples), `metatile(n)` its 8 tile words."""
    def __init__(self, tile, palette, metatile):
        self.tile, self.palette, self.metatile = tile, palette, metatile


def metatile_picture(primary, secondary, mid):
    """The 16 x 16 pixels of block `mid` (TeachyTvComputeMapTilesFromTilesetAndMetaTiles): the four tiles of the bottom layer (words 0-3), then those of the top
    layer (words 4-7) over them where their pixel is not index 0; a tile word is tile (bits 0-9), flipped across (10), flipped down (11), palette (12-15), a tile
    from 640 on being the secondary tileset's and a palette from 7 on. -> 16 rows of 16 (r, g, b) or None where both layers are clear."""
    words = primary.metatile(mid) if mid < NUM_METATILES_IN_PRIMARY else secondary.metatile(mid - NUM_METATILES_IN_PRIMARY)
    out = [[None] * 16 for _ in range(16)]
    for layer in range(2):
        for quad in range(4):
            w = words[layer * 4 + quad]
            tid, hflip, vflip, pal = w & 0x3FF, w >> 10 & 1, w >> 11 & 1, w >> 12
            ts, local = (primary, tid) if tid < NUM_TILES_IN_PRIMARY else (secondary, tid - NUM_TILES_IN_PRIMARY)
            colors = (primary if pal < NUM_PALS_IN_PRIMARY else secondary).palette(pal)
            ox, oy = (quad & 1) * 8, (quad >> 1) * 8
            for y in range(8):
                for x in range(8):
                    idx = ts.tile(local, 7 - x if hflip else x, 7 - y if vflip else y) & 15      # (the PNG may keep a palette number in the high bits)
                    if idx:
                        out[oy + y][ox + x] = tuple(colors[idx])
    return out


def route1_piece(blocks, width, primary, secondary):
    """The picture of the blocks the TV shows: `blocks` the layout's 16-bit block words, `width` its width in blocks. -> (colors, rows): rows are
    16 * BLOCKS_HIGH strings of two hex digits a pixel; colour 0 is black (the backdrop where both layers are clear)."""
    colors, number = [(0, 0, 0)], {(0, 0, 0): 0}
    rows = [[] for _ in range(16 * BLOCKS_HIGH)]
    for i in range(BLOCKS_HIGH):
        for j in range(BLOCKS_WIDE):
            mid = blocks[FIRST_COLUMN + (i + FIRST_ROW) * width + j] & 0x3FF
            pic = metatile_picture(primary, secondary, mid)
            for y in range(16):
                for x in range(16):
                    c = pic[y][x] or (0, 0, 0)
                    if c not in number:
                        number[c] = len(colors)
                        colors.append(c)
                    rows[i * 16 + y].append('%02x' % number[c])
    assert len(colors) <= 256, len(colors)
    return [list(c) for c in colors], [''.join(r) for r in rows]


HEX = '0123456789abcdef'


def sprite_sheet(pixel, width, height, palette):
    """A sprite sheet as the game's `sprites` hold it: `pixel(x, y)` the PNG's value (its low 4 bits are the palette index), `palette` the 16 colours the sprite's
    palette file gives. -> dict(colors, rows): `rows` are `height` strings of `width` characters, one hex digit of the palette index each, '.' where it is 0 (clear)."""
    assert len(palette) == 16, len(palette)
    rows = []
    for y in range(height):
        rows.append(''.join('.' if pixel(x, y) & 15 == 0 else HEX[pixel(x, y) & 15] for x in range(width)))
    return dict(colors=[list(c) for c in palette], rows=rows)


def noise_tile(pixel):
    """The static's tile (tile 0x1F of palette 3): 8 strings of 8 characters of `ALPHABET`, '.' where the tile's pixel is index 0. `pixel(tile, x, y)` as in `compose`."""
    return [''.join('.' if pixel(NOISE_TILE, x, y) & 15 == 0 else ALPHABET[NOISE_PALETTE * 16 + (pixel(NOISE_TILE, x, y) & 15)] for x in range(8)) for y in range(8)]


def end_card(pixel):
    """The picture BG1 shows for 127 frames after the POKe DUDE has walked home (sBg1EndGraphic): 16 strings of 64 characters, ALPHABET[index] of palette 0 or '.' for index 0."""
    rows = []
    for tile_row in END_CARD_TILES:
        for y in range(8):
            rows.append(''.join('.' if pixel(t, x, y) & 15 == 0 else ALPHABET[pixel(t, x, y) & 15] for t in tile_row for x in range(8)))
    return rows


def grass_pattern(c_source):
    """sGrassAnimArray of teachy_tv.c: the 0 / 1 of each of its cells in order (8 to a line)."""
    import re
    body = re.search(r'sGrassAnimArray\[\]\s*=\s*\{(.*?)\};', c_source, re.S)
    assert body, 'sGrassAnimArray not found'
    return [int(v) for v in re.findall(r'\b[01]\b', body.group(1))]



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
    import re
    import struct

    def tileset(path):
        png = Image.open(REF / path / 'tiles.png')
        sources[f'{path}/tiles.png'] = hashlib.sha256((REF / path / 'tiles.png').read_bytes()).hexdigest()
        assert png.mode == 'P', path
        pals = [read_palettes(raw(f'{path}/palettes/{i:02}.pal').decode('ascii')) for i in range(16)]
        mt = list(struct.iter_unpack('<8H', raw(f'{path}/metatiles.bin')))
        cols = png.width // 8
        return Tileset(lambda t, x, y: png.getpixel(((t % cols) * 8 + x, (t // cols) * 8 + y)) if (t // cols) * 8 + y < png.height else 0, lambda n: pals[n], lambda n: mt[n])

    layouts = json.loads(raw('data/layouts/layouts.json').decode('utf-8'))['layouts']
    layout = next(l for l in layouts if l.get('id') == 'LAYOUT_ROUTE1')
    assert layout['primary_tileset'] == 'gTileset_General' and layout['secondary_tileset'] == 'gTileset_PalletTown', layout
    map_bin = raw(layout['blockdata_filepath'])
    blocks = [v for (v,) in struct.iter_unpack('<H', map_bin)]
    assert len(blocks) == layout['width'] * layout['height'], len(blocks)
    r_colors, r_rows = route1_piece(blocks, layout['width'], tileset('data/tilesets/primary/general'), tileset('data/tilesets/secondary/pallet_town'))
    c_src = raw('src/teachy_tv.c').decode('utf-8')
    bx = re.search(r'ChangeBgX\(3, (0x[0-9A-Fa-f]+), (\d)\)', c_src)
    by = re.search(r'ChangeBgY\(3, (0x[0-9A-Fa-f]+), (\d)\)', c_src)
    assert bx and by and bx.group(2) == '2' and by.group(2) == '1', (bx, by)      # op 2 takes away, op 1 adds (bg.c ChangeBgX / ChangeBgY)
    scroll = [-(int(bx.group(1), 16) >> 8), int(by.group(1), 16) >> 8]
    def sheet(path, pal_path, w, h):
        png = Image.open(REF / path)
        sources[path] = hashlib.sha256((REF / path).read_bytes()).hexdigest()
        assert png.mode == 'P' and png.size == (w, h), (path, png.mode, png.size)
        pal = read_palettes(raw(pal_path).decode('ascii'))
        return sprite_sheet(lambda x, y: png.getpixel((x, y)), w, h, pal)
    host = sheet('graphics/object_events/pics/people/teachy_tv_host.png', 'graphics/object_events/palettes/npc_white.pal', 144, 32)
    grass = sheet('graphics/field_effects/pics/tall_grass.png', 'graphics/field_effects/palettes/general_1.pal', 16, 80)
    pattern = grass_pattern(c_src)
    assert len(pattern) == 144, len(pattern)
    sprites = dict(host=dict(frame_width=16, frame_height=32, **host), grass=dict(frame_width=16, frame_height=16, **grass), grass_pattern=pattern)
    # TeachyTvBg2AnimController: BG2's cells in rows 1-12, columns 2-27 are tile 0x1F of palette 3, flipped by Random() & 3 (bit 10 across, bit 11 down), every frame
    noise = noise_tile(pixel)
    out = dict(revision=REV, alphabet=ALPHABET, noise=noise, end_card=end_card(pixel), colors=colors, screen=compose(raw('graphics/teachy_tv/screen.bin'), pixel),
               title=compose(raw('graphics/teachy_tv/title.bin'), pixel),
               route1=dict(width=16 * BLOCKS_WIDE, height=16 * BLOCKS_HIGH, scroll=scroll, colors=r_colors, rows=r_rows), sprites=sprites)
    (ROOT / 'data/teachy_tv.json').write_text(json.dumps(out, indent=1) + '\n', encoding='utf-8')
    (ROOT / 'data/teachy_tv-provenance.json').write_text(json.dumps(dict(revision=REV, sources=sources), indent=2) + '\n', encoding='utf-8')
    print('Teachy TV: frame and title composed,', sum(c != '.' for r in out['screen'] for c in r), 'frame pixels')


if __name__ == '__main__':
    main()
