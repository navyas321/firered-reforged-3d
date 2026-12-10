"""Bake source tile artwork into local textures; no billboards or AI-generated assets."""
import collections, hashlib, json, pathlib, struct, subprocess, sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parent))
import ground_pick
from PIL import Image, ImageDraw

ROOT=pathlib.Path(__file__).resolve().parents[1]
REF=ROOT/'reference/pokefirered'
REV='037335f4c725d7c9aecdac87066f2002b4bd7e14'
assert subprocess.check_output(['git','-C',str(REF),'rev-parse','HEAD'],text=True).strip()==REV
OUT=ROOT/'assets/textures';OUT.mkdir(parents=True,exist_ok=True)
world=json.loads((ROOT/'data/world.json').read_text(encoding='utf-8'))
layouts={x['id']:x for x in json.loads((REF/'data/layouts/layouts.json').read_text())['layouts'] if 'id' in x}
sets = {
    'gTileset_General': 'primary/general',
    'gTileset_PalletTown': 'secondary/pallet_town',
    'gTileset_Building': 'primary/building',
    'gTileset_GenericBuilding1': 'secondary/generic_building_1',
    'gTileset_GenericBuilding2': 'secondary/generic_building_2',
    'gTileset_Lab': 'secondary/lab',
    'gTileset_ViridianCity': 'secondary/viridian_city',
    'gTileset_Mart': 'secondary/mart',
    'gTileset_PokemonCenter': 'secondary/pokemon_center',
    'gTileset_School': 'secondary/school',
    'gTileset_ViridianGym': 'secondary/viridian_gym',
    'gTileset_ViridianForest': 'secondary/viridian_forest',
    'gTileset_PewterCity': 'secondary/pewter_city',
    'gTileset_PewterGym': 'secondary/pewter_gym',
    'gTileset_Museum': 'secondary/museum',
    'gTileset_CeruleanCity': 'secondary/cerulean_city',
    'gTileset_Cave': 'secondary/cave',
    'gTileset_CeruleanGym': 'secondary/cerulean_gym',
    'gTileset_BikeShop': 'secondary/bike_shop',
    'gTileset_SeaCottage': 'secondary/sea_cottage',
    'gTileset_BurgledHouse': 'secondary/burgled_house',
    'gTileset_VermilionCity': 'secondary/vermilion_city',
    'gTileset_VermilionGym': 'secondary/vermilion_gym',
    'gTileset_FanClubDaycare': 'secondary/fan_club_daycare',
    'gTileset_UndergroundPath': 'secondary/underground_path',
    'gTileset_DiglettsCave': 'secondary/digletts_cave',
    'gTileset_SSAnne': 'secondary/ss_anne',
    'gTileset_LavenderTown': 'secondary/lavender_town',
    'gTileset_RockTunnel': 'secondary/rock_tunnel',
    'gTileset_PokemonTower': 'secondary/pokemon_tower',
    'gTileset_PowerPlant': 'secondary/power_plant',
    'gTileset_CeladonCity': 'secondary/celadon_city',
    'gTileset_CeladonGym': 'secondary/celadon_gym',
    'gTileset_DepartmentStore': 'secondary/department_store',
    'gTileset_GameCorner': 'secondary/game_corner',
    'gTileset_SilphCo': 'secondary/silph_co',
    'gTileset_Condominiums': 'secondary/condominiums',
    'gTileset_RestaurantHotel': 'secondary/restaurant_hotel',
    'gTileset_FuchsiaCity': 'secondary/fuchsia_city',
    'gTileset_FuchsiaGym': 'secondary/fuchsia_gym',
    'gTileset_SafariZoneBuilding': 'secondary/safari_zone_building',
    'gTileset_SaffronCity': 'secondary/saffron_city',
    'gTileset_SaffronGym': 'secondary/saffron_gym',
    'gTileset_CinnabarIsland': 'secondary/cinnabar_island',
    'gTileset_CinnabarGym': 'secondary/cinnabar_gym',
    'gTileset_SeafoamIslands': 'secondary/seafoam_islands',
    'gTileset_PokemonMansion': 'secondary/pokemon_mansion',
    'gTileset_IndigoPlateau': 'secondary/indigo_plateau',
    'gTileset_PokemonLeague': 'secondary/pokemon_league',
    'gTileset_HallOfFame': 'secondary/hall_of_fame',
    'gTileset_CeruleanCave': 'secondary/cerulean_cave',
    'gTileset_SeviiIslands123': 'secondary/sevii_islands_123',
    'gTileset_IslandHarbor': 'secondary/island_harbor',
    'gTileset_MtEmber': 'secondary/mt_ember',
    'gTileset_BerryForest': 'secondary/berry_forest',
    'gTileset_SeviiIslands45': 'secondary/sevii_islands_45',
    'gTileset_SeviiIslands67': 'secondary/sevii_islands_67',
    'gTileset_NavelRock': 'secondary/navel_rock',
    'gTileset_TanobyRuins': 'secondary/tanoby_ruins',
    'gTileset_TrainerTower': 'secondary/trainer_tower',
}
hashes={};outputs={}
def read(path):
    data=(REF/path).read_bytes();hashes[str(path)]=hashlib.sha256(data).hexdigest();return data
def rgb555(v):return tuple(((v>>s)&31)*255//31 for s in [0,5,10])
# A local USA FireRed ROM (v1.0 or Rev 1) is optional: it only cross-checks the pret graphics.
rom_file=ROOT/'rom/firered_usa.gba'  # the player's own file, copied here by Setup (BL-2990)
rom=rom_file.read_bytes() if rom_file.exists() else None
if rom is None:print('No ROM at',rom_file,'- skipping the ROM cross-check')
else:assert hashlib.sha1(rom).hexdigest() in ('41cb23d8dccc8ebd7c649cd8fbb58eeace6e2fdc','dd5945db9b930750cb39d00c84da8571feebf417'), 'unsupported ROM (needs USA FireRed v1.0 or Rev 1)'
SYMBOLS='firered_rev1.tsv' if rom is not None and hashlib.sha1(rom).hexdigest()=='dd5945db9b930750cb39d00c84da8571feebf417' else 'firered.tsv'  # Rev 1 addresses differ
symbols={}
for line in (ROOT/'data/symbols'/SYMBOLS).read_text().splitlines():
    fields=line.split('\t')
    if len(fields)>=3 and not line.startswith('#'):symbols[fields[-1]]=int(fields[0],16)-0x08000000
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
cache={}
def tileset(symbol):
    if symbol in cache:return cache[symbol]
    path=pathlib.Path('data/tilesets')/sets[symbol]
    art_path=pathlib.Path('data/tilesets/secondary/condominiums') if symbol=='gTileset_SilphCo' else path
    read(art_path/'tiles.png');tiles=Image.open(REF/art_path/'tiles.png');assert tiles.mode=='P'
    palettes=[]
    for i in range(16):
        lines=read(art_path/f'palettes/{i:02}.pal').decode().splitlines()[3:]
        palettes.append([tuple(map(int,line.split())) for line in lines if line.strip()])
    raw=read(path/'metatiles.bin');metatiles=list(struct.iter_unpack('<8H',raw))
    # Cross-check PNG indices, palettes and metatile definitions against the local ROM.
    if rom is None:
        cache[symbol]=(tiles,palettes,metatiles);return cache[symbol]
    offset=symbols[symbol];tp,pp,mp=struct.unpack_from('<3I',rom,offset+4)
    packed=lz(tp-0x08000000) if rom[offset] else rom[tp-0x08000000:tp-0x08000000+tiles.width*tiles.height//2]
    assert len(packed)<=tiles.width*tiles.height//2, (symbol,len(packed),tiles.size)
    for i,b in enumerate(packed):
        tile_index,within=divmod(i,32);tx=tile_index%(tiles.width//8)*8;ty=tile_index//(tiles.width//8)*8
        px=(within%4)*2;py=within//4
        assert tiles.getpixel((tx+px,ty+py))==b&15
        assert tiles.getpixel((tx+px+1,ty+py))==b>>4
    assert rom[mp-0x08000000:mp-0x08000000+len(raw)]==raw
    # Palette files are 8-bit representations of the original 5-bit colours.
    for i,palette in enumerate(palettes):
        for j,color in enumerate(palette):
            value=struct.unpack_from('<H',rom,pp-0x08000000+(i*16+j)*2)[0]
            assert all(abs(a-b)<=1 for a,b in zip(color,rgb555(value)))
    cache[symbol]=(tiles,palettes,metatiles);return cache[symbol]
def decode(primary,secondary,mid):
    pt,pp,pm=tileset(primary);st,sp,sm=tileset(secondary)
    words=pm[mid] if mid<640 else sm[mid-640]
    image=Image.new('RGBA',(16,16))
    for layer in range(2):
        for quad in range(4):
            word=words[layer*4+quad];tid=word&1023;pal=(word>>12)&15
            source=pt if tid<640 else st;index=tid if tid<640 else tid-640
            tx=index%(source.width//8)*8;ty=index//(source.width//8)*8
            if ty+8 > source.height:
                continue
            palette=pp[pal] if pal<7 else sp[pal]
            for y in range(8):
                for x in range(8):
                    v=source.getpixel((tx+(7-x if word&1024 else x),ty+(7-y if word&2048 else y)))
                    if v:image.putpixel((quad%2*8+x,quad//2*8+y),palette[v]+(255,))
    return image
def save(name,image):
    # BL-3157: the record is the picture's own pixels (mode, size and bytes), not the PNG file's bytes, which change with
    # the encoder's version (CI installs the newest Pillow): the same picture gives the same record on every machine.
    rgb=image.convert('RGB');path=OUT/name;rgb.save(path)
    outputs[name]=hashlib.sha256(f'{rgb.mode} {rgb.width}x{rgb.height};'.encode()+rgb.tobytes()).hexdigest()
sizes={x['id']:(len(x['tiles'][0]),len(x['tiles'])) for x in world['maps']}
for m in world['maps']:
    original=json.loads(read(pathlib.Path('data/maps')/m['source']/'map.json'))
    layout=layouts[original['layout']];primary=layout['primary_tileset'];secondary=layout['secondary_tileset']
    decoded={mid:decode(primary,secondary,mid) for mid in set(v&1023 for v in m['cells'])}
    # The ground is the metatile the player mostly walks on that has a picture: a metatile with nothing drawn (the Pokemon Tower's void,
    # the S.S. Anne corridor's floor layer) saves as black, and the Tower's floor cells carry a behaviour, so the plain-cell test found none.
    drawn={mid:decode(primary,secondary,mid).getbbox() is not None for mid in decoded}
    plain=ground_pick.counter(m['cells'],m['behaviors'],drawn,ground_pick.reachable(m['cells'],m['behaviors'],len(m['tiles'][0]),ground_pick.entry_cells(len(m['tiles'][0]),len(m['tiles']),m.get('spawn'),m['warps'],m['dynamic_warps'],m['connections'],sizes)))
    base=decoded[plain.most_common(1)[0][0]]
    w=len(m['tiles'][0]);h=len(m['tiles']);ground=Image.new('RGBA',(w*16,h*16),(189,255,139,255))
    preview=ground.copy()
    for i,v in enumerate(m['cells']):
        at=(i%w*16,i//w*16);art=decoded[v&1023]
        ground.alpha_composite(base,at)
        # Do not flatten roofs, trees or furniture onto the ground below the model.
        if not m['indoor'] and not (v>>10)&3 and m['behaviors'][i] not in [0x60,0x61,0x62,0x63,0x69]:ground.alpha_composite(art,at)
        preview.alpha_composite(art,at)
    save(m['id']+'_ground.png',ground)
    if m['id']=='pallet':
        (ROOT/'captures').mkdir(exist_ok=True);preview.resize((w*32,h*32),Image.Resampling.NEAREST).save(ROOT/'captures/source-pallet-art.png')
        sheet=Image.new('RGB',(16*80,7*90),(60,70,80));draw=ImageDraw.Draw(sheet)
        for i,mid in enumerate(range(640,752)):
            try:art=decode(primary,secondary,mid)
            except IndexError:continue
            x=i%16*80;y=i//16*90;sheet.paste(art.resize((64,64),Image.Resampling.NEAREST),(x,y),art.resize((64,64),Image.Resampling.NEAREST));draw.text((x,y+65),f'{mid:03X}',fill='white')
        sheet.save(ROOT/'captures/source-building-tiles.png')
        def repeat(art,nx,ny):
            result=Image.new('RGBA',(art.width*nx,art.height*ny),(240,224,184,255))
            for y in range(ny):
                for x in range(nx):result.alpha_composite(art,(x*art.width,y*art.height))
            return result
        save('roof.png',repeat(decode(primary,secondary,0x28a),4,4))
        save('lab_roof.png',repeat(decode(primary,secondary,0x2b1),4,4))
        siding=decode(primary,secondary,0x29a).crop((0,9,16,16))
        save('wall.png',repeat(siding,6,4))
        save('lab_wall.png',repeat(decode(primary,secondary,0x2c2),6,2))
        windows=Image.new('RGBA',(32,16));windows.alpha_composite(decode(primary,secondary,0x299),(0,0));windows.alpha_composite(decode(primary,secondary,0x29a),(16,0))
        save('window.png',windows.crop((4,0,20,10)))
        save('door.png',decode(primary,secondary,0x2a3))

if rom is not None:red=[rgb555(v) for v in struct.unpack_from('<16H',rom,symbols['gObjectEventPal_Player'])]
else:
    # pret's 8-bit JASC palette -> the ROM's 5-bit colour (gbagfx keeps the top 5 bits) -> 8-bit.
    pal=read(pathlib.Path('graphics/object_events/palettes/player.pal')).decode().splitlines()[3:19]
    red=[rgb555((r>>3)|((g>>3)<<5)|((b>>3)<<10)) for r,g,b in (map(int,l.split()) for l in pal)]
# Sprite palette and General greenery colour the solid abstract character and trees.
(ROOT/'data/art.json').write_text(json.dumps({'red_palette':red,'tree_palette':tileset('gTileset_General')[1][0]},indent=2))
# BL-3157: the tracked provenance holds the pinned sources' part only; the player's own file's check is untracked.
if rom:
    (ROOT/'data/rom-check-art.json').write_text(json.dumps({'rom_sha1':hashlib.sha1(rom).hexdigest(),'rom_verified_tilesets':list(cache)},indent=2))
(ROOT/'data/art-provenance.json').write_text(json.dumps({'repository':'https://github.com/pret/pokefirered','revision':REV,'source_hashes':hashes,'textures':outputs},indent=2))
print('Baked',len(outputs),'source textures;','ROM-verified tiles, palettes and metatile definitions' if rom else 'no ROM check (pret graphics only)')
