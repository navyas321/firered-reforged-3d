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
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',240,160,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(bytes(pixels)))+chunk(b'IEND',b'')
    path=out/f'mail_{mail}.png';path.write_bytes(png)
    mails.append(dict(name=f'mail_{mail}',source_tiles_sha256=hashlib.sha256(tiles).hexdigest(),output_sha256=hashlib.sha256(png).hexdigest()))
# ---- town map begin ----------------------------------------------------------------------------------------------------------------
# FireRed's region map (region_map.c), the picture of the TOWN MAP and of FLY's choice (0.15.0 R-8). Its pictures are `static const`
# data of that source, so the symbol map names them (sTopBar_Pal ... sKanto_Tilemap): each is the first of its name at or after
# sTopBar_Pal, where the file's region map data begins. Tiles are 4 bits a pixel, left pixel in the low nibble; tile sheets and
# tilemaps are LZ77, palettes are not. The picture is the map as the game puts it together on BG0 (LoadRegionMapGfx: sRegionMap_Pal
# at the palettes from 0, TintMapEdgesPalette making palette 2, sRegionMap_Gfx's tiles, sKanto_Tilemap's 30 by 20 entries), 240 by
# 160 pixels; the map's own 22 by 15 sections lie at 8 pixels each from (32, 32) (CreateMapCursor: the cursor's centre is
# 8 * x + 36), so the screen draws FireRed's cursor and the player's icon over it; both are 16 by 16 sprites.
TOWN_MAP_SYMBOLS=('sTopBar_Pal','sMapCursor_Pal','sPlayerIcon_RedPal','sPlayerIcon_LeafPal','sRegionMap_Pal','sMapCursor_Gfx',
    'sPlayerIcon_Red','sPlayerIcon_Leaf','sRegionMap_Gfx','sKanto_Tilemap')
TOWN_MAP_WINDOW_SPAN=0x4000   # how far past sTopBar_Pal the file's region map data goes
TOWN_MAP_FILES=('town_map.png','town_map_cursor_0.png','town_map_cursor_1.png','town_map_player_red.png','town_map_player_leaf.png')
def town_map_art(rom,symbols,out):
    """The region map's pictures from the file as PNG files in `out`: `symbols` maps a symbol name to every address (ROM offset)
    it has. Returns the record of them."""
    def lz_data(offset):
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
    lo=min(symbols['sTopBar_Pal'])
    where={}
    for name in TOWN_MAP_SYMBOLS:
        found=[a for a in symbols.get(name,()) if lo<=a<lo+TOWN_MAP_WINDOW_SPAN]
        assert found,f'the symbol map has no {name} in the region map data'
        where[name]=min(found)
    def colour(v,alpha=255):return tuple(((v>>sh)&31)*255//31 for sh in (0,5,10))+(alpha,)
    def pal(name,count):return [list(struct.unpack_from('<16H',rom,where[name]+32*n)) for n in range(count)]
    def darken(values,tint):
        """RegionMap_DarkenPalette (region_map.c 940-956), in whole numbers as the game does."""
        out_values=[]
        for v in values:
            r,g,b=v&31,(v>>5)&31,(v>>10)&31
            r,g,b=[((((c<<8)//100)*tint)>>8) for c in (r,g,b)]
            out_values.append(r|(g<<5)|(b<<10))
        return out_values
    def tiles(data):
        sheet=[]
        for t in range(len(data)//32):
            px=[]
            for byte in data[t*32:t*32+32]:px.extend((byte&15,byte>>4))
            sheet.append(px)
        return sheet
    def png(width,height,rows):
        def ch(kind,data):return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data))
        raw=bytearray()
        for row in rows:
            raw.append(0)
            for px in row:raw.extend(px)
        return b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>2I5B',width,height,8,6,0,0,0))+ch(b'IDAT',zlib.compress(bytes(raw)))+ch(b'IEND',b'')
    # The palettes the map is drawn with: sRegionMap_Pal's five, palette 2 made by TintMapEdgesPalette, the top bar's as 12.
    region=pal('sRegionMap_Pal',5)
    region[2]=darken(region[2],95);region[2][15]=pal('sRegionMap_Pal',5)[2][15]
    palettes={n:region[n] for n in range(5)};palettes[12]=pal('sTopBar_Pal',1)[0]
    sheet=tiles(lz_data(where['sRegionMap_Gfx']))
    layout=struct.unpack('<600H',lz_data(where['sKanto_Tilemap']))
    backdrop=colour(region[0][0])
    image=[[backdrop]*240 for _ in range(160)]
    for i,entry in enumerate(layout):
        tile,hflip,vflip,pn=entry&0x3FF,entry&0x400,entry&0x800,entry>>12
        assert tile<len(sheet) and pn in palettes,f'tilemap entry {i}: tile {tile} of {len(sheet)}, palette {pn}'
        px=sheet[tile]
        for y in range(8):
            for x in range(8):
                v=px[(7-y if vflip else y)*8+(7-x if hflip else x)]
                if v:image[(i//30)*8+y][(i%30)*8+x]=colour(palettes[pn][v])
    def sprite(data,palette,first):
        """A 16 by 16 sprite of four tiles in 1D order, colour 0 clear."""
        t=tiles(data);assert len(t)>=first+4,f'{len(t)} tiles'
        return [[colour(palette[t[first+(y//8)*2+x//8][(y%8)*8+x%8]],255 if t[first+(y//8)*2+x//8][(y%8)*8+x%8] else 0) for x in range(16)] for y in range(16)]
    cursor=lz_data(where['sMapCursor_Gfx']);cpal=pal('sMapCursor_Pal',1)[0]
    pictures={
        'town_map.png':png(240,160,image),
        # The cursor's two frames (sAnim_MapCursor: tiles 0 and 4, 20 frames each).
        'town_map_cursor_0.png':png(16,16,sprite(cursor,cpal,0)),
        'town_map_cursor_1.png':png(16,16,sprite(cursor,cpal,4)),
        'town_map_player_red.png':png(16,16,sprite(lz_data(where['sPlayerIcon_Red']),pal('sPlayerIcon_RedPal',1)[0],0)),
        'town_map_player_leaf.png':png(16,16,sprite(lz_data(where['sPlayerIcon_Leaf']),pal('sPlayerIcon_LeafPal',1)[0],0)),
    }
    assert tuple(pictures)==TOWN_MAP_FILES
    out.mkdir(parents=True,exist_ok=True)
    for name,data in pictures.items():(out/name).write_bytes(data)
    return dict(source='the region map as FireRed draws it',symbols={n:hex(where[n]+0x08000000) for n in TOWN_MAP_SYMBOLS},
        files={n:hashlib.sha256(d).hexdigest() for n,d in pictures.items()})
def town_map_symbols(path):
    """Every address of every name in a symbol table file, as ROM offsets."""
    every={}
    for line in path.read_text().splitlines():
        f=line.split('\t')
        if len(f)>=3 and not line.startswith('#'):every.setdefault(f[-1],[]).append(int(f[0],16)-0x08000000)
    return every
# ---- town map end ------------------------------------------------------------------------------------------------------------------
town_map=town_map_art(rom,town_map_symbols(ROOT/'data/symbols'/SYMBOLS),out)
# BL-3157: every record comes from the player's own file, so the record is untracked (no tracked provenance file).
(ROOT/'data/rom-check-battle-art.json').write_text(json.dumps(dict(rom_sha1=hashlib.sha1(rom).hexdigest(),sprites=records,mails=mails,town_map=town_map),indent=2)+'\n')
print(f'Extracted {len(records)} original battle pictures, {len(mails)} mail cards and the town map; transparent native UI art.')
