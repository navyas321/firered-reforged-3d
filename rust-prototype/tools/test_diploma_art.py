"""The diploma's pictures (import_battle_art.diploma_art): from a made-up file (CI has no game file), two 240 by 160 pictures, the first block of
the 64 by 32 background for the Kanto diploma and the second for the National one, each tile read with its flips and its palette, colour 0 of a tile
clear (the backdrop shows), and a symbol the table has twice failing loud."""
import hashlib, struct, sys, tempfile, zlib
from pathlib import Path

src = (Path(__file__).parent / 'import_battle_art.py').read_text(encoding='utf-8')
block = src[src.index('# ---- diploma begin'):src.index('# ---- diploma end')]
ns = {'struct': struct, 'zlib': zlib, 'hashlib': hashlib}
exec(compile(block, 'import_battle_art.py:diploma', 'exec'), ns)


def lz_stored(data):
    out = bytearray([0x10]) + len(data).to_bytes(3, 'little')
    for i in range(0, len(data), 8):
        out.append(0)
        out.extend(data[i:i + 8])
    return bytes(out)


def rgb(v):
    return tuple(((v >> s) & 31) * 255 // 31 for s in (0, 5, 10))


def png_pixels(data, w, h):
    assert data[:8] == b'\x89PNG\r\n\x1a\n' and struct.unpack('>2I', data[16:24]) == (w, h)
    i, idat = 8, b''
    while i < len(data):
        n = struct.unpack('>I', data[i:i + 4])[0]
        if data[i + 4:i + 8] == b'IDAT':
            idat += data[i + 8:i + 8 + n]
        i += 12 + n
    raw = zlib.decompress(idat)
    return lambda x, y: tuple(raw[y * (w * 4 + 1) + 1 + x * 4:][:4])


def tile(n):
    """Tile n: pixel (x, y) is (n + x + 2 * y) % 15 + 1 (never clear), except tile 0, which is all clear."""
    if n == 0:
        return bytes(32)
    data = bytearray()
    for y in range(8):
        for x in range(0, 8, 2):
            data.append(((n + x + 2 * y) % 15 + 1) | (((n + x + 1 + 2 * y) % 15 + 1) << 4))
    return bytes(data)


def pixel(n, x, y):
    return 0 if n == 0 else (n + x + 2 * y) % 15 + 1


def main():
    palette = [((i * 3) % 32) | (((i * 5) % 32) << 5) | (((i * 7) % 32) << 10) for i in range(32)]
    tiles = b''.join(tile(n) for n in range(6))
    entries = [0] * 2048
    # Kanto page (block 0): tile 1 at (0, 0) with palette 0, tile 2 flipped across at (1, 0) with palette 1, tile 3 flipped down at (29, 19).
    entries[0] = 1
    entries[1] = 2 | 0x400 | (1 << 12)
    entries[19 * 32 + 29] = 3 | 0x800
    # National page (block 1): tile 4 at (0, 0) with palette 1, tile 5 at (29, 19).
    entries[1024] = 4 | (1 << 12)
    entries[1024 + 19 * 32 + 29] = 5
    # A cell past the 30 by 20 the screen shows holds a tile that must not be read.
    entries[31] = 5
    tmap = struct.pack('<2048H', *entries)
    rom = bytearray(0x8000)
    g, t, p = lz_stored(tiles), lz_stored(tmap), struct.pack('<32H', *palette)
    rom[0x100:0x100 + len(g)] = g
    rom[0x1000:0x1000 + len(t)] = t
    rom[0x6000:0x6000 + len(p)] = p
    sym = {'sDiplomaGfx': [0x100], 'sDiplomaTilemap': [0x1000], 'sDiplomaPal': [0x6000]}
    with tempfile.TemporaryDirectory() as d:
        out = Path(d)
        rec = ns['diploma_art'](bytes(rom), sym, out)
        assert set(rec['symbols']) == set(sym) and set(rec['files']) == set(ns['DIPLOMA_FILES'])
        kanto = png_pixels((out / 'diploma_kanto.png').read_bytes(), 240, 160)
        national = png_pixels((out / 'diploma_national.png').read_bytes(), 240, 160)
        backdrop = rgb(palette[0]) + (255,)
        # Tile 0 (every cell the page does not set) is clear: the backdrop colour, palette 0's first.
        assert kanto(100, 100) == backdrop and national(100, 100) == backdrop
        for x in range(8):
            for y in range(8):
                assert kanto(x, y) == rgb(palette[pixel(1, x, y)]) + (255,), (x, y)
                assert kanto(8 + x, y) == rgb(palette[16 + pixel(2, 7 - x, y)]) + (255,), ('flipped across', x, y)
                assert kanto(29 * 8 + x, 19 * 8 + y) == rgb(palette[pixel(3, x, 7 - y)]) + (255,), ('flipped down', x, y)
                assert national(x, y) == rgb(palette[16 + pixel(4, x, y)]) + (255,), ('national', x, y)
                assert national(29 * 8 + x, 19 * 8 + y) == rgb(palette[pixel(5, x, y)]) + (255,), ('national', x, y)
        # The Kanto picture does not hold the National page's tiles, nor the other way about.
        assert kanto(0, 0) != national(0, 0)
        for name in sym:
            two = dict(sym, **{name: [sym[name][0], 0x7000]})
            try:
                ns['diploma_art'](bytes(rom), two, out)
            except AssertionError:
                pass
            else:
                raise SystemExit(f'two copies of {name} must fail loud')
    print('diploma pictures: ok')


main()
