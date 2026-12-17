"""The battle pictures from the player's own FireRed file: the first ten, then every kind's (1 to 386) front and back in normal and shiny colours and its party icon, and the Pokemon Tower's GHOST;
the twelve mails' cards; the Game Corner's slot machine pictures (assets/battle/slot_machine.json), as FireRed's own slot machine screen draws
them; and the town map."""
import hashlib, json, os, struct, sys, zlib
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent / 'letsgo'))
import game_data  # noqa: E402
try:
    import numpy as np
except ImportError:   # the pictures are then made pixel by pixel, as before (the files are the same)
    np=None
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
                if back>len(data):raise IndexError('bytearray index out of range')
                # The copy reads what it has just written when it reaches back less than its length: the last `back` bytes, over and over.
                data+=(data[-back:]*(length//back+1))[:length]
            else:data.append(rom[offset]);offset+=1
    return bytes(data[:size])

def chunk(kind,data):return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data))
def pixel_tables(width,height,byte_of):
    """(the byte of the tile data each pixel is read from, the shift of its nibble), as arrays of height by width: the rule of the loops they
    replace, `byte_of(x,y)` the byte's place and the low nibble for an even x."""
    place=np.array([[byte_of(x,y) for x in range(width)] for y in range(height)],dtype=np.int64)
    shift=np.array([[4*(x%2) for x in range(width)] for y in range(height)],dtype=np.uint8)
    return place,shift
def pixel_rows(tiles,colors,place,shift):
    """The PNG's rows of a picture, each a filter byte 0 and its pixels as four bytes: what the pixel loops made, in one step."""
    index=(np.frombuffer(tiles,dtype=np.uint8)[place]>>shift)&15
    pixels=np.asarray(colors,dtype=np.uint8)[index]
    rows=np.zeros((place.shape[0],1+4*place.shape[1]),dtype=np.uint8)
    rows[:,1:]=pixels.reshape(place.shape[0],-1)
    return rows.tobytes()
if np is not None:
    PICTURE_BYTE,PICTURE_SHIFT=pixel_tables(64,64,lambda x,y:((y//8)*8+x//8)*32+(y%8)*4+(x%8)//2)
    ICON_BYTE,ICON_SHIFT=pixel_tables(32,64,lambda x,y:((y%32//8)*4+x//8+(y//32)*16)*32+(y%8)*4+(x%8)//2)
def picture(rom,out,name,species,table,ptr,palptr,frame=0,palette=0):
    """One 64 by 64 picture (4 bits a pixel, its own 16 colours, colour 0 clear) as a PNG file in the folder; its record. `frame` is the
    picture's place in its sheet (2048 bytes each) and `palette` its 16 colours' place in the palette block (32 bytes each): a kind
    with forms keeps them in a row (CASTFORM's four looks, DEOXYS's two Formes: `forms_art`); every other kind's are the first."""
    tiles=lz(rom,ptr);pal=lz(rom,palptr)
    assert len(tiles)>=2048*(frame+1) and len(pal)>=32*(palette+1) and len(pal)%32==0,(name,len(tiles),len(pal))
    tiles=tiles[2048*frame:2048*(frame+1)];pal=pal[32*palette:32*(palette+1)]
    values=struct.unpack('<16H',pal)
    colors=[tuple(((v>>s)&31)*255//31 for s in [0,5,10])+(255 if i else 0,) for i,v in enumerate(values)]
    pixels=pixel_rows(tiles,colors,PICTURE_BYTE,PICTURE_SHIFT) if np is not None else bytearray()
    if np is None:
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
def egg_card_icon(rom,out,symbols):
    """FireRed's egg icon (gMonIcon_Egg, the party menu's picture of an egg): the first of its two 32 by 32 frames as egg_card_icon.png, in the
    16 colours gMonIconPaletteIndices names for SPECIES_EGG (412) in gMonIconPalettes. Tiles are raw 4 bits a pixel, 4 by 4 tiles."""
    start=symbols['gMonIcon_Egg'];tiles=rom[start:start+0x400]
    index=rom[symbols['gMonIconPaletteIndices']+412]
    values=struct.unpack_from('<16H',rom,symbols['gMonIconPalettes']+32*index)
    colors=[tuple(((v>>s)&31)*255//31 for s in [0,5,10])+(255 if i else 0,) for i,v in enumerate(values)]
    pixels=bytearray()
    for y in range(32):
        pixels.append(0)
        for x in range(32):
            byte=tiles[((y//8)*4+x//8)*32+(y%8)*4+(x%8)//2]
            pixels.extend(colors[(byte>>(4*(x%2)))&15])
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',32,32,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(pixels))+chunk(b'IEND',b'')
    path=out/'egg_card_icon.png';path.write_bytes(png)
    return dict(name='egg_card_icon',species=412,table='gMonIconTable',sprite_pointer=hex(start+0x08000000),palette_index=index,
        source_tiles_sha256=hashlib.sha256(tiles).hexdigest(),output_sha256=hashlib.sha256(path.read_bytes()).hexdigest())
# ---- species art begin ------------------------------------------------------------------------------------------------------------
# Every kind's pictures (0.21.0, PIC-152-386 and ICON-1-386). FireRed's tables are indexed by its species NUMBER (not the National number): the
# 386 kinds are numbers 1 to 251 and 277 to 411 (252 to 276 are the old UNOWN stand-ins and are not kinds). All of it is read from the
# player's own file that Setup copies to rom/ and from the symbol map Setup ships (data/symbols); nothing else is read.
# Files, named by the kind's key (models::species_key, battle_screen::sprite_path), in assets/battle:
#   <key>_front.png, <key>.png (back), <key>_front_shiny.png, <key>_shiny.png: 64 by 64, as the game draws them;
#   <key>_icon.png: the party icon, 32 wide and 64 high: the two frames (the first on top), the palette the icon table's index names.
LEGACY_NAMES={('charmander',''):'charmander',('bulbasaur',''):'bulbasaur',('pidgey',''):'pidgey',('rattata',''):'rattata',
    ('charmander','_front'):'charmander_front',('bulbasaur','_front'):'bulbasaur_front',('pidgey','_front'):'pidgey_front',('rattata','_front'):'rattata_front'}
FIRST_TEN=[('charmander',4,'gMonBackPicTable'),('squirtle',7,'gMonFrontPicTable'),('bulbasaur',1,'gMonBackPicTable'),('charmander_front',4,'gMonFrontPicTable'),
    ('squirtle_back',7,'gMonBackPicTable'),('bulbasaur_front',1,'gMonFrontPicTable'),('pidgey',16,'gMonBackPicTable'),('pidgey_front',16,'gMonFrontPicTable'),
    ('rattata',19,'gMonBackPicTable'),('rattata_front',19,'gMonFrontPicTable')]
def kinds_of(ids):
    """The 386 kinds as (key, species number), sorted by number, from core.json's `ids`: numbers 1 to 251 and 277 to 411."""
    out=sorted((v,k[8:].lower()) for k,v in ids.items() if k.startswith('SPECIES_') and (1<=v<=251 or 277<=v<=411))
    assert len(out)==386,len(out)
    return [(k,v) for v,k in out]
def species_art(rom,symbols,out,kinds,first_ten=True):
    """The pictures and icons of `kinds` ((key, number) pairs) as files in `out` (the first ten's too, unless `first_ten` is False);
    the records of the pictures (the icons' too)."""
    records=[]
    def pointer(table,species,stride):return struct.unpack_from('<I',rom,symbols[table]+stride*species)[0]-0x08000000
    def attempt(name,make):
        # One picture that cannot be read never fails Setup: it is left out with a line, and the game draws what it drew before.
        try:records.append(make())
        except (AssertionError,IndexError,KeyError,ValueError,struct.error) as e:
            print(f'Skipped {name}: {type(e).__name__} {e}')
    for name,species,table in FIRST_TEN if first_ten else ():
        attempt(name,lambda:picture(rom,out,name,species,table,pointer(table,species,8),pointer('gMonPaletteTable',species,8)))
    for key,species in kinds:
        palptr,shinyptr=pointer('gMonPaletteTable',species,8),pointer('gMonShinyPaletteTable',species,8)
        for suffix,table in (('_front','gMonFrontPicTable'),('','gMonBackPicTable')):
            ptr=pointer(table,species,8)
            # The first ten's names came first (and 'squirtle' is its front, 'squirtle_back' its back).
            if key!='squirtle' and (key,suffix) not in LEGACY_NAMES:
                attempt(key+suffix,lambda:picture(rom,out,key+suffix,species,table,ptr,palptr))
            attempt(key+suffix+'_shiny',lambda:picture(rom,out,key+suffix+'_shiny',species,table,ptr,shinyptr))
        attempt(key+'_icon',lambda:mon_icon(rom,out,key+'_icon',species,symbols))
    return records
# FireRed's own forms (src/fr_forms.rs), each drawn as FireRed draws it, under the key the game asks for (fr_forms: unown::key,
# castform::Look::key, deoxys::KEY), with the same five files as a kind (front, back, shiny front, shiny back; icons below):
#   UNOWN's letters B to Z, ! and ?: species numbers 413 to 439 (SPECIES_UNOWN_B = NUM_SPECIES + 1 to SPECIES_UNOWN_QMARK = NUM_SPECIES + 27,
#     include/constants/species.h 425-451), each with its own pictures, palettes and party icon in the same tables (LoadSpecialPokePic,
#     decompress.c 85-97; gMonIconTable, pokemon_icon.c 442-468). The letter A is UNOWN's own (`unown`).
#   CASTFORM's sunny, rainy and snowy looks: its picture sheets are the four looks' pictures in a row (normal, sunny, rainy, snowy:
#     graphics_file_rules.mk 29-39) and its palette blocks the four looks' palettes in the same order (40-44); a battle shows look n with
#     frame n (StartSpriteAnim(..., gBattleMonForms), battle_controller_opponent.c 1078; battle_anim_effects_3.c 2264) and palette n
#     (castformPalette[gBattleMonForms], battle_gfx_sfx_util.c 354-359). Its party icon is the kind's (one icon, CASTFORM's).
#   DEOXYS's ATTACK Forme: its sheets hold the Normal Forme, then the ATTACK Forme, and FireRed draws the second (DuplicateDeoxysTiles copies
#     it over the first, decompress.c 108-112). The plain `deoxys` files keep the first, the Normal Forme. Its party icon is the kind's.
# (the letter's key word, its SPECIES_UNOWN_ constant's end)
UNOWN_LETTERS=[(chr(c),chr(c).upper()) for c in range(ord('b'),ord('z')+1)]+[('exclamation','EMARK'),('question','QMARK')]
CASTFORM_LOOKS=('sunny','rainy','snowy')
def forms_of(ids):
    """FireRed's forms as (key, species number, frame, palette, icon species or None), from core.json's `ids`: UNOWN's 27 letters, CASTFORM's
    three looks, DEOXYS's ATTACK Forme."""
    out=[(f'unown_{word}',ids[f'SPECIES_UNOWN_{end}'],0,0,ids[f'SPECIES_UNOWN_{end}']) for word,end in UNOWN_LETTERS]
    out+=[(f'castform_{look}',ids['SPECIES_CASTFORM'],i,i,None) for i,look in enumerate(CASTFORM_LOOKS,1)]
    out.append(('deoxys_attack',ids['SPECIES_DEOXYS'],1,0,None))
    return out
def forms_art(rom,symbols,out,forms):
    """The pictures of `forms` (forms_of's rows) as files in `out`, and the letters' icons; their records."""
    records=[]
    def pointer(table,species,stride):return struct.unpack_from('<I',rom,symbols[table]+stride*species)[0]-0x08000000
    for key,species,frame,palette,icon in forms:
        palptr,shinyptr=pointer('gMonPaletteTable',species,8),pointer('gMonShinyPaletteTable',species,8)
        for suffix,table in (('_front','gMonFrontPicTable'),('','gMonBackPicTable')):
            ptr=pointer(table,species,8)
            records.append(picture(rom,out,key+suffix,species,table,ptr,palptr,frame,palette))
            records.append(picture(rom,out,key+suffix+'_shiny',species,table,ptr,shinyptr,frame,palette))
        if icon is not None:
            records.append(mon_icon(rom,out,key+'_icon',icon,symbols))
    return records
def species_chunk(job):
    """One process's share of the kinds (species_art over `kinds`, the first ten left to the caller): the file is read here."""
    rom_path,symbols,out,kinds=job
    return species_art(Path(rom_path).read_bytes(),symbols,Path(out),kinds,first_ten=False)
def species_art_pooled(rom_path,rom,symbols,out,kinds):
    """species_art made by every core but one (FR3D_IMPORT_WORKERS=1: by this one): the kinds in shares, each kind's files its own, the records
    joined in the kinds' own order, so the files and the records are those of one core."""
    # par lives in tools/letsgo, and its folder stays on sys.path while the pool runs: a worker process starts with this process's sys.path
    # and imports par by name to unpickle its work. Run by a system Python (12-09, #775's rule-19 run on 3.10), the folder taken off before
    # the pool started left every worker dead at start ("No module named 'par'") and this import waiting at no CPU. (Setup's embedded
    # Python lists the folder in its ._pth, make_payload.py, so Setup's stage was not hit by this.)
    letsgo=str(Path(__file__).resolve().parent/'letsgo')
    sys.path.insert(0,letsgo)
    try:
        import par
        n=par.workers(len(kinds))
        records=species_art(rom,symbols,out,[],first_ten=True)
        if n<=1:return records+species_art(rom,symbols,out,kinds,first_ten=False)
        step=max(1,-(-len(kinds)//(n*4)))
        shares=[(str(rom_path),symbols,str(out),kinds[i:i+step]) for i in range(0,len(kinds),step)]
        for part in par.run_ordered(species_chunk,shares,n):records.extend(part)
        return records
    finally:
        sys.path.remove(letsgo)
def icon_png(tiles,palette):
    """A 32 by 64 PNG of an icon sheet: two frames of 32 by 32 (4 by 4 tiles in a sprite's order, 4 bits a pixel, colour 0 clear), the first on top."""
    assert len(tiles)>=0x400 and len(palette)==16
    colors=[tuple(((v>>s)&31)*255//31 for s in [0,5,10])+(255 if i else 0,) for i,v in enumerate(palette)]
    pixels=bytearray()
    if np is not None:pixels=pixel_rows(tiles,colors,ICON_BYTE,ICON_SHIFT)
    else:
        for y in range(64):
            pixels.append(0)
            for x in range(32):
                frame,fy=divmod(y,32)
                tile=frame*16+(fy//8)*4+x//8
                byte=tiles[tile*32+(fy%8)*4+(x%8)//2]
                pixels.extend(colors[(byte>>(4*(x%2)))&15])
    return b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',32,64,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(bytes(pixels)))+chunk(b'IEND',b'')
def mon_icon(rom,out,name,species,symbols):
    """One kind's party icon (gMonIconTable's sheet, the colours gMonIconPaletteIndices names in gMonIconPalettes) as `name`.png; its record."""
    start=struct.unpack_from('<I',rom,symbols['gMonIconTable']+4*species)[0]-0x08000000
    index=rom[symbols['gMonIconPaletteIndices']+species]
    assert index<3,(name,index)
    pstart=symbols['gMonIconPalettes']+32*index
    tiles=rom[start:start+0x400]
    png=icon_png(tiles,list(struct.unpack('<16H',rom[pstart:pstart+32])))
    path=out/(name+'.png');path.write_bytes(png)
    return dict(name=name,species=species,table='gMonIconTable',sprite_pointer=hex(start+0x08000000),palette_index=index,
        source_tiles_sha256=hashlib.sha256(tiles).hexdigest(),output_sha256=hashlib.sha256(png).hexdigest())
def egg_icon(rom,out,symbols):
    """FireRed's egg icon (SPECIES_EGG's, number 412, in the same table), as egg_icon.png: the party menu's picture of an egg."""
    return mon_icon(rom,out,'egg_icon',412,symbols)
# ---- species art end --------------------------------------------------------------------------------------------------------------
# ---- town map begin ----------------------------------------------------------------------------------------------------------------
# FireRed's region map (region_map.c), the picture of the TOWN MAP and of FLY's choice (0.15.0 R-8). Its pictures are `static const`
# data of that source, so the symbol map names them (sTopBar_Pal ... sKanto_Tilemap): each is the first of its name at or after
# sTopBar_Pal, where the file's region map data begins. Tiles are 4 bits a pixel, left pixel in the low nibble; tile sheets and
# tilemaps are LZ77, palettes are not. The picture is the map as the game puts it together on BG0 (LoadRegionMapGfx: sRegionMap_Pal
# at the palettes from 0, TintMapEdgesPalette making palette 2, sRegionMap_Gfx's tiles, sKanto_Tilemap's 30 by 20 entries), 240 by
# 160 pixels; the map's own 22 by 15 sections lie at 8 pixels each from (32, 32) (CreateMapCursor: the cursor's centre is
# 8 * x + 36), so the screen draws FireRed's cursor, the player's icon and (on FLY's map) the fly icons over it; all are 16 by 16 sprites.
TOWN_MAP_SYMBOLS=('sTopBar_Pal','sMapCursor_Pal','sPlayerIcon_RedPal','sPlayerIcon_LeafPal','sMiscIcon_Pal','sRegionMap_Pal','sMapCursor_Gfx',
    'sPlayerIcon_Red','sPlayerIcon_Leaf','sRegionMap_Gfx','sKanto_Tilemap','sFlyIcon')
TOWN_MAP_WINDOW_SPAN=0x4000   # how far past sTopBar_Pal the file's region map data goes
TOWN_MAP_FILES=('town_map.png','town_map_cursor_0.png','town_map_cursor_1.png','town_map_player_red.png','town_map_player_leaf.png',
    'town_map_fly_0.png','town_map_fly_1.png')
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
        # The FLY map's destination icon (CreateFlyIcons; sFlyIcon with sMiscIcon_Pal): sAnim_FlyIcon shows tile 0 for 30 frames, tile 4 for 60.
        'town_map_fly_0.png':png(16,16,sprite(lz_data(where['sFlyIcon']),pal('sMiscIcon_Pal',1)[0],0)),
        'town_map_fly_1.png':png(16,16,sprite(lz_data(where['sFlyIcon']),pal('sMiscIcon_Pal',1)[0],4)),
    }
    assert tuple(pictures)==TOWN_MAP_FILES
    out.mkdir(parents=True,exist_ok=True)
    for name,data in pictures.items():(out/name).write_bytes(data)
    return dict(source='the region map as FireRed draws it',symbols={n:hex(where[n]+0x08000000) for n in TOWN_MAP_SYMBOLS},
        files={n:hashlib.sha256(d).hexdigest() for n,d in pictures.items()})
class Symbols(dict):
    """name -> every address (ROM offset) it has; `sizes` holds (name, address) -> the size the table gives it, in bytes."""
    def __init__(self,*a):
        super().__init__(*a)
        self.sizes={}
def town_map_symbols(path):
    """Every address of every name in a symbol table file, as ROM offsets, with each one's size."""
    every=Symbols()
    for line in path.read_text().splitlines():
        f=line.split('\t')
        if len(f)>=3 and not line.startswith('#'):
            at=int(f[0],16)-0x08000000
            every.setdefault(f[-1],[]).append(at)
            every.sizes[(f[-1],at)]=int(f[1],16)
    return every
# ---- town map end ------------------------------------------------------------------------------------------------------------------
# ---- weather fog (field_weather_effects.c FogHorizontal_*, field_weather.c) ----------------------------------------------------------
# FOG_HORIZONTAL's picture: one 64 by 64 sprite sheet (gWeatherFogHorizontalTiles, 0x800 bytes of 4 bit tiles in 1D order, left pixel in the
# low nibble, not compressed) in the weather palette (gDefaultWeatherSpritePalette, colour 0 clear). The picture is FireRed's own colours, opaque
# where the sheet has a colour and clear where it has none; the screen blends it (BLDALPHA, weather_screen.rs) over the 5 by 4 lattice of the 20 sprites.
FOG_FILE='weather_fog_horizontal.png'
FOG_SYMBOLS=('gWeatherFogHorizontalTiles','gDefaultWeatherSpritePalette')
def weather_fog_art(rom,symbols,out):
    """The fog's picture as a PNG file in `out`: `symbols` maps a symbol name to every address (ROM offset) it has. Returns the record."""
    where={}
    for name in FOG_SYMBOLS:
        found=symbols.get(name,())
        assert len(found)==1,f'the symbol map has {len(found)} of {name}, not one'
        where[name]=found[0]
    palette=struct.unpack_from('<16H',rom,where['gDefaultWeatherSpritePalette'])
    data=rom[where['gWeatherFogHorizontalTiles']:where['gWeatherFogHorizontalTiles']+0x800]
    assert len(data)==0x800
    def colour(v):
        return tuple(((v>>sh)&31)*255//31 for sh in (0,5,10))
    raw=bytearray()
    for y in range(64):
        raw.append(0)
        for x in range(64):
            tile=(y//8)*8+x//8
            byte=data[tile*32+(y%8)*4+(x%8)//2]
            v=(byte>>4) if (x%8)&1 else byte&15
            raw.extend(colour(palette[v])+(255,) if v else (0,0,0,0))
    def ch(kind,body):return struct.pack('>I',len(body))+kind+body+struct.pack('>I',zlib.crc32(kind+body))
    png=b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>2I5B',64,64,8,6,0,0,0))+ch(b'IDAT',zlib.compress(bytes(raw)))+ch(b'IEND',b'')
    out.mkdir(parents=True,exist_ok=True)
    (out/FOG_FILE).write_bytes(png)
    return dict(source='the horizontal fog as FireRed draws it',symbols={n:hex(where[n]+0x08000000) for n in FOG_SYMBOLS},sha256=hashlib.sha256(png).hexdigest())
# ---- weather fog end ---------------------------------------------------------------------------------------------------------------
# ---- diploma begin (diploma.c; D-1133: the diploma's picture) ------------------------------------------------------------------------
# The DIPLOMA screen's picture: sDiplomaGfx (4 bit tiles, LZ77), sDiplomaTilemap (LZ77, a 64 by 32 background as two 32 by 32 screen blocks) and
# sDiplomaPal (two palettes of 16), each a static of diploma.c. The Kanto diploma is the first block; with the National POKeDEX complete
# (HasAllMons) FireRed scrolls the background 0x100 pixels, to the second (DiplomaInitScreen). Each block is made as one 240 by 160 picture
# on the backdrop colour (palette 0's first), colour 0 of a tile clear; the words are the screen's (src/diploma_screen.rs), as FireRed's text window is over it.
DIPLOMA_SYMBOLS=('sDiplomaGfx','sDiplomaTilemap','sDiplomaPal')
DIPLOMA_FILES=('diploma_kanto.png','diploma_national.png')
def diploma_art(rom,symbols,out):
    """The diploma's two pictures as PNG files in `out`: `symbols` maps a symbol name to every address (ROM offset) it has. Returns the record."""
    def lz_data(offset):
        assert rom[offset]==0x10,f'{offset:#x} is not LZ77 data'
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
    where={}
    for name in DIPLOMA_SYMBOLS:
        found=symbols.get(name,())
        assert len(found)==1,f'the symbol map has {len(found)} of {name}, not one'
        where[name]=found[0]
    tiles=lz_data(where['sDiplomaGfx'])
    tmap=lz_data(where['sDiplomaTilemap'])
    assert len(tmap)==0x1000,f'the diploma tilemap is {len(tmap)} bytes, not 4096'
    palette=struct.unpack_from('<32H',rom,where['sDiplomaPal'])
    def colour(v):return tuple(((v>>sh)&31)*255//31 for sh in (0,5,10))
    def ch(kind,body):return struct.pack('>I',len(body))+kind+body+struct.pack('>I',zlib.crc32(kind+body))
    pictures={}
    for page,name in enumerate(DIPLOMA_FILES):
        card=[[colour(palette[0])]*240 for _ in range(160)]
        for ty in range(20):
            for tx in range(30):
                entry=struct.unpack_from('<H',tmap,(page*1024+ty*32+tx)*2)[0]
                index,hflip,vflip,pn=entry&0x3FF,entry&0x400,entry&0x800,entry>>12
                assert (index+1)*32<=len(tiles) and pn<2,f'diploma tilemap entry ({tx}, {ty}) of page {page}: tile {index} of {len(tiles)//32}, palette {pn}'
                for py in range(8):
                    for px in range(8):
                        sx=7-px if hflip else px
                        sy=7-py if vflip else py
                        byte=tiles[index*32+sy*4+sx//2]
                        v=(byte>>(4*(sx%2)))&15
                        if v:card[ty*8+py][tx*8+px]=colour(palette[pn*16+v])
        raw=bytearray()
        for row in card:
            raw.append(0)
            for r,g,b in row:raw.extend((r,g,b,255))
        pictures[name]=b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>2I5B',240,160,8,6,0,0,0))+ch(b'IDAT',zlib.compress(bytes(raw)))+ch(b'IEND',b'')
    out.mkdir(parents=True,exist_ok=True)
    for name,data in pictures.items():(out/name).write_bytes(data)
    return dict(source='the diploma as FireRed draws it',symbols={n:hex(where[n]+0x08000000) for n in DIPLOMA_SYMBOLS},
        files={n:hashlib.sha256(d).hexdigest() for n,d in pictures.items()})
# ---- diploma end -------------------------------------------------------------------------------------------------------------------

# ---- area map begin
# ---- the POKeDEX's area map (pokedex_screen.c DexScreen_DrawMonAreaPage, pokedex_area_markers.c) ---------------------------------------------------
# The area screen draws Kanto's map (12 by 9 tiles) and the seven islands' (4 by 3, or 4 by 4 tiles) as windows over BG2, and marks where a kind lives
# with markers: sprites of the object window (the shapes of sMarkerTiles' 37 tiles) through which BG1, one red tile (tile 15 of the Pokedex's own
# tiles, one colour of the file's palette), shows, blended 12/16 over 8/16 of the map. All of it is the player's own file's: the maps' tiles (4 bits a pixel, LZ77) with
# the Pokedex palette (sKantoDexPalette, palette 0), the 37 marker tiles (the sMarkerTiles that CreatePokedexAreaMarkers loads), and the 88 by 16 ellipse behind
# "AREA UNKNOWN" (sBlitTiles_WideEllipse, not compressed). Pictures are PNG; the markers' sheet is one column of 37 tiles, a clear pixel where the shape
# has none.
AREA_MAPS=(('kanto','sTilemap_AreaMap_Kanto',12,9),('island_1','sTilemap_AreaMap_OneIsland',4,3),('island_2','sTilemap_AreaMap_TwoIsland',4,3),
    ('island_3','sTilemap_AreaMap_ThreeIsland',4,3),('island_4','sTilemap_AreaMap_FourIsland',4,4),('island_5','sTilemap_AreaMap_FiveIsland',4,4),
    ('island_6','sTilemap_AreaMap_SixIsland',4,4),('island_7','sTilemap_AreaMap_SevenIsland',4,4))
AREA_FILES=tuple(f'pokedex_area_{n}.png' for n,*_ in AREA_MAPS)+('pokedex_area_markers.png','pokedex_area_unknown.png','pokedex_area_colours.png')
AREA_MARKER_TILES=37
AREA_RED_TILE=15   # the BG1 tile the markers show through (CreatePokedexAreaMarkers fills BG1 with tile 15 of sKantoDexTiles): one colour, read from it
def pokedex_area_art(rom,symbols,out):
    """The area screen's pictures as PNG files in `out`; `symbols` maps a symbol name to every address (ROM offset) it has. Returns the record."""
    def one(name):
        assert len(symbols.get(name,()))==1,f'the symbol map has not exactly one {name}'
        return symbols[name][0]
    palette=[list(struct.unpack_from('<16H',rom,one('sKantoDexPalette')))][0]
    def colour(v,alpha=255):return bytes([((v>>sh)&31)*255//31 for sh in (0,5,10)]+[alpha])
    def tiles(data):
        sheet=[]
        for t in range(len(data)//32):
            px=[]
            for byte in data[t*32:t*32+32]:px.extend((byte&15,byte>>4))
            sheet.append(px)
        return sheet
    def png(width,height,rows):
        raw=bytearray()
        for row in rows:raw.append(0);raw.extend(row)
        return b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',width,height,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(bytes(raw)))+chunk(b'IEND',b'')
    def window(sheet,wide,high,key=False):
        """The tiles of a window in the order its tilemap puts them (row by row), as rows of RGBA bytes; colour 0 is the palette's own first colour, or clear
        when `key` (a blit with colour key 0 leaves those pixels as they were)."""
        assert len(sheet)==wide*high,f'{len(sheet)} tiles for {wide} by {high}'
        return [b''.join(colour(palette[sheet[(y//8)*wide+x//8][(y%8)*8+x%8]],0 if key and sheet[(y//8)*wide+x//8][(y%8)*8+x%8]==0 else 255) for x in range(wide*8)) for y in range(high*8)]
    pictures={}
    for name,symbol,wide,high in AREA_MAPS:
        pictures[f'pokedex_area_{name}.png']=png(wide*8,high*8,window(tiles(lz(rom,one(symbol))),wide,high))
    # The marker tiles: the sMarkerTiles CreatePokedexAreaMarkers loads is the one its own literal pool points at.
    pool=one('CreatePokedexAreaMarkers')
    size=getattr(symbols,'sizes',{}).get(('CreatePokedexAreaMarkers',pool))
    assert size,'the symbol map gives no size for CreatePokedexAreaMarkers'     # the function's own size from the symbol map, not a count kept here
    words={struct.unpack_from('<I',rom,a)[0]-0x08000000 for a in range(pool,pool+size-3,2)}
    found=[a for a in symbols.get('sMarkerTiles',()) if a in words]
    assert len(found)==1,'sMarkerTiles is not in the literal pool of CreatePokedexAreaMarkers'
    marks=tiles(lz(rom,found[0]));assert len(marks)==AREA_MARKER_TILES,f'{len(marks)} marker tiles'
    pictures['pokedex_area_markers.png']=png(8,8*AREA_MARKER_TILES,[b''.join(bytes([255,255,255,255 if marks[t][y*8+x] else 0]) for x in range(8)) for t in range(AREA_MARKER_TILES) for y in range(8)])
    # "AREA UNKNOWN"'s ellipse (BlitBitmapRectToWindow: window.c 321-334 passes colour key 0, so its colour 0 pixels are not blitted): 88 by 16 pixels, 11 by 2 tiles.
    ellipse=tiles(rom[one('sBlitTiles_WideEllipse'):one('sBlitTiles_WideEllipse')+0x2C0])
    pictures['pokedex_area_unknown.png']=png(88,16,window(ellipse,11,2,True))
    # The two colours the screen needs besides the pictures: the red of the BG1 tile the markers show through (tile 15, one colour), and what a marker past a
    # map window's edge is blended over: BG3, which DexScreen_DrawMonAreaPage fills with tile 1 everywhere (pokedex_screen.c 928) and frames at tile
    # rows 2 to 17 with tile 1 inside (3000-3019: interior rows 3 to 16, the bottom edge row 17 is tile 5 flipped vertically), from sKantoDexTiles
    # under BG palette 0 (sKantoDexPalette, 927). A marker reaches only the interior (ROUTE_25's top rows) and the bottom edge's first two rows
    # (the Tanoby chambers'), so the layer under it is tile 1 and tile 5's last two rows: read from the file, and asserted to be one colour.
    bg=tiles(lz(rom,one('sKantoDexTiles')))
    reds={bg[AREA_RED_TILE][i] for i in range(64)}
    assert len(reds)==1,f'BG1 tile {AREA_RED_TILE}, the one the markers show through, is not one colour: {sorted(reds)}'
    red=reds.pop()
    under={bg[1][i] for i in range(64)}|{bg[5][y*8+x] for y in (6,7) for x in range(8)}
    assert len(under)==1,f'the layer under the markers is not one colour: {sorted(under)}'
    pictures['pokedex_area_colours.png']=png(2,1,[colour(palette[red])+colour(palette[(back:=under.pop())])])
    assert tuple(pictures)==AREA_FILES
    out.mkdir(parents=True,exist_ok=True)
    for name,data in pictures.items():(out/name).write_bytes(data)
    return dict(source='the POKeDEX area map as FireRed draws it',red=[c for c in colour(palette[red])[:3]],backdrop=[c for c in colour(palette[back])[:3]],
        files={n:hashlib.sha256(d).hexdigest() for n,d in pictures.items()})
# ---- area map end ------------------------------------------------------------------------------------------------------------------------------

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
    # BL-3026 and 0.21.0 (PIC-152-386, ICON-1-386): every kind's front and back picture in its normal and shiny colours, and its party icon.
    ids=json.loads(Path(game_data.data_file('core.json',ROOT)).read_text(encoding='utf-8'))['ids']
    records.extend(species_art_pooled(ROOT/'rom/firered_usa.gba',rom,symbols,out,kinds_of(ids)))
    # battle-152-plus-pictures-census: FireRed's own forms (UNOWN's letters, CASTFORM's looks, DEOXYS's ATTACK Forme), each under its key.
    records.extend(forms_art(rom,symbols,out,forms_of(ids)))
    # Recipe 4: FireRed's own picture of the Pokemon Tower's unidentified GHOST (the ghost case of the opponent's picture load,
    # DecompressGhostFrontPic): a 64 by 64 picture and its palette, each one compressed block of the file, named by its symbol.
    records.append(picture(rom,out,'ghost_front',0,'gGhostFrontPic',symbols['gGhostFrontPic'],symbols['gGhostPalette']))
    # BR-9: FireRed's egg, in the party menu and the summary: its front picture (SPECIES_EGG's entry of gMonFrontPicTable, gMonFrontPic_Egg with
    # gMonPalette_Egg) and its icon, named egg_front and egg_card_icon as `battle_screen::sprite_path` and `portraits` look for them.
    records.append(picture(rom,out,'egg_front',412,'gMonFrontPic_Egg',symbols['gMonFrontPic_Egg'],symbols['gMonPalette_Egg']))
    records.append(egg_card_icon(rom,out,symbols))
    # The egg's party icon (the egg itself and its hatch are breeding's, 0.22.0): egg_icon.png, as `portraits` and the party screen look for it.
    records.append(egg_icon(rom,out,symbols))
    # The twelve mails' cards (mail.c ReadMail, DoInitMailView 8-12; sGfxHeaders): what the BAG's USE on a mail shows. FireRed draws two
    # backgrounds, BG2 filled with tile 1 and BG1 the mail's own map over it, on the backdrop colour; colour 0 of a tile is clear. The
    # card is made here as one 240 x 160 picture, mail_<name>.png, with the two gender colours (sGenderPals, the boy's) in slots 10 and 11.
    mails=[]
    for mail in ('orange','harbor','glitter','mech','wood','wave','bead','shadow','tropic','dream','fab','retro'):
        start=symbols[f'gFile_graphics_mail_{mail}_palette_pal']
        pal=list(struct.unpack('<16H',rom[start:start+32]))
        pal[10]=13|22<<5|26<<10
        pal[11]=5|13<<5|20<<10
        tiles=lz(rom,symbols[f'gFile_graphics_mail_{mail}_tiles_sheet'])
        tmap=lz(rom,symbols[f'gFile_graphics_mail_{mail}_map_tilemap'])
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
    # The Game Corner's slot machines: one file, read by the screen (src/slot_art.rs).
    slot=slot_machine_art(rom,every)
    slot_path=out/'slot_machine.json';slot_path.write_text(json.dumps(slot,separators=(',',':'))+'\n')
    # BL-3157: every record comes from the player's own file, so the record is untracked (no tracked provenance file).
    town_map=town_map_art(rom,town_map_symbols(ROOT/'data/symbols'/SYMBOLS),out)
    area_map=pokedex_area_art(rom,town_map_symbols(ROOT/'data/symbols'/SYMBOLS),out)
    fog=weather_fog_art(rom,town_map_symbols(ROOT/'data/symbols'/SYMBOLS),out)
    diploma=diploma_art(rom,town_map_symbols(ROOT/'data/symbols'/SYMBOLS),out)
    (ROOT/'data/rom-check-battle-art.json').write_text(json.dumps(dict(rom_sha1=hashlib.sha1(rom).hexdigest(),sprites=records,mails=mails,town_map=town_map,pokedex_area=area_map,weather_fog=fog,diploma=diploma,
        slot_machine=dict(symbols=slot['symbols'],output_sha256=hashlib.sha256(slot_path.read_bytes()).hexdigest())),indent=2)+'\n')
    print(f'Extracted {len(records)} original battle pictures, {len(mails)} mail cards, the slot machine pictures and the town map; transparent native UI art.')

if __name__=='__main__':main()
