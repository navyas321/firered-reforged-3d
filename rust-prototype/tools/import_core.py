"""Import complete core tables from the pinned source; never link C at runtime."""
import hashlib
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'
assert subprocess.check_output(['git', '-C', str(REF), 'rev-parse', 'HEAD'], text=True).strip() == REV
sources = {}

def read(path):
    raw = (REF / path).read_bytes()
    sources[path] = hashlib.sha256(raw).hexdigest()
    return raw.decode()

headers = ['global', 'pokemon', 'species', 'moves', 'items', 'abilities', 'pokedex', 'item_effects']
prefix = '#define FIRERED 1\n#define TRUE 1\n#define FALSE 0\n' + ''.join(
    '#include "constants/' + h + '.h"\n' for h in headers)
for h in headers:
    read('include/constants/' + h + '.h')

def cpp(text):
    env = dict(os.environ, PATH='C:/msys64/mingw64/bin;' + os.environ['PATH'])
    return subprocess.check_output(['C:/msys64/mingw64/bin/gcc.exe', '-E', '-P', '-x', 'c',
        '-I', str(REF / 'include'), '-'], input=prefix + text, text=True, env=env)

def entries(text):
    result = []
    for match in re.finditer(r'\[(\d+)\]\s*=\s*\{', text):
        start = match.end()
        depth, end = 1, start
        while depth:
            depth += (text[end] == '{') - (text[end] == '}')
            end += 1
        result.append((match[1], text[start:end-1]))
    return result

species_raw = read('src/data/pokemon/species_info.h')
species = {}
for sid, body in entries(cpp(species_raw)):
    fields = dict(re.findall(r'\.(\w+)\s*=\s*(\{[^}]*\}|[^,]+)', body))
    if not fields:
        continue  # SPECIES_NONE is the original zero sentinel, never creatable.
    # PERCENT_FEMALE(p) expands to min(254, ((p * 255) / 100)), which the comma split above cuts short;
    # store the u8 the game keeps (the C expression's value, truncated): 0 male only, 254 female only,
    # 255 genderless, otherwise the threshold the personality's low byte is compared with.
    ratio = re.search(r'\.genderRatio\s*=\s*min\(254,\s*\(\(([\d.]+)\s*\*\s*255\)\s*/\s*100\)\)', body)
    if ratio:
        fields['genderRatio'] = str(min(254, int(float(ratio[1]) * 255 / 100)))
    elif 'genderRatio' in fields:
        fields['genderRatio'] = str(int(fields['genderRatio'].strip(), 0))
    keys = ['baseHP', 'baseAttack', 'baseDefense', 'baseSpeed', 'baseSpAttack', 'baseSpDefense']
    species[sid] = dict(base=[int(fields[k]) for k in keys],
        growth=int(fields['growthRate']), friendship=int(fields['friendship']),
        abilities=[int(v) for v in fields['abilities'].strip('{} ').split(',')], fields=fields)

from choice_rows import firered_text
learnsets = firered_text(read('src/data/pokemon/level_up_learnsets.h'))
sets = {name: [[int(level), move] for level, move in
    re.findall(r'LEVEL_UP_MOVE\((\d+),\s*(\w+)\)', body)]
    for name, body in re.findall(r'(s\w+LevelUpLearnset)\[\].*?\{(.*?)\};', learnsets, re.S)}
pointers = cpp(read('src/data/pokemon/level_up_learnset_pointers.h'))
pointer_pairs = re.findall(r'\[(\d+)\]\s*=\s*(s\w+LevelUpLearnset)', pointers)

moves = {}
for mid, body in entries(cpp(read('src/data/battle_moves.h'))):
    fields = dict(re.findall(r'\.(\w+)\s*=\s*([^,]+)', body))
    moves[mid] = dict(pp=int(fields['pp']), fields=fields)

items = json.loads(read('src/data/items.json'))['items']
symbols = []
for path in ['include/constants/species.h', 'include/constants/moves.h', 'include/constants/items.h']:
    symbols.extend(re.findall(r'^#define\s+((?:SPECIES|MOVE|ITEM)_\w+)\s', read(path), re.M))
# National Pokedex numbers are enum members, so the authoring compiler resolves them too.
symbols.extend(re.findall(r'^\s+(NATIONAL_DEX_\w+),', read('include/constants/pokedex.h'), re.M))
experience_source = read('src/data/pokemon/experience_tables.h')
# FireRed's item effect table (gItemEffectTable): the bytes of every row, read by PokemonUseItemEffects. The authoring
# compiler evaluates the table's own macros (ITEM4_HEAL_HP, ITEM6_HEAL_HP_FULL, a vitamin's friendship rows ...), so no
# byte is typed here; the item of each row is the table's own index.
effect_source = read('src/data/pokemon/item_effects.h')
effect_rows = re.findall(r'\[(ITEM_\w+)\s*-\s*ITEM_POTION\]\s*=\s*(sItemEffect_\w+)', effect_source)
assert len(effect_rows) == 63, len(effect_rows)
# Which TMs and HMs each kind can learn (sTMHMLearnsets, a 64-bit mask over the machines, in two words): evaluated by the
# authoring compiler from the table's own macros.
tmhm_source = read('src/data/pokemon/tmhm_learnsets.h')
# The move tutors' table and its constants are compiled by the same authoring compiler (read here so the provenance lists them).
read('src/data/pokemon/tutor_learnsets.h')
read('include/constants/party_menu.h')
# Let the authoring compiler evaluate original C table expressions and symbolic
# aliases. This avoids duplicating growth formulas or losing reserved IDs.
authoring = '#include <stdio.h>\ntypedef unsigned int u32;\ntypedef unsigned char u8;\ntypedef unsigned short u16;\ntypedef unsigned long long u64;\n' + prefix + experience_source
authoring += '\n#include "data/pokemon/item_effects.h"\n#include "data/pokemon/tmhm_learnsets.h"\n#include "constants/party_menu.h"\n#include "data/pokemon/tutor_learnsets.h"\n'
authoring += '\nint main(void) {\n' + '\n'.join(
    'printf("ID ' + name + ' %u\\n", (unsigned)(' + name + '));' for name in symbols)
authoring += '\n' + '\n'.join(
    'printf("EFFECT ' + item + ' %d", (int)sizeof(' + row + '));for(int i=0;i<(int)sizeof(' + row + ');i++)printf(" %u",(unsigned)' + row + '[i]);printf("\\n");'
    for item, row in effect_rows)
authoring += '\nfor (int s=0;s<(int)(sizeof(sTMHMLearnsets)/sizeof(sTMHMLearnsets[0]));s++) printf("TMHM %d %u %u\\n",s,sTMHMLearnsets[s][0],sTMHMLearnsets[s][1]);'
authoring += '\nfor (int s=0;s<(int)(sizeof(sTutorLearnsets)/sizeof(sTutorLearnsets[0]));s++) printf("TUTOR %d %u\\n",s,(unsigned)sTutorLearnsets[s]);'
authoring += '\nfor (int m=0;m<TUTOR_MOVE_COUNT;m++) printf("TUTORMOVE %d %u\\n",m,(unsigned)sTutorMoves[m]);'
authoring += '\nfor (int g=0;g<6;g++) for (int n=0;n<=100;n++) printf("EXP %d %d %u\\n",g,n,gExperienceTables[g][n]);\nreturn 0; }\n'
with tempfile.TemporaryDirectory(dir=ROOT/'tools', prefix='core-import-') as temp:
    exe = Path(temp)/'tables.exe'
    env = dict(os.environ, PATH='C:/msys64/mingw64/bin;' + os.environ['PATH'])
    subprocess.run(['C:/msys64/mingw64/bin/gcc.exe', '-x', 'c', '-I', str(REF/'include'), '-I', str(REF/'src'),
        '-', '-o', str(exe)], input=authoring, text=True, env=env, check=True)
    resolved = subprocess.check_output([str(exe)], text=True, env=env)
ids = {name: int(value) for name, value in re.findall(r'^ID (\w+) (\d+)$', resolved, re.M)}
# The item effect table as the authoring compiler evaluated it: item id -> the row's bytes (PokemonUseItemEffects reads
# them by position). FireRed's own 63 rows, none left out; an item with no row has no effect (IS_POKEMON_ITEM, NULL).
item_effects = {}
for item, count, *row in (line.split()[1:] for line in resolved.splitlines() if line.startswith('EFFECT ')):
    assert len(row) == int(count)
    item_effects[str(ids[item])] = [int(b) for b in row]
tmhm_learnsets = {int(s): [int(lo), int(hi)] for s, lo, hi in re.findall(r'^TMHM (\d+) (\d+) (\d+)$', resolved, re.M) if int(lo) or int(hi)}
assert len(tmhm_learnsets) > 300 and (tmhm_learnsets[ids['SPECIES_GEODUDE']][0] | tmhm_learnsets[ids['SPECIES_GEODUDE']][1] << 32) >> (ids['ITEM_TM39'] - ids['ITEM_TM01']) & 1, len(tmhm_learnsets)
# The move tutors (party_menu.c CanLearnTutorMove, GetTutorMove): the move of each tutor number, and a bit per tutor for every kind.
tutor_learnsets = {int(s): int(bits) for s, bits in re.findall(r'^TUTOR (\d+) (\d+)$', resolved, re.M) if int(bits)}
tutor_moves = [int(m) for _, m in sorted((int(i), m) for i, m in re.findall(r'^TUTORMOVE (\d+) (\d+)$', resolved, re.M))]
assert len(tutor_moves) == 15 and tutor_moves[9] == ids['MOVE_SOFT_BOILED'] and tutor_moves[5] == ids['MOVE_COUNTER'], tutor_moves
assert tutor_learnsets[ids['SPECIES_CHANSEY']] >> 9 & 1 and not tutor_learnsets.get(ids['SPECIES_RATTATA'], 0) >> 9 & 1, "SOFTBOILED is CHANSEY's, not RATTATA's"

# 0.21.0 TMHM-8: eight kinds have no machine or tutor row because the decomp gives them none (TMHM_LEARNSET(0), tutor 0), not because a lookup missed them:
# UNOWN, WOBBUFFET, SMEARGLE, WURMPLE, SILCOON, CASCOON, WYNAUT and BELDUM learn nothing by TM, HM or tutor in Gen 3. "No row" is right; checked here.
for _kind in ('UNOWN', 'WOBBUFFET', 'SMEARGLE', 'WURMPLE', 'SILCOON', 'CASCOON', 'WYNAUT', 'BELDUM'):
    assert re.search(r'\[SPECIES_%s\]\s*=\s*TMHM_LEARNSET\(0\)' % _kind, tmhm_source), _kind
    assert not tmhm_learnsets.get(ids['SPECIES_' + _kind]) and not tutor_learnsets.get(ids['SPECIES_' + _kind]), _kind
assert len(item_effects) == 63 == len(effect_rows), (len(item_effects), [l for l in resolved.splitlines() if l.startswith('EFFECT ')][:3])
for sid, name in pointer_pairs:
    if sid in species and name in sets:
        species[sid]['learnset'] = [[level, ids[move]] for level, move in sets[name] if move in ids]
# Pokedex number, height (decimetres) and weight (hectograms) per species, for model sizes and
# movement styles (BL-2866) and the team screens (BL-2861).
dex_entries = {name: (int(h), int(w)) for name, h, w in re.findall(
    r'\[(NATIONAL_DEX_\w+)\]\s*=\s*\{[^}]*?\.height\s*=\s*(\d+),\s*\.weight\s*=\s*(\d+)',
    read('src/data/pokemon/pokedex_entries.h'))}
species_names = {}
for name, value in ids.items():
    if name.startswith('SPECIES_'):
        species_names.setdefault(str(value), name[len('SPECIES_'):])
for sid, s in species.items():
    dex_name = 'NATIONAL_DEX_' + species_names.get(sid, '')
    if dex_name in ids and dex_name in dex_entries:
        s['dex'] = ids[dex_name]
        s['height_dm'], s['weight_hg'] = dex_entries[dex_name]
# Evolutions (BL-3010), as evolution.h writes them: method, its level or item, target. 0.6.0 acts on the
# level method only; the rest are kept for later versions.
for kind, body in re.findall(r'\[(SPECIES_\w+)\]\s*=\s*(.*?)(?=\[SPECIES_|\Z)', read('src/data/pokemon/evolution.h'), re.S):
    if kind not in ids or str(ids[kind]) not in species:
        continue
    evos = []
    for method, param, target in re.findall(r'\{\s*(EVO_\w+)\s*,\s*(\w+)\s*,\s*(SPECIES_\w+)\s*\}', body):
        value = int(param) if param.isdigit() else ids.get(param, 0)
        evos.append([method, value, ids[target]])
    if evos:
        species[str(ids[kind])]['evolutions'] = evos
# Trainers (BL-2951): FireRed's trainers with their class, name, single or double battle, the prize's
# base (gTrainerMoneyTable; a class not in it uses the table's last entry, as GetTrainerMoneyToGive does) and
# their party: kind, level, IV (0-255), held item and moves (empty: the kind's default level-up moves).
trainer_ids = dict((n, int(v)) for n, v in re.findall(r'^#define\s+(TRAINER_\w+)\s+(\d+)\s*$', read('include/constants/opponents.h'), re.M))
class_ids = dict((n, int(v, 0)) for n, v in re.findall(r'^#define\s+(TRAINER_CLASS_\w+)\s+(0x[0-9A-Fa-f]+|\d+)\s*$', read('include/constants/trainers.h'), re.M))
class_names = dict(re.findall(r'\[(TRAINER_CLASS_\w+)\]\s*=\s*_\("([^"]*)"\)', read('src/data/text/trainer_class_names.h')))
money_rows = re.findall(r'\{\s*(TRAINER_CLASS_\w+|0xFF)\s*,\s*(\d+)\s*\}', read('src/battle_main.c').split('gTrainerMoneyTable[] =', 1)[1].split('};', 1)[0])
money = {c: int(v) for c, v in money_rows}
money_default = int(money_rows[-1][1])
parties = {}
# A party ends at its own "};": a one-line party ("{DUMMY_TRAINER_MON};") ends on its line, so the party after it
# is never read as part of it (that took YOUNGSTER BEN's and BUG CATCHER ANTHONY's parties, BL-3017 / S-1).
for name, body in re.findall(r'(sParty_\w+)\[\]\s*=\s*\{(.*?)\};', read('src/data/trainer_parties.h'), re.S):
    mons = []
    for mon in re.findall(r'\{(.*?)\}\s*,?\s*(?=\{|$)', body, re.S):
        f = dict(re.findall(r'\.(\w+)\s*=\s*([^,\n]+?)\s*,?\s*$', mon, re.M))
        mv = re.search(r'\.moves\s*=\s*\{([^}]*)\}', mon)
        move_ids = [ids[m.strip()] for m in mv[1].split(',') if m.strip() and m.strip() in ids] if mv else []
        if 'species' not in f:
            continue
        mons.append([ids[f['species']], int(f['lvl']), int(f.get('iv', '0')), ids.get(f.get('heldItem', 'ITEM_NONE'), 0), move_ids])
    parties[name] = mons
trainers = {}
dropped = {}
for tname, body in re.findall(r'\[(TRAINER_\w+)\]\s*=\s*\{(.*?)\n    \},', read('src/data/trainers.h'), re.S):
    if tname not in trainer_ids or tname == 'TRAINER_NONE':
        continue
    cls = re.search(r'\.trainerClass\s*=\s*(TRAINER_CLASS_\w+)', body)[1]
    party = re.search(r'\.party\s*=\s*\w+\((sParty_\w+)\)', body)
    if not party or party[1] not in parties:
        raise ValueError(f'{tname}: its party is not read ({party and party[1]})')
    if not parties[party[1]]:
        # Ruby and Sapphire's leftovers: FireRed gives them DUMMY_TRAINER_MON and no map battles them.
        dropped[tname] = 'a party with no Pokemon'
        continue
    trainers[str(trainer_ids[tname])] = dict(
        key=tname, pic=re.search(r'\.trainerPic\s*=\s*(TRAINER_PIC_\w+)', body)[1], cls=class_names.get(cls, ''), name=re.search(r'\.trainerName\s*=\s*_\("([^"]*)"\)', body)[1],
        double='doubleBattle = TRUE' in body, female='F_TRAINER_FEMALE' in body,
        encounter=re.search(r'\.encounterMusic_gender\s*=\s*(TRAINER_ENCOUNTER_MUSIC_\w+)', body)[1],
        items=[ids[n] for n in re.findall(r'ITEM_\w+', (re.search(r'\.items\s*=\s*\{([^}]*)\}', body) or [None, ''])[1])],
        money=money.get(cls, money_default), party=parties[party[1]])
# PlayTrainerEncounterMusic (battle_setup.c): which song each kind of encounter music plays, read from FireRed's own switch.
encounter_song_ids = dict((n, int(v)) for n, v in re.findall(r'#define\s+(MUS_ENCOUNTER_\w+)\s+(\d+)', read('include/constants/songs.h')))
encounter_switch = re.search(r'switch \(GetTrainerEncounterMusicId.*?\n        \}', re.search(r'void PlayTrainerEncounterMusic\(void\)\s*\{(.*?)\n\}', read('src/battle_setup.c'), re.S)[1], re.S)[0]
encounter_kinds, encounter_default, pending, is_default = {}, None, [], False
for line in encounter_switch.splitlines():
    m = re.match(r'\s*case (TRAINER_ENCOUNTER_MUSIC_\w+):', line)
    if m:
        pending.append(m[1])
        continue
    if re.match(r'\s*default:', line):
        is_default = True
        continue
    m = re.match(r'\s*music = (MUS_ENCOUNTER_\w+);', line)
    if m:
        song = encounter_song_ids[m[1]]
        if is_default:
            encounter_default = song
        for kind in pending:
            encounter_kinds[kind] = song
        pending, is_default = [], False
assert encounter_default is not None and len(encounter_kinds) == 11, (encounter_default, encounter_kinds)
encounter_songs = dict(kinds=encounter_kinds, default=encounter_default)
assert trainers[str(trainer_ids['TRAINER_BUG_CATCHER_RICK'])]['party'] == [[ids['SPECIES_WEEDLE'], 6, 0, 0, []], [ids['SPECIES_CATERPIE'], 6, 0, 0, []]]
assert trainers[str(trainer_ids['TRAINER_BUG_CATCHER_RICK'])]['cls'] == 'BUG CATCHER'
assert trainers[str(trainer_ids['TRAINER_YOUNGSTER_BEN'])]['party'] == [[ids['SPECIES_RATTATA'], 11, 0, 0, []], [ids['SPECIES_EKANS'], 11, 0, 0, []]]
assert [m[0] for m in trainers[str(trainer_ids['TRAINER_BUG_CATCHER_ANTHONY'])]['party']] == [ids['SPECIES_CATERPIE'], ids['SPECIES_CATERPIE']]
# Every trainer FireRed names is imported or dropped for a reason the report gives; no other is left out.
named = [t for t in trainer_ids if t != 'TRAINER_NONE' and not t.startswith(('TRAINERS_COUNT', 'MAX_TRAINERS'))]
assert sorted(named) == sorted([t['key'] for t in trainers.values()] + list(dropped)), sorted(set(named) - {t['key'] for t in trainers.values()} - set(dropped))
# The VS SEEKER's table (vs_seeker.c sRematches, VS-6): one row per route trainer, up to six trainer ids (the first team, then five
# later slots; a slot is a new id, SKIP or empty). SKIP is 0xFFFF, an empty slot 0, as FireRed's own array holds them.
SKIP = 0xFFFF
rematch_text = read('src/vs_seeker.c').split('sRematches[] =', 1)[1].split('\n};', 1)[0]
rematches = []
for ids_text in re.findall(r'\{\s*\{([^{}]*)\}\s*,\s*MAP\(\w+\)\s*\}', rematch_text):
    row = [SKIP if n.strip() == 'SKIP' else trainer_ids[n.strip()] for n in ids_text.replace('\n', ' ').split(',') if n.strip()]
    assert 2 <= len(row) <= 6 and all(t == SKIP or str(t) in trainers for t in row), ids_text
    rematches.append(row + [0] * (6 - len(row)))
# FireRed's own counts (design VS-SEEKER-and-rematches section 2.5): 221 rows, 85 with a stronger team, 130 stronger teams in all.
stronger = [[t for t in row[1:] if t not in (0, SKIP, row[0])] for row in rematches]
assert len(rematches) == 221 and sum(1 for s in stronger if s) == 85 and sum(len(s) for s in stronger) == 130, (len(rematches), sum(1 for s in stronger if s), sum(len(s) for s in stronger))
assert rematches[0] == [trainer_ids['TRAINER_YOUNGSTER_BEN'], trainer_ids['TRAINER_YOUNGSTER_BEN_2'], SKIP, trainer_ids['TRAINER_YOUNGSTER_BEN_3'], trainer_ids['TRAINER_YOUNGSTER_BEN_4'], 0], rematches[0]
experience = [[0]*101 for _ in range(6)]
for g, n, value in re.findall(r'^EXP (\d+) (\d+) (\d+)$', resolved, re.M):
    experience[int(g)][int(n)] = int(value)
# The original table is positional. Reserved entries repeat ITEM_NONE; using
# itemId as a dictionary key would silently erase those source slots.
item_data = {str(index): item for index, item in enumerate(items)}
pokemon = read('src/pokemon.c')
natures = [[int(n) for n in row.split(',')] for row in re.findall(
    r'\[NATURE_\w+\]\s*=\s*\{([^}]+)\}', pokemon)]

# The words the summary and learning screens show (BL-2978): move names and descriptions, ability names
# and descriptions, nature names, from the decompilation's own text. A description's line breaks (the
# GBA's narrow box) become spaces; the game wraps the line to its own box.
def strings(text, pattern):
    return {m[0]: m[1].replace('\\n', ' ') for m in re.findall(pattern, text)}
def defines(path, prefix_name):
    return {k: int(v, 0) for k, v in re.findall(r'^#define\s+(' + prefix_name + r'\w+)\s+(\d+|0x[0-9A-Fa-f]+)\s*$', read(path), re.M)}
move_name_text = read('src/data/text/move_names.h')
move_names = {str(ids[k]): v for k, v in strings(move_name_text, r'\[(MOVE_\w+)\]\s*=\s*_\("([^"]*)"\)').items() if k in ids and k != 'MOVE_NONE'}
desc_text = read('src/move_descriptions.c')
desc_bodies = strings(desc_text, r'const u8 (gMoveDescription_\w+)\[\]\s*=\s*_\("((?:[^"\\]|\\.)*)"\)')
move_descriptions = {str(ids[k]): desc_bodies[v] for k, v in re.findall(r'\[(MOVE_\w+)\s*-\s*1\]\s*=\s*(gMoveDescription_\w+)', desc_text) if k in ids and v in desc_bodies}
ability_ids = defines('include/constants/abilities.h', 'ABILITY_')
ability_text = read('src/data/text/abilities.h')
ability_bodies = strings(ability_text, r'static const u8 (s\w+Description)\[\]\s*=\s*_\("((?:[^"\\]|\\.)*)"\)')
names_block = ability_text[ability_text.index('gAbilityNames'):]
ability_names = {ability_ids[k]: v for k, v in strings(names_block, r'\[(ABILITY_\w+)\]\s*=\s*_\("([^"]*)"\)').items() if k in ability_ids}
ability_descriptions = {ability_ids[k]: ability_bodies[v] for k, v in re.findall(r'\[(ABILITY_\w+)\]\s*=\s*(s\w+Description)', ability_text) if k in ability_ids and v in ability_bodies}
nature_ids = defines('include/constants/pokemon.h', 'NATURE_')
nature_text = read('src/data/text/nature_names.h')
nature_bodies = strings(nature_text, r'static const u8 (s\w+NatureName)\[\]\s*=\s*_\("([^"]*)"\)')
nature_names = {nature_ids[k]: nature_bodies[v] for k, v in re.findall(r'\[(NATURE_\w+)\]\s*=\s*(s\w+NatureName)', nature_text) if k in nature_ids and v in nature_bodies}
count = max(ability_names) + 1
# The Pokédex's words (BL-2981): each kind's category and FireRed's own entry text (pokedex_text_fr.h;
# LeafGreen's differ), by National Pokédex number. The entry's line breaks become spaces.
dex_entries_text = read('src/data/pokemon/pokedex_entries.h')
# Two entries differ between FireRed's first release and Rev 1 (#if REVISION): the preprocessor picks the
# first release's, as the importers' other tables do (REVISION is not defined; D-100). Both are beyond the
# first 151 (CHIKORITA No. 152, TYRANITAR No. 248): the Brilliant Diamond work (BL-2988) meets them first.
dex_text = cpp(read('src/data/pokemon/pokedex_text_fr.h'))
dex_bodies = {}
for name, body in re.findall(r'const u8 (g\w+PokedexText)\[\]\s*=\s*_\(\s*((?:"(?:[^"\\]|\\.)*"\s*)+)\);', dex_text):
    dex_bodies[name] = ' '.join(part.replace('\\n', ' ') for part in re.findall(r'"((?:[^"\\]|\\.)*)"', body)).replace('  ', ' ').strip()
dex_categories = {}
dex_descriptions = {}
for dex_name, body in re.findall(r'\[(NATIONAL_DEX_\w+)\]\s*=\s*\{(.*?)\n\s*\},', dex_entries_text, re.S):
    if dex_name not in ids or dex_name == 'NATIONAL_DEX_NONE':
        continue
    category = re.search(r'\.categoryName\s*=\s*_\("([^"]*)"\)', body)
    description = re.search(r'\.description\s*=\s*(g\w+PokedexText)', body)
    if category:
        dex_categories[str(ids[dex_name])] = category[1]
    if description and description[1] in dex_bodies:
        dex_descriptions[str(ids[dex_name])] = dex_bodies[description[1]]
assert dex_categories['1'] == 'SEED' and dex_descriptions['1'].startswith('There is a plant seed on its back')
assert len(dex_categories) >= 386 and len(dex_descriptions) >= 386, (len(dex_categories), len(dex_descriptions))
# FireRed's words for using an item (party_menu.c's messages, battle_message.c's stat booster lines), raw as the
# source writes them: {STR_VAR_1} the Pokemon's name, {STR_VAR_2} the second word, {PAUSE_UNTIL_PRESS} the wait.
strings_c = read('src/strings.c')
battle_message_c = read('src/battle_message.c')
item_word_names = ['gText_WontHaveEffect', 'gText_UseOnWhichPokemon', 'gText_RestoreWhichMove', 'gText_BoostPp',
    'gText_PkmnCuredOfPoison', 'gText_PkmnCuredOfParalysis', 'gText_PkmnWokeUp2', 'gText_PkmnBurnHealed',
    'gText_PkmnThawedOut', 'gText_PPWasRestored', 'gText_PkmnBecameHealthy', 'gText_MovesPPIncreased',
    'gText_PkmnElevatedToLvVar2', 'gText_PkmnBaseVar2StatIncreased', 'gText_PkmnSnappedOutOfConfusion',
    'gText_PkmnGotOverInfatuation', 'gText_PkmnHPRestoredByVar2', 'gText_ItemEffect_HP', 'gText_ItemEffect_Attack',
    'gText_ItemEffect_Defense', 'gText_ItemEffect_SpAtk', 'gText_ItemEffect_SpDef', 'gText_ItemEffect_Speed',
    'gText_PkmnCantLearnMove', 'gText_PkmnAlreadyKnows', 'gText_PkmnNeedsToReplaceMove', 'gText_PkmnLearnedMove3',
    'gText_WhichMoveToForget', 'gText_StopLearningMove2', 'gText_MoveNotLearned', 'gText_12PoofForgotMove',
    'gText_TeachWhichPokemon', 'gText_Var1IsSelected', 'gOtherText_Use', 'gOtherText_Exit', 'gText_TmCase',
    'gText_PokeSum_HmMovesCantBeForgotten', 'gText_BoxFull',
    'gText_PlayedPokeFlute', 'gText_PlayedPokeFluteCatchy', 'gText_PokeFluteAwakenedMon',
    'gText_CantBeUsedOnPkmn', 'gText_NotEnoughHp',
    'gText_UsedVar2WildLured', 'gText_UsedVar2WildRepelled', 'gText_PowderQty',
    # Breeding (0.22.0): the Day Care woman's four lines on how well the two get along (daycare.c sCompatibilityMessages), the hatch
    # scene's two lines, the egg's name, the summary's four hatch-time lines and the day-care origin, the battle and trade refusals.
    'gDaycareText_GetAlongVeryWell', 'gDaycareText_GetAlong', 'gDaycareText_DontLikeOther', 'gDaycareText_PlayOther',
    'gText_HatchedFromEgg', 'gText_NickHatchPrompt', 'gText_EggNickname', 'gText_PokeSum_EggHatch_LongTime',
    'gText_PokeSum_EggHatch_SomeTime', 'gText_PokeSum_EggHatch_Soon', 'gText_PokeSum_EggHatch_AlmostReady',
    'gText_PokeSum_EggOrigin_DayCare', 'gText_EggCantBattle', 'gText_EggCantBeTradedNow']
item_words = {}
for name in item_word_names:
    found = re.search(r'const u8 ' + name + r'\[\]\s*=\s*_\("((?:[^"\\]|\\.)*)"\)', strings_c)
    assert found, name
    # The ellipsis FireRed's font draws as two dots is three plain dots here, as the game's other lines write it.
    item_words[name] = found[1].replace('‥', '...')
battle_word_names = ['gBattleText_MistShroud', 'gBattleText_GetPumped', 'gText_DefendersStatRose', 'gBattleText_Rose',
    'sText_PlayerUsedItem', 'sText_ItemsCantBeUsedNow', 'sText_HP2', 'sText_Attack2', 'sText_Defense2', 'sText_Speed',
    'sText_SpAtk2', 'sText_SpDef2', 'sText_Accuracy', 'sText_Evasiveness']
for name in battle_word_names:
    found = re.search(r'const u8 ' + name + r'\[\]\s*=\s*_\("((?:[^"\\]|\\.)*)"\)', battle_message_c)
    assert found, name
    item_words[name] = found[1]
text = dict(
    dex_categories=dex_categories,
    dex_descriptions=dex_descriptions,
    move_names=move_names,
    move_descriptions=move_descriptions,
    ability_names=[ability_names.get(i, '') for i in range(count)],
    ability_descriptions=[ability_descriptions.get(i, '') for i in range(count)],
    nature_names=[nature_names[i] for i in range(25)],
    item_words=item_words,
)
# The script runner's bufferstdstring (scrcmd.c 1693): gStdStringPtrs (script_menu.c 574), in STDSTRING_ order
# (constants/menu.h), each its text in strings.c ("POKe BALLS POCKET" as FireRed writes it).
std_ids = defines('include/constants/menu.h', 'STDSTRING_')
menu_text = read('src/script_menu.c')
std_block = menu_text[menu_text.index('gStdStringPtrs[]'):]
std_block = std_block[:std_block.index('};')]
std_texts = strings(read('src/strings.c'), r'const u8 (gText_\w+)\[\]\s*=\s*_\("([^"]*)"\)')
std_pairs = {std_ids[k]: std_texts[v] for k, v in re.findall(r'\[(STDSTRING_\w+)\]\s*=\s*(gText_\w+)', std_block)}
text['std_strings'] = [std_pairs[i] for i in range(len(std_pairs))]
assert len(std_pairs) == 29 and text['std_strings'][26] == 'POK\u00e9 BALLS POCKET', text['std_strings']
assert len(move_names) == 354 and len(move_descriptions) == 354, (len(move_names), len(move_descriptions))
assert move_names[str(ids['MOVE_TACKLE'])] == 'TACKLE' and nature_names[0] == 'HARDY' and len(nature_names) == 25
assert ability_names[ability_ids['ABILITY_OVERGROW']] == 'OVERGROW' and all(text['ability_descriptions'][1:])

for path in ['src/item.c', 'src/event_data.c', 'src/new_game.c', 'include/random.h', 'src/random.c',
             'include/constants/flags.h', 'include/constants/vars.h']:
    read(path)
assert len(species) == 411 and len(moves) == 356 and len(natures) == 25
# DEOXYS's stats are the FireRed build's own (pokemon.c sDeoxysBaseStats, the ATTACK forme), not species_info.h's (BL-3254).
from choice_rows import firered_deoxys_base
_deoxys = firered_deoxys_base(read('src/pokemon.c'))
species[str(ids['SPECIES_DEOXYS'])]['base'] = [_deoxys[k] for k in ['baseHP', 'baseAttack', 'baseDefense', 'baseSpeed', 'baseSpAttack', 'baseSpDefense']]
assert all('learnset' in s for s in species.values())
assert species[str(ids['SPECIES_CATERPIE'])]['evolutions'] == [['EVO_LEVEL', 7, ids['SPECIES_METAPOD']]]
assert species[str(ids['SPECIES_GLOOM'])]['evolutions'][0][0] == 'EVO_ITEM'
assert sorted(s['dex'] for s in species.values() if 'dex' in s) == list(range(1, 387))
# ItemIdToBattleMoveId (party_menu.c 4717): the move of TM01 to HM08, by the item's place after ITEM_TM01 in
# sTMHMMoves (data/party_menu.h 1197).
tm_text = read('src/data/party_menu.h')
tm_block = tm_text[tm_text.index('sTMHMMoves[] ='):]
tm_moves = [ids[m] for m in re.findall(r'\b(MOVE_\w+)', tm_block[:tm_block.index('};')])]
assert len(tm_moves) == 58 and tm_moves[0] == ids['MOVE_FOCUS_PUNCH'] and ids['ITEM_HM08'] - ids['ITEM_TM01'] == 57
# The script choice lists (LP-1, LP-2: choice_list.rs): every multichoice set (script_menu.c sMultichoiceLists, 497-567)
# and every ListMenu list (field_specials.c ListMenu 1164-1255, sListMenuLabels 1257-), their rows as FireRed's build
# shows them. The FireRed build is the decompilation's default (GAME_REVISION 0, config.mk 4): the LEAFGREEN prizes and
# the rev A order of the link rooms' choice are not in it. The two readings (#if and a row's two texts) are in
# tools/choice_rows.py, with their test.
from choice_rows import active_lines, split_row
choice_words ={k: v for k, v in re.findall(r'const u8 (g\w+)\[\]\s*=\s*_\("((?:[^"\\]|\\.)*)"\)', read('src/strings.c'))}
def choice_rows(names, where):
    for n in names:
        assert n in choice_words, f'{where}: no text {n}'
    return [split_row(choice_words[n], f'{where} {n}') for n in names]

menu_defines = defines('include/constants/menu.h', 'MULTICHOICE_')
menu_list_defines = defines('include/constants/menu.h', 'LISTMENU_')
sets_text = re.sub(r'//[^\n]*', '', menu_text[menu_text.index('static const struct MenuAction sMultichoiceList_YesNo[]'):menu_text.index('// From Cool to Berries goes unused')])
sets_text = active_lines(sets_text, {'FIRERED': 1, 'REVISION': 0})
set_arrays = {name: re.findall(r'\{\s*(g\w+)\s*\}', body) for name, body in
    re.findall(r'static const struct MenuAction (sMultichoiceList_\w+)\[\]\s*=\s*\{(.*?)\};', sets_text, re.S)}
set_table = re.findall(r'\[(MULTICHOICE_\w+)\]\s*=\s*MULTICHOICE\((sMultichoiceList_\w+)\)', sets_text)
multichoice = [dict(id=menu_defines[const], name=const[len('MULTICHOICE_'):], rows=choice_rows(set_arrays[array], const)) for const, array in set_table]
multichoice.sort(key=lambda x: x['id'])
assert [m['id'] for m in multichoice] == list(range(65)), 'the sets are not 0 to 64'
assert {f'MULTICHOICE_{m["name"]}' for m in multichoice} | {'MULTICHOICE_NONE'} == set(menu_defines), 'a constant in constants/menu.h has no list'
specials_text = read('src/field_specials.c')
list_body = specials_text[specials_text.index('void ListMenu(void)'):specials_text.index('static const u8 *const sListMenuLabels')]
list_data = {}
for const, body in re.findall(r'case (LISTMENU_\w+):[^\n]*\n((?:\s+task->data\[\d+\] = [^;]+;\n)+)', list_body):
    list_data[const] = {int(i): v.strip() for i, v in re.findall(r'task->data\[(\d+)\] = ([^;]+);', body)}
labels_block = specials_text[specials_text.index('sListMenuLabels[][12]'):]
labels_block = labels_block[:labels_block.index('\n};')]
list_labels = {const: re.findall(r'\bg\w*Text_\w+', body) for const, body in re.findall(r'\[(LISTMENU_\w+)\]\s*=\s*(?://[^\n]*)?\s*\{(.*?)\}', labels_block, re.S)}
list_menu = []
for const, d in list_data.items():
    rows = choice_rows(list_labels[const], const)
    shown, total, left, top, stays = (int(d[0]), int(d[1]), int(d[2]), int(d[3]), int(d[6]) == 1)
    assert len(rows) == total and 0 < shown <= total, const
    list_menu.append(dict(id=menu_list_defines[const], name=const[len('LISTMENU_'):], shown=shown, total=total, left=left, top=top, stays_open=stays, rows=rows))
list_menu.sort(key=lambda x: x['id'])
assert [m['id'] for m in list_menu] == list(range(7)) and set(list_data) == set(menu_list_defines), 'a LISTMENU constant has no list'
choice_row_count = sum(len(m['rows']) for m in multichoice)
assert len(multichoice) == 65 and choice_row_count == 210 and len(list_menu) == 7, (len(multichoice), choice_row_count, len(list_menu))
choice_lists = dict(multichoice=multichoice, list_menu=list_menu)

# The in-game trades (src/data/ingame_trades.h, trade_scene.c InGameTrade): the file holds both versions' rows (NIDORAN, NIDORINOA
# and LICKITUNG differ), so it is read with firered_text and only FireRed's side is ever seen (BL-3254). The ids are
# constants/trade.h's INGAME_TRADE_*.
trade_ids = {k: int(v) for k, v in re.findall(r'#define (INGAME_TRADE_\w+)\s+(\d+)', read('include/constants/trade.h'))}
trade_text = firered_text(read('src/data/ingame_trades.h'))
in_game_trades = [None] * len(trade_ids)
for const, body in re.findall(r'\[(INGAME_TRADE_\w+)\]\s*=\s*\{(.*?)\n\s*\}', trade_text, re.S):
    def field(name, pattern=r'([^,\n]+?)'):
        found = re.search(r'\.' + name + r'\s*=\s*' + pattern + r'\s*(?:,|$)', body, re.M)
        assert found, (const, name)
        return found[1].strip()
    def text_of(name):
        return re.search(r'\.' + name + r'\s*=\s*_\("([^"]*)"\)', body)[1]
    def numbers(name):
        return [int(n) for n in re.search(r'\.' + name + r'\s*=\s*\{([^}]*)\}', body)[1].split(',')]
    in_game_trades[trade_ids[const]] = dict(
        key=const, nickname=text_of('nickname'), species=ids[field('species')], ivs=numbers('ivs'),
        ability_num=int(field('abilityNum')), ot_id=int(field('otId')), conditions=numbers('conditions'),
        personality=int(field('personality'), 0), held_item=ids[field('heldItem')], mail_num=int(field('mailNum')),
        ot_name=text_of('otName'), ot_female=field('otGender') == 'FEMALE', sheen=int(field('sheen')),
        requested_species=ids[field('requestedSpecies')])
assert all(in_game_trades) and len(in_game_trades) == 9, in_game_trades
# gSpeciesNames (src/data/text/species_names.h): the names FireRed's texts say ("MR. MIME", "FARFETCH'D", "NIDORAN" with its sign).
species_labels = {str(ids[k]): v for k, v in re.findall(r'\[(SPECIES_\w+)\]\s*=\s*_\("([^"]*)"\)', read('src/data/text/species_names.h')) if k in ids}
assert species_labels[str(ids['SPECIES_MR_MIME'])] == 'MR. MIME' and species_labels[str(ids['SPECIES_FARFETCHD'])] == "FARFETCH'D" and species_labels[str(ids['SPECIES_NIDORAN_F'])] == 'NIDORAN\u2640'
by_key = {t['key']: t for t in in_game_trades}
# FireRed's side, by FireRed's own rows (the LeafGreen rows are MR. NIDO / NINO and ask a SLOWBRO).
assert (by_key['INGAME_TRADE_NIDORAN']['nickname'], by_key['INGAME_TRADE_NIDORAN']['species'], by_key['INGAME_TRADE_NIDORAN']['requested_species']) == ('MS. NIDO', ids['SPECIES_NIDORAN_F'], ids['SPECIES_NIDORAN_M'])
assert (by_key['INGAME_TRADE_NIDORINOA']['nickname'], by_key['INGAME_TRADE_NIDORINOA']['species']) == ('NINA', ids['SPECIES_NIDORINA'])
assert by_key['INGAME_TRADE_LICKITUNG']['requested_species'] == ids['SPECIES_GOLDUCK']
assert by_key['INGAME_TRADE_MR_MIME']['requested_species'] == ids['SPECIES_ABRA'] and by_key['INGAME_TRADE_MR_MIME']['personality'] == 0x9cae
# The FAME CHECKER (0.17.0; fame_checker.c, data/text/fame_checker.inc): the sixteen people, their facts and the scripts that unlock them.
from import_fame import fame_table
fame_files = sorted(p.relative_to(REF).as_posix() for p in [*REF.glob('data/maps/*/scripts.inc'), *REF.glob('data/scripts/*.inc')]
    if re.search(r'^\s*famechecker\s', p.read_text(encoding='utf-8'), re.M))
fame = fame_table(read, fame_files, trainer_ids, trainers)
# Breeding (0.22.0, BR-4 and BR-8): every kind's egg moves (src/data/pokemon/egg_moves.h, one `egg_moves(KIND, MOVE...)` row each, at most 10
# moves: EGG_MOVES_ARRAY_COUNT) and the colours of the egg's sprite (graphics/pokemon/egg/normal.pal, JASC, 16 colours) the hatch scene's egg is painted
# with. One table for both presets.
egg_moves = {}
for kind, body in re.findall(r'egg_moves\(([A-Z0-9_]+),(.*?)\)', read('src/data/pokemon/egg_moves.h'), re.S):
    egg_moves[str(ids['SPECIES_' + kind])] = [ids[m] for m in re.findall(r'MOVE_\w+', body)]
assert len(egg_moves) == 165 and all(1 <= len(v) <= 10 for v in egg_moves.values()), len(egg_moves)
assert egg_moves[str(ids['SPECIES_BULBASAUR'])][0] == ids['MOVE_LIGHT_SCREEN'] and egg_moves[str(ids['SPECIES_CHARMANDER'])][-1] == ids['MOVE_DRAGON_DANCE']
_pal = read('graphics/pokemon/egg/normal.pal').split()
assert _pal[:3] == ['JASC-PAL', '0100', '16'] and len(_pal) == 3 + 48, _pal[:4]
egg_palette = [[int(c) for c in _pal[3 + 3 * i:6 + 3 * i]] for i in range(16)]
assert egg_palette[3] == [246, 246, 213]
breeding = dict(egg_moves=egg_moves, egg_palette=egg_palette)
data = dict(revision=REV, species=species, moves=moves, items=item_data, ids=ids, trainers=trainers, rematches=rematches, encounter_songs=encounter_songs,
    natures=natures, experience=experience, text=text, choice_lists=choice_lists, tm_moves=tm_moves, item_effects=item_effects, tmhm_learnsets=tmhm_learnsets, tutor_learnsets=tutor_learnsets, tutor_moves=tutor_moves, in_game_trades=in_game_trades, species_labels=species_labels, fame=fame, breeding=breeding)
(ROOT/'data/core.json').write_text(json.dumps(data, indent=2)+'\n', encoding='utf-8')
(ROOT/'data/core-provenance.json').write_text(json.dumps(dict(revision=REV, sources=sources,
    status='Imported tables; new runtime behaviour unverified against original C.',
    counts=dict(rematch_rows=len(rematches), species=len(species), moves=len(moves), items=len(item_data), item_effects=len(item_effects), choice_sets=len(multichoice), choice_rows=choice_row_count, choice_list_menus=len(list_menu), in_game_trades=len(in_game_trades), fame_persons=len(fame['persons']), fame_sites=len(fame['sites']), egg_move_kinds=len(egg_moves))), indent=2)+'\n')
print(f'Imported {len(species)} species entries, {len(moves)} moves, {len(item_data)} items and six growth tables.')
print(f'Imported {len(trainers)} trainers; left out {len(dropped)} with no Pokemon (Ruby and Sapphire leftovers)')
