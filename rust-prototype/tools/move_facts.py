"""0.26.0 step O1 (design MOVES-animation-overhaul.md MO-1, MO-2, MO-40; section 1b's recount): reads FireRed's own move
animation scripts as FACTS: which effect pictures (sprite templates) each of the 354 moves draws, how many, in what order, at
which frame, which visual tasks it runs, which sprite graphics it loads (`loadspritegfx` tags) and whether it changes the backdrop. Nothing of the decompilation's pictures is
copied: only names, counts and frames are kept, in move-facts.json (checked in, so the generators and tests need no decompilation checkout).

    python -I tools/move_facts.py [decomp dir] [out file]        (defaults: reference/pokefirered, move-facts.json)
    python -I tools/move_facts.py --recount                        prints section 1b's counts for the design page

The walk follows `call` (a subroutine, expanded each time it is called, so FIRE BLAST's three rings are three), `goto`, and
`return`, and runs on from a label into the next one as the game does (a label is only a place in the script: MACH PUNCH's
`fadetobg` runs on into MachPunchContinue). A conditional jump (`jumpargeq`, `jumpreteq`, `jumprettrue`, `jumpretfalse`) goes
the way the game goes for the answer the question task gave (it runs at once, battle_anim.c:428-429): the answers are
tools/move_sounds.py's QUERIES, the one table of them, in its default scenario (the player's Pokemon attacks the foe in a single
battle outside a contest, the first value of a power level, a weather, a terrain: FOCUS PUNCH's jumpretfalse to
FocusPunchOnOpponent, RETURN's weakest arm), and AnimTask_GetRolloutCounter's first roll (0). A jump on an argument no question
or `setarg` gave stops with a named error. `jumpifcontest` is not taken (a battle), `jumpifmoveturn` takes the first turn (Triple
Kick's counted hits). A sprite whose callback picks its picture from one of
its arguments (`StartSpriteAnim(sprite, gBattleAnimArgs[N])`, read from the decomp's C) is named by that picture,
`template/anim` (gFistFootSpriteTemplate with argument 4 = 0 draws sAnim_Fist: gFistFootSpriteTemplate/sAnim_Fist). A `choosetwoturnanim` move's look is its second
(attacking) turn: the first is the charge turn the game already has. `delay N` advances the move's own clock in frames (60 a
second); a wait for the visual tasks adds nothing (FireRed's own length is the longest sprite, which tools/move_sounds.py
measures for the sounds).
"""
import json
import re
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import move_sounds as ms

ROOT = Path(__file__).resolve().parents[1]

BACKDROP = {'fadetobg', 'fadetobgfromset', 'changebg'}
JUMPS = {'jumpreteq', 'jumprettrue', 'jumpretfalse', 'jumpargeq', 'jumpifcontest', 'jumpifmoveturn'}


def strip(line):
    line = line.split('@')[0].rstrip()
    return line.strip()


def read_script(path):
    """label -> list of (command, [args]); the labels keep the script's order, so a label's body runs on into the next (NEXT)."""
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


def next_labels(labels):
    """label -> the label written after it in the script, where a body with no `end`, `goto` or `return` runs on to."""
    keys = list(labels)
    return dict(zip(keys, keys[1:]))



def sprite_anims(decomp):
    """template -> (N, [anim names]) for every sprite template whose callback starts its picture from argument N
    (`StartSpriteAnim(sprite, gBattleAnimArgs[N])` in its body, the anim table its `.anims` names): the sprite draws anim N of the
    table (from anim k when `.anims = &table[k]`). Five callbacks do it inside a branch, and the picture is still anim N:
    AnimFurySwipes (battle_anim_effects_2.c:3634-3638), AnimPerishSongMusicNote (:3761-3766), AnimWillOWispOrb
    (battle_anim_fire.c:1059-1063) and AnimIngrainRoot (battle_anim_effects_1.c:2930-2937) on their first frame, which every sprite
    runs; AnimGuillotinePincer (battle_anim_effects_2.c:1937-1943) only when the argument is not 0, and a sprite starts on anim 0
    without it. AnimFistOrFootRandomPos draws a random anim when the argument is below 0 (battle_anim_fight.c:467-469):
    sprite_name() stops on such an argument. A function that starts a picture from an argument and is not read here stops the build."""
    text = '\n'.join(f.read_text(encoding='utf-8', errors='replace') for f in sorted((Path(decomp) / 'src').glob('*.c')))
    call = r'StartSpriteAnim\(sprite, gBattleAnimArgs\[(\d)\]\)'
    tables = {m.group(1): [x.strip().lstrip('&') for x in m.group(2).split(',') if x.strip()]
              for m in re.finditer(r'const union AnimCmd \*\s*const (\w+)\[\]\s*=\s*\{(.*?)\};', text, re.S)}
    funcs = {m.group(1): m.group(2)
             for m in re.finditer(r'\n(?:static )?void (\w+)\(struct Sprite\s*\*\s*sprite\)\n\{(.*?)\n\}', text, re.S)}
    read = sum(len(re.findall(call, body)) for body in funcs.values())
    if read != len(re.findall(call, text)):
        raise SystemExit(f'{len(re.findall(call, text)) - read} StartSpriteAnim(sprite, gBattleAnimArgs[..]) calls are outside the sprite callbacks read here')
    out = {}
    for m in re.finditer(r'const struct SpriteTemplate (\w+)\s*=\s*\{(.*?)\};', text, re.S):
        anims = re.search(r'\.anims\s*=\s*(&?)(\w+)(?:\[(\d+)\])?', m.group(2))
        callback = re.search(r'\.callback\s*=\s*(\w+)', m.group(2))
        if not anims or not callback or callback.group(1) not in funcs:
            continue
        arg = re.search(call, funcs[callback.group(1)])
        if not arg:
            continue
        if anims.group(1) != bool(anims.group(3)) * '&':
            raise SystemExit(f'{m.group(1)}: .anims {anims.group(0)} is not a table or &table[k]')
        table = tables[anims.group(2)][int(anims.group(3) or 0):]
        if len(table) > 1:       # a table of one picture names nothing more than its template
            out[m.group(1)] = (int(arg.group(1)), table)
    return out


def sprite_name(template, args, anims, env):
    """The name a drawn sprite goes by: its template, or `template/anim` when its callback picks the picture from an argument."""
    if template not in anims:
        return template
    n, table = anims[template]
    value = env.value(args[3 + n]) if len(args) > 3 + n else None
    if value is None or not 0 <= value < len(table):
        raise SystemExit(f'{template}: argument {n} is {args[3 + n:4 + n]}, not a picture of {table}')
    return f'{template}/{table[value]}'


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


def walk(labels, start, anims, env, turn=None):
    """One move's facts. `turn` picks a two-turn move's turn (0 charge, 1 attack); None takes the second when there are two."""
    sprites, tasks, state = [], [], {'frame': 0, 'backdrop': 0, 'steps': 0}
    answers = {}            # gBattleAnimArgs[i] as the question tasks and `setarg` wrote them
    following = next_labels(labels)

    def number(token):
        v = env.value(token)
        if v is None:
            raise SystemExit(f'{start}: cannot read {token!r}')
        return v

    def jump_if(arg, want, label, depth):
        if arg not in answers:
            raise SystemExit(f'{start}: a jump on argument {arg} that no question task or setarg gave')
        return run(label, depth + 1) if answers[arg] == want else None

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
                sprites.append({'template': sprite_name(a[0], a, anims, env), 'frame': state['frame'], 'args': a[2:]})
            elif cmd == 'createvisualtask':
                tasks.append({'task': a[0], 'frame': state['frame'], 'args': a[2:]})
                if a[0] in ms.QUERIES:
                    arg, domain = ms.QUERIES[a[0]]
                    answers[arg] = domain[0]
                elif a[0] == 'AnimTask_GetRolloutCounter':
                    answers[number(a[2])] = 0        # the first roll
            elif cmd == 'setarg':
                answers[number(a[0])] = number(a[1]) & 0xFFFF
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
            elif cmd in ('jumpargeq', 'jumpreteq', 'jumprettrue', 'jumpretfalse'):
                arg, want, to = {'jumpargeq': lambda: (number(a[0]), number(a[1]), a[2]),
                                 'jumpreteq': lambda: (ms.ARG_RET, number(a[0]), a[1]),
                                 'jumprettrue': lambda: (ms.ARG_RET, 1, a[0]),
                                 'jumpretfalse': lambda: (ms.ARG_RET, 0, a[0])}[cmd]()
                went = jump_if(arg, want, to, depth)
                if went is not None:
                    return went
            elif cmd == 'jumpifcontest':
                continue  # a battle, not a contest
        if label in following:
            return run(following[label], depth)       # no `end`, `goto` or `return`: the script runs on into the next label
        return 'return'

    run(start)
    return sprites, tasks, state


def reach(labels, start, anims, env):
    """Everything a move's script can show on ANY of its arms (both turns, every conditional case), by distinct names: what
    section 1b of the design counts."""
    seen, todo, sprites, tasks, tags, backdrop, count = set(), [start], [], [], [], False, 0
    following = next_labels(labels)
    while todo:
        label = todo.pop()
        if label in seen or label not in labels:
            continue
        seen.add(label)
        if label in following and (not labels[label] or labels[label][-1][0] not in ('end', 'goto', 'return', 'choosetwoturnanim')):
            todo.append(following[label])
        for cmd, a in labels[label]:
            if cmd == 'createsprite':
                sprites.append(sprite_name(a[0], a, anims, env))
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
    anims = sprite_anims(decomp)
    env = ms.Env(ms.load_defines(Path(decomp)))
    moves = {}
    for mid, label in move_table(script):
        if mid in ('MOVE_NONE', 'MOVE_COUNT'):
            continue
        sprites, tasks, state = walk(labels, label, anims, env)
        every = reach(labels, label, anims, env)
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
        for t in {t.partition('/')[0] for t in m['all_templates']}:     # templates, not the pictures a template's argument picks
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
