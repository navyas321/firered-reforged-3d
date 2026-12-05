"""Import the Trainer Tower's four shipped sets and its rule tables from the pinned source (0.22.0 TT-2, TT-5), into
data/trainer_tower.json: `src/trainer_tower_sets.c` (the 32 floors, their trainers and the trainers' six Pokemon each, and
the table `gTrainerTowerFloors` that says which floor of which mode is which), and from `src/trainer_tower.c` the prize list,
the three tables that say which of a trainer's six Pokemon fight on which floor, the facility-class tables (TT-4) that say how
each trainer looks and which music plays, and the Tower's own limits
(include/constants/trainer_tower.h). Nothing is typed in by hand. The e-Reader path is not imported (F-64): the game has no
e-Reader, only the four shipped sets apply.

The floors are C designated initialisers; they are read by a small parser (comments out, `_("...")` strings, integer
expressions of `|`, `<<` and parentheses, the one macro `DUMMY_TOWER_TEAM(iv)` for an empty trainer slot). A field written
twice takes its last value, as the compiler's initialiser does. Names stay names (SPECIES_, ITEM_, MOVE_, EC_WORD_,
FACILITY_CLASS_): the game reads each id from core.json, and the Easy Chat words are turned into text by import_easy_chat.py.

Floor order inside a mode is `gTrainerTowerFloors` (floor 1 first): MIXED reuses Double_8, Knockout_8, Double_3 and Knockout_2 at
its floors 4, 6, 7 and 8, so a floor's own `challengeType` (not its mode) says how it is fought (F-55, Q-11)."""
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'
sys.path.insert(0, str(ROOT / 'tools'))
sources = {}


def read(path):
    raw = (REF / path).read_bytes()
    sources[path] = hashlib.sha256(raw).hexdigest()
    return raw.decode('utf-8')


from c_init import Parser, tokens  # noqa: E402


sets_c = read('src/trainer_tower_sets.c')
tower_c = read('src/trainer_tower.c')
consts_h = read('include/constants/trainer_tower.h')

# The floors: `static const struct TrainerTowerFloor sTrainerTowerFloor_X = { ... };`
floors = {}
for m in re.finditer(r'static const struct TrainerTowerFloor sTrainerTowerFloor_(\w+) = (\{.*?\n\};)', sets_c, re.S):
    p = Parser(tokens(m.group(2)))
    raw = p.braces()
    trainers = []
    for t in raw['trainers']:
        if 'dummy_iv' in t:
            trainers.append(None)
            continue
        assert len(t['mons']) == 6, t['name']
        mons = []
        for mon in t['mons']:
            assert 'species' in mon, t['name']
            mons.append(dict(
                species=mon['species'], held_item=mon['heldItem'], moves=mon['moves'],
                evs=[mon[k] for k in ('hpEV', 'attackEV', 'defenseEV', 'speedEV', 'spAttackEV', 'spDefenseEV')],
                ivs=[mon[k] for k in ('hpIV', 'attackIV', 'defenseIV', 'speedIV', 'spAttackIV', 'spDefenseIV')],
                ability_num=mon['abilityNum'], personality=mon['personality'], ot_id=mon['otId'],
                nickname=mon['nickname'], friendship=mon['friendship']))
        trainers.append(dict(
            name=t['name'], facility_class=t['facilityClass'], text_color=t['textColor'],
            speech_before=t['speechBefore'], speech_win=t['speechWin'], speech_lose=t['speechLose'], speech_after=t['speechAfter'],
            mons=mons))
    assert len(trainers) == 3, m.group(1)
    floors[m.group(1)] = dict(id=raw['id'], floor_idx=raw['floorIdx'], challenge_type=raw['challengeType'], prize=raw['prize'], trainers=trainers)

# gTrainerTowerFloors: the four sets, floor 1 first.
table = re.search(r'gTrainerTowerFloors\[NUM_TOWER_CHALLENGE_TYPES\]\[MAX_TRAINER_TOWER_FLOORS\] = \{(.*)\n\};', sets_c, re.S).group(1)
modes = ['SINGLE', 'DOUBLE', 'KNOCKOUT', 'MIXED']
sets = []
for mode in modes:
    body = re.search(r'\[CHALLENGE_TYPE_' + mode + r'\] = \{(.*?)\}', table, re.S).group(1)
    names = re.findall(r'&sTrainerTowerFloor_(\w+)', body)
    assert len(names) == 8 and all(n in floors for n in names), (mode, names)
    sets.append(names)
header = re.search(r'gTrainerTowerLocalHeader = \{\s*\.numFloors = (\w+),\s*\.id = (\d+)', sets_c)
assert header.group(1) == 'MAX_TRAINER_TOWER_FLOORS'

# The names the constants give.
consts = {n: int(v, 0) for n, v in re.findall(r'#define\s+(\w+)\s+(0x[0-9A-Fa-f]+|\d+)\b', consts_h)}
challenge = {n: consts['CHALLENGE_TYPE_' + n] for n in modes}
assert challenge == {'SINGLE': 0, 'DOUBLE': 1, 'KNOCKOUT': 2, 'MIXED': 3}
max_floors, per_floor, max_time = consts['MAX_TRAINER_TOWER_FLOORS'], consts['MAX_TRAINERS_PER_FLOOR'], consts['TRAINER_TOWER_MAX_TIME']
assert (max_floors, per_floor, max_time) == (8, 3, 215999)
prize_names = [n for n, _ in sorted(((n, v) for n, v in consts.items() if n.startswith('TTPRIZE_')), key=lambda x: x[1])]
prize_items = re.findall(r'ITEM_\w+', re.search(r'sPrizeList\[\] = \{(.*?)\};', tower_c, re.S).group(1))
assert len(prize_items) == len(prize_names) == 15
for f in floors.values():
    f['challenge_type'] = challenge[f['challenge_type'].removeprefix('CHALLENGE_TYPE_')]
    f['prize'] = prize_names.index(f['prize']) if isinstance(f['prize'], str) else f['prize']
    f['floor_idx'] = consts[f['floor_idx']] if isinstance(f['floor_idx'], str) else f['floor_idx']  # every floor writes MAX_TRAINER_TOWER_FLOORS

# Which of a trainer's six Pokemon fight, by floor (0 to 7): single (two of one trainer), double (one of each of two),
# knockout (one of each of three).
def table_of(name, width):
    body = re.search(name + r'\[MAX_TRAINER_TOWER_FLOORS\]\[\d+\] = \{(.*?)\n\};', tower_c, re.S).group(1)
    rows = [[int(x) for x in r.split(',')] for r in re.findall(r'\{([\d, ]+)\}', body)]
    assert len(rows) == 8 and all(len(r) == width and all(0 <= x < 6 for x in r) for r in rows), name
    return rows


picks = dict(single=table_of('sSingleBattleChallengeMonIdxs', 2), double=table_of('sDoubleBattleChallengeMonIdxs', 2),
             knockout=table_of('sKnockoutChallengeMonIdxs', 3))

# Trainer looks (TT-4): FireRed's facility-class tables. gFacilityClassToTrainerClass and gFacilityClassToPicIndex say a class's
# trainer class and battle picture; sSingleBattleTrainerInfo / sDoubleBattleTrainerInfo its map sprite(s) and gender (the text
# colour); sTrainerEncounterMusicLUT its encounter music. The LUT's field is called facilityClass but PlayTrainerTowerEncounterMusic
# compares it with the TRAINER class number (gFacilityClassToTrainerClass[..]); that is kept, the numbers are compared as FireRed does.
trainers_h = read('include/constants/trainers.h')
lookups_c = read('src/data/pokemon/trainer_class_lookups.h')
num = {n: int(v) for n, v in re.findall(r'#define\s+((?:FACILITY|TRAINER)_CLASS_\w+)\s+(\d+)\b', trainers_h)}
to_class = dict(re.findall(r'\[(FACILITY_CLASS_\w+)\]\s*=\s*(TRAINER_CLASS_\w+)', lookups_c))
to_pic = dict(re.findall(r'\[(FACILITY_CLASS_\w+)\]\s*=\s*(TRAINER_PIC_\w+)', lookups_c))
assert len(to_class) == len(to_pic) == 150 and set(to_class) == set(to_pic)
gender_of = {'MALE': 0, 'FEMALE': 1}
single = {}
for gfx, cls, g in re.findall(r'\{(OBJ_EVENT_GFX_\w+),\s*(FACILITY_CLASS_\w+),\s*(MALE|FEMALE)\}', re.search(r'sSingleBattleTrainerInfo\[\] = \{(.*?)\n\};', tower_c, re.S).group(1)):
    single.setdefault(cls, dict(obj_gfx=gfx, gender=gender_of[g]))  # the first match wins, as the game's search does
double = {}
for g1o, g2o, cls, g1, g2 in re.findall(r'\{(OBJ_EVENT_GFX_\w+),\s*(OBJ_EVENT_GFX_\w+),\s*(FACILITY_CLASS_\w+),\s*(MALE|FEMALE),\s*(MALE|FEMALE)\}',
                                        re.search(r'sDoubleBattleTrainerInfo\[\] = \{(.*?)\n\};', tower_c, re.S).group(1)):
    double.setdefault(cls, dict(obj_gfx=[g1o, g2o], gender=[gender_of[g1], gender_of[g2]]))
assert len(single) > 40 and len(double) >= 8, (len(single), len(double))
music_of_kind = dict(re.findall(r'\[(TRAINER_ENCOUNTER_MUSIC_\w+)\]\s*=\s*(MUS_\w+)', re.search(r'sTrainerTowerEncounterMusic\[\] = \{(.*?)\};', tower_c, re.S).group(1)))
kind_index = {n: int(v) for n, v in re.findall(r'#define\s+(TRAINER_ENCOUNTER_MUSIC_\w+)\s+(\d+)', trainers_h)}
lut = re.findall(r'\{(FACILITY_CLASS_\w+),\s*(TRAINER_ENCOUNTER_MUSIC_\w+)\}', re.search(r'sTrainerEncounterMusicLUT\[105\] = \{(.*?)\n\};', tower_c, re.S).group(1))
assert len(lut) == 105 and all(k in music_of_kind for _, k in lut)
default_music = [m for k, m in sorted(music_of_kind.items(), key=lambda kv: kind_index[kv[0]])][0]


def encounter_music(facility):
    for lut_class, kind in lut:
        if num[lut_class] == num[to_class[facility]]:
            return music_of_kind[kind]
    return default_music


def model_pic(facility):
    """The picture whose model draws the class: its own; a Ruby/Sapphire-only class (pic TRAINER_PIC_RS_*) takes its FireRed class's."""
    pic = to_pic[facility]
    if not pic.startswith('TRAINER_PIC_RS_'):
        return pic
    plain = 'FACILITY_CLASS_' + facility[len('FACILITY_CLASS_RS_'):] if facility.startswith('FACILITY_CLASS_RS_') else None
    return to_pic.get(plain)


class_names = dict(re.findall(r'\[(TRAINER_CLASS_\w+)\]\s*=\s*_\("([^"]*)"\)', read('src/data/text/trainer_class_names.h')))
assert all(c in class_names for c in to_class.values())
looks = {f: dict(trainer_class=to_class[f], class_name=class_names[to_class[f]], pic=to_pic[f], model_pic=model_pic(f), single=single.get(f), double=double.get(f),
                 music=encounter_music(f)) for f in sorted(to_class)}
for f in floors.values():
    for t in f['trainers']:
        if t:
            assert t['facility_class'] in looks, t['facility_class']

# The layout each floor swaps to by how it is fought (InitTrainerTowerFloor: sFloorLayouts[floor][challenge type]), and the others the
# Tower's maps use. The maps themselves are TT-1's; the names are the layouts' own.
layout_rows = re.findall(r'\{(LAYOUT_TRAINER_TOWER_\w+),\s*(LAYOUT_TRAINER_TOWER_\w+),\s*(LAYOUT_TRAINER_TOWER_\w+)\}',
                         re.search(r'sFloorLayouts\[MAX_TRAINER_TOWER_FLOORS\]\[NUM_TOWER_CHALLENGE_TYPES - 1\] = \{(.*?)'+chr(92)+'n\};', tower_c, re.S).group(1))
assert len(layout_rows) == 8
floor_layouts = [list(r) for r in layout_rows]
layout_names = dict(lobby='LAYOUT_TRAINER_TOWER_LOBBY', roof='LAYOUT_TRAINER_TOWER_ROOF', elevator='LAYOUT_TRAINER_TOWER_ELEVATOR')

named = [t for f in floors.values() for t in f['trainers'] if t]
used = {n for s in sets for n in s}
out = dict(revision=REV, num_floors=max_floors, set_id=int(header.group(2)), trainers_per_floor=per_floor, max_time=max_time,
           modes=modes, prizes=dict(names=prize_names, items=prize_items), picks=picks, sets=sets, floors=floors, looks=looks, floor_layouts=floor_layouts, layouts=layout_names)
(ROOT / 'data/trainer_tower.json').write_text(json.dumps(out, indent=1, ensure_ascii=False) + '\n', encoding='utf-8')
(ROOT / 'data/trainer_tower-provenance.json').write_text(
    json.dumps(dict(revision=REV, sources=sources, floors=len(floors), floors_in_sets=len(used), trainers=len(named), facility_classes=len(looks),
                    pokemon=sum(len(t['mons']) for t in named)), indent=2) + '\n', encoding='utf-8')
print(f"Trainer Tower: {len(floors)} floors ({len(used)} in the four sets), {len(named)} trainers, {sum(len(t['mons']) for t in named)} Pokemon")
