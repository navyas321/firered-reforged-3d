"""Every move, move effect, battle script, kind, ability and hold effect of FireRed, as data (BL-3039 M1,
design BATTLE-every-move-in-one-go.md EM-1 to EM-3). From the pinned pret/pokefirered decomp, no ROM; nothing
here is run, it is read: the battle scripts become labels and instructions, as the AI scripts already are.

Writes data/battle_all.json and data/battle_all-provenance.json. Today's battle rules read data/battle.json,
which this leaves as it is; the new engine (M2 on) reads this file. The counts are checked against the
original's own lists, so a decomp change that drops or adds one fails here, not in a battle.
"""
import hashlib
import json
import re
import subprocess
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


def defines(text, prefix):
    """Every `#define PREFIX_NAME value` in order, as (name, value text)."""
    return re.findall(r'^#define\s+(' + prefix + r'\w+)\s+(\S+)', text, re.M)


def value(v):
    v = v.strip()
    if re.fullmatch(r'-?\d+', v):
        return int(v)
    if re.fullmatch(r'0x[0-9A-Fa-f]+', v):
        return int(v, 16)
    if v.startswith('{') and v.endswith('}'):
        return [value(x) for x in v[1:-1].split(',') if x.strip()]
    if v.startswith('_("') and v.endswith('")'):
        return v[3:-2]
    if '|' in v:
        return [x.strip() for x in v.split('|') if x.strip()]
    return v


def entries(text, prefix):
    """Every `[PREFIX_NAME] = { .field = value, ... }` of a C table, as {name: {field: value}}."""
    out = {}
    # A body never runs on into the next slot (`[SPECIES_NONE] = {0},` has no closing line of its own).
    slot = r'\[' + prefix + r'\w+\]\s*='
    for name, body in re.findall(r'\[(' + prefix + r'\w+)\]\s*=\s*\{((?:(?!' + slot + r').)*?)\n\s*\},', text, re.S):
        fields = {}
        for key, v in re.findall(r'\.(\w+)\s*=\s*(\{[^}]*\}|[^,\n]+)', body):
            fields[key] = value(v)
        out[name] = fields
    return out


def script(paths):
    """Battle scripts as labels (their index into the instructions) and instructions [op, [args]]."""
    labels, instructions, tables = {}, [], {}
    table = None
    for path in paths:
        for raw in read(path).splitlines():
            line = raw.split('@')[0].strip()
            if not line or line.startswith(('.include', '.align', '.section', '.global', '.set')):
                continue
            if line.endswith('::') or line.endswith(':'):
                name = line.rstrip(':')
                labels[name] = len(instructions)
                table = name
                continue
            if line.startswith('.4byte'):
                # A table of script pointers (gBattleScriptsForMoveEffects and its kind).
                tables.setdefault(table, []).extend(a.strip() for a in line[len('.4byte'):].split(',') if a.strip())
                continue
            op, _, args = line.partition(' ')
            if '\t' in op:
                op, args = line.split(None, 1)
            instructions.append([op, [s.strip() for s in args.split(',') if s.strip()]])
    return labels, instructions, tables


moves = entries(read('src/data/battle_moves.h'), 'MOVE_')
effect_names = [n for n, _ in defines(read('include/constants/battle_move_effects.h'), 'EFFECT_')]
labels, instructions, tables = script(['data/battle_scripts_1.s', 'data/battle_scripts_2.s'])
effect_scripts = tables['gBattleScriptsForMoveEffects']
species = entries(read('src/data/pokemon/species_info.h'), 'SPECIES_')
# DEOXYS's stats are the FireRed build's own (pokemon.c sDeoxysBaseStats, the ATTACK forme), not species_info.h's (BL-3254).
from choice_rows import firered_deoxys_base
species['SPECIES_DEOXYS'].update(firered_deoxys_base(read('src/pokemon.c')))
# Each kind's Pokédex weight in tenths of a kilogram (LOW KICK, Cmd_weightdamagecalculation through
# GetPokedexHeightWeight): gPokedexEntries is by NATIONAL_DEX_*, and sSpeciesToNationalPokedexNum maps SPECIES_X to
# NATIONAL_DEX_X by the same name for every kind.
dex_weight = {n: int(w) for n, w in re.findall(r'\[NATIONAL_DEX_(\w+)\]\s*=\s*\{[^}]*?\.weight\s*=\s*(\d+)',
                                                 read('src/data/pokemon/pokedex_entries.h'), re.S)}
for name, kind in species.items():
    kind['weight'] = dex_weight[name[len('SPECIES_'):]]
assert species['SPECIES_BULBASAUR']['weight'] == 69 and species['SPECIES_SNORLAX']['weight'] == 4600
from choice_rows import firered_text
learnset_text = firered_text(read('src/data/pokemon/level_up_learnsets.h'))
learnsets = {}
for name, body in re.findall(r's(\w+)LevelUpLearnset\[\]\s*=\s*\{(.*?)\};', learnset_text, re.S):
    learnsets[name] = [[int(l), m] for l, m in re.findall(r'LEVEL_UP_MOVE\(\s*(\d+),\s*(MOVE_\w+)\)', body)]
abilities = [n for n, _ in defines(read('include/constants/abilities.h'), 'ABILITY_') if n != 'ABILITY_NAME_LENGTH']
hold_effects = [n for n, _ in defines(read('include/constants/hold_effects.h'), 'HOLD_EFFECT_')]
items = json.loads(read('src/data/items.json'))['items']
# The battle's lines (printstring, printfromtable): every STRINGID's text with FireRed's placeholders
# ({B_ATK_NAME_WITH_PREFIX} and the like), and the id tables that printfromtable picks from.
message = read('src/battle_message.c')
texts = {name: ''.join(re.findall(r'"((?:[^"\\]|\\.)*)"', body)) for name, body in
         re.findall(r'^(?:static )?const u8 (\w+)\[\]\s*=\s*_\((.*?)\);', message, re.M | re.S)}
# Four of the table's lines (a caught Pokémon sent to a PC box) are the field's texts, written as `.string`s.
for name, body in re.findall(r'^(\w+)::\n((?:\s*\.string ".*"\n)+)', read('data/text/pc_transfer.inc'), re.M):
    texts.setdefault(name, ''.join(re.findall(r'\.string "(.*)"', body)).rstrip('$'))
table_body = re.search(r'gBattleStringsTable\[[^\]]*\]\s*=\s*\{(.*?)\n\};', message, re.S)[1]
table = re.findall(r'\[(STRINGID_\w+)\s*-\s*BATTLESTRINGS_TABLE_START\]\s*=\s*(\w+)', table_body)
strings = {sid: texts[t] for sid, t in table if t in texts}
# OAK's lessons in the first battle (battle_message.c 507-515): not in the table, said by the battle controller (battle_controller_oak_old_man.c);
# kept by their own names so the game says FireRed's text with its pages ("\p": a page that waits for a button).
for oak in ('gText_ForPetesSake', 'gText_TheTrainerThat', 'gText_TryBattling', 'gText_InflictingDamageIsKey', 'gText_LoweringStats',
            'gText_KeepAnEyeOnHP', 'gText_OakNoRunningFromATrainer', 'gText_WinEarnsPrizeMoney', 'gText_HowDissapointing'):
    strings[oak] = texts[oak]
# The battle's opening lines (battle_message.c 380, 388: BufferStringBattle's wild and trainer starts): not in the table either; kept so the
# game asks the text, not a list, whether the line waits for a button (BL-3226).
OPENING = ('sText_WildPkmnAppeared', 'sText_Trainer1WantsToBattle')
for name in OPENING:
    strings[name] = texts[name]
# Each id table by index: an entry is either designated ("[B_MSG_LEECH_SEED_SET] = STRINGID_PKMNSEEDED", its index
# the constant's value) or by position (gWrappedStringIds lists one per trapping move); comments are dropped first.
def uncommented(text):
    return re.sub(r'//[^\n]*|/\*.*?\*/', '', text, flags=re.S)


def header_values(text):
    """The numbers a header gives names: its `#define NAME number`s and its enums' entries (from 0, or "= n")."""
    values = {n: int(v, 0) for n, v in re.findall(r'^#define (\w+)\s+(\d+|0x[0-9a-fA-F]+)\s*(?://.*)?$', text, re.M)}
    for body in re.findall(r'\benum\s*\w*\s*\{(.*?)\}', text, re.S):
        n = 0
        for entry in (e.strip() for e in uncommented(body).split(',')):
            m = re.fullmatch(r'(\w+)(?:\s*=\s*(\d+|0x[0-9a-fA-F]+))?', entry)
            if not m:
                break
            n = int(m[2], 0) if m[2] else n
            values.setdefault(m[1], n)
            n += 1
    return values


# The headers a designated index may come from: the constants first, then the rest (BALL_NO_SHAKES is an enum in
# include/battle_controllers.h). Only the header that names it is read through read(), so the provenance lists
# exactly the files the tables came from.
HEADERS = sorted((REF / 'include/constants').glob('*.h')) + sorted(h for h in (REF / 'include').rglob('*.h') if h.parent.name != 'constants')


def constant(name):
    for h in HEADERS:
        if re.search(r'\b' + name + r'\b', h.read_text(encoding='utf-8', errors='replace')):
            values = header_values(read(h.relative_to(REF).as_posix()))
            if name in values:
                return values[name]
    raise AssertionError(f'no value for {name}')


def id_table(body):
    body = uncommented(body)
    slots, at = {}, 0
    for entry in (e.strip() for e in body.split(',')):
        if not entry:
            continue
        m = re.fullmatch(r'\[(\w+)\]\s*=\s*(STRINGID_\w+)', entry)
        if m:
            at = int(m[1], 0) if m[1].isdigit() else constant(m[1])
            entry = m[2]
        assert re.fullmatch(r'STRINGID_\w+', entry), entry
        slots[at] = entry
        at += 1
    assert sorted(slots) == list(range(len(slots))), sorted(slots)
    return [slots[i] for i in range(len(slots))]


string_tables = {name: id_table(body) for name, body in
                 re.findall(r'^const u16 (g\w+StringIds)\[\]\s*=\s*\{(.*?)\};', message, re.M | re.S)}
assert all(string_tables.values()), [k for k, v in string_tables.items() if not v]
assert string_tables['gWrappedStringIds'][1] == 'STRINGID_PKMNWRAPPEDBY', string_tables['gWrappedStringIds']
assert string_tables['gLeechSeedStringIds'][3] == 'STRINGID_PKMNSAPPEDBYLEECHSEED', string_tables['gLeechSeedStringIds']
# gTypeEffectiveness (src/battle_main.c), in its order up to TYPE_ENDTABLE: attacking type, defending type,
# multiplier, with the TYPE_FORESIGHT marker before NORMAL and FIGHTING against GHOST.
type_body = re.search(r'gTypeEffectiveness\[\d+\]\s*=\s*\{(.*?)\};', read('src/battle_main.c'), re.S).group(1)
type_effectiveness = [list(t) for t in re.findall(r'(TYPE_\w+),\s*(TYPE_\w+),\s*(TYPE_MUL_\w+)', type_body)]
type_effectiveness = type_effectiveness[:[t[0] for t in type_effectiveness].index('TYPE_ENDTABLE')]
assert len(type_effectiveness) == 111 and type_effectiveness[108] == ['TYPE_FORESIGHT', 'TYPE_FORESIGHT', 'TYPE_MUL_NO_EFFECT'], len(type_effectiveness)
assert type_effectiveness[0] == ['TYPE_NORMAL', 'TYPE_ROCK', 'TYPE_MUL_NOT_EFFECTIVE'] and type_effectiveness[110] == ['TYPE_FIGHTING', 'TYPE_GHOST', 'TYPE_MUL_NO_EFFECT']
# Each move's name as the battle shows it (gMoveNames: some differ from the id, THUNDERSHOCK for THUNDER_SHOCK).
move_names = dict(re.findall(r'\[(MOVE_\w+)\]\s*=\s*_\("([^"]*)"\)', read('src/data/text/move_names.h')))
item_holds = {i['itemId']: [i['holdEffect'], i['holdEffectParam']] for i in items if i['holdEffect'] != 'HOLD_EFFECT_NONE'}

# The original's own counts (design section 1): 354 moves and MOVE_NONE, 214 effects with one script each, 77
# abilities and ABILITY_NONE, every species slot of the table, 67 hold effects.
assert len(moves) == 355 and 'MOVE_NONE' in moves, len(moves)
assert len(effect_names) == 214 and len(effect_scripts) == 214, (len(effect_names), len(effect_scripts))
assert all(s in labels for s in effect_scripts), [s for s in effect_scripts if s not in labels][:5]
assert all(m['effect'] in effect_names for m in moves.values())
assert len(abilities) == 78, len(abilities)
assert len(hold_effects) == 67, len(hold_effects)
# 386 string ids, of which the table (from STRINGID_TRAINER1LOSETEXT on) holds 374: each has its text.
assert len(strings) == len(table) + 9 + len(OPENING) and len(table) >= 370, (len(strings), len(table), [t for _, t in table if t not in texts][:5])
# Texts keep FireRed's own control codes as written (\n, \p, \l).
assert strings['STRINGID_ATTACKMISSED'] == "{B_ATK_NAME_WITH_PREFIX}'s\\nattack missed!", strings.get('STRINGID_ATTACKMISSED')
assert string_tables['gMissStringIds'][0] == 'STRINGID_ATTACKMISSED'
assert len(move_names) == 355 and move_names['MOVE_THUNDER_SHOCK'] == 'THUNDERSHOCK', len(move_names)
# The table has 412 slots: SPECIES_NONE ({0}) and 25 old Unown filled by a macro are placeholders; the 386 kinds
# are written out.
assert len(re.findall(r'^\s*\[SPECIES_\w+\]\s*=', read('src/data/pokemon/species_info.h'), re.M)) == 412
kinds = len(species)
assert kinds == 386 and all('baseHP' in s and 'types' in s for s in species.values()), kinds

data = dict(
    revision=REV,
    moves=moves,
    effects=[dict(name=n, script=s) for n, s in zip(effect_names, effect_scripts)],
    labels=labels,
    instructions=instructions,
    species=species,
    learnsets=learnsets,
    abilities=abilities,
    hold_effects=hold_effects,
    item_holds=item_holds,
    strings=strings,
    move_names=move_names,
    string_tables=string_tables,
    type_effectiveness=type_effectiveness,
    counts=dict(moves=len(moves) - 1, effects=len(effect_names), kinds=kinds, abilities=len(abilities) - 1,
                hold_effects=len(hold_effects), scripts=len(labels), instructions=len(instructions)),
)
(ROOT / 'data/battle_all.json').write_text(json.dumps(data, indent=1) + '\n')
(ROOT / 'data/battle_all-provenance.json').write_text(json.dumps(dict(revision=REV, sources=sources), indent=2) + '\n')
print('Imported', data['counts'])
