"""The town map's pictures (import_battle_art.town_map_art): from a made-up file (CI has no game file), the output names every piece
of FireRed's region map the screen draws: the map as the GBA puts it together (palettes from 0, palette 2 tinted by
TintMapEdgesPalette, tiles flipped as the tilemap says), the cursor's two frames and the player's two icons; each symbol read from
its own address at or after sTopBar_Pal even where another file's static shares a name. The importer is a flat script that reads the
player's file when run, so the block between its markers is the unit under test."""
import hashlib, json, struct, sys, tempfile, zlib
from pathlib import Path
HERE = Path(__file__).resolve().parent
src = (HERE / 'import_battle_art.py').read_text(encoding='utf-8')
block = src[src.index('# ---- town map begin'):src.index('# ---- town map end')]
ns = {'struct': struct, 'zlib': zlib, 'hashlib': hashlib, 'json': json, 'Path': Path}
exec(compile(block, 'import_battle_art.py:town map', 'exec'), ns)
town_map_art = ns['town_map_art']

def lz_stored(data):
    out = bytearray([0x10]) + len(data).to_bytes(3, 'little')
    for i in range(0, len(data), 8):
        out.append(0)
        out.extend(data[i:i + 8])
    return bytes(out)

def pal(seed, count=1):
    return b''.join(struct.pack('<16H', *[((seed * 7 + p * 5 + i * 3) % 32) | (((seed + i) % 32) << 5) | (((seed * 2 + p) % 32) << 10) for i in range(16)]) for p in range(count))

def tile(n):
    """A tile whose pixel (x, y) is (n + x + 2 * y) % 15 + 1: never clear, and turned tiles differ."""
    data = bytearray()
    for y in range(8):
        for x in range(0, 8, 2):
            data.append(((n + x + 2 * y) % 15 + 1) | (((n + x + 1 + 2 * y) % 15 + 1) << 4))
    return bytes(data)

def png_pixels(data):
    assert data[:8] == b'\x89PNG\r\n\x1a\n'
    w, h = struct.unpack('>2I', data[16:24])
    i, idat = 8, b''
    while i < len(data):
        n = struct.unpack('>I', data[i:i + 4])[0]
        if data[i + 4:i + 8] == b'IDAT':
            idat += data[i + 8:i + 8 + n]
        i += 12 + n
    raw = zlib.decompress(idat)
    rows = []
    for y in range(h):
        row = raw[y * (w * 4 + 1) + 1:(y + 1) * (w * 4 + 1)]
        rows.append([tuple(row[x * 4:x * 4 + 4]) for x in range(w)])
    return w, h, rows

def rgb(v, a=255):
    return tuple(((v >> s) & 31) * 255 // 31 for s in (0, 5, 10)) + (a,)

def main():
    rom = bytearray(0x10000)
    sym = {}
    def put(name, data, at):
        rom[at:at + len(data)] = data
        sym.setdefault(name, []).append(at)
    # Another file's statics of the same names lie before the region map's own and must not be read.
    put('sRegionMap_Pal', pal(9, 5), 0x100)
    put('sRegionMap_Gfx', lz_stored(tile(1)), 0x300)
    put('sTopBar_Pal', pal(1), 0x2000)
    put('sMapCursor_Pal', pal(2), 0x2020)
    put('sPlayerIcon_RedPal', pal(3), 0x2040)
    put('sPlayerIcon_LeafPal', pal(4), 0x2060)
    region = pal(5, 5)
    put('sRegionMap_Pal', region, 0x2080)
    sheet = b''.join(tile(n) for n in range(6))
    put('sRegionMap_Gfx', lz_stored(sheet), 0x2200)
    # Tilemap: entry i uses tile i % 6, palette i % 5, and every seventh is turned both ways.
    entries = [(i % 6) | ((i % 5) << 12) | (0xC00 if i % 7 == 0 else 0) for i in range(600)]
    put('sKanto_Tilemap', lz_stored(struct.pack('<600H', *entries)), 0x2800)
    # The Sevii pages: each its own tilemap over the same tiles (page n uses tile (i + n) % 6, palette 0).
    seviis = {}
    for n, name in enumerate(('sSevii123_Tilemap', 'sSevii45_Tilemap', 'sSevii67_Tilemap'), 1):
        seviis[name] = [((i + n) % 6) for i in range(600)]
        put(name, lz_stored(struct.pack('<600H', *seviis[name])), 0x3800 + 0x600 * n)
    put('sMapCursor_Gfx', lz_stored(b''.join(tile(20 + n) for n in range(8))), 0x3000)
    put('sPlayerIcon_Red', lz_stored(b''.join(tile(40 + n) for n in range(4))), 0x3200)
    put('sPlayerIcon_Leaf', lz_stored(b''.join(tile(60 + n) for n in range(4))), 0x3400)
    put('sMiscIcon_Pal', pal(6), 0x3600)
    put('sFlyIcon', lz_stored(b''.join(tile(80 + n) for n in range(8))), 0x3700)
    with tempfile.TemporaryDirectory() as d:
        out = Path(d)
        record = town_map_art(bytes(rom), sym, out)
        assert set(record['symbols']) == set(ns['TOWN_MAP_SYMBOLS']), record['symbols']
        for name, address in record['symbols'].items():
            assert int(address, 16) - 0x08000000 >= 0x2000, f'{name} was read from another file\'s static at {address}'
        assert tuple(sorted(p.name for p in out.iterdir())) == tuple(sorted(ns['TOWN_MAP_FILES'])), sorted(p.name for p in out.iterdir())
        assert set(record['files']) == set(ns['TOWN_MAP_FILES'])
        w, h, rows = png_pixels((out / 'town_map.png').read_bytes())
        assert (w, h) == (240, 160)
        # Palettes from 0; palette 2 is TintMapEdgesPalette's: 95 percent of each colour, its last colour untouched.
        def expected(entry_index, px_x, px_y):
            e = entries[entry_index]
            t, pn = e & 0x3FF, e >> 12
            x = 7 - px_x if e & 0x400 else px_x
            y = 7 - px_y if e & 0x800 else px_y
            v = (tile_values[t][y * 8 + x])
            values = list(struct.unpack_from('<16H', region, 32 * pn))
            if pn == 2 and v != 15:
                c = values[v]
                r, g, b = c & 31, (c >> 5) & 31, (c >> 10) & 31
                r, g, b = [((((q << 8) // 100) * 95) >> 8) for q in (r, g, b)]
                values[v] = r | (g << 5) | (b << 10)
            return rgb(values[v])
        tile_values = []
        for n in range(6):
            px = []
            for byte in tile(n):
                px.extend((byte & 15, byte >> 4))
            tile_values.append(px)
        for entry_index in (0, 1, 2, 7, 12, 32, 599):
            ex, ey = (entry_index % 30) * 8, (entry_index // 30) * 8
            for px_y in (0, 3, 7):
                for px_x in (0, 5, 7):
                    assert rows[ey + px_y][ex + px_x] == expected(entry_index, px_x, px_y), (entry_index, px_x, px_y)
        for name, file in (('sSevii123_Tilemap', 'town_map_sevii_123.png'), ('sSevii45_Tilemap', 'town_map_sevii_45.png'), ('sSevii67_Tilemap', 'town_map_sevii_67.png')):
            sw, sh, srows = png_pixels((out / file).read_bytes())
            assert (sw, sh) == (240, 160), file
            for entry_index in (0, 31, 599):
                ex, ey = (entry_index % 30) * 8, (entry_index // 30) * 8
                v = tile_values[seviis[name][entry_index]][3 * 8 + 5]
                values = list(struct.unpack_from('<16H', region, 0))
                assert srows[ey + 3][ex + 5] == rgb(values[v]), (file, entry_index)
            assert srows != rows, 'a Sevii page is its own picture, not the Kanto one'
        for name in ('town_map_cursor_0.png', 'town_map_cursor_1.png', 'town_map_player_red.png', 'town_map_player_leaf.png', 'town_map_fly_0.png', 'town_map_fly_1.png'):
            w, h, rows = png_pixels((out / name).read_bytes())
            assert (w, h) == (16, 16), name
        # The cursor's second frame is tiles 4 to 7: its first pixel is tile 24's first pixel in the cursor palette.
        _, _, c1 = png_pixels((out / 'town_map_cursor_1.png').read_bytes())
        first = tile(24)[0] & 15
        cpal = list(struct.unpack_from('<16H', rom, 0x2020))
        assert c1[0][0] == rgb(cpal[first], 255 if first else 0), c1[0][0]
        # The fly icon's frames are tiles 0 to 3 and 4 to 7 of sFlyIcon, drawn with sMiscIcon_Pal (sAnim_FlyIcon: frame 0, frame 4).
        mpal = list(struct.unpack_from('<16H', rom, 0x3600))
        for name, first_tile in (('town_map_fly_0.png', 80), ('town_map_fly_1.png', 84)):
            _, _, f = png_pixels((out / name).read_bytes())
            v = tile(first_tile)[0] & 15
            assert f[0][0] == rgb(mpal[v], 255 if v else 0), (name, f[0][0])
    print('town map pictures: ok')

if __name__ == '__main__':
    main()
