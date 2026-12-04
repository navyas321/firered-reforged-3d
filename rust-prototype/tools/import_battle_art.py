"""The battle pictures from the player's own FireRed file: the first ten, then every Kanto kind's front and back, and the Pokemon Tower's GHOST."""
import hashlib, json, struct, zlib
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
rom=(ROOT/'rom/firered_usa.gba').read_bytes()  # the player's own file, copied here by Setup (BL-2990)
assert hashlib.sha1(rom).hexdigest() in ('41cb23d8dccc8ebd7c649cd8fbb58eeace6e2fdc','dd5945db9b930750cb39d00c84da8571feebf417')  # also accept USA Rev 1
SYMBOLS='firered_rev1.tsv' if rom is not None and hashlib.sha1(rom).hexdigest()=='dd5945db9b930750cb39d00c84da8571feebf417' else 'firered.tsv'  # Rev 1 addresses differ
symbols={}
for line in (ROOT/'data/symbols'/SYMBOLS).read_text().splitlines():
    f=line.split('\t')
    if len(f)>=3 and not line.startswith('#'):symbols[f[-1]]=int(f[0],16)-0x08000000
def lz(offset):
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
out=ROOT/'assets/battle';out.mkdir(parents=True,exist_ok=True)
def chunk(kind,data):return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data))
def picture(name,species,table,ptr,palptr):
    """One 64 by 64 picture (4 bits a pixel, its own 16 colours, colour 0 clear) as a PNG file in the folder; its record."""
    tiles=lz(ptr);pal=lz(palptr)
    assert len(tiles)>=2048 and len(pal)==32
    values=struct.unpack('<16H',pal)
    colors=[tuple(((v>>s)&31)*255//31 for s in [0,5,10])+(255 if i else 0,) for i,v in enumerate(values)]
    pixels=bytearray()
    for y in range(64):
        pixels.append(0)
        for x in range(64):
            byte=tiles[((y//8)*8+x//8)*32+(y%8)*4+(x%8)//2]
            pixels.extend(colors[(byte>>(4*(x%2)))&15])
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',64,64,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(pixels))+chunk(b'IEND',b'')
    path=out/(name+'.png');path.write_bytes(png)
    return dict(name=name,species=species,table=table,sprite_pointer=hex(ptr+0x08000000),
        palette_pointer=hex(palptr+0x08000000),source_tiles_sha256=hashlib.sha256(tiles).hexdigest(),
        output_sha256=hashlib.sha256(path.read_bytes()).hexdigest())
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
    records.append(picture(name,species,table,ptr,palptr))
# Recipe 3: FireRed's own picture of the Pokemon Tower's unidentified GHOST (the ghost case of the opponent's picture load,
# DecompressGhostFrontPic): a 64 by 64 picture and its palette, each one compressed block of the file, named by its symbol.
records.append(picture('ghost_front',0,'gGhostFrontPic',symbols['gGhostFrontPic'],symbols['gGhostPalette']))
# BL-3157: every record comes from the player's own file, so the record is untracked (no tracked provenance file).
(ROOT/'data/rom-check-battle-art.json').write_text(json.dumps(dict(rom_sha1=hashlib.sha1(rom).hexdigest(),sprites=records),indent=2)+'\n')
print(f'Extracted {len(records)} original battle pictures; transparent native UI art.')
