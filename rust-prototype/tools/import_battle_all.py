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
learnset_text = read('src/data/pokemon/level_up_learnsets.h')
learnsets = {}
for name, body in re.findall(r's(\w+)LevelUpLearnset\[\]\s*=\s*\{(.*?)\};', learnset_text, re.S):
    learnsets[name] = [[int(l), m] for l, m in re.findall(r'LEVEL_UP_MOVE\(\s*(\d+),\s*(MOVE_\w+)\)', body)]
abilities = [n for n, _ in defines(read('include/constants/abilities.h'), 'ABILITY_') if n != 'ABILITY_NAME_LENGTH']
hold_effects = [n for n, _ in defines(read('include/constants/hold_effects.h'), 'HOLD_EFFECT_')]
items = json.loads(read('src/data/items.json'))['items']
item_holds = {i['itemId']: [i['holdEffect'], i['holdEffectParam']] for i in items if i['holdEffect'] != 'HOLD_EFFECT_NONE'}

# The original's own counts (design section 1): 354 moves and MOVE_NONE, 214 effects with one script each, 77
# abilities and ABILITY_NONE, every species slot of the table, 67 hold effects.
assert len(moves) == 355 and 'MOVE_NONE' in moves, len(moves)
assert len(effect_names) == 214 and len(effect_scripts) == 214, (len(effect_names), len(effect_scripts))
assert all(s in labels for s in effect_scripts), [s for s in effect_scripts if s not in labels][:5]
assert all(m['effect'] in effect_names for m in moves.values())
assert len(abilities) == 78, len(abilities)
assert len(hold_effects) == 67, len(hold_effects)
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
    counts=dict(moves=len(moves) - 1, effects=len(effect_names), kinds=kinds, abilities=len(abilities) - 1,
                hold_effects=len(hold_effects), scripts=len(labels), instructions=len(instructions)),
)
(ROOT / 'data/battle_all.json').write_text(json.dumps(data, indent=1) + '\n')
(ROOT / 'data/battle_all-provenance.json').write_text(json.dumps(dict(revision=REV, sources=sources), indent=2) + '\n')
print('Imported', data['counts'])
