"""Import the battle data of all 386 kinds of FireRed (stats, yields, default moves), the opening rival and the AI scripts.

No ROM/emulator is used at runtime. Unsupported AI instructions fail in the VM.
"""
import hashlib
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'
assert subprocess.check_output(['git','-C',str(REF),'rev-parse','HEAD'],text=True).strip()==REV
sources = {}

def read(path):
    raw = (REF / path).read_bytes()
    sources[path] = hashlib.sha256(raw).hexdigest()
    return raw.decode()

def block(text, key):
    return re.search(r'\[' + key + r'\]\s*=\s*\{(.*?)\n\s*\}', text, re.S)[1]

species_text = read('src/data/pokemon/species_info.h')
moves_text = read('src/data/battle_moves.h')
from choice_rows import firered_text, firered_deoxys_base
learnsets = firered_text(read('src/data/pokemon/level_up_learnsets.h'))
# Each kind's learnset by FireRed's own pointer table (gLevelUpLearnsets), the one rule for every kind.
learnset_of = dict(re.findall(r'\[SPECIES_(\w+)\]\s*=\s*s(\w+)LevelUpLearnset', read('src/data/pokemon/level_up_learnset_pointers.h')))
trainer = block(read('src/data/trainers.h'), 'TRAINER_RIVAL_OAKS_LAB_SQUIRTLE')
party = read('src/data/trainer_parties.h')
assert re.search(r'sParty_RivalOaksLabSquirtle\[\].*?\.iv = 0,.*?\.lvl = 5,.*?SPECIES_SQUIRTLE', party, re.S)
assert 'AI_SCRIPT_CHECK_BAD_MOVE | AI_SCRIPT_TRY_TO_FAINT | AI_SCRIPT_CHECK_VIABILITY' in trainer
species = []
all_species_names = ['Charmander', 'Squirtle', 'Bulbasaur', 'Pidgey', 'Rattata', 'Caterpie', 'Metapod', 'Butterfree', 'Weedle', 'Kakuna', 'Beedrill', 'Pikachu', 'Spearow', 'Mankey', 'Geodude', 'Onix', 'Sandshrew', 'Zubat', 'Paras', 'Clefairy', 'Ekans', 'Nidoran_F', 'Nidoran_M', 'Jigglypuff', 'Abra', 'Bellsprout', 'Oddish', 'Staryu', 'Starmie', 'Horsea', 'Goldeen', 'Shellder', 'Pidgeotto', 'Raticate', 'Kadabra',
                     # BL-2916 / BL-3010: every kind a battle-ready kind evolves into by level (N-11).
                     'Ivysaur', 'Venusaur', 'Charmeleon', 'Charizard', 'Wartortle', 'Blastoise', 'Pidgeot', 'Fearow',
                     'Arbok', 'Sandslash', 'Nidorina', 'Nidorino', 'Golbat', 'Gloom', 'Weepinbell', 'Parasect', 'Primeape',
                     'Graveler', 'Seadra', 'Seaking',
                     # D-371/D-376, area by area: Mt. Moon's trainers (JOVAN, MIGUEL, the ROCKETS) and Route 4's water, with
                     # their level evolutions (N-11); their abilities are whole (D-376's batches).
                     'Grimer', 'Muk', 'Koffing', 'Weezing', 'Magnemite', 'Magneton', 'Voltorb', 'Electrode',
                     'Tentacool', 'Tentacruel',
                     # Cerulean City to Route 25: the trainers' DROWZEE and MACHOP, Route 25's SLOWPOKE.
                     'Drowzee', 'Hypno', 'Machop', 'Machoke', 'Slowpoke', 'Slowbro',
                     # Routes 5 and 6: the wild MEOWTH.
                     'Meowth', 'Persian',
                     # Vermilion City and the S.S. ANNE: the trainers' GROWLITHE, PONYTA and RAICHU.
                     'Growlithe', 'Ponyta', 'Rapidash', 'Raichu',
                     # Route 11 and DIGLETT's CAVE: the wild DIGLETT and DUGTRIO, the trainers' POLIWAG and VULPIX.
                     'Diglett', 'Dugtrio', 'Poliwag', 'Poliwhirl', 'Vulpix',
                     # Routes 9 and 10 (and ROCK TUNNEL, nothing new): the trainers' CUBONE, LICKITUNG, RHYHORN, VENONAT.
                     'Cubone', 'Marowak', 'Lickitung', 'Rhyhorn', 'Rhydon', 'Venonat', 'Venomoth',
                     # LAVENDER TOWN and the POKeMON TOWER: the wild GASTLY and HAUNTER, the trainers' EXEGGCUTE and GYARADOS.
                     'Gastly', 'Haunter', 'Exeggcute', 'Gyarados',
                     # Routes 8 and 7 (nothing new) and CELADON CITY: the trainers' KANGASKHAN, TANGELA, VICTREEBEL, VILEPLUME.
                     'Kangaskhan', 'Tangela', 'Victreebel', 'Vileplume',
                     # The CYCLING ROAD (Routes 16 to 18): the wild DODUO and DODRIO, the trainers' MACHAMP and NINETALES.
                     'Doduo', 'Dodrio', 'Machamp', 'Ninetales',
                     # Routes 12 to 15 (FUCHSIA CITY: nothing new): the wild DITTO, the trainers' FARFETCH'D, HITMONCHAN,
                     # HITMONLEE, MAGIKARP and WIGGLYTUFF.
                     'Ditto', 'Farfetchd', 'Hitmonchan', 'Hitmonlee', 'Magikarp', 'Wigglytuff',
                     # The SAFARI ZONE: CHANSEY, PINSIR and TAUROS (its other kinds are open already).
                     'Chansey', 'Pinsir', 'Tauros',
                     # SAFFRON CITY and SILPH CO. (their maps come with the next world import, BL-3016): the trainers'
                     # ALAKAZAM, MR. MIME and NIDOQUEEN.
                     'Alakazam', 'Mr_Mime', 'Nidoqueen',
                     # Routes 19 and 20 and the SEAFOAM ISLANDS: the wild SEEL, DEWGONG and KRABBY (with KINGLER), the
                     # trainers' CLOYSTER.
                     'Seel', 'Dewgong', 'Krabby', 'Kingler', 'Cloyster',
                     # CINNABAR ISLAND and the POKeMON MANSION, Route 21 and the POWER PLANT: the trainers' ARCANINE.
                     'Arcanine',
                     # Routes 22 and 23 and VICTORY ROAD: the trainers' EXEGGUTOR, GOLDUCK, LAPRAS and NIDOKING.
                     'Exeggutor', 'Golduck', 'Lapras', 'Nidoking',
                     # The rest of Kanto's 151, tied to no area's tables or trainers: the statics, the gifts and fossils,
                     # the GAME CORNER's prizes, the in-game trades, the stone and trade evolutions, MEWTWO and MEW.
                     'Clefable', 'Psyduck', 'Poliwrath', 'Golem', 'Gengar', 'Scyther', 'Jynx', 'Electabuzz', 'Magmar',
                     'Eevee', 'Vaporeon', 'Jolteon', 'Flareon', 'Porygon', 'Omanyte', 'Omastar', 'Kabuto', 'Kabutops',
                     'Aerodactyl', 'Snorlax', 'Articuno', 'Zapdos', 'Moltres', 'Dratini', 'Dragonair', 'Dragonite',
                     'Mewtwo', 'Mew']
# BL-3265 (0.17.2): every kind of FireRed's table battles, not only Kanto's 151. The 151 above keep their places (the battle data's
# order is part of its use); every other kind follows in species number order, by the one rule below. The kinds are the table's own:
# numbers 1 to 251 and 277 to 411 of include/constants/species.h (252 to 276 are the old UNOWN placeholders, 412 the egg), the same
# 386 as tools/import_battle_art.py's kinds_of and import_battle_all.py's species.
def kind_name(symbol):
    return '_'.join(word.capitalize() for word in symbol.split('_'))
numbers = {}
for symbol, number in re.findall(r'^#define SPECIES_(\w+)\s+(\d+)\s*$', read('include/constants/species.h'), re.M):
    if 1 <= int(number) <= 251 or 277 <= int(number) <= 411:
        numbers[kind_name(symbol)] = int(number)
assert len(numbers) == 386, len(numbers)
assert sorted(numbers[n] for n in all_species_names) == list(range(1, 152)), 'the 151 listed above are numbers 1 to 151'
all_species_names = all_species_names + [n for n in sorted(numbers, key=numbers.get) if n not in all_species_names]
assert len(all_species_names) == 386 and len(set(all_species_names)) == 386
for name in all_species_names:
    b = block(species_text, 'SPECIES_' + name.upper())
    bases = [int(re.search(r'\.' + key + r' = (\d+)', b)[1]) for key in
             ['baseHP', 'baseAttack', 'baseDefense', 'baseSpeed', 'baseSpAttack', 'baseSpDefense']]
    ls = re.search(r's' + learnset_of[name.upper()] + r'LevelUpLearnset\[\].*?\{(.*?)\};', learnsets, re.S)[1]
    moves = [m for level, m in re.findall(r'LEVEL_UP_MOVE\((\d+), (MOVE_\w+)\)', ls) if int(level) <= 5]
    if not moves:
        moves = [m for level, m in re.findall(r'LEVEL_UP_MOVE\((\d+), (MOVE_\w+)\)', ls)[:2]]
    if name == 'Deoxys':
        # CalculateMonStats takes DEOXYS's base stats from pokemon.c's sDeoxysBaseStats (the ATTACK forme in a FireRed build).
        bases = [firered_deoxys_base(read('src/pokemon.c'))[key] for key in
                 ['baseHP', 'baseAttack', 'baseDefense', 'baseSpeed', 'baseSpAttack', 'baseSpDefense']]
    exp_yield=int(re.search(r'\.expYield = (\d+)',b)[1])
    ev_yield=[int(re.search(r'\.'+key+r' = (\d+)',b)[1]) for key in
              ['evYield_HP','evYield_Attack','evYield_Defense','evYield_Speed','evYield_SpAttack','evYield_SpDefense']]
    species.append(dict(name=name, base=bases, moves=moves, exp_yield=exp_yield, ev_yield=ev_yield))
needed_moves = {'MOVE_SCRATCH', 'MOVE_GROWL', 'MOVE_TACKLE', 'MOVE_TAIL_WHIP', 'MOVE_SAND_ATTACK', 'MOVE_QUICK_ATTACK', 'MOVE_STRING_SHOT', 'MOVE_POISON_STING', 'MOVE_HARDEN', 'MOVE_THUNDER_SHOCK', 'MOVE_PECK', 'MOVE_LEER', 'MOVE_KARATE_CHOP', 'MOVE_LOW_KICK', 'MOVE_DEFENSE_CURL', 'MOVE_ROCK_THROW', 'MOVE_BIND', 'MOVE_ROCK_TOMB', 'MOVE_EMBER', 'MOVE_WATER_GUN', 'MOVE_VINE_WHIP', 'MOVE_LEECH_SEED', 'MOVE_LEECH_LIFE', 'MOVE_POUND', 'MOVE_WRAP', 'MOVE_SING', 'MOVE_TELEPORT', 'MOVE_ABSORB', 'MOVE_RAPID_SPIN', 'MOVE_RECOVER', 'MOVE_SWIFT', 'MOVE_BUBBLE', 'MOVE_WATER_SPORT', 'MOVE_WITHDRAW', 'MOVE_GUST', 'MOVE_KINESIS', 'MOVE_CONFUSION',
                # BL-2968 batch 1 (D-57): moves the early kinds learn whose effects the battles already run.
                'MOVE_HORN_ATTACK', 'MOVE_SLAM', 'MOVE_WING_ATTACK', 'MOVE_BUBBLE_BEAM', 'MOVE_CONSTRICT', 'MOVE_RAZOR_LEAF',
                'MOVE_SLASH', 'MOVE_SLEEP_POWDER', 'MOVE_SPORE', 'MOVE_AERIAL_ACE', 'MOVE_SMOKESCREEN',
                # BL-2968 batch 2: the status moves (paralysis, poison, confusion).
                'MOVE_STUN_SPORE', 'MOVE_THUNDER_WAVE', 'MOVE_POISON_POWDER', 'MOVE_SUPERSONIC'}
moves = {}
for name in sorted(list(needed_moves)):
    b = block(moves_text, name)
    moves[name] = {k: int(re.search(r'\.' + k + r' = (\d+)', b)[1]) for k in ['power', 'accuracy', 'pp']}
    moves[name]['effect'] = re.search(r'\.effect = (\w+)', b)[1]

labels, instructions = {}, []
for raw in read('data/battle_ai_scripts.s').splitlines():
    line = raw.split('@')[0].strip()
    if not line or line.startswith(('.include', '.align', '.4byte', '.section')):
        continue
    if line.endswith(':'):
        labels[line.rstrip(':')] = len(instructions)
        continue
    op, _, args = line.partition(' ')
    if '\t' in op:
        op, args = line.split(None, 1)
    instructions.append([op, [s.strip() for s in args.split(',') if s.strip()]])

# Trainer personality uses encoded trainer+species names, not their ASCII bytes.
charmap = read('charmap.txt')
chars = {ch: int(code, 16) for ch, code in re.findall(r"^'(.)'\s*=\s*([0-9A-F]{2})\s*$", charmap, re.M)}
trainer_name = re.search(r'\.trainerName = _\("(.*?)"\)', trainer)[1]
personality = 0x88 + (sum(chars[c] for c in trainer_name + 'SQUIRTLE') << 8)
pokemon = read('src/pokemon.c')
natures = [[int(n) for n in row.split(',')] for row in re.findall(
    r'\[NATURE_\w+\]\s*=\s*\{([^}]+)\}', pokemon)]
assert len(natures) == 25
data = dict(revision=REV, species=species, moves=moves, labels=labels,
            instructions=instructions, natures=natures, rival_personality=personality,
            ai_roots=['AI_CheckBadMove', 'AI_CheckViability', 'AI_TryToFaint'])
experience=read('src/data/pokemon/experience_tables.h')
assert '#define EXP_MEDIUM_SLOW(n)((6 * CUBE(n)) / 5 - (15 * SQUARE(n)) + (100 * n) - 140)' in experience
data['experience']=[0,1]+[6*n**3//5-15*n*n+100*n-140 for n in range(2,101)]
(ROOT / 'data/battle.json').write_text(json.dumps(data, indent=2) + '\n')
(ROOT / 'data/battle-provenance.json').write_text(json.dumps(dict(
    revision=REV, sources=sources, trainer='TRAINER_RIVAL_OAKS_LAB_SQUIRTLE',
    player_fixture='Level 5 Charmander, Hardy, all IVs 31, all EVs 0; explicit test fixture',
    rival_personality=personality, rival_nature=personality % 25,
    runtime='Native Rust; source AI scripts are data, not ARM code'), indent=2) + '\n')
print(f'Imported {len(species)} kinds, the opening rival\'s personality and the AI scripts.')
# Every move, effect, script, kind, ability and hold effect for the new battle engine (BL-3039 M1), made with
# the rest of the battle data wherever this importer runs (CI included).
import runpy
runpy.run_path(str(Path(__file__).with_name('import_battle_all.py')), run_name='__main__')
