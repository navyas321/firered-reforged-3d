"""The horizontal fog's picture (import_battle_art.weather_fog_art): from a made-up file (CI has no game file), a 64 by 64 picture of half alpha
whose colours are the palette's times 1.5 (never over 255), clear where the sheet has colour 0."""
import hashlib, struct, sys, tempfile, zlib
from pathlib import Path

src = (Path(__file__).parent / 'import_battle_art.py').read_text(encoding='utf-8')
block = src[src.index('# ---- weather fog ('):src.index('# ---- weather fog end')]
ns = {'struct': struct, 'zlib': zlib, 'hashlib': hashlib}
exec(compile(block, 'import_battle_art.py:weather fog', 'exec'), ns)

def main():
    rom = bytearray(0x4000)
    palette = [((i * 3) % 32) | (((i * 5) % 32) << 5) | (((i * 7) % 32) << 10) for i in range(16)]
    rom[0x100:0x120] = struct.pack('<16H', *palette)
    sheet = bytearray()
    for tile in range(64):
        for y in range(8):
            for x in range(0, 8, 2):
                sheet.append(((tile + x + y) % 16) | ((((tile + x + 1 + y) % 16)) << 4))
    rom[0x1000:0x1800] = sheet
    sym = {'gDefaultWeatherSpritePalette': [0x100], 'gWeatherFogHorizontalTiles': [0x1000]}
    with tempfile.TemporaryDirectory() as d:
        out = Path(d)
        rec = ns['weather_fog_art'](bytes(rom), sym, out)
        assert set(rec['symbols']) == set(sym)
        data = (out / ns['FOG_FILE']).read_bytes()
        assert data[:8] == b'\x89PNG\r\n\x1a\n' and struct.unpack('>2I', data[16:24]) == (64, 64)
        i, idat = 8, b''
        while i < len(data):
            n = struct.unpack('>I', data[i:i + 4])[0]
            if data[i + 4:i + 8] == b'IDAT':
                idat += data[i + 8:i + 8 + n]
            i += 12 + n
        raw = zlib.decompress(idat)
        def px(x, y):
            o = y * (64 * 4 + 1) + 1 + x * 4
            return tuple(raw[o:o + 4])
        clear = solid = 0
        for y in range(64):
            for x in range(64):
                tile = (y // 8) * 8 + x // 8
                byte = sheet[tile * 32 + (y % 8) * 4 + (x % 8) // 2]
                v = (byte >> 4) if (x % 8) & 1 else byte & 15
                if v == 0:
                    assert px(x, y)[3] == 0, (x, y)
                    clear += 1
                else:
                    c = palette[v]
                    want = tuple(min(255, (((c >> s) & 31) * 255 // 31) * 3 // 2) for s in (0, 5, 10)) + (128,)
                    assert px(x, y) == want, (x, y, px(x, y), want)
                    solid += 1
        assert clear and solid
        two = dict(sym, gWeatherFogHorizontalTiles=[0x1000, 0x2000])
        try:
            ns['weather_fog_art'](bytes(rom), two, out)
        except AssertionError:
            pass
        else:
            raise SystemExit('two copies of a symbol must fail loud')
    print('weather fog picture: ok')

main()
