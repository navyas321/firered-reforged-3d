"""The battle pictures from the player's own FireRed file: the first ten, then every Kanto kind's front and back; and the Game Corner's
slot machine pictures (assets/battle/slot_machine.json), as FireRed's own slot machine screen draws them."""
import hashlib, json, struct, zlib
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def lz(rom,offset):
    assert rom[offset]==0x10
    size=int.from_bytes(rom[offset+1:offset+4],'little');offset+=4;data=bytearray()
    while len(data)<size:
        flags=rom[offset];offset+=1
        for bit in range(7,-1,-1):
            if len(data)>=size:break
            if flags&(1<<bit):
                a,b=rom[offset:offset+2];offset+=2
                length=(a>>4)+3;back=((a&15)<<8)+b+1
                for _ in range(length):data.append(data[-back])
            else:data.append(rom[offset]);offset+=1
    return bytes(data[:size])

# ---- The Game Corner's slot machines (FireRed's slot machine source and its graphics/slot_machine/firered) ------------------------------------------
# The machine's pictures are `static const` data of that source, so the symbol map names them (several statics share a name:
# sBg_Pal and sBg_Tiles belong to other screens too): each is the first of its name at or after sReelIcons_Pal, where the file's
# slot machine data begins. Tiles are 4 bits a pixel, left pixel in the low nibble; the tile data and tilemaps are LZ77, the palettes
# are not. Everything is written as the GBA holds it (colours as 15 bit values), for the screen to put together as the GBA does.
SLOT_SYMBOLS=('sReelIcons_Pal','sReelIcons_Tiles','sClefairy_Pal','sClefairy_Tiles','sDigits_Pal','sDigits_Tiles','sBg_Pal','sBg_Tiles',
    'sBg_Tilemap','sBgPal_MatchLines','sBgPal_PayoutLight','sButtonPressed_Tiles','sCombosWindow_Pal','sCombosWindow_Tiles','sCombosWindow_Tilemap')
# The reel symbols in ICON_ order (ICON_7 .. ICON_SHELLDER of the source) and the palette each is drawn with (sReelIconPaletteTags,
# FIRERED: PALTAG_REEL_ICONS_n is the n-th palette of sReelIcons_Pal).
SLOT_ICONS=(('7',2),('rocket',2),('pikachu',0),('psyduck',0),('cherries',2),('magnemite',4),('shellder',3))
SLOT_CLEFAIRY_FRAMES=6   # sClefairy_Tiles: 0xc00 bytes, 32 by 32 each
SLOT_WINDOW_SPAN=0x8000  # how far past sReelIcons_Pal the file's slot machine data goes
def slot_machine_art(rom,symbols):
    """The slot machine's pictures from the file: `symbols` maps a symbol name to every address (ROM offset) it has."""
    lo=symbols['sReelIcons_Pal'][0]
    where={}
    for name in SLOT_SYMBOLS:
        found=[a for a in symbols.get(name,()) if lo<=a<lo+SLOT_WINDOW_SPAN]
        assert found,f'the symbol map has no {name} in the slot machine data'
        where[name]=min(found)
    def pals(name,count):
        base=where[name]
        return [list(struct.unpack_from('<16H',rom,base+32*n)) for n in range(count)]
    def tiles(data):
        """A tile sheet as 64 palette indices a tile."""
        out=[]
        for t in range(len(data)//32):
            px=[]
            for byte in data[t*32:t*32+32]:px.extend((byte&15,byte>>4))
            out.append(px)
        return out
    def sprite(tile_list,first,wide,high):
        """A wide by high tiles sprite, tiles in the order a 1D mapped sprite reads them, as one list of indices, row by row."""
        px=[0]*(wide*8*high*8)
        for n in range(wide*high):
            tx,ty=n%wide,n//wide
            for y in range(8):
                for x in range(8):px[(ty*8+y)*wide*8+tx*8+x]=tile_list[first+n][y*8+x]
        return px
    def hexed(px):return ''.join('%x'%v for v in px)
    icons=tiles(lz(rom,where['sReelIcons_Tiles']));assert len(icons)==16*len(SLOT_ICONS),len(icons)
    clef=tiles(lz(rom,where['sClefairy_Tiles']));assert len(clef)==16*SLOT_CLEFAIRY_FRAMES,len(clef)
    digits=tiles(lz(rom,where['sDigits_Tiles']));assert len(digits)==20,len(digits)
    bg_tiles=tiles(lz(rom,where['sBg_Tiles']))
    bg_map=struct.unpack('<640H',lz(rom,where['sBg_Tilemap']))
    combos_tiles=tiles(lz(rom,where['sCombosWindow_Tiles']))
    combos_map=struct.unpack('<640H',lz(rom,where['sCombosWindow_Tilemap']))
    buttons=tiles(lz(rom,where['sButtonPressed_Tiles']));assert len(buttons)==4,len(buttons)
    reel_pals=pals('sReelIcons_Pal',5)
    return dict(
        source='the slot machine as FireRed draws it',
        symbols={n:hex(where[n]+0x08000000) for n in SLOT_SYMBOLS},
        reel_palettes=reel_pals,
        # Each symbol is a 32 by 32 sprite of the reel sheet, its tiles 16 apart, one palette of the five.
        icons={name:dict(palette=pal,pixels=hexed(sprite(icons,16*i,4,4))) for i,(name,pal) in enumerate(SLOT_ICONS)},
        clefairy=dict(palette=pals('sClefairy_Pal',1)[0],frames=[hexed(sprite(clef,16*f,4,4)) for f in range(SLOT_CLEFAIRY_FRAMES)]),
        # A digit is an 8 by 16 sprite, two tiles each, 0 to 9.
        digits=dict(palette=pals('sDigits_Pal',1)[0],digits=[hexed(sprite(digits,2*d,1,2)) for d in range(10)]),
        bg=dict(palettes=pals('sBg_Pal',5),tiles=[hexed(t) for t in bg_tiles],tilemap=list(bg_map),match_lines=pals('sBgPal_MatchLines',1)[0],
            payout_lights=pals('sBgPal_PayoutLight',3),button_pressed=[hexed(t) for t in buttons]),
        # The COMBOS window: its own 32 by 20 tilemap, drawn with the three palettes loaded as BG palettes 7 to 9.
        combos=dict(palettes=pals('sCombosWindow_Pal',3),tiles=[hexed(t) for t in combos_tiles],tilemap=list(combos_map)))

def main():
    rom=(ROOT/'rom/firered_usa.gba').read_bytes()  # the player's own file, copied here by Setup (BL-2990)
    assert hashlib.sha1(rom).hexdigest() in ('41cb23d8dccc8ebd7c649cd8fbb58eeace6e2fdc','dd5945db9b930750cb39d00c84da8571feebf417')  # also accept USA Rev 1
    SYMBOLS='firered_rev1.tsv' if hashlib.sha1(rom).hexdigest()=='dd5945db9b930750cb39d00c84da8571feebf417' else 'firered.tsv'  # Rev 1 addresses differ
    symbols={}
    every={}
    for line in (ROOT/'data/symbols'/SYMBOLS).read_text().splitlines():
        f=line.split('\t')
        if len(f)>=3 and not line.startswith('#'):
            symbols[f[-1]]=int(f[0],16)-0x08000000
            every.setdefault(f[-1],[]).append(int(f[0],16)-0x08000000)
    out=ROOT/'assets/battle';out.mkdir(parents=True,exist_ok=True)
    records=[]
    for name,species,table in [
        ('charmander',4,'gMonBackPicTable'),
        ('squirtle',7,'gMonFrontPicTable'),
        ('bulbasaur',1,'gMonBackPicTable'),
        ('charmander_front',4,'gMonFrontPicTable'),
        ('squirtle_back',7,'gMonBackPicTable'),
        ('bulbasaur_front',1,'gMonFrontPicTable'),
        ('pidgey',16,'gMonBackPicTable'),
        ('pidgey_front',16,'gMonFrontPicTable'),
        ('rattata',19,'gMonBackPicTable'),
        ('rattata_front',19,'gMonFrontPicTable')
    ]+[
        # BL-3026: every Kanto kind's front and back picture, named by its species constant as the game looks for
        # them (models::species_key, battle_screen::sprite_path), so no screen falls back to a letter.
        (key+suffix,species,table)
        for key,species in sorted((k[8:].lower(),v) for k,v in json.loads((ROOT/'data/core.json').read_text(encoding='utf-8'))['ids'].items() if k.startswith('SPECIES_') and 1<=v<=151)
        for suffix,table in (('_front','gMonFrontPicTable'),('','gMonBackPicTable'))
        # Squirtle's two came first under other names ('squirtle' is its front, 'squirtle_back' its back).
        if key!='squirtle' and not (key,suffix) in {('charmander',''),('bulbasaur',''),('pidgey',''),('rattata',''),('charmander','_front'),('bulbasaur','_front'),('pidgey','_front'),('rattata','_front')}
    ]:
        ptr=struct.unpack_from('<I',rom,symbols[table]+8*species)[0]-0x08000000
        palptr=struct.unpack_from('<I',rom,symbols['gMonPaletteTable']+8*species)[0]-0x08000000
        tiles=lz(rom,ptr);pal=lz(rom,palptr)
        assert len(tiles)>=2048 and len(pal)==32
        values=struct.unpack('<16H',pal)
        colors=[tuple(((v>>s)&31)*255//31 for s in [0,5,10])+(255 if i else 0,) for i,v in enumerate(values)]
        pixels=bytearray()
        for y in range(64):
            pixels.append(0)
            for x in range(64):
                byte=tiles[((y//8)*8+x//8)*32+(y%8)*4+(x%8)//2]
                pixels.extend(colors[(byte>>(4*(x%2)))&15])
        def chunk(kind,data):return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data))
        png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',64,64,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(pixels))+chunk(b'IEND',b'')
        path=out/(name+'.png');path.write_bytes(png)
        records.append(dict(name=name,species=species,table=table,sprite_pointer=hex(ptr+0x08000000),
            palette_pointer=hex(palptr+0x08000000),source_tiles_sha256=hashlib.sha256(tiles).hexdigest(),
            output_sha256=hashlib.sha256(path.read_bytes()).hexdigest()))
    # The Game Corner's slot machines: one file, read by the screen (src/slot_art.rs).
    slot=slot_machine_art(rom,every)
    slot_path=out/'slot_machine.json';slot_path.write_text(json.dumps(slot,separators=(',',':'))+'\n')
    # BL-3157: every record comes from the player's own file, so the record is untracked (no tracked provenance file).
    (ROOT/'data/rom-check-battle-art.json').write_text(json.dumps(dict(rom_sha1=hashlib.sha1(rom).hexdigest(),sprites=records,
        slot_machine=dict(symbols=slot['symbols'],output_sha256=hashlib.sha256(slot_path.read_bytes()).hexdigest())),indent=2)+'\n')
    print(f'Extracted {len(records)} original battle pictures and the slot machine pictures; transparent native UI art.')

if __name__=='__main__':main()
