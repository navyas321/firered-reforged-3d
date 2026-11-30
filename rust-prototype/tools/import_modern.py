"""BL-3039, D-148/D-233: Modern's numbers from Pokemon Showdown's base data (the ninth generation's), at the pinned
commit 51d66c4096cbc62343fd76d075810e5bf269a8d1 (MIT). Reads data/moves.ts, pokedex.ts and typechart.ts from the
checkout given, checks each file's SHA-256 against the pinned list, and writes data/modern.json (generated, not
committed) and data/modern-provenance.json (committed).

For each of FireRed's 354 moves: power, accuracy, PP, type, category, priority. For each of the 386 kinds: base
stats. The type chart. Nothing is typed by hand; a FireRed move with no row stops the import with its name.

usage: python -I tools/import_modern.py [showdown checkout] [battle_all.json] [out dir]
(defaults: reference/pokemon-showdown, data/battle_all.json, data; fetch-modern.ps1 fetches the first)
"""
import hashlib
import json
import re
import sys
from pathlib import Path

COMMIT = '51d66c4096cbc62343fd76d075810e5bf269a8d1'
PINNED = {
    'data/moves.ts': '7f7ca039190ebf3a86aa58f254e22d4b196857977781560d4c8d41a6c0ef6db2',
    'data/pokedex.ts': '5e572601f4700f99835845eee5cd3e53362e43d885e2753fcc32418f636b83ed',
    'data/typechart.ts': '9b4cd632118111e4f3154e2ad50e752e07463fbae655e85f44304101bd90b1ad',
}
# FireRed's constant names whose Showdown id is not the name without underscores (the move was renamed later).
RENAMED = {
    'MOVE_FAINT_ATTACK': 'feintattack',
    'MOVE_HI_JUMP_KICK': 'highjumpkick',
    'MOVE_SMELLING_SALT': 'smellingsalts',
    'MOVE_VICE_GRIP': 'visegrip',
}
SPECIES_RENAMED = {
    'SPECIES_NIDORAN_F': 'nidoranf',
    'SPECIES_NIDORAN_M': 'nidoranm',
    'SPECIES_MR_MIME': 'mrmime',
    'SPECIES_FARFETCHD': 'farfetchd',
    'SPECIES_HO_OH': 'hooh',
}
TYPES = ['Normal', 'Fighting', 'Flying', 'Poison', 'Ground', 'Rock', 'Bug', 'Ghost', 'Steel', '???', 'Fire', 'Water',
         'Grass', 'Electric', 'Psychic', 'Ice', 'Dragon', 'Dark']


def rows(text):
    """The top-level entries of a Showdown data file, by its fixed layout (one tab before an entry's `id: {` and
    its closing `},`, two before each of its own fields): id -> the entry's lines."""
    out, key, lines = {}, None, []
    for line in text.splitlines():
        m = re.match(r'\t"?(\w+)"?: \{$', line)
        if m and key is None:
            key, lines = m.group(1), []
        elif key is not None and line == '\t},':
            out[key] = '\n'.join(lines)
            key = None
        elif key is not None:
            lines.append(line)
    return out


def field(row, name):
    m = re.search(r'(?m)^\t\t' + name + r': (.+?),$', row)
    return m.group(1) if m else None


def write(path, text):
    """LF endings on every system, so the committed provenance reads the same in CI."""
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        f.write(text + '\n')


def main():
    here = Path(__file__).resolve().parent.parent
    args = sys.argv[1:] + [None] * 3
    src = Path(args[0] or here / 'reference/pokemon-showdown')
    battle_all = Path(args[1] or here / 'data/battle_all.json')
    out = Path(args[2] or here / 'data')
    hashes = {}
    for rel in PINNED:
        hashes[rel] = hashlib.sha256((src / rel).read_bytes()).hexdigest()
    for rel, h in hashes.items():
        if PINNED[rel] != h:
            sys.exit(f'{rel}: hash {h} is not the pinned one')
    fr = json.loads(battle_all.read_text(encoding='utf-8'))
    moves_ts = rows((src / 'data/moves.ts').read_text(encoding='utf-8'))
    moves, missing = {}, []
    fr_type = lambda name: TYPES.index(fr['moves'][name]['type'].removeprefix('TYPE_').title().replace('Mystery', '???')) if isinstance(fr['moves'][name].get('type'), str) else int(fr['moves'][name]['type'])
    for name in fr['moves']:
        if name == 'MOVE_NONE':
            continue
        sid = RENAMED.get(name, name[5:].lower().replace('_', ''))
        row = moves_ts.get(sid)
        if row is None:
            missing.append(name)
            continue
        acc = field(row, 'accuracy')
        moves[name] = {
            'showdown': sid,
            'power': int(field(row, 'basePower')),
            'accuracy': None if acc == 'true' else int(acc),
            'pp': int(field(row, 'pp')),
            # FireRed has no FAIRY type: a move the newest games made FAIRY keeps FireRed's type (A-111).
            'type': fr_type(name) if field(row, 'type').strip('"') == 'Fairy' else TYPES.index(field(row, 'type').strip('"')),
            'category': field(row, 'category').strip('"'),
            'priority': int(field(row, 'priority')),
        }
    if missing:
        sys.exit(f'no Showdown row: {missing}')
    dex = rows((src / 'data/pokedex.ts').read_text(encoding='utf-8'))
    species, missing = {}, []
    for name in fr['species']:
        if name in ('SPECIES_NONE', 'SPECIES_EGG') or name.startswith('SPECIES_OLD_UNOWN') or name.startswith('SPECIES_UNOWN_'):
            continue
        sid = SPECIES_RENAMED.get(name, name[8:].lower().replace('_', ''))
        row = dex.get(sid)
        if row is None:
            missing.append(name)
            continue
        stats = re.search(r'baseStats: \{ hp: (\d+), atk: (\d+), def: (\d+), spa: (\d+), spd: (\d+), spe: (\d+) \}', row)
        if not stats:
            sys.exit(f'{sid}: no baseStats')
        hp, atk, de, spa, spd, spe = map(int, stats.groups())
        # FireRed's order: HP, Attack, Defense, Speed, Sp. Atk, Sp. Def.
        species[name] = {'showdown': sid, 'base_stats': [hp, atk, de, spe, spa, spd]}
    if missing:
        sys.exit(f'no Showdown row: {missing}')
    chart_ts = rows((src / 'data/typechart.ts').read_text(encoding='utf-8'))
    # damageTaken: 0 normal, 1 super effective, 2 not very effective, 3 no effect (attacker -> this defender).
    to_mult = {0: 10, 1: 20, 2: 5, 3: 0}
    chart = []
    for d, dname in enumerate(TYPES):
        if dname == '???':
            continue
        row = chart_ts[dname.lower()]
        for a, aname in enumerate(TYPES):
            if aname == '???':
                continue
            m = re.search(r'\b' + aname + r': (\d)', row)
            v = to_mult[int(m.group(1))]
            if v != 10:
                chart.append([a, d, v])
    out.mkdir(parents=True, exist_ok=True)
    write(out / 'modern.json', json.dumps({'commit': COMMIT, 'moves': moves, 'species': species, 'type_chart': chart}, indent=1, sort_keys=True))
    write(out / 'modern-provenance.json', json.dumps({
        'source': 'https://github.com/smogon/pokemon-showdown', 'commit': COMMIT, 'licence': 'MIT', 'files': hashes,
        'counts': {'moves': len(moves), 'species': len(species), 'type_chart_rows': len(chart)},
    }, indent=1, sort_keys=True))
    print(f'{len(moves)} moves, {len(species)} kinds, {len(chart)} type-chart rows')


if __name__ == '__main__':
    main()
