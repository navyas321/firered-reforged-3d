"""The POKeDEX area screen's pictures (import_battle_art.pokedex_area_art), from a made-up file (CI has no game file): the eight maps are their tiles in
window order (row by row) under the Pokedex palette; the marker sheet is the 37 tiles of the sMarkerTiles the function CreatePokedexAreaMarkers points to
(not another static of that name), clear where a tile's pixel is 0; the ellipse is 11 by 2 tiles. The importer is a flat script that reads the player's
file when run, so the block between its markers is the unit under test."""
import hashlib, json, struct, sys, zlib
from pathlib import Path
HERE = Path(__file__).resolve().parent
src = (HERE / 'import_battle_art.py').read_text(encoding='utf-8')
head = src[src.index('def lz(rom,offset):'):src.index('def pixel_tables')]
block = src[src.index('# ---- area map begin'):src.index('# ---- area map end')]
ns = {'struct': struct, 'zlib': zlib, 'hashlib': hashlib, 'json': json, 'Path': Path}
exec(compile(head, 'import_battle_art.py:lz', 'exec'), ns)
exec(compile('def chunk(kind,data):return struct.pack(">I",len(data))+kind+data+struct.pack(">I",zlib.crc32(kind+data))', 'chunk', 'exec'), ns)
exec(compile(block, 'import_battle_art.py:area map', 'exec'), ns)
pokedex_area_art = ns['pokedex_area_art']


class Symbols(dict):
    """What import_battle_art.Symbols is to the importer: names to addresses, and the size each (name, address) has in the symbol map."""
    def __init__(self, *a):
        super().__init__(*a)
        self.sizes = {}


def lz_stored(data):
    out = bytearray([0x10]) + len(data).to_bytes(3, 'little')
    for i in range(0, len(data), 8):
        out.append(0)
        out.extend(data[i:i + 8])
    return bytes(out)


def tile(n, clear=None):
    """A tile whose pixel (x, y) is (n + x + y) % 14 + 1, or 0 on its right half (clear='right') or its left half (clear='left')."""
    zero = (lambda x: x >= 4) if clear == 'right' else (lambda x: x < 4) if clear == 'left' else (lambda x: False)
    data = bytearray()
    for y in range(8):
        for x in range(0, 8, 2):
            a, b = (n + x + y) % 14 + 1, (n + x + 1 + y) % 14 + 1
            data.append((0 if zero(x) else a) | ((0 if zero(x + 1) else b) << 4))
    return bytes(data)


def pixels(data):
    assert data[:8] == b'\x89PNG\r\n\x1a\n'
    w, h = struct.unpack('>2I', data[16:24])
    i, idat = 8, b''
    while i < len(data):
        n = struct.unpack('>I', data[i:i + 4])[0]
        if data[i + 4:i + 8] == b'IDAT':
            idat += data[i + 8:i + 8 + n]
        i += 12 + n
    raw = zlib.decompress(idat)
    return w, h, [[tuple(raw[1 + y * (1 + 4 * w) + x * 4:1 + y * (1 + 4 * w) + x * 4 + 4]) for x in range(w)] for y in range(h)]


def test_the_maps_the_markers_and_the_ellipse_are_made_from_the_file_s_own_data(tmp_path=None):
    import tempfile
    out = Path(tmp_path) if tmp_path else Path(tempfile.mkdtemp())
    rom = bytearray(0x20000)
    where = {}

    def put(name, data, at):
        rom[at:at + len(data)] = data
        where.setdefault(name, []).append(at)
    palette = struct.pack('<16H', *[(i * 2 % 32) | ((i * 3 % 32) << 5) | ((i * 5 % 32) << 10) for i in range(16)])
    put('sKantoDexPalette', palette, 0x100)
    at = 0x1000
    for name, symbol, wide, high in ns['AREA_MAPS']:
        put(symbol, lz_stored(b''.join(tile(i + 3) for i in range(wide * high))), at)
        at += 0x1000
    # Two statics of the name: the one the function's literal pool points at is the markers'.
    wrong = lz_stored(b''.join(tile(i, 'left') for i in range(37)))
    right = lz_stored(b''.join(tile(i + 50, 'right') for i in range(37)))
    put('sMarkerTiles', wrong, 0xA000)
    put('sMarkerTiles', right, 0xB000)
    pool = struct.pack('<I', 0x08000000 + 0xB000) + struct.pack('<I', 0x08000000 + 0x100)
    put('CreatePokedexAreaMarkers', b'\x00\x00' * 8 + pool, 0xC000)
    # The function's size is the symbol map's: the scan covers the whole function (a pool word at its very end is found) and no more.
    where = Symbols(where)
    where.sizes[('CreatePokedexAreaMarkers', 0xC000)] = 16 + len(pool)
    # sKantoDexTiles: tile 1 solid colour 5, tile 5 a frame edge whose last two rows are colour 5 too (the bottom edge, flipped, is what a marker meets),
    # tile 15 (BG1's, the one the markers show through) solid colour 12: the red is read from it, not assumed.
    edge = b''.join(bytes([0x33] * 4) if y < 6 else bytes([0x55] * 4) for y in range(8))
    dex_tiles = lambda red_tile: lz_stored(bytes(32) + bytes([0x55] * 32) + bytes(96) + edge + bytes(32 * 9) + red_tile)
    put('sKantoDexTiles', dex_tiles(bytes([0xCC] * 32)), 0xE000)
    put('sBlitTiles_WideEllipse', b''.join(tile(i, 'right') for i in range(22)), 0xD000)
    record = pokedex_area_art(bytes(rom), where, out)
    assert sorted(p.name for p in out.iterdir()) == sorted(ns['AREA_FILES'])
    assert record['red'] == [(12 * 2 % 32) * 255 // 31, (12 * 3 % 32) * 255 // 31, (12 * 5 % 32) * 255 // 31]
    # A map: tile i of the file is the i-th tile of the window, row by row (Kanto's 12 by 9).
    w, h, px = pixels((out / 'pokedex_area_kanto.png').read_bytes())
    assert (w, h) == (96, 72)
    colour = lambda v: tuple(((struct.unpack('<16H', palette)[v] >> sh) & 31) * 255 // 31 for sh in (0, 5, 10)) + (255,)
    assert px[0][0] == colour((3 + 0 + 0) % 14 + 1) and px[0][8] == colour((4 + 0 + 0) % 14 + 1), 'the second tile of the first row is tile 1'
    assert px[8][0] == colour((3 + 12 + 0) % 14 + 1), 'the first tile of the second row is tile 12 (the window is 12 tiles wide)'
    assert pixels((out / 'pokedex_area_island_4.png').read_bytes())[:2] == (32, 32)
    assert pixels((out / 'pokedex_area_island_1.png').read_bytes())[:2] == (32, 24)
    # The markers: the pool's table, and a tile's clear half stays clear.
    w, h, px = pixels((out / 'pokedex_area_markers.png').read_bytes())
    assert (w, h) == (8, 8 * 37)
    assert px[0][0][3] == 255 and px[0][7][3] == 0
    # The wrong static would clear the other half: the literal pool's choice shows in which half is clear, and in the pixels (tile 50 + n).
    assert px[0][3] == (255, 255, 255, 255) and px[0][4][3] == 0, 'the right half of the real tiles is clear, the left half of the other static would be'
    # The ellipse: colour 0 is clear (the blit's colour key 0, window.c 321-334), every other pixel its palette colour.
    w, h, px = pixels((out / 'pokedex_area_unknown.png').read_bytes())
    assert (w, h) == (88, 16)
    assert px[0][0] == colour(0 + 0 + 0 + 1)[:3] + (255,) and px[0][4][3] == 0 and px[0][5][3] == 0, 'the right half of every tile is colour 0: clear'
    # The two colours: the markers' red (tile 15's one colour, 12) and the layer under a marker past a map's edge (colour 5: BG3's tile 1).
    w, h, px = pixels((out / 'pokedex_area_colours.png').read_bytes())
    assert (w, h) == (2, 1) and px[0][0] == colour(12)[:3] + (255,) and px[0][1] == colour(5)[:3] + (255,)
    assert record['backdrop'] == list(colour(5)[:3])
    # A tile 15 of two colours is no one red: the import stops with that named.
    rom[0xE000:0xE000 + len(dex_tiles(bytes(32)))] = dex_tiles(bytes([0xCC] * 16 + [0xDD] * 16))
    try:
        pokedex_area_art(bytes(rom), where, out)
    except AssertionError as e:
        assert 'BG1 tile 15' in str(e) and '[12, 13]' in str(e), str(e)
    else:
        raise AssertionError('a two-colour tile 15 was taken as the red')
    # The function's size is read, not assumed: a map with no size for it stops the import, and a size that ends before the pool word finds no marker tiles.
    rom[0xE000:0xE000 + len(dex_tiles(bytes(32)))] = dex_tiles(bytes([0xCC] * 32))
    sized = Symbols(where)
    sized.sizes.update(where.sizes)
    del sized.sizes[('CreatePokedexAreaMarkers', 0xC000)]
    try:
        pokedex_area_art(bytes(rom), sized, out)
    except AssertionError as e:
        assert 'gives no size for CreatePokedexAreaMarkers' in str(e), str(e)
    else:
        raise AssertionError('a function with no size in the symbol map was scanned anyway')
    sized.sizes[('CreatePokedexAreaMarkers', 0xC000)] = 16
    try:
        pokedex_area_art(bytes(rom), sized, out)
    except AssertionError as e:
        assert 'sMarkerTiles is not in the literal pool' in str(e), str(e)
    else:
        raise AssertionError('a pool word past the end of the function was found')


if __name__ == '__main__':
    test_the_maps_the_markers_and_the_ellipse_are_made_from_the_file_s_own_data()
    print('ok')
