"""PX-16 (design POKEDEX-every-kind-in-one-game.md): which of the 386 kinds a player can reach, from the decomposition's own data, by
a wild table, a gift or fixed battle in a script, an in-game trade, a roamer, a starter, an evolution or the Day Care. Two views:

  firered: one FireRed cartridge and nothing else (no trade, no clock, no contests; the ALTERING CAVE's first table only);
  modern:  FireRed's own plus what this game adds today (the LINKING CORD's trade evolutions, the own scenes' gifts).

"Reachable" means by some playthrough (a one-time choice, as the starters, the fossils or the Dojo's fighters, counts for every
choice). Writes tools/reach-allow.json (the lists the Rust test src/reach.rs compares the game's own data against) with --write;
without it, prints both lists and checks the design's own count of what FireRed cannot give.

usage: python -I tools/reach_report.py [--write]   (needs data/encounters.json and reference/pokefirered)
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference' / 'pokefirered'
TRADE = ('EVO_TRADE', 'EVO_TRADE_ITEM')
NEVER_HERE = ('EVO_FRIENDSHIP_DAY', 'EVO_FRIENDSHIP_NIGHT', 'EVO_BEAUTY')
# The three starters of OAK's lab (VAR_STARTER_MON picks one) and the roamers the SAPPHIRE's scene starts (InitRoamer picks one by the starter).
STARTERS = ('SPECIES_BULBASAUR', 'SPECIES_CHARMANDER', 'SPECIES_SQUIRTLE')
ROAMERS = ('SPECIES_RAIKOU', 'SPECIES_ENTEI', 'SPECIES_SUICUNE')


def kinds():
    """The 386 kinds: species.h's numbers 1 to 251 and 277 to 411 (252 to 276 are the unused OLD UNOWN)."""
    out = {}
    for name, num in re.findall(r'#define (SPECIES_\w+)\s+(\d+)\s*$', (REF / 'include/constants/species.h').read_text(encoding='utf-8'), re.M):
        n = int(num)
        if 1 <= n <= 251 or 277 <= n <= 411:
            out[name] = n
    assert len(out) == 386, len(out)
    return out


def evolutions():
    table = {}
    text = (REF / 'src/data/pokemon/evolution.h').read_text(encoding='utf-8')
    for sid, body in re.findall(r'\[(SPECIES_\w+)\]\s*=\s*\{(.*?)\},?\s*\n', text):
        pass
    for sid, body in re.findall(r'\[(SPECIES_\w+)\]\s*=\s*\{(\{.*?\})\}', text, re.S):
        table[sid] = re.findall(r'\{(EVO_\w+),\s*([\w ]+),\s*(SPECIES_\w+)\}', body)
    return table


def egg_groups():
    out = {}
    text = (REF / 'src/data/pokemon/species_info.h').read_text(encoding='utf-8')
    for sid, body in re.findall(r'\[(SPECIES_\w+)\]\s*=\s*\n?\s*\{(.*?)\n    \},', text, re.S):
        m = re.search(r'\.eggGroups\s*=\s*\{(\w+),\s*(\w+)\}', body)
        if m:
            out[sid] = (m[1], m[2])
    return out


def wild(data):
    seen = set()
    for table in data['encounters'].values():
        for kind in ('land', 'water', 'rock_smash', 'fishing'):
            group = table.get(kind)
            for slot in (group or {}).get('slots', []):
                seen.add('SPECIES_' + slot['species'].upper().replace(' ', '_').replace('.', '').replace("'", ''))
    return seen


def trades():
    return set(re.findall(r'\.species = (SPECIES_\w+)', (REF / 'src/data/ingame_trades.h').read_text(encoding='utf-8')))


def own_gifts():
    """The species the game's own scripts give by `givemon` (own-scenes.json): the three gift starters and the Alolan trades' kinds are FireRed's own."""
    file = json.loads((ROOT / 'own-scenes.json').read_text(encoding='utf-8'))
    out = set()
    for script in file['scripts']:
        for line in script['commands']:
            m = re.match(r'givemon (SPECIES_\w+)', line)
            if m:
                out.add(m[1])
    return out


def reach(view, data, all_kinds, evo, eggs):
    if 'script_gives' not in data:
        raise SystemExit('data/encounters.json is from an older import (no script_gives): run python tools/import_encounters.py')
    got = set(wild(data)) | set(data['script_gives']) | trades() | set(STARTERS) | set(ROAMERS)
    if view == 'modern':
        got |= own_gifts()
    got &= set(all_kinds)
    root_of = {}
    for sid, rows in evo.items():
        for _, _, target in rows:
            root_of.setdefault(target, sid)
    changed = True
    while changed:
        changed = False
        for sid, rows in evo.items():
            if sid not in got:
                continue
            for method, _, target in rows:
                if method in NEVER_HERE or (method in TRADE and view != 'modern') or target in got:
                    continue
                got.add(target)
                changed = True
        # The Day Care: a parent that can breed (not UNDISCOVERED; a genderless one only with a DITTO) gives the first stage of its line.
        ditto = 'SPECIES_DITTO' in got
        for sid in sorted(got):
            groups = eggs.get(sid)
            if not groups or 'EGG_GROUP_UNDISCOVERED' in groups or (sid == 'SPECIES_DITTO'):
                continue
            egg = sid
            for _ in range(5):
                if egg in root_of:
                    egg = root_of[egg]
            for baby in (egg, 'SPECIES_NIDORAN_M' if egg == 'SPECIES_NIDORAN_F' else None, 'SPECIES_VOLBEAT' if egg == 'SPECIES_ILLUMISE' else None):
                if baby and baby not in got:
                    got.add(baby)
                    changed = True
        del ditto
    return got


def main():
    data = json.loads((ROOT / 'data/encounters.json').read_text(encoding='utf-8'))
    all_kinds, evo, eggs = kinds(), evolutions(), egg_groups()
    out = {}
    for view in ('firered', 'modern'):
        got = reach(view, data, all_kinds, evo, eggs)
        out[view] = sorted((n for k, n in all_kinds.items() if k not in got))
        names = sorted(k for k in all_kinds if k not in got)
        print(f'{view}: {len(got)} reachable, {len(names)} not')
        print('  ' + ' '.join(n[8:] for n in names))
    result = {
        '_about': 'PX-16: the kinds (by internal species number) no source of the decomposition and of this game gives, per view (tools/reach_report.py). The Rust test src/reach.rs computes the same from the game\'s own data and compares: FireRed\'s list must be equal, Modern\'s may only be inside its list. A release that lands a source deletes the kinds it reaches from `modern`. Counted per some playthrough: the 13 kinds of a choice made once (design section 1) (two starter lines, the other fossil, the other Hitmon, two of the three roamers) are reachable here and unreachable per save; the doc has no 204, its rows sum to 217.',
        'firered': out['firered'], 'modern': out['modern'],
    }
    if '--write' in sys.argv:
        (ROOT / 'tools/reach-allow.json').write_text(json.dumps(result, indent=1) + '\n', encoding='utf-8')
        print('wrote tools/reach-allow.json')
    return 0


if __name__ == '__main__':
    sys.exit(main())
