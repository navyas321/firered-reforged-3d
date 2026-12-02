"""0.11.0 "a look for every move", step L1 (ML-3, ML-8, ML-10): writes move-looks.json, ONE row for each of the moves the
game ships, from the move's own data. Run by hand when the rules below change; the output is checked in and never edited:

    python -I tools/gen_move_looks.py [modern.json] [showdown checkout] [out file]
    (defaults: data/modern.json, reference/pokemon-showdown, move-looks.json; run from rust-prototype)

The moves are the 354 of FireRed's table and the added ones of data/modern.json. Each move's facts that the look needs
(its category, whether it touches, its target, type, power, multi-hit, two-turn, what it changes) are read from the move's
row in the pinned Pokemon Showdown data that tools/import_modern.py already reads (the same checkout, the same ids).

A row says: the recipe (one of the first eight, RECIPES), the type (its colour is the game's one table), the size (three
sizes by power, a status move is small), where it starts and ends (a joint of a model by name, "user.mouth", "target.center":
the game reads the joint's place every frame and walks JOINTS' chain when the model lacks it), the hit frame and the length
in frames at 60 a second, the direction of a stat's arrows, the multi-hit and two-turn marks, and `sound` (an empty list
that step L2 fills with FireRed's cues). A recipe is DATA too (RECIPES: its parts): the game draws any recipe from its
parts, so a later step adds a recipe or moves moves to another by editing this file only.
"""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import import_modern as im  # the same reader of the pinned source (rows, field)

# The eight recipes of L1 and the sorting that gives every move one of them. Later steps add recipes and re-sort moves.
RECIPES = ['strike', 'projectile', 'beam', 'burst', 'wave', 'aura', 'cloud', 'stat']

# ML-8: a joint by its word, then the chain the game walks when a model lacks the first (every one of the 151 models has
# EffCenter01, so the chain ends there; a model with none at all takes its own middle).
JOINTS = {
    'mouth': ['EffMouth01', 'EffFront01', 'EffCenter01'],
    'front': ['EffFront01', 'EffAttack01_01', 'EffCenter01'],
    'hand': ['EffHand01', 'EffAttack01_01', 'EffFront01', 'EffCenter01'],
    'shoot': ['EffShoot01_01', 'EffMouth01', 'EffCenter01'],
    'center': ['EffCenter01'],
    'head': ['EffHeadCenter01', 'EffCenter01'],
    'over': ['EffOverHead01', 'EffHeadCenter01', 'EffCenter01'],
    'feet': ['EffFoot01', 'EffCenter01'],
    'tail': ['EffTail01', 'EffCenter01'],
}
# ML-10: three sizes by power (under 60, 60 to 99, 100 and over; a status move is small); what each scales the parts by.
SIZES = {'small': 1.0, 'medium': 1.4, 'large': 2.0}

SELF_TARGETS = {'self', 'adjacentAlly', 'adjacentAllyOrSelf', 'allies'}
SIDE_TARGETS = {'allySide', 'allyTeam'}
FIELD_TARGETS = {'all', 'foeSide'}
SPREAD_TARGETS = {'allAdjacent', 'allAdjacentFoes', 'foeSide'}
DEFENSIVE_STATS = {'def', 'spd', 'evasion'}
DARK_ARTS = {'PSYCHIC', 'DARK', 'GHOST', 'FAIRY'}

# Frames at 60 a second per recipe: (the frame the look reaches the target, the look's whole length). A large move runs
# a little longer. No look is longer than MAX_FRAMES (the hidden run's six seconds).
FRAMES = {
    'strike': (24, 48), 'projectile': (40, 66), 'beam': (42, 90), 'burst': (26, 60),
    'wave': (38, 72), 'aura': (30, 66), 'cloud': (32, 72), 'stat': (26, 60),
}
LARGE_EXTRA = 12
MAX_FRAMES = 360


def size_of(category, power):
    """ML-10: a status move is small; under 60 small, 60 to 99 medium, 100 and over large."""
    if category == 'Status':
        return 'small'
    return 'small' if power < 60 else 'medium' if power < 100 else 'large'


def recipe_of(m):
    """The ONE rule that gives a move its recipe (first match wins). `m` holds the move's own facts: category, power, type
    (upper case), target (the simulator's word), flags (a set), boosts (stat -> change), status, volatile, weather,
    side_condition, pseudo_weather, terrain, selfdestruct, contact. Returns (recipe, why)."""
    flags = m['flags']
    field = bool(m['weather'] or m['terrain'] or m['pseudo_weather'])
    if m['category'] == 'Status':
        boosts = m['boosts']
        if 'sound' in flags:
            return 'wave', 'a sound'
        if m['target'] in FIELD_TARGETS or field:
            return 'wave', 'the whole field'
        if m['target'] in SIDE_TARGETS or m['side_condition']:
            return 'aura', 'a screen or a guard on its own side'
        if m['target'] in SELF_TARGETS:
            if boosts and not set(boosts) <= DEFENSIVE_STATS:
                return 'stat', 'raises its own stats'
            return 'aura', 'a glow on the user'
        if boosts and not (m['status'] or m['volatile']):
            if 'accuracy' in boosts:
                return 'cloud', 'dust in the foe\'s eyes'
            return 'stat', 'changes the foe\'s stats'
        return 'cloud', 'a status on the foe'
    if m['selfdestruct']:
        return 'wave', 'the user blows up'
    if 'sound' in flags:
        return 'wave', 'a sound'
    if m['target'] in SPREAD_TARGETS:
        return 'wave', 'hits every foe'
    if m['contact']:
        return 'strike', 'touches the target'
    if 'bullet' in flags:
        return 'projectile', 'a thrown ball'
    if 'recharge' in flags or 'pulse' in flags:
        return 'beam', 'a beam that tires the user or a pulse'
    if m['category'] == 'Special':
        if m['type'] in DARK_ARTS:
            return 'burst', 'a mind or dark blast'
        if m['power'] >= 90:
            return 'beam', 'a strong ray'
        return 'projectile', 'a shot'
    return 'projectile', 'something thrown, not touching'


def joints_of(recipe, m):
    """Where the look starts and ends: the user's joint by the move (a punch: hand, a bite: mouth), the target's centre;
    a look on one Pokemon starts and ends on it. Words of JOINTS."""
    at_self = m['target'] in SELF_TARGETS | SIDE_TARGETS
    side = 'user' if at_self else 'target'
    if recipe == 'strike':
        start = 'hand' if 'punch' in m['flags'] else 'mouth' if 'bite' in m['flags'] else 'front'
        return f'user.{start}', 'target.center'
    if recipe == 'projectile':
        return 'user.mouth', 'target.center'
    if recipe == 'beam':
        return 'user.shoot', 'target.center'
    if recipe == 'burst':
        return 'user.front', 'target.center'
    if recipe == 'wave':
        return 'user.feet', 'target.feet' if m['target'] != 'all' else 'user.feet'
    if recipe == 'aura':
        return 'user.center', 'user.center'
    if recipe == 'cloud':
        return 'user.mouth', 'target.center'
    return f'{side}.feet', f'{side}.over'


def body_of(m):
    """ML-15 (a): how the user's own body moves, by the move's data. `lunge`: a move that touches carries the user across to
    the target and back; `step`: a physical move that does not touch takes a step from its spot; `spot`: everything else is
    done from the spot. (The kinds that leave the field, recoil and self-destruct are step L4's: they take other words.)"""
    if m['category'] == 'Physical' and m['contact']:
        return 'lunge'
    # A move that hits from the user's own place (every Pokemon beside it, or itself: the ground, a blast) stays on its spot.
    if m['category'] == 'Physical' and m['target'] not in SPREAD_TARGETS and not m['selfdestruct']:
        return 'step'
    return 'spot'


# Step L1 (the two-turn moves, until L4 builds leaving the field): on the FIRST turn of a move whose effect takes two (the
# engine says which turn: the event's `charging`) the look is a charge on the user, the user staying on its spot; the move's
# own row plays on the second turn. The game overlays this on the move's row.
CHARGE_TURN = {'recipe': 'aura', 'body': 'spot', 'start': 'user.center', 'end': 'user.center', 'hit': 30, 'length': 66, 'fast': False}

# ML-16: the user's own attack motion by a rule key; the game asks the model for the key's names in this order and takes the
# first it has, the last being today's clip of the move's class ("Attack" for physical, "Special" otherwise). With today's
# models only the last exists, so every move plays exactly the clip it plays now.
MOTIONS = {
    'bite': ['Attack_bite', 'Attack'], 'punch': ['Attack_punch', 'Attack'], 'kick': ['Attack_kick', 'Attack'],
    'tail': ['Attack_tail', 'Attack'], 'horn': ['Attack_horn', 'Attack'], 'slice': ['Attack_slice', 'Attack'],
    'breath': ['Special_breath', 'Special'], 'plain': ['Attack'],
}


def motion_of(m):
    """The rule key of the user's motion, from the move's own flags (kick, tail, horn, breath come with the re-made models'
    manifest and a later step's rules)."""
    for flag, key in (('bite', 'bite'), ('punch', 'punch'), ('slicing', 'slice')):
        if flag in m['flags']:
            return key
    return 'plain'


def row_of(m):
    recipe, why = recipe_of(m)
    start, end = joints_of(recipe, m)
    size = size_of(m['category'], m['power'])
    hit, length = FRAMES[recipe]
    if size == 'large':
        length += LARGE_EXTRA
    boosts = m['boosts']
    down = bool(boosts) and all(v < 0 for v in boosts.values())
    return {
        'recipe': recipe, 'type': m['type'], 'size': size, 'start': start, 'end': end,
        'motion': motion_of(m), 'body': body_of(m), 'fast': m['priority'] > 0,
        'hit': hit, 'length': length, 'dir': -1 if down else 1,
        'multi': m['multihit'], 'two_turn': 'charge' in m['flags'],
        'sound': [], 'why': why,
    }


# ---- reading a move's facts from the simulator's row ----

def block(row, name):
    """The text of a field of an entry that starts with `name: {` (two tabs in), braces balanced; None when absent."""
    m = re.search(r'(?m)^\t\t' + name + r': \{', row)
    if not m:
        return None
    depth, i = 0, m.end() - 1
    for j in range(i, len(row)):
        if row[j] == '{':
            depth += 1
        elif row[j] == '}':
            depth -= 1
            if depth == 0:
                return row[i + 1:j]
    return None


def word(row, name):
    v = im.field(row, name)
    return v.strip('"\'') if v is not None else None


def facts_of(name, power, category, type_name, row, priority=0):
    """The facts rule `recipe_of` reads, for one move, from its simulator row."""
    flags = set(re.findall(r'(\w+): 1', block(row, 'flags') or ''))
    boosts = {k: int(v) for k, v in re.findall(r'(\w+): (-?\d+)', block(row, 'boosts') or '')}
    return {
        'name': name, 'category': category, 'power': power, 'type': type_name,
        'target': word(row, 'target') or 'normal', 'flags': flags, 'contact': 'contact' in flags, 'boosts': boosts,
        'status': word(row, 'status'), 'volatile': word(row, 'volatileStatus'), 'weather': word(row, 'weather'),
        'side_condition': word(row, 'sideCondition'), 'pseudo_weather': word(row, 'pseudoWeather'),
        'terrain': word(row, 'terrain'), 'priority': priority, 'selfdestruct': word(row, 'selfdestruct') is not None,
        'multihit': im.field(row, 'multihit') is not None,
    }


def all_moves(modern, showdown_rows):
    """(constant name, facts) for every shipped move: FireRed's table and the added ones."""
    out = []
    for table in (modern['moves'], modern['added_moves']):
        for mid, v in table.items():
            sid = v['showdown']
            out.append((mid, facts_of(mid, v['power'], v['category'], v['type_name'], showdown_rows[sid], v.get('priority', 0))))
    return out


# ---- the parts of the recipes (an effect is data): the game draws any recipe from these ----
# A part: shape (sphere, cone, ring, streak, glow), `from` and `to` (where it is at the start and end of its life: "start",
# "end", or "start"/"end" with an offset in the part's own words), t0 and t1 (the part of the look's length it lives in, 0 to
# 1), `r` its radius as a fraction of the model's height (the model it is measured on is `ref`), `grow` its size at the
# start and end of its life, `alpha` its opacity then, `pulse` (opacity rises and falls), `lift` how far it rises over its life
# (a fraction of the height, times the row's `dir`), `plane` (ground, screen, path: where a ring or glow faces), `count`
# copies `lag` of the life apart, `spread` the circle they stand on (a fraction of the height), `white` (0 to 1) how much of the
# type's colour is washed to white, `tail` (a streak's length behind its head, as a part of the path; 1 is all of it).
def part(shape, frm, to, t0, t1, r, ref='user', grow=(1, 1), alpha=(1, 1), **kw):
    p = {'shape': shape, 'from': frm, 'to': to, 't0': t0, 't1': t1, 'r': r, 'ref': ref, 'grow': list(grow), 'alpha': list(alpha)}
    p.update(kw)
    return p


PARTS = {
    # A streak crosses from the user's joint to the target; where it lands a flash and a ring open.
    'strike': [
        part('streak', 'start', 'end', 0.08, 0.50, 0.08, tail=0.45, white=0.35),
        part('glow', 'end', 'end', 0.50, 0.95, 0.40, ref='target', grow=(0.35, 1.3), alpha=(1, 0), plane='screen', white=0.5),
        part('ring', 'end', 'end', 0.50, 1.0, 0.45, ref='target', grow=(0.3, 1.7), alpha=(0.9, 0), plane='screen'),
    ],
    # A ball leaves the user's mouth and flies to the target, with a short tail; it bursts there.
    'projectile': [
        part('sphere', 'start', 'end', 0.10, 0.60, 0.15, grow=(1, 1), white=0.3),
        part('glow', 'start', 'end', 0.10, 0.60, 0.28, alpha=(0.55, 0.55), plane='screen'),
        part('sphere', 'start', 'end', 0.10, 0.66, 0.07, count=3, lag=0.06, alpha=(0.7, 0.0)),
        part('glow', 'end', 'end', 0.60, 1.0, 0.45, ref='target', grow=(0.3, 1.3), alpha=(1, 0), plane='screen', white=0.4),
        part('ring', 'end', 'end', 0.60, 1.0, 0.4, ref='target', grow=(0.3, 1.5), alpha=(0.8, 0), plane='screen'),
    ],
    # A ray grows from the user's shooting joint to the target, holds, and fades.
    'beam': [
        part('streak', 'start', 'end', 0.10, 0.90, 0.12, tail=1.0, alpha=(1, 0.0), pulse=True, white=0.45),
        part('glow', 'start', 'start', 0.05, 0.60, 0.30, grow=(0.5, 1.2), alpha=(0.9, 0), plane='screen', white=0.5),
        part('glow', 'end', 'end', 0.40, 1.0, 0.50, ref='target', grow=(0.4, 1.4), alpha=(1, 0), plane='screen', white=0.5),
    ],
    # A mind or dark blast: a thin thread to the target, then a blast and rings that open on it.
    'burst': [
        part('streak', 'start', 'end', 0.0, 0.40, 0.05, tail=0.3, alpha=(0.8, 0.8)),
        part('sphere', 'end', 'end', 0.30, 0.85, 0.50, ref='target', grow=(0.2, 1.4), alpha=(0.9, 0), white=0.2),
        part('ring', 'end', 'end', 0.35, 0.95, 0.50, ref='target', grow=(0.2, 2.0), alpha=(1, 0), plane='screen', count=2, lag=0.18),
    ],
    # A ring leaves the user's feet and spreads across the ground to the target, three after one another.
    'wave': [
        part('ring', 'start', 'end', 0.05, 0.90, 0.35, grow=(0.6, 1.6), alpha=(0.9, 0.0), plane='ground', count=3, lag=0.14),
        part('glow', 'start', 'start', 0.0, 0.35, 0.35, alpha=(0.8, 0), grow=(0.6, 1.2), plane='screen'),
        part('glow', 'end', 'end', 0.45, 1.0, 0.45, ref='target', grow=(0.4, 1.3), alpha=(0.9, 0), plane='screen'),
    ],
    # A glow about the user, rings rising round it, a few sparks lifting.
    'aura': [
        part('sphere', 'start', 'start', 0.0, 1.0, 0.62, grow=(0.8, 1.15), alpha=(0.0, 0.5), pulse=True, white=0.25),
        part('ring', 'start', 'start', 0.05, 0.85, 0.5, grow=(1.1, 0.8), alpha=(0.9, 0.0), plane='ground', lift=0.9, count=2, lag=0.2),
        part('sphere', 'start', 'start', 0.10, 0.95, 0.05, lift=1.0, count=5, lag=0.07, spread=0.35, alpha=(0.9, 0.0), white=0.5),
    ],
    # A puff leaves the user's mouth; a cloud of puffs gathers on the target and drifts up.
    'cloud': [
        part('sphere', 'start', 'end', 0.05, 0.40, 0.08, alpha=(0.8, 0.8)),
        part('sphere', 'end', 'end', 0.20, 0.97, 0.30, ref='target', grow=(0.6, 1.3), alpha=(0.0, 0.5), pulse=True, lift=0.3, count=6, lag=0.05, spread=0.40, white=0.15),
    ],
    # Arrows rise (or fall: the row's dir) about the Pokemon the stats change on, over a ring on the ground.
    'stat': [
        part('cone', 'start', 'start', 0.05, 0.90, 0.16, grow=(1, 1), alpha=(0.0, 0.9), pulse=True, lift=0.8, count=3, lag=0.12, spread=0.30, white=0.3),
        part('ring', 'start', 'start', 0.0, 0.70, 0.45, grow=(0.7, 1.2), alpha=(0.8, 0), plane='ground', white=0.2),
    ],
}


# L4: where FireRed's own script moves the user's body (data/move-screen-tasks.json: the user slides, lunges, dips, runs an ellipse, winds
# up and lunges, hops), THAT is the movement and the recipe's lunge or step is not also played: the row says `own`. A move whose
# script has none (and an added move whose paired move has none) keeps the recipe's. Nothing is decided at play time.
POSITIONAL_HOWS = {'slide_to_offset', 'slide_to_offset_and_back', 'lunge', 'dip', 'ellipse', 'wind_up_lunge', 'helping_hand_lunges',
                   'extreme_speed_impact', 'water_spout_launch', 'splash_hops', 'slide_off_screen'}


def own_motion_moves(screen_tasks):
    """The ids of the moves whose FireRed script moves the user's body (any turn)."""
    out = set()
    for mid, row in screen_tasks['moves'].items():
        for turn in row['turns']:
            for t in turn['tasks']:
                if t['kind'] in ('body_move', 'battler_move') and t.get('who') == 'attacker' and t.get('how') in POSITIONAL_HOWS:
                    out.add(mid)
    return out


def build(modern, showdown_rows, screen_tasks=None):
    moves = all_moves(modern, showdown_rows)
    if len(moves) != len({mid for mid, _ in moves}):
        sys.exit('a move is in the tables twice')
    rows = {mid: row_of(m) for mid, m in moves}
    if screen_tasks is not None:
        for mid in own_motion_moves(screen_tasks):
            if mid in rows and rows[mid]['body'] in ('lunge', 'step'):
                rows[mid]['body'] = 'own'
    for mid, r in rows.items():
        if r['recipe'] not in RECIPES:
            sys.exit(f'{mid}: {r["recipe"]} is not a recipe')
        if not 0 < r['hit'] <= r['length'] <= MAX_FRAMES:
            sys.exit(f'{mid}: hit {r["hit"]} length {r["length"]}')
    return {
        'format': 1,
        'about': 'Made by tools/gen_move_looks.py; never edited by hand. One row per shipped move (ML-3): recipe, type, size, '
                 'start and end joints (ML-8), hit frame and length in frames at 60 a second, the stat arrows\' direction, the '
                 'multi-hit and two-turn marks, `sound` (empty: step L2 fills it). `recipes` holds each recipe\'s parts: an '
                 'effect is data.',
        'sizes': SIZES, 'joints': JOINTS, 'motions': MOTIONS, 'charge_turn': CHARGE_TURN, 'recipes': {k: {'parts': PARTS[k]} for k in RECIPES}, 'moves': rows,
    }


def main(argv):
    modern_path = Path(argv[1] if len(argv) > 1 else 'data/modern.json')
    src = Path(argv[2] if len(argv) > 2 else 'reference/pokemon-showdown')
    out = Path(argv[3] if len(argv) > 3 else 'move-looks.json')
    modern = json.loads(modern_path.read_text(encoding='utf-8'))
    showdown_rows = im.rows((src / 'data/moves.ts').read_text(encoding='utf-8'))
    tasks_path = modern_path.parent / 'move-screen-tasks.json'
    screen_tasks = json.loads(tasks_path.read_text(encoding='utf-8')) if tasks_path.exists() else None
    doc = build(modern, showdown_rows, screen_tasks)
    out.write_text(json.dumps(doc, indent=1, sort_keys=False) + '\n', encoding='utf-8', newline='\n')
    counts = {}
    for r in doc['moves'].values():
        counts[r['recipe']] = counts.get(r['recipe'], 0) + 1
    print(f'{len(doc["moves"])} moves:', ', '.join(f'{k} {counts.get(k, 0)}' for k in RECIPES))


if __name__ == '__main__':
    main(sys.argv)
