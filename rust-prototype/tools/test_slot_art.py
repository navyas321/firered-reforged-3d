"""The slot machine's pictures (import_battle_art.slot_machine_art): the output names every symbol the screen draws, from a made-up
file (CI has no game file): the seven reel symbols, six CLEFAIRY frames, ten digits, the background and the COMBOS window, each read
from the address of its own slot_machine.c static even where other screens' statics share its name."""
import struct, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import import_battle_art as imp

def lz_stored(data):
    """LZ77 (type 0x10) with every byte a literal: what lz() reads back."""
    out = bytearray([0x10]) + len(data).to_bytes(3, 'little')
    for i in range(0, len(data), 8):
        out.append(0)
        out.extend(data[i:i + 8])
    return bytes(out)

def tiles(count, seed):
    """`count` tiles of 4 bits a pixel, each pixel's index a pure function of (tile, pixel) so a misplaced tile shows."""
    data = bytearray()
    for t in range(count):
        for b in range(32):
            data.append(((seed + t + 2 * b) % 16) | (((seed + t + 2 * b + 1) % 16) << 4))
    return bytes(data)

def pal(n, seed):
    return b''.join(struct.pack('<16H', *[(seed * 100 + p * 16 + i) & 0x7FFF for i in range(16)]) for p in range(n))

def main():
    rom = bytearray(0x10000)
    sym = {}
    def put(name, data, at, decoy=False):
        rom[at:at + len(data)] = data
        sym.setdefault(name, []).append(at)
    # Other screens' statics of the same names lie before the slot machine's own, and must not be read.
    put('sBg_Pal', pal(2, 9), 0x100)
    put('sBg_Tiles', lz_stored(tiles(3, 9)), 0x300)
    put('sBg_Tilemap', lz_stored(bytes(1280)), 0x600)
    base = 0x4000
    cursor = [base]
    def next_put(name, data):
        put(name, data, cursor[0])
        cursor[0] += (len(data) + 3) & ~3
    tilemap = struct.pack('<640H', *[(i % 144) | ((i % 7) << 12) for i in range(640)])
    # The order slot_machine.c holds them in.
    next_put('sReelIcons_Pal', pal(5, 1))
    next_put('sReelIcons_Tiles', lz_stored(tiles(16 * 7, 1)))
    next_put('sClefairy_Pal', pal(1, 2))
    next_put('sClefairy_Tiles', lz_stored(tiles(16 * 6, 2)))
    next_put('sDigits_Pal', pal(1, 3))
    next_put('sDigits_Tiles', lz_stored(tiles(20, 3)))
    next_put('sBg_Pal', pal(5, 4))
    next_put('sBg_Tiles', lz_stored(tiles(144, 4)))
    next_put('sBg_Tilemap', lz_stored(tilemap))
    next_put('sBgPal_MatchLines', pal(1, 5))
    next_put('sBgPal_PayoutLight', pal(3, 6))
    next_put('sButtonPressed_Tiles', lz_stored(tiles(4, 7)))
    next_put('sCombosWindow_Pal', pal(3, 8))
    next_put('sCombosWindow_Tiles', lz_stored(tiles(35, 8)))
    next_put('sCombosWindow_Tilemap', lz_stored(tilemap))
    assert cursor[0] < len(rom)
    # Every static is inside the window the importer reads (the combos at the far end).
    assert max(a for n in imp.SLOT_SYMBOLS for a in sym[n]) < base + imp.SLOT_WINDOW_SPAN, 'the made-up file is outside the window'
    art = imp.slot_machine_art(bytes(rom), sym)
    # The symbols the screen draws, each named with the address it was read from (its own, not another screen's).
    assert set(art['symbols']) == set(imp.SLOT_SYMBOLS), art['symbols']
    for name, address in art['symbols'].items():
        assert int(address, 16) - 0x08000000 >= base, f'{name} was read from another screen\'s static at {address}'
    # Every reel symbol of slot_machine.c, in ICON_ order, a 32 by 32 picture and one of the five palettes.
    assert list(art['icons']) == ['7', 'rocket', 'pikachu', 'psyduck', 'cherries', 'magnemite', 'shellder'], list(art['icons'])
    for name, icon in art['icons'].items():
        assert len(icon['pixels']) == 32 * 32 and 0 <= icon['palette'] < 5, name
    assert [i['palette'] for i in art['icons'].values()] == [2, 2, 0, 0, 2, 4, 3]
    assert len(art['reel_palettes']) == 5
    # The first pixel of each symbol is the first pixel of its own 16 tiles: the sheet's tile 16k, not another symbol's.
    sheet = imp.lz(bytes(rom), sym['sReelIcons_Tiles'][0])
    for i, icon in enumerate(art['icons'].values()):
        assert int(icon['pixels'][0], 16) == sheet[16 * 32 * i] & 15, icon
    assert len(art['clefairy']['frames']) == 6 and all(len(f) == 32 * 32 for f in art['clefairy']['frames'])
    assert len(art['clefairy']['palette']) == 16
    assert len(art['digits']['digits']) == 10 and all(len(d) == 8 * 16 for d in art['digits']['digits'])
    bg = art['bg']
    assert len(bg['tilemap']) == 640 and len(bg['palettes']) == 5 and len(bg['tiles']) == 144 and all(len(t) == 64 for t in bg['tiles'])
    assert len(bg['payout_lights']) == 3 and len(bg['match_lines']) == 16 and len(bg['button_pressed']) == 4
    assert bg['palettes'][0][0] == (4 * 100) & 0x7FFF, 'the background palettes are the slot machine\'s own'
    combos = art['combos']
    assert len(combos['tilemap']) == 640 and len(combos['palettes']) == 3 and len(combos['tiles']) == 35
    print('slot machine pictures: ok')

if __name__ == '__main__':
    main()
