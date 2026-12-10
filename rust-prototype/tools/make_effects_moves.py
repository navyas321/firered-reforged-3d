"""Writes tools/letsgo/effects-moves.json: the moves the game ships, by the game's move number, with Modern's type of each.
The Let's Go effects importer (tools/letsgo/import_letsgo_effects.py) runs inside Setup, where the game's data files are not,
so it reads this table: which timelines' pictures and models to make (only the shipped moves' ones, ML-14) and which type's
material a move's pictures count for (ML-10). FireRed's moves are numbered by their place in data/battle_all.json (the
game's own numbers); an added move by its national move number (`num`, src/added_moves.rs).
usage: python -I tools/make_effects_moves.py [--data DIR] [--check]   (--check: exit 1 when the file differs from what the data makes)"""
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / 'letsgo'))
import game_data  # noqa: E402
OUT = ROOT / 'tools/letsgo/effects-moves.json'


def table(data=None):
    data = pathlib.Path(data if data is not None else game_data.data_dir(ROOT))
    battle = json.loads((data / 'battle_all.json').read_text(encoding='utf-8'))
    modern = json.loads((data / 'modern.json').read_text(encoding='utf-8'))
    ids = list(battle['moves'])
    moves = {}
    for mid, row in modern['moves'].items():
        moves[ids.index(mid)] = row['type_name']
    for row in modern['added_moves'].values():
        moves[row['num']] = row['type_name']
    return {str(n): moves[n] for n in sorted(moves)}


def text(moves):
    lines = ['{', '"about": "The moves the game ships by the game\'s move number, with Modern\'s type. Made by tools/make_effects_moves.py; never edit.",', '"moves": {']
    items = list(moves.items())
    lines += [f'"{k}": "{v}"' + (',' if i + 1 < len(items) else '') for i, (k, v) in enumerate(items)]
    lines.append('}}')
    return '\n'.join(lines) + '\n'


if __name__ == '__main__':
    args = sys.argv[1:]
    data = None
    if '--data' in args:
        data = pathlib.Path(args[args.index('--data') + 1])
        del args[args.index('--data'):args.index('--data') + 2]
    t = text(table(data))
    if args == ['--check']:
        sys.exit(0 if OUT.read_text(encoding='utf-8') == t else 1)
    OUT.write_bytes(t.encode('utf-8'))
    print('wrote', OUT, len(json.loads(t)['moves']), 'moves')
