"""0.11.0 "a look for every move", step L1 (ML-3, ML-8, ML-10): writes move-looks.json, ONE row for each of the moves the
game ships, from the move's own data. Run by hand when the rules below change; the output is checked in and never edited:

    python -I tools/gen_move_looks.py [modern.json] [showdown checkout] [out file]
    (defaults: the game's data folder's modern.json (FR3D_GAME_DATA, else data/), reference/pokemon-showdown, move-looks.json; run from rust-prototype)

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
sys.path.insert(0, str(Path(__file__).resolve().parent / 'letsgo'))
import game_data  # noqa: E402
import import_modern as im  # the same reader of the pinned source (rows, field)

# The eight recipes of L1 and the sorting that gives every move one of them. Later steps add recipes and re-sort moves.
RECIPES = ['strike', 'projectile', 'beam', 'burst', 'wave', 'aura', 'cloud', 'bite', 'slice', 'punch', 'kick', 'stream', 'bolt', 'fall',
           'rise', 'sound', 'drain', 'stat_up', 'stat_down', 'weather', 'hazard', 'screen', 'protect', 'heal', 'bind', 'blast']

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
    'wave': (38, 72), 'aura': (30, 66), 'cloud': (32, 72),
}
LARGE_EXTRA = 12
MAX_FRAMES = 360


def size_of(category, power):
    """ML-10: a status move is small; under 60 small, 60 to 99 medium, 100 and over large."""
    if category == 'Status':
        return 'small'
    return 'small' if power < 60 else 'medium' if power < 100 else 'large'


TRAP_VOLATILES = {'partiallytrapped', 'trapped', 'leechseed'}
GUARD_VOLATILES = {'protect', 'endure', 'substitute', 'kingsshield', 'spikyshield', 'banefulbunker', 'obstruct', 'maxguard', 'detect'}
FIRE_WATER_STREAMS = {'FIRE', 'WATER', 'POISON'}


def recipe_of(m):
    """The ONE rule that gives a move its recipe (first match wins), from the move's own data: category, power, type (upper
    case), target (the simulator's word), flags (a set), boosts, status, volatile, weather, side_condition, pseudo_weather,
    terrain, selfdestruct, contact, drain, heal. Returns (recipe, why)."""
    flags = m['flags']
    cat = m['category']
    if m['selfdestruct']:
        return 'blast', 'the user blows up'
    if m['weather'] or m['terrain'] or m['pseudo_weather']:
        return 'weather', 'the whole field'
    if m['side_condition']:
        return ('hazard', 'laid on the foe\'s side') if m['target'] in ('foeSide', 'all') else ('screen', 'a screen on its own side')
    if m['drain']:
        return 'drain', 'takes health from the foe'
    if 'sound' in flags:
        return 'sound', 'a sound'
    if m['volatile'] in TRAP_VOLATILES:
        return 'bind', 'binds the foe'
    if cat == 'Status':
        boosts = m['boosts']
        if m['volatile'] in GUARD_VOLATILES:
            return 'protect', 'a guard round the user'
        if m['target'] in FIELD_TARGETS:
            return 'weather', 'the whole field'
        if m['target'] in SIDE_TARGETS:
            return 'screen', 'a screen on its own side'
        if m['target'] in SELF_TARGETS:
            if 'heal' in flags:
                return 'heal', 'heals the user'
            if boosts and not set(boosts) <= DEFENSIVE_STATS:
                return ('stat_down' if all(v < 0 for v in boosts.values()) else 'stat_up'), 'changes its own stats'
            return 'aura', 'a glow on the user'
        if boosts and not (m['status'] or m['volatile']):
            if 'accuracy' in boosts:
                return 'cloud', 'dust in the foe\'s eyes'
            return ('stat_down' if all(v < 0 for v in boosts.values()) else 'stat_up'), 'changes the foe\'s stats'
        return 'cloud', 'a status on the foe'
    if 'bite' in flags:
        return 'bite', 'jaws'
    if 'slicing' in flags:
        return 'slice', 'a cut'
    if 'punch' in flags:
        return 'punch', 'a fist'
    if m['contact'] and m['type'] == 'FIGHTING':
        return 'kick', 'a fighting blow'
    if m['target'] in SPREAD_TARGETS:
        return 'wave', 'hits every foe'
    if m['contact']:
        return 'strike', 'touches the target'
    if 'bullet' in flags:
        return 'projectile', 'a thrown ball'
    if 'recharge' in flags or 'pulse' in flags:
        return 'beam', 'a beam that tires the user or a pulse'
    if cat == 'Special':
        if m['type'] == 'ELECTRIC':
            return 'bolt', 'lightning from above'
        if m['type'] in FIRE_WATER_STREAMS:
            return 'stream', 'a stream of flame, water or acid'
        if m['type'] in DARK_ARTS:
            return 'burst', 'a mind or dark blast'
        if m['power'] >= 90:
            return 'beam', 'a strong ray'
        return 'projectile', 'a shot'
    if m['type'] in ('ROCK', 'ICE'):
        return 'fall', 'things fall from above'
    if m['type'] == 'GROUND':
        return 'rise', 'the ground rises'
    return 'projectile', 'something thrown, not touching'


def joints_of(recipe, m):
    """Where the look starts and ends: the user's joint by the move (a punch: hand, a bite: mouth), the target's centre;
    a look on one Pokemon starts and ends on it. Words of JOINTS."""
    at_self = m['target'] in SELF_TARGETS | SIDE_TARGETS
    side = 'user' if at_self else 'target'
    if recipe in ('strike', 'punch', 'slice', 'kick', 'bite'):
        start = 'hand' if recipe == 'punch' else 'mouth' if recipe == 'bite' else 'feet' if recipe == 'kick' else 'front'
        return f'user.{start}', 'target.center'
    if recipe in ('projectile', 'stream', 'cloud'):
        return 'user.mouth', 'target.center'
    if recipe == 'beam':
        return 'user.shoot', 'target.center'
    if recipe in ('burst', 'sound'):
        return 'user.front', 'target.center'
    if recipe == 'wave':
        return 'user.feet', 'target.feet' if m['target'] != 'all' else 'user.feet'
    if recipe in ('bolt', 'fall', 'rise', 'bind', 'hazard'):
        return 'user.front', 'target.feet' if recipe in ('rise', 'hazard') else 'target.center'
    if recipe == 'drain':
        return 'target.center', 'user.center'
    if recipe in ('aura', 'heal', 'protect', 'screen', 'blast', 'charge'):
        return 'user.center', 'user.center'
    if recipe == 'weather':
        return 'user.feet', 'target.feet'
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
CHARGE_TURN = {'recipe': 'charge', 'body': 'spot', 'start': 'user.center', 'end': 'user.center', 'hit': 30, 'length': 66, 'fast': False}
# (its parts, small, are CHARGE_PARTS, written with the file)

# ML-16: the user's own attack motion by a rule key; the game asks the model for the key's names in this order and takes the
# first it has, the last being today's clip of the move's class ("Attack" for physical, "Special" otherwise). With today's
# models only the last exists, so every move plays exactly the clip it plays now.
MOTIONS = {
    'bite': ['Attack_bite', 'Attack'], 'punch': ['Attack_punch', 'Attack'], 'kick': ['Attack_kick', 'Attack'],
    'tail': ['Attack_tail', 'Attack'], 'horn': ['Attack_horn', 'Attack'], 'wing': ['Attack_wing', 'Attack'], 'slice': ['Attack_slice', 'Attack'],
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
    if m['multihit']:
        # The look plays once for each hit the engine reports: each is shorter.
        hit, length = round(hit * 0.6), round(length * 0.6)
    boosts = m['boosts']
    down = bool(boosts) and all(v < 0 for v in boosts.values())
    parts = specialise(PARTS[recipe], size, m['type'], recipe)
    # A thrown thing (a physical move that does not touch) flies in an arc: what travels from the start to the end bends.
    if body_of(m) == 'step':
        for p in parts:
            if p['kind'] in ('mesh', 'emitter') and p['from'] != p['to']:
                p['path'], p['bend'] = 'arc', 0.15
    return {
        'recipe': recipe, 'type': m['type'], 'size': size, 'start': start, 'end': end,
        'motion': motion_of(m), 'body': body_of(m), 'fast': m['priority'] > 0,
        'hit': hit, 'length': length, 'dir': -1 if down else 1,
        'multi': m['multihit'], 'two_turn': 'charge' in m['flags'],
        'sound': [], 'why': why, 'parts': parts,
        # The camera (ML-5): a look on the user alone keeps the view the attack had; one that travels to or lands on the target uses
        # the view that holds both. The target's push at the hit, as a part of its height (none for a move that does no damage).
        'view': 'user' if end.startswith('user.') and start.startswith('user.') else 'both',
        'push': 0.0 if m['category'] == 'Status' else 0.25 if m['power'] >= 100 else 0.18,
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
        'multihit': im.field(row, 'multihit') is not None, 'drain': im.field(row, 'drain') is not None,
    }


def all_moves(modern, showdown_rows):
    """(constant name, facts) for every shipped move: FireRed's table and the added ones."""
    out = []
    for table in (modern['moves'], modern['added_moves']):
        for mid, v in table.items():
            sid = v['showdown']
            out.append((mid, facts_of(mid, v['power'], v['category'], v['type_name'], showdown_rows[sid], v.get('priority', 0))))
    return out


# ---- the parts of the recipes (an effect is data): the game draws any recipe from these (step L3, the kit) ----
# A piece is one of two kinds. `mesh`: a plain shape (sphere, cone, ring, streak, cylinder, slash arc, a soft `glow` that faces
# the camera) that lives from `t0` to `t1` (parts of the look's length), moves from `from` to `to` (the row's "start" and "end"
# places) by its `path` (straight, an arc, or homing: a swing that closes on the joint), and changes in size and opacity.
# `emitter`: billboards born one after the other from `t0` to `t1` at a point that travels from `from` to `to`, each living `life`
# (a part of the look), thrown at `speed` (heights a second) within `spread` degrees of its `aim`, pulled by `gravity`, growing
# `size`[0] to `size`[1] and fading `alpha`[0] to [1], coloured along the type's ramp, wearing a kit picture (`type` takes the
# type's own) of `frames` sheet frames; `trail` leaves them where the point was (a ribbon); `dense` marks the ones a particle
# library may take over (L7's seam). (A model's shake, tint and the like are FireRed's screen tasks, step L4's, not the kit's.)
# Sizes are fractions of the height of the model `ref` names (what a Pokemon shoots by its own height, what lands on the target by
# the target's, never under 0.3 m and never under a width on screen: the game's); `lift` is how far a mesh rises over its life (times the row's `dir`), `plane` where a ring or glow faces, `count` copies
# of a mesh `lag` of the look apart, `white` how much the type's colour is washed to white, `tail` a streak's length behind its head.
def mesh(shape, frm, to, t0, t1, r, ref='user', grow=(1, 1), alpha=(1, 1), **kw):
    p = {'kind': 'mesh', 'shape': shape, 'from': frm, 'to': to, 't0': t0, 't1': t1, 'r': r, 'ref': ref, 'grow': list(grow), 'alpha': list(alpha)}
    p.update(kw)
    return p


def emitter(frm, to, t0, t1, count, life, speed, spread, size, alpha=(1, 0), ref='target', aim='out', gravity=0.0, picture='type',
            frames=1, trail=False, white=0.0, rises=False, dense=False, inward=False, area=0.0):
    return {'kind': 'emitter', 'from': frm, 'to': to, 't0': t0, 't1': t1, 'count': count, 'life': life, 'speed': speed,
            'spread': spread, 'size': list(size), 'alpha': list(alpha), 'ref': ref, 'aim': aim, 'gravity': gravity,
            'picture': picture, 'frames': frames, 'trail': trail, 'white': white, 'rises': rises, 'dense': dense,
            'inward': inward, 'area': area}


PARTS = {
    # A streak crosses from the user's joint to the target; where it lands a slash, a flash, a ring and sparks open on it, and
    # and sparks fly.
    'strike': [
        mesh('streak', 'start', 'end', 0.08, 0.50, 0.07, tail=0.45, white=0.35),
        mesh('slash', 'end', 'end', 0.48, 0.80, 0.55, ref='target', grow=(0.6, 1.2), alpha=(1, 0), plane='screen', white=0.55),
        mesh('glow', 'end', 'end', 0.50, 0.80, 0.55, ref='target', grow=(0.35, 1.2), alpha=(0.9, 0), white=0.6),
        mesh('ring', 'end', 'end', 0.50, 1.0, 0.45, ref='target', grow=(0.3, 1.7), alpha=(0.9, 0), plane='screen'),
        emitter('end', 'end', 0.50, 0.56, 14, 0.30, 2.6, 180, (0.12, 0.02), gravity=2.5, picture='spark'),
    ],
    # A ball leaves the user's mouth and flies to the target in a ribbon of sparks; it bursts there.
    'projectile': [
        mesh('sphere', 'start', 'end', 0.10, 0.60, 0.15, white=0.3),
        mesh('glow', 'start', 'end', 0.10, 0.60, 0.30, alpha=(0.6, 0.6)),
        emitter('start', 'end', 0.10, 0.60, 20, 0.22, 0.25, 40, (0.14, 0.02), ref='user', aim='path', trail=True),
        mesh('glow', 'end', 'end', 0.60, 1.0, 0.50, ref='target', grow=(0.3, 1.3), alpha=(1, 0), white=0.45),
        mesh('ring', 'end', 'end', 0.60, 1.0, 0.40, ref='target', grow=(0.3, 1.5), alpha=(0.8, 0), plane='screen'),
        emitter('end', 'end', 0.60, 0.64, 12, 0.32, 2.2, 180, (0.12, 0.02), gravity=2.0, picture='spark'),
    ],
    # A ray grows from the user's shooting joint to the target, holds and fades; sparks fly off where it lands.
    'beam': [
        mesh('streak', 'start', 'end', 0.10, 0.90, 0.16, tail=1.0, alpha=(1, 0.0), pulse=True, white=0.2),
        mesh('glow', 'start', 'start', 0.05, 0.60, 0.15, grow=(0.5, 1.2), alpha=(0.9, 0), white=0.3),
        mesh('glow', 'end', 'end', 0.40, 1.0, 0.50, ref='target', grow=(0.4, 1.4), alpha=(1, 0), white=0.5),
        # Rings run down the ray (seen end-on, along the camera's own axis, a ray is a disc: the rings show it runs away).
        mesh('ring', 'start', 'end', 0.10, 0.85, 0.20, grow=(1.0, 1.0), alpha=(0.9, 0.2), plane='path', count=4, lag=0.07, white=0.1),
        emitter('end', 'end', 0.42, 0.85, 22, 0.22, 1.6, 160, (0.1, 0.02), gravity=1.5, picture='spark'),
        emitter('start', 'end', 0.12, 0.50, 14, 0.25, 0.2, 25, (0.12, 0.02), ref='user', aim='path', trail=True, white=0.3),
    ],
    # A mind or dark blast: a thin thread to the target, then a blast, rings and a swirl of motes open on it.
    'burst': [
        mesh('streak', 'start', 'end', 0.0, 0.40, 0.05, tail=0.3, alpha=(0.8, 0.8)),
        mesh('sphere', 'end', 'end', 0.30, 0.85, 0.50, ref='target', grow=(0.2, 1.4), alpha=(0.9, 0), white=0.2),
        mesh('ring', 'end', 'end', 0.35, 0.95, 0.50, ref='target', grow=(0.2, 2.0), alpha=(1, 0), plane='screen', count=2, lag=0.18),
        emitter('end', 'end', 0.32, 0.50, 16, 0.40, 1.0, 180, (0.16, 0.03), aim='out', picture='type', white=0.2),
    ],
    # Rings leave the user's feet and spread across the ground to the target, three after one another, over a rolling dust.
    'wave': [
        mesh('ring', 'start', 'end', 0.05, 0.90, 0.35, grow=(0.6, 1.6), alpha=(0.9, 0.0), plane='ground', count=3, lag=0.14),
        mesh('glow', 'start', 'start', 0.0, 0.35, 0.35, alpha=(0.8, 0), grow=(0.6, 1.2)),
        mesh('glow', 'end', 'end', 0.45, 1.0, 0.45, ref='target', grow=(0.4, 1.3), alpha=(0.9, 0)),
        emitter('start', 'end', 0.05, 0.60, 16, 0.35, 0.35, 70, (0.2, 0.06), ref='user', aim='up', gravity=-0.2, picture='puff', frames=4, white=0.1, trail=True),
    ],
    # A glow about the user, rings rising round it, sparks lifting.
    'aura': [
        mesh('sphere', 'start', 'start', 0.0, 1.0, 0.62, grow=(0.8, 1.15), alpha=(0.0, 0.5), pulse=True, white=0.25),
        mesh('ring', 'start', 'start', 0.05, 0.85, 0.5, grow=(1.1, 0.8), alpha=(0.9, 0.0), plane='ground', lift=0.9, count=2, lag=0.2),
        emitter('start', 'start', 0.05, 0.85, 16, 0.40, 0.7, 30, (0.1, 0.02), ref='user', aim='up', gravity=-0.3, picture='spark', white=0.3),
    ],
    # A puff leaves the user's mouth; a cloud of puffs gathers on the target and drifts up.
    'cloud': [
        mesh('sphere', 'start', 'end', 0.05, 0.40, 0.08, alpha=(0.8, 0.8)),
        emitter('end', 'end', 0.20, 0.80, 20, 0.45, 0.25, 180, (0.12, 0.34), alpha=(0.55, 0), aim='out', gravity=-0.12, picture='puff', frames=4, white=0.15),
    ],
    # Arrows rise (or fall: the row's dir) about the Pokemon the stats change on, over a ring on the ground, with sparks.
    'stat': [
        mesh('cone', 'start', 'start', 0.05, 0.90, 0.16, alpha=(0.0, 0.9), pulse=True, lift=0.8, count=3, lag=0.12, spread=0.30, white=0.3),
        mesh('ring', 'start', 'start', 0.0, 0.70, 0.45, grow=(0.7, 1.2), alpha=(0.8, 0), plane='ground', white=0.2),
        emitter('start', 'start', 0.10, 0.80, 12, 0.35, 0.6, 25, (0.08, 0.02), ref='user', aim='up', picture='spark', white=0.4, rises=True),
    ],
}
# Step L5: the remaining recipes, each by rule from the move's data (recipe_of), each from the kit.
NEW_PARTS = {
    # Two fangs close on the target from above and below; sparks fly where they meet.
    'bite': [
        mesh('streak', 'start', 'end', 0.08, 0.40, 0.07, tail=0.4, white=0.3),
        mesh('cone', 'end', 'end', 0.38, 0.62, 0.20, ref='target', alpha=(0.0, 1.0), pulse=True, lift=-0.30, offy=0.35, white=0.5, count=1),
        mesh('cone', 'end', 'end', 0.38, 0.62, 0.20, ref='target', alpha=(0.0, 1.0), pulse=True, lift=0.30, offy=-0.35, white=0.5, count=1),
        mesh('glow', 'end', 'end', 0.55, 0.85, 0.45, ref='target', grow=(0.4, 1.2), alpha=(0.9, 0), white=0.5),
        emitter('end', 'end', 0.56, 0.60, 12, 0.30, 2.2, 180, (0.11, 0.02), gravity=2.0, picture='spark'),
    ],
    # Two crossing cuts and a flash.
    'slice': [
        mesh('slash', 'end', 'end', 0.40, 0.70, 0.60, ref='target', grow=(0.6, 1.2), alpha=(1, 0), roll=0.0, white=0.6),
        mesh('slash', 'end', 'end', 0.48, 0.78, 0.60, ref='target', grow=(0.6, 1.2), alpha=(1, 0), roll=1.9, white=0.6),
        mesh('glow', 'end', 'end', 0.50, 0.80, 0.50, ref='target', grow=(0.35, 1.2), alpha=(0.8, 0), white=0.6),
        emitter('end', 'end', 0.50, 0.56, 12, 0.28, 2.4, 180, (0.10, 0.02), gravity=2.2, picture='spark'),
    ],
    # A fist: a fast streak, a hard impact star and a shock ring.
    'punch': [
        mesh('streak', 'start', 'end', 0.10, 0.46, 0.12, tail=0.5, white=0.4),
        mesh('sphere', 'end', 'end', 0.46, 0.74, 0.30, ref='target', grow=(0.3, 1.2), alpha=(1, 0), white=0.4),
        mesh('ring', 'end', 'end', 0.46, 0.95, 0.45, ref='target', grow=(0.3, 2.0), alpha=(0.9, 0), plane='screen'),
        emitter('end', 'end', 0.46, 0.50, 16, 0.30, 3.0, 180, (0.14, 0.02), gravity=1.5, picture='spark'),
    ],
    # A leg's sweep low at the target's feet, with dust.
    'kick': [
        mesh('streak', 'start', 'end', 0.10, 0.48, 0.08, tail=0.45, white=0.3),
        mesh('slash', 'end', 'end', 0.46, 0.76, 0.55, ref='target', grow=(0.6, 1.2), alpha=(1, 0), offy=-0.25, roll=1.2, white=0.5),
        mesh('ring', 'end', 'end', 0.48, 0.95, 0.40, ref='target', grow=(0.3, 1.8), alpha=(0.8, 0), plane='ground'),
        emitter('end', 'end', 0.48, 0.60, 12, 0.40, 0.6, 70, (0.14, 0.05), aim='up', gravity=0.5, picture='puff', frames=4, white=0.1),
    ],
    # A steady stream from the mouth to the target (flame, water, acid), splashing where it lands.
    'stream': [
        emitter('start', 'end', 0.08, 0.66, 30, 0.30, 0.25, 12, (0.12, 0.2), ref='user', aim='path', trail=True),
        mesh('glow', 'start', 'start', 0.05, 0.40, 0.28, alpha=(0.8, 0), white=0.4),
        mesh('glow', 'end', 'end', 0.40, 1.0, 0.45, ref='target', grow=(0.4, 1.3), alpha=(0.9, 0), white=0.4),
        emitter('end', 'end', 0.40, 0.85, 16, 0.30, 1.2, 160, (0.12, 0.03), gravity=1.8),
    ],
    # A bolt falls from above onto the target.
    'bolt': [
        mesh('streak', 'over', 'end', 0.30, 0.48, 0.10, tail=0.7, white=0.6),
        mesh('glow', 'end', 'end', 0.46, 0.85, 0.55, ref='target', grow=(0.3, 1.4), alpha=(1, 0), white=0.6),
        mesh('ring', 'end', 'end', 0.48, 0.95, 0.45, ref='target', grow=(0.3, 1.8), alpha=(0.9, 0), plane='ground'),
        emitter('end', 'end', 0.46, 0.60, 18, 0.35, 2.4, 180, (0.12, 0.02), gravity=1.5, picture='spark'),
    ],
    # Things fall from above onto the target (rocks, ice).
    'fall': [
        emitter('over', 'end', 0.20, 0.50, 8, 0.28, 0.0, 10, (0.20, 0.18), aim='path', picture='shard', gravity=0.0, white=0.1),
        mesh('ring', 'end', 'end', 0.46, 0.95, 0.45, ref='target', grow=(0.3, 1.8), alpha=(0.8, 0), plane='ground'),
        mesh('glow', 'end', 'end', 0.48, 0.80, 0.45, ref='target', grow=(0.4, 1.2), alpha=(0.8, 0), white=0.3),
        emitter('end', 'end', 0.48, 0.60, 14, 0.40, 1.6, 140, (0.12, 0.04), aim='up', gravity=2.5, picture='puff', frames=4, white=0.1),
    ],
    # Spikes and earth rise out of the ground at the target.
    'rise': [
        mesh('cone', 'end', 'end', 0.30, 0.70, 0.20, ref='target', alpha=(0.0, 1.0), pulse=True, lift=0.55, offy=-0.55, spread=0.35, count=4, lag=0.04, white=0.1),
        mesh('ring', 'end', 'end', 0.30, 0.90, 0.45, ref='target', grow=(0.3, 1.8), alpha=(0.8, 0), plane='ground'),
        emitter('end', 'end', 0.30, 0.70, 14, 0.40, 0.7, 60, (0.14, 0.05), aim='up', gravity=1.0, picture='puff', frames=4, white=0.1),
    ],
    # Rings of sound spread from the user toward the target.
    'sound': [
        mesh('ring', 'start', 'end', 0.05, 0.90, 0.30, grow=(0.5, 2.4), alpha=(0.9, 0.0), plane='path', count=4, lag=0.12, white=0.3),
        emitter('start', 'end', 0.05, 0.60, 8, 0.45, 0.5, 30, (0.10, 0.04), ref='user', aim='path', picture='ring', white=0.4),
        mesh('glow', 'end', 'end', 0.45, 1.0, 0.45, ref='target', grow=(0.4, 1.3), alpha=(0.9, 0)),
    ],
    # Motes flow from the target to the user, who glows.
    'drain': [
        emitter('start', 'end', 0.15, 0.65, 22, 0.35, 0.2, 20, (0.10, 0.04), ref='user', aim='path', picture='spark', trail=True, white=0.3),
        mesh('glow', 'start', 'start', 0.15, 0.50, 0.40, ref='target', alpha=(0.8, 0), white=0.2),
        mesh('glow', 'end', 'end', 0.60, 1.0, 0.55, ref='user', grow=(0.5, 1.2), alpha=(0.0, 0.8), pulse=True, white=0.3),
    ],
    # Arrows rise about the Pokemon whose stats go up.
    'stat_up': [
        mesh('cone', 'start', 'start', 0.05, 0.90, 0.16, alpha=(0.0, 0.9), pulse=True, lift=0.8, count=3, lag=0.12, spread=0.30, white=0.3),
        mesh('ring', 'start', 'start', 0.0, 0.70, 0.45, grow=(0.7, 1.2), alpha=(0.8, 0), plane='ground', white=0.2),
        emitter('start', 'start', 0.10, 0.80, 12, 0.35, 0.6, 25, (0.08, 0.02), ref='user', aim='up', picture='spark', white=0.4, rises=True),
    ],
    # Arrows fall about the Pokemon whose stats go down, with a dull mist.
    'stat_down': [
        mesh('cone', 'start', 'start', 0.05, 0.90, 0.16, alpha=(0.0, 0.9), pulse=True, lift=0.8, count=3, lag=0.12, spread=0.30, white=0.0),
        mesh('ring', 'start', 'start', 0.0, 0.70, 0.45, grow=(1.2, 0.7), alpha=(0.8, 0), plane='ground', white=0.0),
        emitter('start', 'start', 0.10, 0.80, 12, 0.40, 0.4, 25, (0.12, 0.04), ref='user', aim='up', picture='puff', frames=4, alpha=(0.5, 0), rises=True),
    ],
    # Weather: the whole field is washed, and things fall or drift across it.
    'weather': [
        mesh('glow', 'mid', 'mid', 0.05, 1.0, 1.4, ref='target', alpha=(0.0, 0.5), pulse=True, white=0.1),
        emitter('over', 'over', 0.05, 0.95, 40, 0.40, 1.2, 12, (0.05, 0.05), ref='target', aim='down', gravity=0.5, picture='streak', area=2.2, white=0.2),
    ],
    # A hazard is thrown and lies at the target's feet.
    'hazard': [
        mesh('sphere', 'start', 'end', 0.08, 0.40, 0.10, ref='user', white=0.2),
        mesh('cone', 'end', 'end', 0.40, 1.0, 0.14, ref='target', alpha=(0.0, 0.9), pulse=True, lift=0.15, offy=-0.45, spread=0.4, count=5, lag=0.03, white=0.1),
        mesh('ring', 'end', 'end', 0.40, 0.95, 0.40, ref='target', grow=(0.3, 1.3), alpha=(0.8, 0), plane='ground'),
    ],
    # A screen on the user's own side: a wall of light and rising motes.
    'screen': [
        mesh('glow', 'start', 'start', 0.05, 1.0, 0.9, alpha=(0.0, 0.35), pulse=True, white=0.3),
        mesh('ring', 'start', 'start', 0.05, 0.9, 0.65, alpha=(0.8, 0), plane='screen', grow=(0.6, 1.3)),
        emitter('start', 'start', 0.10, 0.85, 14, 0.40, 0.4, 40, (0.08, 0.02), ref='user', aim='up', picture='spark', white=0.3),
    ],
    # A guard: a dome closes round the user.
    'protect': [
        mesh('sphere', 'start', 'start', 0.0, 1.0, 0.75, alpha=(0.0, 0.45), pulse=True, white=0.35),
        mesh('ring', 'start', 'start', 0.0, 0.7, 0.55, alpha=(0.9, 0), plane='ground', grow=(1.4, 0.8)),
        emitter('start', 'start', 0.05, 0.50, 10, 0.35, 0.3, 180, (0.07, 0.02), ref='user', aim='out', picture='spark', white=0.5),
    ],
    # Healing: green-white motes rise round the user over a soft light.
    'heal': [
        mesh('glow', 'start', 'start', 0.0, 1.0, 0.7, alpha=(0.0, 0.55), pulse=True, white=0.55),
        emitter('start', 'start', 0.05, 0.85, 20, 0.40, 0.6, 35, (0.09, 0.02), ref='user', aim='up', picture='spark', white=0.6, gravity=-0.2),
        mesh('ring', 'start', 'start', 0.05, 0.85, 0.5, grow=(1.1, 0.8), alpha=(0.9, 0.0), plane='ground', lift=0.9, count=2, lag=0.2, white=0.5),
    ],
    # A binding: rings close round the target and hold.
    'bind': [
        mesh('sphere', 'start', 'end', 0.05, 0.30, 0.08, alpha=(0.8, 0.8)),
        mesh('ring', 'end', 'end', 0.30, 0.95, 0.55, ref='target', grow=(1.6, 0.9), alpha=(0.0, 0.9), pulse=True, plane='ground', lift=0.6, count=3, lag=0.1, white=0.1),
        emitter('end', 'end', 0.30, 0.80, 16, 0.40, 0.4, 180, (0.10, 0.03), ref='target', aim='up', picture='puff', frames=4, white=0.1),
    ],
    # The user blows up: a great sphere, rings across the ground, sparks everywhere.
    'blast': [
        mesh('sphere', 'start', 'start', 0.28, 0.80, 0.80, grow=(0.2, 2.0), alpha=(1.0, 0.0), white=0.4),
        mesh('ring', 'start', 'start', 0.30, 0.95, 0.60, grow=(0.5, 3.5), alpha=(0.9, 0.0), plane='ground', count=3, lag=0.1),
        mesh('glow', 'start', 'start', 0.28, 0.90, 1.0, grow=(0.5, 2.0), alpha=(1.0, 0.0), white=0.6),
        emitter('start', 'start', 0.30, 0.38, 30, 0.40, 3.0, 180, (0.16, 0.03), ref='user', gravity=2.0, picture='spark'),
    ],
    # The first turn of a two-turn move: light gathers into the user.
    'charge': [
        emitter('start', 'start', 0.0, 0.55, 24, 0.50, 1.1, 180, (0.10, 0.03), ref='user', picture='spark', white=0.3, inward=True),
        mesh('glow', 'start', 'start', 0.0, 1.0, 0.45, alpha=(0.0, 0.8), pulse=True, grow=(0.6, 1.2), white=0.4),
        mesh('ring', 'start', 'start', 0.0, 0.7, 0.6, grow=(1.8, 0.4), alpha=(0.0, 0.8), pulse=True, plane='ground'),
    ],
}
NEW_FRAMES = {
    'bite': (22, 50), 'slice': (22, 46), 'punch': (20, 44), 'kick': (24, 50), 'stream': (36, 70), 'bolt': (30, 66),
    'fall': (34, 66), 'rise': (30, 66), 'sound': (36, 72), 'drain': (40, 80), 'stat_up': (26, 60), 'stat_down': (26, 60),
    'weather': (40, 90), 'hazard': (36, 72), 'screen': (30, 66), 'protect': (24, 60), 'heal': (30, 66), 'bind': (30, 72),
    'blast': (30, 66), 'charge': (30, 66),
}
PARTS.update(NEW_PARTS)
FRAMES.update(NEW_FRAMES)
del PARTS['stat']
# The first turn of a two-turn move: a charge on the user (the aura's parts).
CHARGE_PARTS = PARTS['charge']

# ML-10: the eighteen type materials: a colour ramp (hot, the type's own, dark) and the kit's own plain picture the type's
# emitters wear. Let's Go's pictures come with step L6. THE ONE table.
TYPE_COLOURS = {
    'NORMAL': (200, 196, 176), 'FIGHTING': (214, 72, 52), 'FLYING': (150, 170, 240), 'POISON': (176, 78, 200),
    'GROUND': (226, 190, 96), 'ROCK': (190, 168, 100), 'BUG': (170, 206, 48), 'GHOST': (130, 100, 190),
    'STEEL': (184, 190, 214), 'FIRE': (255, 126, 40), 'WATER': (64, 140, 255), 'GRASS': (96, 214, 84),
    'ELECTRIC': (255, 220, 40), 'PSYCHIC': (255, 100, 170), 'ICE': (140, 230, 245), 'DRAGON': (110, 80, 240),
    'DARK': (112, 92, 84), 'FAIRY': (250, 160, 220),
}
TYPE_PICTURES = {
    'NORMAL': 'soft', 'FIGHTING': 'spark', 'FLYING': 'streak', 'POISON': 'drop', 'GROUND': 'puff', 'ROCK': 'shard',
    'BUG': 'soft', 'GHOST': 'puff', 'STEEL': 'shard', 'FIRE': 'puff', 'WATER': 'drop', 'GRASS': 'leaf',
    'ELECTRIC': 'spark', 'PSYCHIC': 'ring', 'ICE': 'shard', 'DRAGON': 'puff', 'DARK': 'puff', 'FAIRY': 'spark',
}


def type_material(rgb):
    # The hot end of the ramp is the type's colour a quarter of the way to white (not half: fire reads orange and red, not a pale streak).
    hot = [round(c + (255 - c) * 0.25) for c in rgb]
    dark = [round(c * 0.35) for c in rgb]
    return {'ramp': [hot, list(rgb), dark]}


# ML-10 sizes: what each size does to a recipe's parts (radius, how many particles, how fast they are thrown).
SIZE_COUNT = {'small': 1.0, 'medium': 1.5, 'large': 2.2}
MAX_PARTICLES = 40


def dense_of(picture, type_name):
    """The kind of dense particle an emitter asks a library for (L7's seam), by its picture and the type: puffs are fire for Fire and
    Dragon, spray for Water, smoke for the rest; drops are spray; every other picture is sparks. Fire, smoke and spray are the
    dense emitters (a library may draw them); sparks stay the kit's own. Smoke is drawn with alpha, the others add light."""
    if picture == 'puff':
        kind = 'fire' if type_name in ('FIRE', 'DRAGON') else 'spray' if type_name == 'WATER' else 'smoke'
    elif picture == 'drop':
        kind = 'spray'
    else:
        kind = 'sparks'
    return kind, kind != 'sparks', 'alpha' if kind == 'smoke' else 'add'


# THE READABILITY RULE (at the battle's own view, where the frame is about 6 m high): a piece is never narrower on screen than
# its `min_screen`, its WIDTH as a part of the frame's height: a streak (a beam, a thrown ball's trail, a bolt) a fortieth (0.025) all
# along its run; a blast or a burst's sphere a tenth (0.10); a big flash or a slash a sixteenth (0.06); a stream's and any other
# particle a fiftieth (0.02); anything else about a sixty-sixth (0.015); the weather's wash most of the frame (0.7). The colour
# is the type's at full strength: no piece is washed to white by more than WHITE_MAX, and the ramp's hot end is a quarter white.
WHITE_MAX = 0.2


def min_screen(q, recipe):
    if q['kind'] == 'emitter':
        return 0.025 if recipe == 'weather' else 0.02
    if recipe == 'weather' and q['shape'] == 'glow':
        return 0.7
    if q['shape'] == 'streak':
        return 0.025
    if q['shape'] == 'sphere' and recipe in ('burst', 'blast', 'punch', 'protect'):
        return 0.10
    if q['shape'] in ('slash', 'glow') and q['r'] >= 0.3:
        return 0.06
    return 0.015


def specialise(parts, size, type_name=None, recipe=None):
    """A recipe's parts for a row of `size`, by rule: radii by the size, the emitters' counts and speeds with it, the readability
    floors and the colour at full strength."""
    k = SIZES[size]
    out = []
    for p in parts:
        q = json.loads(json.dumps(p))
        q['min_screen'] = min_screen(q, recipe)
        q['white'] = min(q.get('white', 0.0), WHITE_MAX)
        if q['kind'] == 'mesh':
            q['r'] = round(q['r'] * k, 4)
        elif q['kind'] == 'emitter':
            q['count'] = min(MAX_PARTICLES, max(1, round(q['count'] * SIZE_COUNT[size])))
            q['size'] = [round(v * k, 4) for v in q['size']]
            q['speed'] = round(q['speed'] * k ** 0.5, 4)
            if type_name:
                # The type's own picture, ramp, and the dense asks, written into the row (nothing is looked up at draw time).
                if q['picture'] == 'type':
                    q['picture'] = TYPE_PICTURES[type_name]
                q['ramp'] = type_material(TYPE_COLOURS[type_name])['ramp']
                q['dense_kind'], q['dense'], q['blend'] = dense_of(q['picture'], type_name)
        out.append(q)
    # A glow that starts or ends a streak is never wider than the streak (its radius times its growth at most the streak's own radius)
    # and never brighter (its opacity under the streak's): the streak reads as a streak, not as a ball at its mouth.
    streaks = [q for q in out if q['kind'] == 'mesh' and q['shape'] == 'streak']
    if streaks:
        width = max(q['r'] for q in streaks)
        for q in out:
            if q['kind'] == 'mesh' and q['shape'] == 'glow':
                grow = max(q['grow'])
                if q['r'] * grow > width:
                    q['r'] = round(width / grow, 4)
                q['alpha'] = [round(v * 0.6, 3) for v in q['alpha']]
    # What lands on a target is at most the target's own height across (a radius of half its height, grown): a 0.4 m Pokemon is not
    # hit by a 1 m flash.
    for q in out:
        if q['kind'] == 'mesh' and q['ref'] == 'target' and q['from'] == 'end' and q['to'] == 'end':
            grow = max(q['grow'])
            if q['r'] * grow > 0.5:
                q['r'] = round(0.5 / grow, 4)
    return out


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


def build(modern, showdown_rows, screen_tasks=None, o1_files=None):
    moves = all_moves(modern, showdown_rows)
    if len(moves) != len({mid for mid, _ in moves}):
        sys.exit('a move is in the tables twice')
    rows = {mid: row_of(m) for mid, m in moves}
    if screen_tasks is not None:
        for mid in own_motion_moves(screen_tasks):
            if mid in rows and rows[mid]['body'] in ('lunge', 'step'):
                rows[mid]['body'] = 'own'
    if o1_files is not None:
        # 0.26.0 O2: the 354 FireRed moves play their own script's parts, the type's language and the step of their strength.
        import gen_move_o1
        facts, parts_table, steps, languages = o1_files
        gen_move_o1.apply(rows, modern, facts, parts_table, steps, languages)
    for mid, r in rows.items():
        if r['recipe'] not in RECIPES:
            sys.exit(f'{mid}: {r["recipe"]} is not a recipe')
        if not 0 < r['hit'] <= r['length'] <= MAX_FRAMES:
            sys.exit(f'{mid}: hit {r["hit"]} length {r["length"]}')
    return {
        'format': 2,
        'about': "Made by tools/gen_move_looks.py; never edited by hand. One row per shipped move (ML-3): recipe, type, size, "
                 "start and end joints (ML-8), hit frame and length in frames at 60 a second, the stat arrows' direction, the "
                 "multi-hit and two-turn marks, `sound` (empty: step L2 fills it), and `parts`: the recipe's parts made for "
                 "the row's size (the kit, L3). `recipes` holds each recipe's base parts, `types` the eighteen type materials: "
                 "an effect is data.",
        'sizes': SIZES, 'joints': JOINTS, 'motions': MOTIONS,
        'charge_turn': dict(CHARGE_TURN, view='user', push=0.0, parts=specialise(CHARGE_PARTS, 'small', 'NORMAL', 'charge')),
        'types': {t: dict(type_material(rgb), picture=TYPE_PICTURES[t]) for t, rgb in TYPE_COLOURS.items()},
        'recipes': {k: {'parts': PARTS[k]} for k in RECIPES + ['charge']}, 'moves': rows,
    }


def dump(doc):
    """The file's text: the tables indented, each move's row on a line with its parts one to a line."""
    moves = doc['moves']
    head = {k: v for k, v in doc.items() if k != 'moves'}
    text = json.dumps(head, indent=1)[:-2]
    lines = [text + ',', ' "moves": {']
    keys = list(moves)
    for i, mid in enumerate(keys):
        row = dict(moves[mid])
        parts = row.pop('parts')
        body = json.dumps(row, separators=(',', ':'))[:-1]
        piece = ',\n    '.join(json.dumps(p, separators=(',', ':')) for p in parts)
        lines.append(f'  {json.dumps(mid)}: {body},"parts":[\n    {piece}\n   ]}}' + (',' if i + 1 < len(keys) else ''))
    lines.append(' }')
    lines.append('}')
    return '\n'.join(lines) + '\n'


def main(argv):
    modern_path = Path(argv[1] if len(argv) > 1 else game_data.data_file('modern.json', Path(__file__).resolve().parents[1]))
    src = Path(argv[2] if len(argv) > 2 else 'reference/pokemon-showdown')
    out = Path(argv[3] if len(argv) > 3 else 'move-looks.json')
    modern = json.loads(modern_path.read_text(encoding='utf-8'))
    showdown_rows = im.rows((src / 'data/moves.ts').read_text(encoding='utf-8'))
    tasks_path = Path(__file__).resolve().parents[1] / 'data' / 'move-screen-tasks.json'      # a file of the tools' own, checked in: never the data folder's older copy
    screen_tasks = json.loads(tasks_path.read_text(encoding='utf-8')) if tasks_path.exists() else None
    import gen_move_o1
    root = Path(__file__).resolve().parents[1]
    doc = build(modern, showdown_rows, screen_tasks, gen_move_o1.load_files(root))
    (root / 'move-o1.json').write_text(json.dumps(gen_move_o1.table_doc(gen_move_o1.LAST_TABLE), indent=1) + '\n', encoding='utf-8', newline='\n')
    (root / 'move-big.json').write_text(json.dumps(gen_move_o1.LAST_BIG, indent=1) + '\n', encoding='utf-8', newline='\n')
    out.write_text(json.dumps(doc, indent=1, sort_keys=False) + '\n', encoding='utf-8', newline='\n')
    counts = {}
    for r in doc['moves'].values():
        counts[r['recipe']] = counts.get(r['recipe'], 0) + 1
    print(f'{len(doc["moves"])} moves:', ', '.join(f'{k} {counts.get(k, 0)}' for k in RECIPES))


if __name__ == '__main__':
    main(sys.argv)
