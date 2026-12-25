"""Every kind's pictures and icon (0.21.0, PIC-152-386 and ICON-1-386): tools/import_battle_art.py's species_art run on a made-up file
(CI has no game file) with the kinds from data/core.json and the icon rows of the decompilation in reference/pokefirered. Every one of
the 386 kinds (numbers 1 to 251 and 277 to 411) gets its front, back, shiny front, shiny back and icon; the egg gets its icon; the icon
sheet is read in a sprite's tile order with the palette its index names; the shiny picture has the shiny colours. FireRed's own forms
(forms_art: UNOWN's 27 letters, CASTFORM's three weather looks, DEOXYS's ATTACK Forme) get their pictures under the game's keys, each its
own frame of the sheet with its own palette; the files made are exactly tools/battle-art-files.txt, the list the game's look census
(src/billboard.rs every_kind_and_form_has_a_look_in_every_place) reads as the files Setup makes.

usage: python -I tools/test_species_art.py   (needs data/core.json and reference/pokefirered)
"""
import importlib.util, json, re, struct, sys, tempfile, zlib
from pathlib import Path
HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE / 'letsgo'))
import game_data  # noqa: E402
spec = importlib.util.spec_from_file_location('import_battle_art', HERE / 'import_battle_art.py')
iba = importlib.util.module_from_spec(spec)
spec.loader.exec_module(iba)

def lz_stored(data):
    out = bytearray([0x10]) + len(data).to_bytes(3, 'little')
    for i in range(0, len(data), 8):
        out.append(0)
        out.extend(data[i:i + 8])
    return bytes(out)

def pal(seed):
    return struct.pack('<16H', *[((seed * 7 + i * 3) % 32) | (((seed + i) % 32) << 5) | (((seed * 2 + i) % 32) << 10) for i in range(16)])

def rgb(v, a=255):
    return tuple(((v >> s) & 31) * 255 // 31 for s in (0, 5, 10)) + (a,)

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

def icon_tiles(seed):
    """Tile t is all colour (t + seed) % 15 + 1, so a wrong tile order shows."""
    return b''.join(bytes([((t + seed) % 15 + 1) * 17]) * 32 for t in range(32))

def reference_icon_rows():
    """From the decompilation: the species constants gMonIconTable names (with their icon) and gMonIconPaletteIndices' index of each."""
    src = (ROOT / 'reference/pokefirered/src/pokemon_icon.c').read_text(encoding='utf-8')
    table = src[src.index('const u8 *const gMonIconTable[]'):src.index('const u8 gMonIconPaletteIndices[]')]
    rows = dict(re.findall(r'\[SPECIES_(\w+)\]\s*=\s*(gMonIcon_\w+)', table))
    idx = src[src.index('const u8 gMonIconPaletteIndices[]'):]
    idx = idx[:idx.index('};')]
    return rows, {k: int(v) for k, v in re.findall(r'\[SPECIES_(\w+)\]\s*=\s*(\d)', idx)}

def main():
    ids = json.loads(Path(game_data.data_file('core.json', ROOT)).read_text(encoding='utf-8'))['ids']
    kinds = iba.kinds_of(ids)
    assert len(kinds) == 386 and kinds[0] == ('bulbasaur', 1) and kinds[250] == ('celebi', 251) and kinds[251] == ('treecko', 277) and kinds[-1] == ('chimecho', 411), (kinds[0], kinds[250], kinds[251], kinds[-1])
    assert not [k for k, n in kinds if 252 <= n <= 276], 'the old UNOWN stand-ins are not kinds'
    # The decompilation names an icon and a palette index for every kind and for the egg.
    if (ROOT / 'reference' / 'pokefirered').is_dir():
        icons, indices = reference_icon_rows()
        for key, n in kinds:
            const = [k for k, v in ids.items() if v == n and k.startswith('SPECIES_')][0][8:]
            assert const in icons, ('no icon row in pokemon_icon.c', const)
            assert indices.get(const) in (0, 1, 2), ('no palette index in pokemon_icon.c', const)
        assert 'EGG' in icons and indices.get('EGG') in (0, 1, 2)
    else:
        print('the icon rows are not checked: no FireRed reference folder (reference/pokefirered) in this tree')
    # A made-up file: every table at its own place, one entry for each number up to the egg's 412.
    rom = bytearray(0x400000)
    sym = {n: 0x1000 * i for i, n in enumerate(('gMonFrontPicTable', 'gMonBackPicTable', 'gMonPaletteTable', 'gMonShinyPaletteTable'), 1)}
    sym.update(gMonIconTable=0x6000, gMonIconPaletteIndices=0x7000, gMonIconPalettes=0x8000)
    for i in range(3):
        rom[0x8000 + 32 * i:0x8000 + 32 * i + 32] = pal(100 + i)
    at = 0x10000
    def place(data):
        nonlocal at
        here = at
        rom[here:here + len(data)] = data
        at += (len(data) + 3) & ~3
        return struct.pack('<I', 0x08000000 + here)
    # Frame f of a sheet: pixel (2i, 0) is colour (n + 3f + i) % 16 and (2i + 1, 0) the next, so each frame shows. CASTFORM's sheets hold its
    # four looks and DEOXYS's its two Formes, as FireRed's own file has them; the UNOWN letters are numbers 413 to 439.
    frames = {385: 4, 410: 2}
    for n in range(440):
        tiles = b''.join(bytes((n + 3 * f + i) % 16 | (((n + 3 * f + i + 1) % 16) << 4) for i in range(2048)) for f in range(frames.get(n, 1)))
        for table in ('gMonFrontPicTable', 'gMonBackPicTable'):
            rom[sym[table] + 8 * n:sym[table] + 8 * n + 4] = place(lz_stored(tiles))
        # CASTFORM (number 385) has four palettes in each block, one for each look, as FireRed's own file has (normal first): look i's is pal(n + i).
        looks = 4 if n == 385 else 1
        rom[sym['gMonPaletteTable'] + 8 * n:sym['gMonPaletteTable'] + 8 * n + 4] = place(lz_stored(b''.join(pal(n + i) for i in range(looks))))
        rom[sym['gMonShinyPaletteTable'] + 8 * n:sym['gMonShinyPaletteTable'] + 8 * n + 4] = place(lz_stored(b''.join(pal(n + 50 + i) for i in range(looks))))
        rom[sym['gMonIconTable'] + 4 * n:sym['gMonIconTable'] + 4 * n + 4] = place(icon_tiles(n))
        rom[sym['gMonIconPaletteIndices'] + n] = n % 3
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp)
        records = iba.species_art(bytes(rom), sym, out, kinds) + [iba.egg_icon(bytes(rom), out, sym)]
        # Every kind has its five files, and the first ten's old names are still there.
        for key, n in kinds:
            # Squirtle's two came first as 'squirtle' (its front) and 'squirtle_back' (its back): the game's sprite_path asks for those.
            plain = ('squirtle', 'squirtle_back') if key == 'squirtle' else (key + '_front', key)
            for name in plain + (key + '_front_shiny', key + '_shiny', key + '_icon'):
                assert (out / (name + '.png')).is_file(), name
        assert (out / 'egg_icon.png').is_file()
        for name in ('squirtle', 'squirtle_back', 'charmander', 'charmander_front', 'rattata', 'rattata_front'):
            assert (out / (name + '.png')).is_file(), name
        assert len({r['name'] for r in records}) == len(records), 'a name is made twice'
        # 386 kinds: 4 pictures and 1 icon each (the first ten are some of those names), and the egg.
        assert len(list(out.glob('*.png'))) == 386 * 5 + 1, len(list(out.glob('*.png')))
        # A picture's colours: the normal and the shiny palette of the kind.
        for key, n in (('chikorita', 152), ('deoxys', 410), ('castform', 385)):
            if (key, n) not in kinds:
                continue
            w, h, normal = png_pixels((out / (key + '_front.png')).read_bytes())
            _, _, shiny = png_pixels((out / (key + '_front_shiny.png')).read_bytes())
            assert (w, h) == (64, 64) and normal != shiny and normal[0][1][:3] == rgb(struct.unpack_from('<16H', pal(n))[(n + 1) % 16])[:3] and shiny[0][1][:3] == rgb(struct.unpack_from('<16H', pal(n + 50))[(n + 1) % 16])[:3], key
        # An icon: 32 by 64, frame 0 on top; tile t of a frame is at column t % 4, row t // 4; colours from the palette its index names; colour 0 clear.
        for key, n in (('bulbasaur', 1), ('chikorita', 152), ('chimecho', 411)):
            w, h, px = png_pixels((out / (key + '_icon.png')).read_bytes())
            assert (w, h) == (32, 64), (key, w, h)
            palette = struct.unpack_from('<16H', rom, 0x8000 + 32 * (n % 3))
            for frame in (0, 1):
                for ty in range(4):
                    for tx in range(4):
                        c = (frame * 16 + ty * 4 + tx + n) % 15 + 1
                        assert px[frame * 32 + ty * 8][tx * 8] == rgb(palette[c]), (key, frame, tx, ty)
        # The egg's icon is number 412's.
        _, _, egg = png_pixels((out / 'egg_icon.png').read_bytes())
        assert egg[0][0] == rgb(struct.unpack_from('<16H', rom, 0x8000 + 32 * (412 % 3))[(0 + 412) % 15 + 1])
        # FireRed's own forms, under the game's keys (src/fr_forms.rs: unown::key, castform::Look::key, deoxys::KEY).
        forms = iba.forms_of(ids)
        letters = [chr(c) for c in range(ord('b'), ord('z') + 1)] + ['exclamation', 'question']
        assert [f[0] for f in forms] == ['unown_' + l for l in letters] + ['castform_sunny', 'castform_rainy', 'castform_snowy', 'deoxys_attack'], forms
        assert [f[1] for f in forms[:27]] == list(range(413, 440)) and forms[27:] == [('castform_sunny', 385, 1, 1, None), ('castform_rainy', 385, 2, 2, None),
            ('castform_snowy', 385, 3, 3, None), ('deoxys_attack', 410, 1, 0, None)], forms
        form_records = iba.forms_art(bytes(rom), sym, out, forms)
        for key, n, frame, palette, icon in forms:
            for name in (key + '_front', key, key + '_front_shiny', key + '_shiny') + ((key + '_icon',) if icon else ()):
                assert (out / (name + '.png')).is_file(), name
            # Each picture is its own frame of the sheet in its own palette: pixel (1, 0) is colour (n + 3 * frame + 1) % 16 (its RGB; colour 0 is clear).
            for name, colours in ((key + '_front', pal(n + palette)), (key, pal(n + palette)), (key + '_front_shiny', pal(n + 50 + palette)), (key + '_shiny', pal(n + 50 + palette))):
                w, h, px = png_pixels((out / (name + '.png')).read_bytes())
                assert (w, h) == (64, 64) and px[0][1][:3] == rgb(struct.unpack_from('<16H', colours)[(n + 3 * frame + 1) % 16])[:3], (name, px[0][1])
        # The letters' icons are their own (numbers 413 to 439, the palette their index names).
        _, _, px = png_pixels((out / 'unown_question_icon.png').read_bytes())
        assert px[0][0] == rgb(struct.unpack_from('<16H', rom, 0x8000 + 32 * (439 % 3))[(0 + 439) % 15 + 1])
        # The plain DEOXYS files keep the sheet's first frame, the Normal Forme; CASTFORM's its normal look.
        for key, n in (('deoxys', 410), ('castform', 385)):
            _, _, px = png_pixels((out / (key + '_front.png')).read_bytes())
            assert px[0][1][:3] == rgb(struct.unpack_from('<16H', pal(n))[(n + 1) % 16])[:3], key
        assert len(form_records) == 27 * 5 + 4 * 4 and len({r['name'] for r in records + form_records}) == len(records) + len(form_records), 'a name is made twice'
        # Every file made is the list the game's look census reads, and nothing else.
        made = sorted(f.name for f in out.glob('*.png'))
        listed = (HERE / 'battle-art-files.txt').read_text(encoding='utf-8').split()
        assert made == listed, (sorted(set(made) - set(listed))[:5], sorted(set(listed) - set(made))[:5])
    # A picture that cannot be read is left out with a line; the rest are still made (never a failed Setup).
    bad = bytearray(rom)
    bad[sym['gMonFrontPicTable'] + 8 * 25:sym['gMonFrontPicTable'] + 8 * 25 + 4] = struct.pack('<I', 0x08000000 + 0x3FFFF0)
    with tempfile.TemporaryDirectory() as tmp:
        records = iba.species_art(bytes(bad), sym, Path(tmp), kinds)
        assert not (Path(tmp) / 'pikachu_front.png').exists() and (Path(tmp) / 'pikachu.png').is_file() and (Path(tmp) / 'bulbasaur_front.png').is_file()
        assert len(list(Path(tmp).glob('*.png'))) == 386 * 5 - 2 and len(records) == len(set(r['name'] for r in records))
    print('species art: ok (386 kinds, 5 files each, the egg icon, and the 31 forms of UNOWN, CASTFORM and DEOXYS)')

if __name__ == '__main__':
    main()
