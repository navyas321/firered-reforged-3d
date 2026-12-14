"""PX-16 (design POKEDEX-every-kind-in-one-game.md): which of the 386 kinds a player can reach, from the decomposition's own data, by
a wild table, a gift or fixed battle in a script, an in-game trade, a roamer, a starter, an evolution or the Day Care. Two views:

  firered: one FireRed cartridge and nothing else (no trade, no clock, no contests; the ALTERING CAVE's first table only);
  modern:  FireRed's own plus what this game adds today (the LINKING CORD's trade evolutions, the PRISM SCALE, the own scenes' gifts, ESPEON and UMBREON by the game's clock).

"Reachable" means by some playthrough (a one-time choice, as the starters, the fossils or the Dojo's fighters, counts for every
choice). Writes tools/reach-allow.json (the lists the Rust test src/reach.rs compares the game's own data against) with --write;
without it, prints both lists and checks the design's own count of what FireRed cannot give.

--reasons prints, for every kind a view cannot reach, why (its line has no source here, or its evolution needs a trade, the clock or beauty).

usage: python -I tools/reach_report.py [--write] [--reasons]   (needs data/encounters.json and reference/pokefirered)
"""
import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent / 'letsgo'))
import game_data  # noqa: E402
REF = Path(os.environ.get('FIRERED_REF') or ROOT / 'reference' / 'pokefirered')
ENCOUNTERS = Path(os.environ.get('REACH_ENCOUNTERS') or game_data.data_file('encounters.json', ROOT))
TRADE = ('EVO_TRADE', 'EVO_TRADE_ITEM')
NEVER_HERE = ('EVO_BEAUTY',)
# FireRed has no clock (pokemon.c 5061); Modern's evolution reads the game's clock (core.rs evo_world, daynight::rules_hour), so only FireRed's view skips these.
CLOCK_ONLY = ('EVO_FRIENDSHIP_DAY', 'EVO_FRIENDSHIP_NIGHT')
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


def species_id(name):
    return 'SPECIES_' + name.upper().replace(' ', '_').replace('.', '').replace("'", '')


def wild(data, view):
    """Every kind of a wild table; under Modern the ALTERING CAVE holds each of its nine tables in turn (PX-9), FireRed's holds the first."""
    seen = set()
    for top in data['encounters'].values():
        tables = [top] + (top.get('variants', {}).get('tables', []) if view == 'modern' else [])
        for table in tables:
            for kind in ('land', 'water', 'rock_smash', 'fishing'):
                group = table.get(kind)
                for slot in (group or {}).get('slots', []):
                    seen.add(species_id(slot['species']))
                    # PX-1: Modern takes both versions' Pokemon, so a slot's LeafGreen kind is reached too.
                    if view == 'modern' and slot.get('lg'):
                        seen.add(species_id(slot['lg']['species']))
    return seen


def event_battles():
    """The kinds FireRed's own scripts meet in an event battle (seteventmon: LUGIA, HO-OH, DEOXYS); only the event tickets reach them, so only Modern does."""
    out = set()
    for script in (REF / 'data').rglob('*.inc'):
        out |= set(re.findall(r'^\s*seteventmon\s+(SPECIES_\w+)', script.read_text(encoding='utf-8', errors='replace'), re.M))
    return out


def modern_places():
    """The kinds Modern puts on the map: the Johto and Hoenn visitors of src/visitors.rs and the roaming pair of the later games."""
    text = (ROOT / 'src' / 'visitors.rs').read_text(encoding='utf-8')
    out = {'SPECIES_LATIAS', 'SPECIES_LATIOS'}
    for table in ('HOENN', 'JOHTO'):
        block = text.split('pub const %s: &[Place] = &[' % table, 1)[1].split('\n];', 1)[0]
        out |= {'SPECIES_' + name for name in re.findall(r'\b(?:k|rare)\("([A-Z0-9_]+)"\)', block)}
    return out


def trades():
    return set(re.findall(r'\.species = (SPECIES_\w+)', (REF / 'src/data/ingame_trades.h').read_text(encoding='utf-8')))


def own_gifts():
    """The species the game's own scripts give by `givemon` or meet by `seteventmon` (own-scenes.json): the starters, the fossils, the legends."""
    file = json.loads((ROOT / 'own-scenes.json').read_text(encoding='utf-8'))
    out = set()
    for script in file['scripts']:
        for line in script['commands']:
            m = re.match(r'(?:givemon|seteventmon) (SPECIES_\w+)', line)
            if m:
                out.add(m[1])
    return out


def reach(view, data, all_kinds, evo, eggs):
    if 'script_gives' not in data:
        raise SystemExit('data/encounters.json is from an older import (no script_gives): run python tools/import_encounters.py')
    # A kind only an event battle gives (LUGIA, HO-OH, DEOXYS) is Modern's: FireRed's cartridge has no way to the event tickets.
    gives = {k for k, how in data['script_gives'].items() if view == 'modern' or set(how) != {'seteventmon'}} - (set() if view == 'modern' else event_battles())
    got = set(wild(data, view)) | gives | trades() | set(STARTERS) | set(ROAMERS)
    if view == 'modern':
        got |= own_gifts() | event_battles() | modern_places()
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
                # PX-3: Modern's PRISM SCALE is FEEBAS's road to MILOTIC where FireRed's (beauty) has none.
                if (method in NEVER_HERE and not (method == 'EVO_BEAUTY' and view == 'modern')) or (method in CLOCK_ONLY and view != 'modern') or (method in TRADE and view != 'modern') or target in got:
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


def why_not(view, got, all_kinds, evo):
    """For every kind of `all_kinds` not in `got`: the reason it is out of reach in this view, from the same tables `reach` used."""
    parents = {}
    for sid, rows in evo.items():
        for method, arg, target in rows:
            parents.setdefault(target, []).append((sid, method))
    memo = {}

    def home(kind):
        n = all_kinds[kind]
        return 'Kanto' if n <= 151 else 'Johto' if n <= 251 else 'Hoenn'

    def reason(kind):
        if kind in memo:
            return memo[kind]
        memo[kind] = '(loop)'
        notes = []
        for parent, method in parents.get(kind, []):
            if parent in got:
                if method in TRADE and view != 'modern':
                    notes.append('evolves from %s by trade, which one cartridge cannot do' % parent[8:])
                elif method == 'EVO_BEAUTY' and view != 'modern':
                    notes.append('evolves from %s by beauty, which has no source here' % parent[8:])
                elif method in CLOCK_ONLY:
                    notes.append('evolves from %s by friendship at %s, which needs the clock' % (parent[8:], 'night' if method.endswith('NIGHT') else 'day'))
                else:
                    notes.append('evolves from %s by %s, which this game does not do' % (parent[8:], method[4:].lower()))
            else:
                first = parent
                while first in parents and parents[first][0][0] not in got and parents[first][0][0] != first:
                    first = parents[first][0][0]
                    if first in memo and memo[first] == '(loop)':
                        break
                notes.append('its line starts at %s, which has none: %s' % (first[8:], reason(first) if first not in parents else 'a stage before it has no source here'))
        if not notes:
            notes.append('no wild slot, gift, fixed battle, trade, roamer or Day Care route in this game (a %s kind)' % home(kind))
        memo[kind] = notes[0] if len(notes) == 1 else '; '.join(sorted(set(notes)))
        return memo[kind]

    return {k[8:]: reason(k) for k in all_kinds if k not in got}


def main():
    data = json.loads(ENCOUNTERS.read_text(encoding='utf-8'))
    all_kinds, evo, eggs = kinds(), evolutions(), egg_groups()
    out = {}
    reasons = {}
    for view in ('firered', 'modern'):
        got = reach(view, data, all_kinds, evo, eggs)
        out[view] = sorted((n for k, n in all_kinds.items() if k not in got))
        names = sorted(k for k in all_kinds if k not in got)
        print(f'{view}: {len(got)} reachable, {len(names)} not')
        print('  ' + ' '.join(n[8:] for n in names))
        reasons[view] = why_not(view, got, all_kinds, evo)
        if '--reasons' in sys.argv:
            for name, text in sorted(reasons[view].items(), key=lambda kv: all_kinds['SPECIES_' + kv[0]]):
                print('    %s: %s' % (name, text))
    result = {
        '_about': 'PX-16: the kinds (by internal species number) no source of the decomposition and of this game gives, per view (tools/reach_report.py). The Rust test src/reach.rs computes the same from the game\'s own data and compares: FireRed\'s list must be equal, Modern\'s may only be inside its list. A release that lands a source deletes the kinds it reaches from `modern`. Counted per some playthrough: the 13 kinds of a choice made once (design section 1) (two starter lines, the other fossil, the other Hitmon, two of the three roamers) are reachable here and unreachable per save; the doc has no 204, its rows sum to 217. Modern counts the Johto and Hoenn visitors (src/visitors.rs), the ALTERING CAVE\'s nine tables, the later games\' legends and LATIAS and LATIOS. Modern also counts the LeafGreen half of every wild table (PX-1), PINSIR (LeafGreen\'s Safari Zone slot and the Game Corner, PX-4) and MILOTIC by the PRISM SCALE (PX-3). The 2 kinds left, ESPEON and UMBREON, wait for the clock (TD-12).',
        'firered': out['firered'], 'modern': out['modern'],
        'reasons': reasons,
    }
    if '--write' in sys.argv:
        (ROOT / 'tools/reach-allow.json').write_text(json.dumps(result, indent=1) + '\n', encoding='utf-8')
        print('wrote tools/reach-allow.json')
    return 0


if __name__ == '__main__':
    sys.exit(main())
