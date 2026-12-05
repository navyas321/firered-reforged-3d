"""Read Let's Go's Master Trainers from your own Let's Go RomFS and write rust-prototype/master-trainers.json (0.25.0, MT-3).

usage: python tools/letsgo/import_letsgo_masters.py <Let's Go RomFS root> [--check]

What it reads (all under <root>/bin):
  trainer/trainer_id_hash_table.tbl        the trainer names (TRID_MASTER_nnn) in file order
  trainer/trainer_data/trainer_data_<i>.bin  the trainer type (byte 0)
  trainer/trainer_poke/trainer_poke_<i>.bin  40 bytes per Pokemon: level u16 at 22, species u16 at 24, four move u16 at 32
  message/English/common/{monsname,wazaname,trtype}  the kind, move and class names (only to find the game's constants)
What it writes: numbers and constants only (the kind, the class, the level, the moves), no Let's Go text. The places and
the cells they stand on are the design's: PLACES below (the fandom list of F-13, FACTS-0.25.0-master-trainers.md) and
tools/place_masters.py. Running it again keeps the cells already placed.
--check reads the file and says whether it is whole (145 battlers, 8 show-me trainers); it needs no RomFS.
"""
import json, os, re, struct, sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(ROOT, 'master-trainers.json')

# TRTYPE_MASTER* of the ROM -> FireRed's class name (the battle text's) and trainerPic.
CLASSES = {
    'TRTYPE_MASTERELITEM': ('COOLTRAINER', 'TRAINER_PIC_COOLTRAINER_M'),
    'TRTYPE_MASTERRESEARCHER': ('SCIENTIST', 'TRAINER_PIC_SCIENTIST'),
    'TRTYPE_MASTERBIKINI': ('BEAUTY', 'TRAINER_PIC_BEAUTY'),
    'TRTYPE_MASTERMINI': ('LASS', 'TRAINER_PIC_LASS'),
    'TRTYPE_MASTERBIRD': ('BIRD KEEPER', 'TRAINER_PIC_BIRD_KEEPER'),
    'TRTYPE_MASTERKARATE': ('BLACK BELT', 'TRAINER_PIC_BLACK_BELT'),
    'TRTYPE_MASTERESPER': ('PSYCHIC', 'TRAINER_PIC_PSYCHIC_M'),
    'TRTYPE_MASTERMOUNT': ('HIKER', 'TRAINER_PIC_HIKER'),
    'TRTYPE_MASTERINSECT': ('BUG CATCHER', 'TRAINER_PIC_BUG_CATCHER'),
    'TRTYPE_MASTERTANPAN': ('YOUNGSTER', 'TRAINER_PIC_YOUNGSTER'),
}
# Where each fights (F-13: the fandom list of places; the ROM's own places are in field scripts). The first word is a
# key of WORLD below; PENDING keys name maps that stretch 8 brings (Route 23, Victory Road): kept here, hooked when they land.
PLACES = """Bulbasaur R4;Ivysaur R14;Venusaur R23;Charmander CondoR;Charmeleon R10;Charizard R23;Squirtle R12;Wartortle R20;Blastoise R20;Caterpie R18;Metapod R11;Butterfree R2;Weedle VForest;Kakuna R13;Beedrill R8;Pidgey R2;Pidgeotto R16;Pidgeot R12;Rattata R10;Raticate Cer;Spearow Pew;Fearow R18;Ekans R4;Arbok Hideout;Pikachu VForest;Raichu PTower;Sandshrew R11;Sandslash R7;Nidoran-F R3;Nidorina UG78;Nidoqueen R23;Nidoran-M R4;Nidorino UG78;Nidoking R23;Clefairy Saf;Clefable MtMoon;Vulpix R6;Ninetales R9;Jigglypuff Pew;Wigglytuff Silph;Zubat RockT;Golbat VRoad;Oddish Vir;Gloom Pew;Vileplume R14;Paras MtMoon;Parasect R2;Venonat R24;Venomoth R15;Diglett Diglett;Dugtrio Diglett;Meowth Vir;Persian Hideout;Psyduck R21;Golduck R4;Mankey R5;Primeape R11;Growlithe R7;Arcanine Cel;Poliwag R12;Poliwhirl Cer;Poliwrath Cer;Abra Vir;Kadabra Saf;Alakazam R10;Machop Silph;Machoke Fuch;Machamp Verm;Bellsprout Vir;Weepinbell PTower;Victreebel Cel;Tentacool R20;Tentacruel R20;Geodude RockT;Graveler VRoad;Golem Museum;Ponyta Saf;Rapidash Saf;Slowpoke R21;Slowbro R21;Magnemite UG56;Magneton UG56;Farfetch'd Verm;Doduo Cer;Dodrio R15;Seel Seafoam;Dewgong Seafoam;Grimer Cel;Muk Mansion;Shellder R19;Cloyster R20;Gastly Lav;Haunter Lav;Gengar Lav;Onix UG78;Drowzee Vir;Hypno PTower;Krabby Verm;Kingler Silph;Voltorb PowerP;Electrode R16;Exeggcute R24;Exeggutor Cinn;Cubone R8;Marowak Lav;Hitmonlee Dojo;Hitmonchan Dojo;Lickitung R16;Koffing R17;Weezing Hideout;Rhyhorn R17;Rhydon Hideout;Chansey Fuch;Tangela R15;Kangaskhan Fuch;Horsea R19;Seadra R12;Goldeen R12;Seaking R13;Staryu R19;Starmie R25;Mr. Mime CondoR;Scyther R15;Jynx Cer;Electabuzz R10;Magmar Mansion;Pinsir R18;Tauros Fuch;Magikarp R4;Gyarados Cel;Lapras PTower;Eevee R17;Vaporeon DeptStore;Jolteon DeptStore;Flareon DeptStore;Porygon GameCorner;Omanyte MtMoon;Omastar Lab;Kabuto MtMoon;Kabutops Pew;Aerodactyl Museum;Snorlax R16;Dratini R23;Dragonair Seafoam;Dragonite Cer"""
# A place's maps (this game's world ids), a floor each in turn for a place that has several; pending: not in this tree's world yet.
WORLD = {
    'R2': ['route2'], 'R3': ['route3'], 'R4': ['route4'], 'R5': ['route5'], 'R6': ['route6'], 'R7': ['route7'], 'R8': ['route8'],
    'R9': ['route9'], 'R10': ['route10'], 'R11': ['route11'], 'R12': ['route12'], 'R13': ['route13'], 'R14': ['route14'],
    'R15': ['route15'], 'R16': ['route16'], 'R17': ['route17'], 'R18': ['route18'], 'R19': ['route19'], 'R20': ['route20'],
    'R21': ['route21_north', 'route21_south'], 'R24': ['route24'], 'R25': ['route25'],
    'VForest': ['viridian_forest'], 'Vir': ['viridian'], 'Pew': ['pewter'], 'Cer': ['cerulean'], 'Saf': ['saffron'],
    'Verm': ['vermilion'], 'Lav': ['lavender'], 'Fuch': ['fuchsia'], 'Cel': ['celadon'], 'Cinn': ['cinnabar_island'],
    'MtMoon': ['mt_moon_1f', 'mt_moon_b1f', 'mt_moon_b2f'], 'RockT': ['rock_tunnel_1f', 'rock_tunnel_b1f'],
    'PTower': ['pokemon_tower_1f', 'pokemon_tower_2f', 'pokemon_tower_3f', 'pokemon_tower_4f'],
    'Silph': ['silph_co_1f', 'silph_co_2f', 'silph_co_3f'], 'Hideout': ['rocket_hideout_b1f', 'rocket_hideout_b2f', 'rocket_hideout_b3f', 'rocket_hideout_b4f'],
    'Seafoam': ['seafoam_islands_1f', 'seafoam_islands_b1f', 'seafoam_islands_b2f'], 'Mansion': ['pokemon_mansion_1f', 'pokemon_mansion_2f'],
    'UG78': ['underground_path_east_west_tunnel'], 'UG56': ['underground_path_tunnel'], 'Diglett': ['digletts_cave_b1f'],
    'PowerP': ['power_plant'], 'Dojo': ['saffron_dojo'], 'Museum': ['pewter_museum', 'pewter_museum_2f'],
    'CondoR': ['celadon_condo_roof'], 'DeptStore': ['celadon_dept_store_1f', 'celadon_dept_store_2f', 'celadon_dept_store_3f'],
    'GameCorner': ['celadon_game_corner'], 'Lab': ['cinnabar_lab_research_room'],
    'R23': ['route23'], 'VRoad': ['victory_road_1f'],
}
PENDING = {'R23', 'VRoad'}
# The eight who do not fight: the kind and where (FACTS F-2). Hoenn-free: Mewtwo, Mew and Ditto in the Mansion as the fandom list has them.
SHOW_ME = [(132, 'Mansion'), (144, 'Seafoam'), (145, 'PowerP'), (146, 'VRoad'), (150, 'Mansion'), (151, 'Mansion'), (440, 'Mansion'), (441, 'Mansion')]
SPECIES_NAMES = {132: 'DITTO', 144: 'ARTICUNO', 145: 'ZAPDOS', 146: 'MOLTRES', 150: 'MEWTWO', 151: 'MEW', 440: 'MELTAN', 441: 'MELMETAL'}
MOVE_ALIASES = {'High Jump Kick': 'MOVE_HI_JUMP_KICK'}


def ahtb(path):
    d = open(path, 'rb').read()
    n = struct.unpack_from('<I', d, 4)[0]
    o, out = 8, []
    for _ in range(n):
        _, l = struct.unpack_from('<QH', d, o)
        o += 10
        out.append(d[o:o + l].rstrip(b'\0').decode())
        o += l
    return out


def messages(path):
    """A Gen 7 text file: its lines as strings (the names only are used)."""
    d = open(path, 'rb').read()
    _, count, _, _, section = struct.unpack_from('<HHIII', d, 0)
    out = []
    for i in range(count):
        off, length, _ = struct.unpack_from('<IHH', d, section + 4 + 8 * i)
        key, chars = (0x7C89 + 0x2983 * i) & 0xFFFF, []
        for j in range(length):
            c = struct.unpack_from('<H', d, section + off + 2 * j)[0] ^ key
            key = ((key << 3) | (key >> 13)) & 0xFFFF
            chars.append(c)
        out.append(''.join(chr(c) for c in chars if 32 <= c < 0xD800))
    return out


def move_constant(name):
    return MOVE_ALIASES.get(name) or 'MOVE_' + re.sub(r'[^A-Z0-9]+', '_', name.upper()).strip('_')


def species_constant(name):
    base = name.replace('♀', '_F').replace('♂', '_M').replace('�', '').replace("'", '')
    base = re.sub(r'[^A-Za-z0-9_]+', '_', base).strip('_').upper()
    return {'SPECIES_FARFETCH_D': 'SPECIES_FARFETCHD'}.get('SPECIES_' + base, 'SPECIES_' + base)


def read_romfs(root):
    b = os.path.join(root, 'bin')
    ids = ahtb(os.path.join(b, 'trainer', 'trainer_id_hash_table.tbl'))
    msg = os.path.join(b, 'message', 'English', 'common')
    mons, moves = messages(os.path.join(msg, 'monsname.dat')), messages(os.path.join(msg, 'wazaname.dat'))
    types = ahtb(os.path.join(msg, 'trtype.tbl'))
    norm = lambda n: re.sub(r'[^a-z0-9]+', '', n.lower().replace('♀', 'f').replace('♂', 'm'))
    where = {norm(x.rsplit(' ', 1)[0]): x.rsplit(' ', 1)[1] for x in PLACES.split(';')}
    battlers = []
    for i, name in enumerate(ids):
        if not name.startswith('TRID_MASTER_') or name.endswith('_000'):
            continue
        kind = int(name[-3:])
        poke = open(os.path.join(b, 'trainer', 'trainer_poke', 'trainer_poke_%03d.bin' % i), 'rb').read()
        data = open(os.path.join(b, 'trainer', 'trainer_data', 'trainer_data_%03d.bin' % i), 'rb').read()
        assert len(poke) == 40, (name, len(poke))
        level, species = struct.unpack_from('<HH', poke, 22)
        assert species == kind, (name, species)
        held = struct.unpack_from('<H', poke, 20)[0]
        assert held == 0, (name, 'holds an item')
        mine = [moves[m] for m in struct.unpack_from('<4H', poke, 32) if m]
        cls, pic = CLASSES[types[data[0]]]
        place = where[norm(mons[species])]
        battlers.append({
            'kind': kind, 'species': species_constant(mons[species]), 'class': cls, 'pic': pic, 'level': level,
            'moves': [move_constant(m) for m in mine], 'place': place,
        })
    return battlers


def world_of(place, nth):
    maps = WORLD[place]
    return maps[nth % len(maps)]


def build(root):
    battlers = read_romfs(root)
    old = {}
    if os.path.exists(OUT):
        old = {b['kind']: b for b in json.load(open(OUT, encoding='utf-8'))['battlers']}
    seen = {}
    for b in battlers:
        n = seen.get(b['place'], 0)
        seen[b['place']] = n + 1
        b['map'] = world_of(b['place'], n)
        b['pending'] = b['place'] in PENDING
        before = old.get(b['kind'], {})
        if before.get('map') == b['map']:
            b['at'], b['facing'] = before.get('at'), before.get('facing', 'south')
        else:
            b['at'], b['facing'] = None, 'south'
    show = []
    for kind, place in SHOW_ME:
        n = seen.get(place, 0)
        seen[place] = n + 1
        show.append({'kind': kind, 'species': 'SPECIES_' + SPECIES_NAMES[kind], 'place': place, 'map': world_of(place, n), 'pending': place in PENDING, 'at': None, 'facing': 'south'})
    old_show = {s['kind']: s for s in json.load(open(OUT, encoding='utf-8')).get('show_me', [])} if os.path.exists(OUT) else {}
    for s in show:
        before = old_show.get(s['kind'], {})
        if before.get('map') == s['map']:
            s['at'], s['facing'] = before.get('at'), before.get('facing', 'south')
    return {
        '_about': "0.25.0 MT-3: Let's Go's Master Trainers as numbers and constants (tools/letsgo/import_letsgo_masters.py reads them from the RomFS: the kind, the class, the level, the moves; "
                  "no names, no text). One Pokemon each, no held item. `map` is this game's world id, `at` the cell (tools/place_masters.py), `pending` a map stretch 8 brings.",
        'battlers': battlers, 'show_me': show,
    }


def check(path=OUT):
    d = json.load(open(path, encoding='utf-8'))
    assert len(d['battlers']) == 145 and len(d['show_me']) == 8, (len(d['battlers']), len(d['show_me']))
    assert len({b['kind'] for b in d['battlers']} | {s['kind'] for s in d['show_me']}) == 153
    assert all(65 <= b['level'] <= 80 and 1 <= len(b['moves']) <= 4 for b in d['battlers'])
    print('master-trainers.json is whole: 145 battlers, 8 show-me trainers')


if __name__ == '__main__':
    if '--check' in sys.argv:
        check()
        sys.exit(0)
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    out = build(sys.argv[1])
    with open(OUT, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(out, f, indent=1, ensure_ascii=True)
        f.write('\n')
    check()
