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


def lz_stored(data):
    out = bytearray([0x10]) + len(data).to_bytes(3, 'little')
    for i in range(0, len(data), 8):
        out.append(0)
        out.extend(data[i:i + 8])
    return bytes(out)


def tile(n, clear_right_half=False):
    """A tile whose pixel (x, y) is (n + x + y) % 14 + 1, or 0 on its right half."""
    data = bytearray()
    for y in range(8):
        for x in range(0, 8, 2):
            a, b = (n + x + y) % 14 + 1, (n + x + 1 + y) % 14 + 1
            data.append((0 if clear_right_half and x >= 4 else a) | ((0 if clear_right_half and x + 1 >= 4 else b) << 4))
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
    wrong = lz_stored(b''.join(tile(i, True) for i in range(37)))
    right = lz_stored(b''.join(tile(i + 50, True) for i in range(37)))
    put('sMarkerTiles', wrong, 0xA000)
    put('sMarkerTiles', right, 0xB000)
    pool = struct.pack('<I', 0x08000000 + 0xB000) + struct.pack('<I', 0x08000000 + 0x100)
    put('CreatePokedexAreaMarkers', b'\x00\x00' * 8 + pool, 0xC000)
    put('sBlitTiles_WideEllipse', b''.join(tile(i) for i in range(22)), 0xD000)
    record = pokedex_area_art(bytes(rom), where, out)
    assert sorted(p.name for p in out.iterdir()) == sorted(ns['AREA_FILES'])
    assert record['red'] == [(14 * 2 % 32) * 255 // 31, (14 * 3 % 32) * 255 // 31, (14 * 5 % 32) * 255 // 31]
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
    assert pixels((out / 'pokedex_area_unknown.png').read_bytes())[:2] == (88, 16)


if __name__ == '__main__':
    test_the_maps_the_markers_and_the_ellipse_are_made_from_the_file_s_own_data()
    print('ok')
