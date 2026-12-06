"""The cable trade scene's pictures (import_battle_art.trade_art): from a made-up file (CI has no game file), the output names every
picture the scene draws: the BG map (the GBA and its cable) and the cable's close-up put together from the tile sheet as their tile
maps say (palette 0 is the GBA's own, 1 to 3 gTradeGba2_Pal's, tiles turned as the entry says, colour 0 clear), and the sprites' sheets
with their palettes. Each symbol is read from its own address at or after sPokeball_Pal even where another file's static shares a name.
The importer is a flat script that reads the player's file when run, so the block between its markers is the unit under test."""
import hashlib, json, struct, sys, tempfile, zlib
from pathlib import Path
HERE = Path(__file__).resolve().parent
src = (HERE / 'import_battle_art.py').read_text(encoding='utf-8')
block = src[src.index('# ---- trade art begin'):src.index('# ---- trade art end')]
ns = {'struct': struct, 'zlib': zlib, 'hashlib': hashlib, 'json': json, 'Path': Path}
exec(compile(block, 'import_battle_art.py:trade art', 'exec'), ns)
trade_art = ns['trade_art']

def pal(seed, count=1):
    return b''.join(struct.pack('<16H', *[((seed * 7 + p * 5 + i * 3) % 32) | (((seed + i) % 32) << 5) | (((seed * 2 + p) % 32) << 10) for i in range(16)]) for p in range(count))

def tile(n):
    """A tile whose pixel (x, y) is (n + x + 2 * y) % 16: colour 0 appears, and turned tiles differ."""
    data = bytearray()
    for y in range(8):
        for x in range(0, 8, 2):
            data.append(((n + x + 2 * y) % 16) | (((n + x + 1 + 2 * y) % 16) << 4))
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
    return w, h, [[tuple(raw[y * (w * 4 + 1) + 1 + x * 4:y * (w * 4 + 1) + 5 + x * 4]) for x in range(w)] for y in range(h)]

def rgb(v, a=255):
    return tuple(((v >> s) & 31) * 255 // 31 for s in (0, 5, 10)) + (a,)

def pixels_of(raw):
    out = []
    for n in range(len(raw) // 32):
        px = []
        for byte in raw[n * 32:n * 32 + 32]:
            px.extend((byte & 15, byte >> 4))
        out.append(px)
    return out

def main():
    rom = bytearray(0x20000)
    sym = {}
    def put(name, data, at):
        rom[at:at + len(data)] = data
        sym.setdefault(name, []).append(at)
    # Another file's static of the same name lies before the scene's and must not be read.
    put('sGba_Pal', pal(99), 0x100)
    put('sPokeball_Pal', pal(1), 0x2000)
    put('sPokeball_Gfx', b''.join(tile(100 + n) for n in range(48)), 0x2020)
    close = [(i % 8) | ((i % 4) << 12 if i % 4 in (0, 2) else 0) | (0x400 if i % 3 == 0 else 0) | (0x800 if i % 5 == 0 else 0) for i in range(1024)]
    put('sCableCloseup_Map', struct.pack('<1024H', *close), 0x3000)
    put('sGba_Pal', pal(2), 0x3800)
    put('sLinkMon_Pal', pal(3), 0x3820)
    put('sLinkMonGlow_Gfx', b''.join(tile(20 + n) for n in range(16)), 0x3840)
    put('sCableEnd_Gfx', b''.join(tile(40 + n) for n in range(16)), 0x3a40)
    put('sGbaScreen_Gfx', b''.join(tile(60 + n) for n in range(128)), 0x3c40)
    cable = [(i % 8) | ((2 << 12) if i % 2 else 0) | (0x400 if i % 7 == 0 else 0) for i in range(2048)]
    put('sGbaMapCable', struct.pack('<2048H', *cable), 0x5000)
    sheet = b''.join(tile(n) for n in range(160))
    put('gTradeGba_Gfx', sheet, 0x8000)
    gba2 = pal(5, 3)
    put('gTradeGba2_Pal', gba2, 0x9000)
    with tempfile.TemporaryDirectory() as d:
        out = Path(d)
        record = trade_art(bytes(rom), sym, out)
        for name, address in record['symbols'].items():
            if name != 'gTradeGba_Gfx' and name != 'gTradeGba2_Pal':
                assert int(address, 16) - 0x08000000 >= 0x2000, f'{name} was read from another file\'s static at {address}'
        assert sorted(p.name for p in out.iterdir()) == sorted(ns['TRADE_FILES']), sorted(p.name for p in out.iterdir())
        assert set(record['files']) == set(ns['TRADE_FILES'])
        pals = {0: struct.unpack_from('<16H', rom, 0x3800), 1: struct.unpack_from('<16H', gba2, 0), 2: struct.unpack_from('<16H', gba2, 32), 3: struct.unpack_from('<16H', gba2, 64)}
        tiles = pixels_of(sheet)
        def expect(entries, wide, index, px_x, px_y):
            e = entries[index]
            x = 7 - px_x if e & 0x400 else px_x
            y = 7 - px_y if e & 0x800 else px_y
            v = tiles[e & 0x3FF][y * 8 + x]
            return rgb(pals[e >> 12][v]) if v else (0, 0, 0, 0)
        for name, entries, wide, high in (('trade_gba_map.png', cable, 32, 64), ('trade_cable_closeup.png', close, 32, 32)):
            w, h, rows = png_pixels((out / name).read_bytes())
            assert (w, h) == (wide * 8, high * 8), name
            for index in (0, 1, 2, 5, 7, 10, 33, len(entries) - 1):
                ex, ey = (index % wide) * 8, (index // wide) * 8
                for px_y in (0, 3, 7):
                    for px_x in (0, 5, 7):
                        assert rows[ey + px_y][ex + px_x] == expect(entries, wide, index, px_x, px_y), (name, index, px_x, px_y)
        # The sprites: sheets as wide as the files graphics/trade/*.png, colour 0 clear, each with its own palette.
        for name, first, wide, high, palette_at in (('trade_link_glow.png', 20, 4, 4, 0x3820), ('trade_cable_end.png', 40, 2, 8, 0x3820),
                                                    ('trade_gba_screen.png', 60, 8, 16, 0x3800), ('trade_pokeball.png', 100, 2, 24, 0x2000)):
            w, h, rows = png_pixels((out / name).read_bytes())
            assert (w, h) == (wide * 8, high * 8), (name, w, h)
            colours = struct.unpack_from('<16H', rom, palette_at)
            for index in (0, 1, wide * high - 1):
                v = tile(first + index)[0] & 15
                assert rows[(index // wide) * 8][(index % wide) * 8] == (rgb(colours[v]) if v else rgb(colours[v], 0)), (name, index)
    print('trade scene pictures: ok')

if __name__ == '__main__':
    main()
