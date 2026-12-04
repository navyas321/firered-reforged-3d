"""The battle pictures from the player's own FireRed file: the first ten, then every Kanto kind's front and back."""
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
    def chunk(kind,data):return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data))
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',64,64,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(pixels))+chunk(b'IEND',b'')
    path=out/(name+'.png');path.write_bytes(png)
    records.append(dict(name=name,species=species,table=table,sprite_pointer=hex(ptr+0x08000000),
        palette_pointer=hex(palptr+0x08000000),source_tiles_sha256=hashlib.sha256(tiles).hexdigest(),
        output_sha256=hashlib.sha256(path.read_bytes()).hexdigest()))
# The twelve mails' cards (mail.c ReadMail, DoInitMailView 8-12; sGfxHeaders): what the BAG's USE on a mail shows. FireRed draws two
# backgrounds, BG2 filled with tile 1 and BG1 the mail's own map over it, on the backdrop colour; colour 0 of a tile is clear. The
# card is made here as one 240 x 160 picture, mail_<name>.png, with the two gender colours (sGenderPals, the boy's) in slots 10 and 11.
mails=[]
for mail in ('orange','harbor','glitter','mech','wood','wave','bead','shadow','tropic','dream','fab','retro'):
    start=symbols[f'gFile_graphics_mail_{mail}_palette_pal']
    pal=list(struct.unpack('<16H',rom[start:start+32]))
    pal[10]=13|22<<5|26<<10
    pal[11]=5|13<<5|20<<10
    tiles=lz(symbols[f'gFile_graphics_mail_{mail}_tiles_sheet'])
    tmap=lz(symbols[f'gFile_graphics_mail_{mail}_map_tilemap'])
    if len(tmap)<1280:continue  # not a card (a different file than FireRed's): no picture, and the BAG says its plain line
    rgb=[tuple(((v>>s)&31)*255//31 for s in [0,5,10]) for v in pal]
    card=[[rgb[0]]*240 for _ in range(160)]
    def put(entry,tx,ty):
        index=entry&0x3FF
        if (index+1)*32>len(tiles):return
        for py in range(8):
            for px in range(8):
                sx=7-px if entry&0x400 else px
                sy=7-py if entry&0x800 else py
                byte=tiles[index*32+sy*4+sx//2]
                colour=(byte>>(4*(sx%2)))&15
                if colour:card[ty*8+py][tx*8+px]=rgb[colour]
    for ty in range(20):
        for tx in range(30):
            put(1,tx,ty)
    for ty in range(20):
        for tx in range(30):
            put(struct.unpack_from('<H',tmap,(ty*32+tx)*2)[0],tx,ty)
    pixels=bytearray()
    for row in card:
        pixels.append(0)
        for r,g,b in row:pixels.extend((r,g,b,255))
    def chunk(kind,data):return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data))
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',240,160,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(bytes(pixels)))+chunk(b'IEND',b'')
    path=out/f'mail_{mail}.png';path.write_bytes(png)
    mails.append(dict(name=f'mail_{mail}',source_tiles_sha256=hashlib.sha256(tiles).hexdigest(),output_sha256=hashlib.sha256(png).hexdigest()))
# BL-3157: every record comes from the player's own file, so the record is untracked (no tracked provenance file).
(ROOT/'data/rom-check-battle-art.json').write_text(json.dumps(dict(rom_sha1=hashlib.sha1(rom).hexdigest(),sprites=records,mails=mails),indent=2)+'\n')
print(f'Extracted {len(records)} original battle pictures and {len(mails)} mail cards; transparent native UI art.')
