"""Reads which effect sprites Pokemon Showdown's battle animation of a move draws, for the moves FireRed has no script for (the
coordinator's ruling for #698: those moves take their parts from Showdown's own animation, not from a pick). Only the NAMES and the
counts of the sprites (`scene.showEffect('rightchop', ...)`) are kept, in move-showdown.json; tools/build_move_parts.py turns each
name into a form of our kit through its own table, and tools/gen_move_o1.py plays those forms.

    python -I tools/showdown_sprites.py <battle-animations-moves.ts> <battle-animations.ts> [out file]

Both files are from github.com/smogon/pokemon-showdown-client (play.pokemonshowdown.com/src/). An alias
(`BattleMoveAnims['lowsweep'] = {anim: BattleMoveAnims['lowkick'].anim}`, `anim: BattleOtherAnims.xattack.anim`) is followed.
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# The six moves FireRed has no script for that the game carries (the added moves with a Showdown animation of their own look).
MOVES = ['MOVE_CIRCLE_THROW', 'MOVE_DOUBLE_HIT', 'MOVE_FORCE_PALM', 'MOVE_LOW_SWEEP', 'MOVE_PLAY_ROUGH', 'MOVE_ROCK_CLIMB']
EFFECT = re.compile(r"showEffect\(\s*'([a-z0-9\-]+)'")


def block(text, key, table):
    """The body of one entry: `\tkey: {` ... the line `\t},` (a tab-indented entry of the table `table`), or None."""
    m = re.search(r'^\t' + re.escape(key) + r': \{\n', text, re.M)
    if not m:
        return None
    end = text.index('\n\t},', m.end())
    return text[m.end():end]


def resolve(key, moves_text, other_text, seen=()):
    """(the entry key actually drawn, its body) following the aliases."""
    if key in seen:
        return None
    body = block(moves_text, key, 'moves')
    if body is not None:
        alias = re.search(r"anim: BattleOtherAnims\.(\w+)\.anim", body)
        if alias and 'showEffect' not in body:
            return resolve_other(alias.group(1), other_text)
        return key, body
    m = re.search(r"BattleMoveAnims\['" + re.escape(key) + r"'\]\s*=\s*\{\s*anim: BattleMoveAnims\['(\w+)'\]\.anim", moves_text)
    if m:
        return resolve(m.group(1), moves_text, other_text, seen + (key,))
    return None


def resolve_other(key, other_text):
    body = block(other_text, key, 'other')
    return (key, body) if body is not None else None


def sprites_of(body):
    seen = {}
    for name in EFFECT.findall(body):
        seen[name] = seen.get(name, 0) + 1
    return seen


def main(argv):
    moves_text = Path(argv[0]).read_text(encoding='utf-8')
    other_text = Path(argv[1]).read_text(encoding='utf-8')
    out = Path(argv[2]) if len(argv) > 2 else ROOT / 'move-showdown.json'
    doc = {'about': "Effect sprites named by Pokemon Showdown's battle animation of each move FireRed has no script for (names and counts only; `attacker_moves` counts how often the animation moves the attacker's own body), "
                    'made by tools/showdown_sprites.py; never edited by hand.', 'moves': {}}
    for mid in MOVES:
        key = mid[5:].replace('_', '').lower()
        got = resolve(key, moves_text, other_text)
        if got is None:
            raise SystemExit(f'no Showdown animation for {mid} ({key})')
        doc['moves'][mid] = {'showdown': key, 'drawn_by': got[0], 'sprites': sprites_of(got[1]),
                             'attacker_moves': len(re.findall(r'attacker\.anim\(', got[1]))}
    out.write_text(json.dumps(doc, indent=1) + '\n', encoding='utf-8', newline='\n')
    for mid, v in doc['moves'].items():
        print(mid, v['drawn_by'], v['sprites'], v['attacker_moves'])
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
