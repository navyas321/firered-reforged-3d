"""0.26.0 step O1 (design MOVES-animation-overhaul.md MO-1, MO-2, MO-40; section 1b's recount): reads FireRed's own move
animation scripts as FACTS: which effect pictures (sprite templates) each of the 354 moves draws, how many, in what order, at
which frame, which visual tasks it runs, which sprite graphics it loads (`loadspritegfx` tags) and whether it changes the backdrop. Nothing of the decompilation's pictures is
copied: only names, counts and frames are kept, in move-facts.json (checked in, so the generators and tests need no decompilation checkout).

    python -I tools/move_facts.py [decomp dir] [out file]        (defaults: reference/pokefirered, move-facts.json)
    python -I tools/move_facts.py --recount                        prints section 1b's counts for the design page

The walk follows `call` (a subroutine, expanded each time it is called, so FIRE BLAST's three rings are three), `goto`, and
`return`; a conditional jump takes the way a normal battle takes (not in a contest, the first turn of a Triple Kick, the
strongest arm of a power switch is NOT taken: the first, plain arm is). A `choosetwoturnanim` move's look is its second
(attacking) turn: the first is the charge turn the game already has. `delay N` advances the move's own clock in frames (60 a
second); a wait for the visual tasks adds nothing (FireRed's own length is the longest sprite, which tools/move_sounds.py
measures for the sounds).
"""
import json
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

BACKDROP = {'fadetobg', 'fadetobgfromset', 'changebg'}
JUMPS = {'jumpreteq', 'jumprettrue', 'jumpretfalse', 'jumpargeq', 'jumpifcontest', 'jumpifmoveturn'}


def strip(line):
    line = line.split('@')[0].rstrip()
    return line.strip()


def read_script(path):
    """label -> list of (command, [args])."""
    labels, cur = {}, None
    for raw in Path(path).read_text(encoding='utf-8').splitlines():
        line = strip(raw)
        if not line or line.startswith('.') and not line.startswith('.4byte'):
            continue
        m = re.match(r'^(\w+)::?$', line)
        if m:
            cur = m.group(1)
            labels[cur] = []
            continue
        if cur is None or line.startswith('.4byte'):
            continue
        parts = line.split(None, 1)
        args = [a.strip() for a in parts[1].split(',')] if len(parts) > 1 else []
        labels[cur].append((parts[0], args))
    return labels


def move_table(path):
    """The moves in FireRed's order: [(MOVE_ID, label)]."""
    out, on = [], False
    for raw in Path(path).read_text(encoding='utf-8').splitlines():
        line = strip(raw)
        if line.startswith('gBattleAnims_Moves::'):
            on = True
            continue
        if on:
            m = re.match(r'^\.4byte (Move_\w+)$', line)
            if not m:
                break
            out.append(('MOVE_' + m.group(1)[5:], m.group(1)))
    return out


def walk(labels, start, turn=None):
    """One move's facts. `turn` picks a two-turn move's turn (0 charge, 1 attack); None takes the second when there are two."""
    sprites, tasks, state = [], [], {'frame': 0, 'backdrop': 0, 'steps': 0}
    stack = []

    def run(label, depth=0):
        if depth > 12 or label not in labels:
            return 'stop'
        i = 0
        body = labels[label]
        while i < len(body):
            state['steps'] += 1
            if state['steps'] > 200000:
                return 'stop'
            cmd, a = body[i]
            i += 1
            if cmd == 'createsprite':
                sprites.append({'template': a[0], 'frame': state['frame'], 'args': a[2:]})
            elif cmd == 'createvisualtask':
                tasks.append({'task': a[0], 'frame': state['frame'], 'args': a[2:]})
            elif cmd == 'delay':
                state['frame'] += int(a[0]) if a and a[0].lstrip('-').isdigit() else 0
            elif cmd in BACKDROP:
                state['backdrop'] += 1
            elif cmd == 'call':
                if run(a[0], depth + 1) == 'stop':
                    return 'stop'
            elif cmd == 'goto':
                return run(a[0], depth + 1)
            elif cmd == 'return':
                return 'return'
            elif cmd == 'end':
                return 'stop'
            elif cmd == 'choosetwoturnanim':
                pick = a[1] if turn != 0 else a[0]
                return run(pick, depth + 1)
            elif cmd == 'jumpifmoveturn':
                # the first turn of a move that has two (Triple Kick's counted hits): the leftmost arm
                if turn == 0 or turn is None:
                    return run(a[1], depth + 1)
            elif cmd in JUMPS:
                if cmd == 'jumpifcontest':
                    continue
                continue  # the plain arm (fall through): a power switch's first, weakest case is the next line
        return 'return'

    run(start)
    return sprites, tasks, state


def reach(labels, start):
    """Everything a move's script can show on ANY of its arms (both turns, every conditional case), by distinct names: what
    section 1b of the design counts."""
    seen, todo, sprites, tasks, tags, backdrop, count = set(), [start], [], [], [], False, 0
    while todo:
        label = todo.pop()
        if label in seen or label not in labels:
            continue
        seen.add(label)
        for cmd, a in labels[label]:
            if cmd == 'createsprite':
                sprites.append(a[0])
            elif cmd == 'createvisualtask':
                tasks.append(a[0])
            elif cmd == 'loadspritegfx':
                tags.append(a[0])
            elif cmd in BACKDROP:
                backdrop = True
            elif cmd in ('call', 'goto'):
                todo.append(a[0])
            elif cmd == 'choosetwoturnanim':
                todo += a[:2]
            elif cmd in JUMPS:
                todo.append(a[-1])
    return {'templates': sorted(set(sprites)), 'tasks': sorted(set(tasks)), 'tags': sorted(set(tags)), 'backdrop': backdrop, 'sprites': len(sprites)}


def facts(decomp):
    script = Path(decomp) / 'data' / 'battle_anim_scripts.s'
    labels = read_script(script)
    moves = {}
    for mid, label in move_table(script):
        if mid in ('MOVE_NONE', 'MOVE_COUNT'):
            continue
        sprites, tasks, state = walk(labels, label)
        every = reach(labels, label)
        moves[mid] = {
            'all_templates': every['templates'],
            'all_tasks': every['tasks'],
            'tags': every['tags'],
            'all_backdrop': every['backdrop'],
            'label': label,
            'templates': [[s['template'], s['frame']] for s in sprites],
            'tasks': [[t['task'], t['frame']] for t in tasks],
            'backdrop': state['backdrop'] > 0,
            'frames': state['frame'],
        }
    return moves


# Section 1b's own numbers (counted 2026-12-05 by a short script that follows call and goto), for the printed comparison.
DESIGN = {'moves': 354, 'templates': 321, 'templates_used_by_one_move': 245, 'visual_tasks': 180, 'sprites_median': 5,
          'moves_with_no_sprites': 42, 'moves_with_12_or_more': 90, 'sprites_most': 62, 'moves_that_change_the_backdrop': 49}


def recount(moves):
    """Section 1b's facts. Distinct templates, tasks, the moves with no sprites and the backdrop changers count every arm a script
    can take; the sprites in a move count the ones the played way draws (a call expanded each time)."""
    per_move = Counter()
    for m in moves.values():
        for t in m['all_templates']:
            per_move[t] += 1
    tasks = {t for m in moves.values() for t in m['all_tasks']}
    played = [len(m['templates']) for m in moves.values()]
    every = [len(m['all_templates']) for m in moves.values()]
    return {
        'moves': len(moves),
        'templates': len(per_move),
        'templates_used_by_one_move': sum(1 for n in per_move.values() if n == 1),
        'visual_tasks': len(tasks),
        'sprites_median': sorted(played)[len(played) // 2],
        'moves_with_no_sprites': sum(1 for c in every if c == 0),
        'moves_with_12_or_more': sum(1 for c in played if c >= 12),
        'sprites_most': max(played),
        'moves_that_change_the_backdrop': sum(1 for m in moves.values() if m['all_backdrop']),
    }


def dump(moves):
    """The file's text: the counts, then each move's facts on a line."""
    head = json.dumps({'about': "Facts read from FireRed's move animation scripts by tools/move_facts.py (names, counts and frames only). Never edited by hand.", 'counts': recount(moves)}, indent=1)[:-2]
    lines = [head + ',', ' "moves": {']
    keys = list(moves)
    for i, k in enumerate(keys):
        lines.append(f'  {json.dumps(k)}: {json.dumps(moves[k], separators=(",", ":"))}' + (',' if i + 1 < len(keys) else ''))
    return '\n'.join(lines + [' }', '}']) + '\n'



def main(argv):
    args = [a for a in argv if not a.startswith('--')]
    decomp = Path(args[0]) if args else ROOT / 'reference' / 'pokefirered'
    moves = facts(decomp)
    if '--recount' in argv:
        have = recount(moves)
        for k, v in have.items():
            print(f'{k:34} recount {v:4}  design page {DESIGN[k]:4}')
        return 0
    out = Path(args[1]) if len(args) > 1 else ROOT / 'move-facts.json'
    out.write_text(dump(moves), encoding='utf-8', newline='\n')
    print('wrote', out, recount(moves))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
