"""0.26.0 step O1 (design MOVES-animation-overhaul.md MO-4, MO-10 to MO-17): writes move-o1.json, ONE row for each of the 354 FireRed
moves that says what the new look is made of, from data only: the move's STEP of strength (move-steps.json, MO-14 to MO-17), the
FORMS of our own kit its script's pictures stand for (move-parts.json, MO-2), its type's LANGUAGE (move-languages.json, MO-10 to
MO-13) and the SIGNATURE that tells it from every other move (MO-4). The signature is built up by a LADDER: each rung adds one more
thing that can be seen, and a move stops at the first rung where nobody else shares its signature, so two moves never look alike.

    python -I tools/gen_move_o1.py [decomp dir] [out file]    (defaults: reference/pokefirered, move-o1.json)

Only names, counts and frames are read from FireRed's scripts (tools/move_facts.py); nothing of any game is copied (MO-36 to MO-40).
The existing move-looks.json is not changed here: wiring these rows into the parts the game plays is step O2.
"""
import hashlib
import json
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parent / 'letsgo'))
import game_data  # noqa: E402
import gen_move_looks as g

ROOT = Path(__file__).resolve().parents[1]
OHKO = {'MOVE_FISSURE', 'MOVE_GUILLOTINE', 'MOVE_HORN_DRILL', 'MOVE_SHEER_COLD'}
# The six moves that are big by name, whatever their power (MO-18).
SIGNATURE_MOVES = {'MOVE_AEROBLAST', 'MOVE_SACRED_FIRE', 'MOVE_DOOM_DESIRE', 'MOVE_PSYCHO_BOOST', 'MOVE_LUSTER_PURGE', 'MOVE_MIST_BALL'}
LADDER = ['forms', 'pictures', 'timing', 'tasks', 'body', 'stage', 'parts']


FPS = 60
MAX_PIECES = 16        # MO-32
MAX_ALIVE = 400        # MO-32: particles alive at once, counted as the sum of the emitters' counts
BIG = {}               # the big moves' staging (gen_move_big.table), set by apply()
LAST_BIG = {}
LAST_TABLE = {}        # the no-twins table of the last apply(), for main()

# A form's path word -> (from, to, whose height, the kit's mover, extras, how its time is placed).
PATHS = {
    'travel': ('start', 'end', 'user', 'straight', {}, 'launch'),
    'arc': ('start', 'end', 'user', 'arc', {'bend': 0.35}, 'launch'),
    'homing': ('start', 'end', 'user', 'homing', {'bend': 0.3}, 'launch'),
    'fall': ('over', 'end', 'target', 'straight', {}, 'launch'),
    'at_target': ('end', 'end', 'target', 'straight', {}, 'impact'),
    'rise': ('end', 'end', 'target', 'straight', {'lift': 0.8}, 'impact'),
    'orbit': ('end', 'end', 'target', 'straight', {'count': 4, 'lag': 0.06, 'spread': 0.45}, 'impact'),
    'scatter': ('end', 'end', 'target', 'straight', {}, 'impact'),
    'mid': ('mid', 'mid', 'user', 'straight', {}, 'impact'),
    'at_user': ('start', 'start', 'user', 'straight', {}, 'user'),
    'inward': ('start', 'start', 'user', 'straight', {'inward': True}, 'user'),
}
AIMS = {'travel': 'path', 'arc': 'path', 'homing': 'path', 'fall': 'down', 'rise': 'up', 'inward': 'out', 'at_target': 'out',
        'orbit': 'out', 'scatter': 'out', 'mid': 'out', 'at_user': 'out'}


def step_of(mid, power, category, steps):
    """The step 1 to 5 a move is dressed in: by its power at the table's edges; a status move 1; a one-hit knock-out 5."""
    if mid in OHKO or mid in SIGNATURE_MOVES:
        return 5
    if category == 'Status':
        return 1
    for row in steps['steps']:
        if row['power_to'] is not None and power <= row['power_to']:
            return row['step']
    return 5


def window(kind, ff, hit_f):
    """Where in the look (parts of its length) a piece of a form is born, from the frame its script drew it at (ff, 0 to 1)."""
    if kind == 'launch':
        return 0.05 + 0.25 * ff
    if kind == 'user':
        return 0.02 + 0.2 * ff
    return min(0.9, max(0.05, hit_f - 0.03 + 0.3 * ff * (1 - hit_f)))


def piece_of(form, spec, ff, hit_f, length, typ, lang, k, count_k, first_mesh):
    """One piece of the look for a form of the parts table (MO-2): the kit's own mesh or emitter, in the type's two colours."""
    from_, to, ref, mover, extra, when = PATHS[spec['path']]
    t0 = window(when, ff, hit_f)
    dark = lang['blend'] == 'dark'
    if spec['kind'] == 'mesh':
        life = max(spec['life'] / length, 0.08)
        t1 = max(hit_f, t0 + 0.1) if when == 'launch' else t0 + life
        t0, t1 = min(t0, 0.95), min(1.0, t1)
        grow = list(spec.get('grow', [1, 1]))
        if extra.get('inward'):
            grow = [1.7, 0.3]
        q = g.mesh(spec['shape'], from_, to, round(t0, 3), round(max(t1, t0 + 0.04), 3), round(spec['r'] * k, 4), ref=ref, grow=grow,
                   alpha=(1, 0),
                   white=min(spec.get('white', 0.0), g.WHITE_MAX) if not dark else 0.0)
        for key in ('pulse', 'tail'):
            if key in spec:
                q[key] = spec[key]
        if lang['fade_in'] and first_mesh:
            q['pulse'] = True      # it fades in from nothing and out again
        if lang['flicker'] and spec['shape'] == 'glow':
            q['pulse'] = True
        for key in ('lift', 'count', 'lag', 'spread'):
            if key in extra:
                q[key] = extra[key]
        if 'count' in spec:
            q['count'] = max(q.get('count', 1), spec['count'])
            q.setdefault('lag', 0.05)
        q['path'], q['bend'] = mover, extra.get('bend', 0.0)
        q['plane'] = 'path' if spec['shape'] == 'ring' and spec['path'] == 'travel' else 'ground' if spec['shape'] == 'ring' and spec['path'] == 'at_user' else 'screen'
        q['blend'] = 'dark' if dark else 'add'
        q['min_screen'] = g.min_screen(q, 'strike')
        return q
    life = spec['life']
    t1 = max(hit_f, t0 + 0.1) if when == 'launch' else min(1.0, t0 + max(0.15, life * 1.5))
    t0 = min(t0, 0.95)
    count = max(1, min(g.MAX_PARTICLES, round(spec['count'] * count_k)))
    q = g.emitter(from_, to, round(t0, 3), round(max(t1, t0 + 0.05), 3), count, life, round(spec['speed'] * lang['tempo'], 4), spec['spread'],
                  [round(v * k, 4) for v in spec['size']], ref=ref, aim=AIMS[spec['path']], gravity=spec.get('gravity', lang['gravity']),
                  picture=spec['picture'], frames=4 if spec['picture'] == 'puff' else 1, trail=bool(spec.get('trail')),
                  white=min(spec.get('white', 0.0), g.WHITE_MAX), inward=bool(extra.get('inward')))
    return finish_emitter(q, typ, lang, spec['kind'] == 'emitter' and spec.get('blend'))


def finish_emitter(q, typ, lang, blend=None):
    """The type's own written into an emitter (nothing is looked up at draw time): its ramp is the accent at the hot end, the
    type's colour, then the type's dark; the dense asks; the blend (dark types draw with alpha: they take light away)."""
    own, accent = lang['own'], lang['accent']
    q['ramp'] = [list(accent), list(own), [round(c * 0.35) for c in own]]
    q['dense_kind'], q['dense'], q['blend'] = g.dense_of(q['picture'], typ)
    if blend == 'alpha' or lang['blend'] == 'dark':
        q['blend'] = 'alpha'
    q['min_screen'] = g.min_screen(q, 'strike')
    return q


def signature_piece(sig, typ, lang, hit_f, length, k):
    """One of the type's signature pieces (MO-10 to MO-13): at the run, at the hit or after it."""
    if sig['at'] == 'run':
        t0, t1, from_, to = 0.05, max(hit_f, 0.15), 'start', 'end'
    elif sig['at'] == 'hit':
        t0, t1, from_, to = hit_f, min(1.0, hit_f + 0.2), 'end', 'end'
    else:
        t0, t1, from_, to = min(0.9, hit_f + 0.05), 1.0, 'end', 'end'
    if sig['kind'] == 'mesh':
        life = max(sig['life'], 0.1)
        t1 = min(1.0, t0 + life) if sig['at'] != 'run' else t1
        q = g.mesh(sig['shape'], from_, to, round(t0, 3), round(max(t1, t0 + 0.04), 3), round(sig['r'] * k, 4), ref='target' if to == 'end' else 'user',
                   grow=sig.get('grow', [1, 1]), alpha=sig['alpha'], white=min(sig.get('white', 0.0), g.WHITE_MAX), plane=sig.get('plane', 'screen'))
        for key in ('pulse', 'tail', 'lag'):
            if key in sig:
                q[key] = sig[key]
        if sig.get('count', 1) > 1:
            q['count'] = sig['count']
        q['path'], q['bend'], q['blend'] = 'straight', 0.0, 'dark' if lang['blend'] == 'dark' else 'add'
        q['min_screen'] = g.min_screen(q, 'strike')
        return q
    q = g.emitter(from_, to, round(t0, 3), round(max(t1, t0 + 0.05), 3), min(g.MAX_PARTICLES, sig['count']), sig['life'],
                  round(sig['speed'] * lang['tempo'], 4), sig['spread'], [round(v * k, 4) for v in sig['size']], ref='target' if to == 'end' else 'user',
                  aim=sig.get('aim', lang['aim']), gravity=sig['gravity'], picture=sig['picture'], frames=4 if sig['picture'] == 'puff' else 1,
                  trail=bool(sig.get('trail')), white=min(sig.get('white', 0.0), g.WHITE_MAX))
    return finish_emitter(q, typ, lang, sig.get('blend'))


def step_pieces(names, hit_f, typ, lang, windup_f, length):
    """What a step adds to the script's own parts (MO-14 to MO-17)."""
    dark = lang['blend'] == 'dark'
    blend = 'dark' if dark else 'add'
    out = []
    for name in names:
        if name == 'core':
            q = g.mesh('glow', 'end', 'end', round(hit_f - 0.02, 3), round(min(1.0, hit_f + 0.16), 3), 0.28, ref='target', grow=(0.4, 1.3), alpha=(1, 0), white=0.5 if not dark else 0.0)
        elif name == 'trail':
            q = g.mesh('streak', 'start', 'end', 0.05, round(max(hit_f, 0.12), 3), 0.05, tail=0.5, alpha=(0.8, 0.2), white=0.3 if not dark else 0.0)
        elif name == 'gather':
            q = g.mesh('glow', 'start', 'start', 0.0, round(max(hit_f - 0.02, 0.1), 3), 0.45, grow=(1.6, 0.4), alpha=(0.0, 0.9), white=0.4 if not dark else 0.0)
        elif name == 'shockwave':
            q = g.mesh('ring', 'end', 'end', round(hit_f, 3), round(min(1.0, hit_f + 0.3), 3), 0.9, ref='target', grow=(0.2, 2.0), alpha=(0.9, 0), plane='ground', white=0.2 if not dark else 0.0)
        elif name == 'flash':
            q = g.mesh('glow', 'end', 'end', round(hit_f - 0.01, 3), round(min(1.0, hit_f + 0.1), 3), 0.9, ref='target', grow=(0.6, 1.4), alpha=(0.7, 0), white=0.9 if not dark else 0.0, pulse=True)
        elif name == 'debris':
            q = g.emitter('end', 'end', round(hit_f, 3), round(min(1.0, hit_f + 0.3), 3), 10, 0.4, 2.0, 160, (0.1, 0.03), ref='target', aim='out', gravity=2.0, picture='shard')
            out.append(finish_emitter(q, typ, lang))
            continue
        else:
            raise SystemExit(f'step piece {name}')
        q['path'], q['bend'], q['blend'] = 'straight', 0.0, blend
        q.setdefault('plane', 'screen')
        q['min_screen'] = g.min_screen(q, 'strike')
        out.append(q)
    return out


def wave_pieces(hit_f, typ, lang, k, rgb=None):
    """THE WAVE RULE: every move that is a wave (the `wave` recipe: it hits every foe or the whole field; and every move whose script
    sweeps a surf wave over the stage) draws a wave that CROSSES the stage from the user to the target: crests (the kit's crescent,
    facing the camera) and rings on the ground, a few copies one after another, run from the user's feet to the target's over the run
    and are still on their way, near the target, a fifth of the look after the hit, so a player sees the wave at the hit and after it."""
    dark = lang['blend'] == 'dark'
    blend = 'dark' if dark else 'add'
    t1 = round(min(0.95, max(hit_f + 0.2, HOLD_TO)), 3)
    crest = g.mesh('slash', 'start', 'end', 0.04, t1, round(0.8 * k, 4), ref='user', grow=(0.8, 1.4), alpha=(0.95, 0.4), plane='screen',
                   white=0.0 if dark else 0.15, count=3, lag=0.08, offy=0.3)
    roll = g.mesh('ring', 'start', 'end', 0.04, t1, round(0.5 * k, 4), ref='user', grow=(0.8, 2.0), alpha=(0.9, 0.2), plane='ground',
                  white=0.0 if dark else 0.1, count=3, lag=0.1)
    out = []
    for q in (crest, roll):
        if rgb:
            q['rgb'] = list(rgb)     # muddy water's wave is the colour of mud, not of its type (AnimTask_CreateSurfWave's argument is TRUE)
        q['path'], q['bend'], q['blend'] = 'straight', 0.0, blend
        q['min_screen'] = g.min_screen(q, 'strike')
        out.append(q)
    return out


HOLD_TO = 0.8


CONTACT = ('strike', 'punch', 'kick', 'slice', 'bite')


def contact_hit(parts, hit_f, typ, lang, size, step):
    """THE CONTACT RULE: a hit of the body (a strike, punch, kick, slice or bite) is a short starburst: two to four crossing cuts (by the step), a flash and
    a few streaks, gone a few frames after the hit (the target's own hurt clip is its recoil). Never a dome: a dome is a screen or a
    guard. What lands on the target of the recipe's own parts is replaced by it; what flies to the target stays."""
    kept = [p for p in parts if not (p['from'] == 'end' and p['to'] == 'end' and p.get('ref', 'target') == 'target' and p.get('plane') != 'ground')]
    dark = lang['blend'] == 'dark'
    t0, t1 = round(max(0.0, hit_f - 0.03), 3), round(min(1.0, hit_f + 0.12), 3)
    fresh = []
    # (a stronger step has more cuts in its star: two, three, four; the test of MO-14 wants each step to have more parts)
    cuts = 2 if step < 3 else 3 if step < 5 else 4
    for roll in [i * 3.14159 / cuts for i in range(cuts)]:
        fresh.append(g.mesh('slash', 'end', 'end', t0, t1, 0.3, ref='target', grow=(0.5, 1.3), alpha=(1, 0), plane='screen', roll=roll, white=0.4))
    fresh.append(g.mesh('glow', 'end', 'end', t0, round(min(1.0, hit_f + 0.1), 3), 0.3, ref='target', grow=(0.4, 1.3), alpha=(1, 0), white=0.5))
    k = g.SIZES[size]
    for q in fresh:
        q['r'] = round(q['r'] * k, 4)
        q['white'] = min(q['white'], g.WHITE_MAX) if not dark else 0.0
        q['path'], q['bend'], q['blend'], q['plane'] = 'straight', 0.0, 'dark' if dark else 'add', 'screen'
        q['min_screen'] = g.min_screen(q, 'strike')
    streaks = g.emitter('end', 'end', round(hit_f, 3), round(min(0.97, hit_f + 0.04), 3), min(g.MAX_PARTICLES, round(8 * g.SIZE_COUNT[size])), 0.2, 2.4,
                        180, (round(0.12 * k, 4), round(0.02 * k, 4)), picture='streak')
    fresh.append(finish_emitter(streaks, typ, lang))
    parts[:] = kept + fresh
    return parts


def jag_bolt(parts, hit_f):
    """THE BOLT RULE: a bolt that falls from above onto the target is a jagged bolt (a line of segments that swing to either side), not a
    block; it is on from before the hit to a little after it, and the flash on the target (the recipe's own glow) opens as it lands."""
    for p in parts:
        if p['kind'] == 'mesh' and p['shape'] == 'streak' and p['from'] == 'over' and p['to'] == 'end':
            p['count'], p['lag'], p['spread'], p['jag'] = 7, 0.0, 0.0, 0.12
            p['t0'] = round(max(0.0, hit_f - 0.1), 3)
            p['t1'] = round(min(1.0, max(p['t1'], hit_f + 0.25)), 3)
            p['alpha'] = [1, 0.5]
            p['pulse'] = False
            p['r'] = round(min(p['r'], 0.05), 4)
            p['min_screen'] = 0.012
    return parts


def hold_through(parts):
    """THE HOLD RULE: what lands on the target lasts through the row, to the move's end: nothing of it is gone before 70 percent, so
    the look can be read at any moment. A part on the target (from and to `end`) lives to HOLD_TO of the look at least; an emitter
    on the target is born over a window that ends early enough that its last particle is alive then. What flies from the user to
    the target (or is the user's own wind-up) ends where it arrives, as it must: it is the same piece, not a second one."""
    for p in parts:
        if p['from'] != 'end' or p['to'] != 'end':
            continue
        if p['kind'] == 'mesh':
            p['t1'] = round(max(p['t1'], min(1.0, HOLD_TO)), 3)
            # It has not faded away by 70 percent: at that moment it is at half its opacity at least.
            span = p['t1'] - p['t0']
            w70 = (0.7 - p['t0']) / span if span > 0 else 1.0
            if not p.get('pulse') and 0.5 < w70 <= 1.0 and p['alpha'][1] < p['alpha'][0]:
                p['alpha'] = [p['alpha'][0], round(max(p['alpha'][1], p['alpha'][0] * (1 - 0.5 / w70)), 3)]
        else:
            p['t1'] = round(min(0.97, max(p['t1'], HOLD_TO - p['life'])), 3)
            # A cluster: its particles are born over a patch of the target (a share of its reach).
            if p['picture'] != 'streak' and not p.get('area'):
                p['area'] = 0.4
    return parts


def hit_flash(parts, hit_f, lang):
    """THE HIT RULE: a move that lands on a target has something on it at the hit: a flash of light (alpha-blended for the dark types)
    when no part of its look is a mesh on the target. The game sizes it from the target's screen size, like every part that lands."""
    if len(parts) >= MAX_PIECES or any(p['kind'] == 'mesh' and p['from'] == 'end' and p['to'] == 'end' for p in parts):
        return parts
    dark = lang['blend'] == 'dark'
    q = g.mesh('glow', 'end', 'end', round(max(0.0, hit_f - 0.03), 3), HOLD_TO, 0.3, ref='target', grow=(0.5, 1.2), alpha=(1, 0), white=0.0 if dark else 0.4)
    q['path'], q['bend'], q['blend'], q['plane'] = 'straight', 0.0, 'dark' if dark else 'add', 'screen'
    q['min_screen'] = g.min_screen(q, 'strike')
    parts.append(q)
    return parts


def lead_in(parts, hit_f):
    """THE LEAD-IN RULE: what lands on the target is already THERE at the hit, never born at it: a particle fades in over the first
    twelfth of its life, so a target emitter's first particle is born at least an eighth of its life before the hit (it is fully
    visible at the hit); a part that rises from nothing (`pulse`) is a fifth through its life at the hit; any other part starts a
    little before it. Only the start moves: where the piece ends is as it was."""
    for p in parts:
        if p['from'] != 'end' or p['to'] != 'end' or p['ref'] != 'target':
            continue
        if p['kind'] == 'emitter':
            want = hit_f - 0.125 * p['life']
        elif p.get('pulse'):
            want = (hit_f - 0.2 * p['t1']) / 0.8
        else:
            want = hit_f - 0.03
        if p['t0'] > want:
            p['t0'] = round(max(0.0, min(want, p['t1'] - 0.04)), 3)
    return parts


def fillers(parts, floor, hit_f, typ, lang, k):
    """Parts a look is lifted to its floor with (a step 1 look has 4 parts at least, a step 2 and over 5): from the type's language and
    the look's own times, each of a kind the look has not got yet. Never past MO-32's 16."""
    dark = lang['blend'] == 'dark'
    blend = 'dark' if dark else 'add'
    have = {(p['kind'], p.get('shape', p.get('picture')), p['from'], p['to']) for p in parts}
    def mk(name):
        if name == 'muzzle':
            q = g.mesh('glow', 'start', 'start', 0.0, round(max(0.12, hit_f * 0.5), 3), round(0.2 * k, 4), grow=(0.6, 1.3), alpha=(0.9, 0), white=0.0 if dark else 0.3)
        elif name == 'ring':
            q = g.mesh('ring', 'end', 'end', round(hit_f, 3), round(min(1.0, hit_f + 0.25), 3), round(0.3 * k, 4), ref='target', grow=(0.3, 1.5), alpha=(0.8, 0), white=0.0 if dark else 0.2)
        elif name == 'flash':
            q = g.mesh('glow', 'end', 'end', round(max(0.0, hit_f - 0.02), 3), round(min(1.0, hit_f + 0.12), 3), round(0.3 * k, 4), ref='target', grow=(0.4, 1.2), alpha=(1, 0), white=0.0 if dark else 0.4)
        else:
            q = None
        if q is not None:
            q['path'], q['bend'], q['blend'], q['plane'] = 'straight', 0.0, blend, 'screen'
            q['min_screen'] = g.min_screen(q, 'strike')
        return q
    def emit(name):
        if name == 'wake':
            q = g.emitter('start', 'end', 0.05, round(max(hit_f, 0.15), 3), 10, 0.3, round(0.3 * lang['tempo'], 4), 30, [round(0.08 * k, 4), 0.02], ref='user', aim='path',
                          gravity=lang['gravity'], picture=lang['picture'], frames=4 if lang['picture'] == 'puff' else 1, trail=True)
        else:
            q = g.emitter('end', 'end', round(min(0.9, hit_f + 0.05), 3), 0.97, 8, 0.5, round(0.4 * lang['tempo'], 4), 60, [round(0.1 * k, 4), 0.03], ref='target', aim=lang['aim'],
                          gravity=lang['gravity'], picture=lang['picture'], frames=4 if lang['picture'] == 'puff' else 1)
        return finish_emitter(q, typ, lang)
    order = ['wake', 'muzzle', 'ring', 'linger', 'flash']
    for name in order:
        if len(parts) >= floor or len(parts) >= MAX_PIECES:
            break
        q = emit(name) if name in ('wake', 'linger') else mk(name)
        key = (q['kind'], q.get('shape', q.get('picture')), q['from'], q['to'])
        if key in have:
            continue
        have.add(key)
        parts.append(q)
    return parts


CLOSE_FRAMES = 24      # a look runs this long past the last sound the script plays
LATE = {}              # a move's id -> the pieces drawn again at its late sounds, added after every other pass (they keep their frames)
CLOSING = {}           # a move's id -> the index of the piece that stands for the last picture its script draws
_CUES = {}


def cue_frames(mid):
    """The frames (at 60 a second) of the sounds a move's script plays in its first turn, from data/move-sounds.json."""
    if not _CUES:
        data = json.loads((ROOT / 'data' / 'move-sounds.json').read_text(encoding='utf-8'))
        for k, v in data.get('moves', data).items():
            if isinstance(v, dict) and v.get('turns'):
                _CUES[k] = [c['frame'] for c in v['turns'][0].get('cues', []) if 'frame' in c]
    return _CUES.get(mid, [])


def close_on_late_sounds(mid, parts, hit, length):
    """THE LATE SOUND RULE: a sound the script plays after the look is over has its picture with it. The look runs to the last such
    sound and as long past it as the look ran after its hit; the pieces it had keep their frames; the piece that stands for the last picture the script draws is drawn
    again at each late sound (the sounds a dozen frames apart are one). Returns the new length."""
    LATE.pop(mid, None)
    late = [c for c in cue_frames(mid) if c > length]
    if not late:
        return length
    new = min(g.MAX_FRAMES, max(late) + max(CLOSE_FRAMES, length - hit))     # the look's own after-the-hit time runs past the last sound
    if new <= length:
        return length
    k = length / new
    src = CLOSING.get(mid)
    source = json.loads(json.dumps(parts[src])) if src is not None and src < len(parts) else None
    if source is None:
        landing = [p for p in parts if p['kind'] == 'emitter' and p['from'] == 'end' and p['to'] == 'end']
        source = json.loads(json.dumps(landing[-1])) if landing else None
    elif source['from'] != 'end':
        # The closing is on the target: an emitter lands there as a cluster; a mesh that travels (a bolt falling from over) is the
        # move's own landing cluster instead, and with none the closing picture is not drawn again.
        if source['kind'] == 'emitter':
            source.update({'from': 'end', 'to': 'end', 'ref': 'target', 'aim': 'out'})
        else:
            landing = [p for p in parts if p['kind'] == 'emitter' and p['from'] == 'end' and p['to'] == 'end']
            source = json.loads(json.dumps(landing[-1])) if landing else None
    for p in parts:
        p['t0'], p['t1'] = round(p['t0'] * k, 3), round(max(p['t1'] * k, p['t0'] * k + 0.04), 3)
        if p['kind'] == 'emitter':
            p['life'] = round(p['life'] * k, 3)
        if 'lag' in p:
            p['lag'] = round(p['lag'] * k, 3)
    if source is None:
        return new
    span = max(source['t1'] - source['t0'], 0.04) * k
    if source['kind'] == 'emitter':
        source['life'] = round(source['life'] * k, 3)
    if 'lag' in source:
        source['lag'] = round(source['lag'] * k, 3)
    at, seen, copies = [], None, []
    for c in sorted(late):
        if seen is None or c - seen > 12:
            at.append(c)
            seen = c
    for c in at[:3]:
        q = json.loads(json.dumps(source))
        q['closing'] = True       # drawn again at a late sound: the lead-in rule (before the hit) is not for it
        q['t0'] = round(min(max(c - 2, 0) / new, 0.96), 3)
        q['t1'] = round(min(0.97 if q['kind'] == 'emitter' else 1.0, max(q['t0'] + span, q['t0'] + 0.04)), 3)
        copies.append(q)
    LATE[mid] = copies
    return new


GAP_FRAMES = 3         # a sound this many frames from every live piece falls in a gap


def alive_spans(parts, length):
    """The frames each piece is alive over, as (first, last): an emitter's born pieces live `life` of the look past its end."""
    spans = []
    for p in parts:
        a, b = p['t0'] * length, p['t1'] * length
        if p['kind'] == 'emitter':
            b += p.get('life', 0) * length
        spans.append((a, b))
    return spans


def fill_gap_sounds(mid, parts, length):
    """THE GAP SOUND RULE (the late sound rule's follow-up, 0.17.3): a sound FireRed's script plays INSIDE the look, where no piece of
    ours is alive, has the nearest piece drawn again at the target there (born two frames before it, as long as it lived), so a sound
    never plays over nothing. Sounds a dozen frames apart are one, at most three are drawn, a sound within GAP_FRAMES of a live piece is
    left alone, and the wind-up's sounds before the first piece are left to the lead-in rule. Returns the copies."""
    cues = sorted(c for c in cue_frames(mid) if 0 < c <= length)
    spans = alive_spans(parts, length)
    if not cues or not parts:
        return []
    first = min(a for a, _ in spans)
    gaps, seen = [], None
    for c in cues:
        if c < first or any(a - GAP_FRAMES <= c <= b + GAP_FRAMES for a, b in spans):
            continue
        if seen is None or c - seen > 12:
            gaps.append(c)
            seen = c
    copies = []
    for c in gaps[:3]:
        # the nearest piece in time that is a drawing (not a stage change or a body motion), the one that ended last before the sound
        before = [(c - b, i) for i, (a, b) in enumerate(spans) if b < c and parts[i]['kind'] in ('emitter', 'mesh')]
        if not before:
            continue
        source = json.loads(json.dumps(parts[min(before)[1]]))
        span = max(source['t1'] - source['t0'], 0.04)
        if source['from'] != 'end':
            if source['kind'] == 'emitter':
                source.update({'from': 'end', 'to': 'end', 'ref': 'target', 'aim': 'out'})
            else:
                continue
        source['closing'] = True
        source['t0'] = round(min(max(c - 2, 0) / length, 0.96), 3)
        source['t1'] = round(min(0.97 if source['kind'] == 'emitter' else 1.0, max(source['t0'] + span, source['t0'] + 0.04)), 3)
        copies.append(source)
    return copies


# A move whose own script draws nothing but the plain hit splat (and the steps of the bodies) plays its script's own look (#698: FireRed's
# own animation scripts decide, never a hand table): the splat it draws and the steps it runs. The graphics a script loads
# (`loadspritegfx`, move-facts.json `tags`) give it forms through move-parts.json's `tags` table (built by tools/build_move_parts.py);
# a move FireRed has no script for takes the forms of Showdown's animation of it (move-parts.json `added`, from tools/showdown_sprites.py).
TAGS = {}              # move-parts.json `tags`: a loaded sprite graphics tag -> a form, set by apply()
TASK_FORMS = {}        # move-parts.json `task_forms`: a task that draws a copy of a battler -> a form, set by apply()
NO_FORM_TAGS = set()   # move-parts.json `no_form_tags`: the tags that give no form on purpose, set by apply()
ADDED = {}             # move-parts.json `added`: a move FireRed has no script for -> {forms, steps}, set by apply()
SCREEN_SCRIPT = set()  # a move whose script (or, for an added move, its pair's) draws no picture and plays screen tasks: not a plain hit
SCREEN_ONLY = set()    # a move whose script draws no picture at all and plays screen tasks only (FLASH, HAZE, HARDEN, SURF's wave): set by compose()
STEPS = {}             # a move's id -> the steps of its own body its script (or Showdown's animation) runs, set by compose()


def steps_of(mid, fact):
    """The steps of the bodies a move's script runs: the lunges, dips, fades and turns (tools/move_tasks.py's tables), by name. An added move
    plays the tasks of the FireRed move it is paired with (data/move-screen-tasks.json), so it counts that move's steps."""
    import move_tasks as mt
    names = [t for t, _ in fact['templates'] if t in mt.BODY_TEMPLATES or t in mt.BALL_TEMPLATES]
    names += [t for t, _ in fact['tasks'] if t in mt.BODY_TASKS or t in mt.HIDE_TASKS]
    return sorted(set(names))


MUDDY_RGB = [226, 190, 96]     # the ground type's own colour (move-languages.json GROUND): MUDDY WATER's wave


def surf_wave_is_muddy(mid):
    """AnimTask_CreateSurfWave's argument (data/move-screen-tasks.json `args`): TRUE for MUDDY WATER (the wave is mud), FALSE for SURF."""
    doc = json.loads((ROOT / 'data' / 'move-screen-tasks.json').read_text(encoding='utf-8'))
    for turn in doc.get('moves', doc)[mid].get('turns', [])[:1]:
        for t in turn.get('tasks', []):
            if t.get('task') == 'AnimTask_CreateSurfWave':
                return bool(t.get('args') and t['args'][0])
    return False


def screen_tasks():
    """The tasks that change the whole screen or a battler's colour (tools/move_tasks.py's tables: shakes, washes, flashes, the overlays, the
    metallic shine): data/move-screen-tasks.json plays them for the move, whatever pictures it has. A move whose script draws no
    picture and runs one of them is not a plain hit: the screen task IS its animation."""
    import move_tasks as mt
    return set(mt.SHAKE_TASKS) | set(mt.WASH_TASKS) | set(mt.FLASH_TASKS) | set(mt.SCREEN_OVERLAYS) | {'AnimTask_MetallicShine'}


def compose(mid, fact, row, step_row, typ, lang, form_row, forms, own_recipe=None):
    """The parts, the hit and the length a FireRed move plays: its script's pictures as the table's parts, the type's signature, the
    step's own pieces; the wind-up and aftermath lengthen the look and never cut the script's own (MO-16)."""
    big = BIG.get(mid)
    windup_s, after_s = (big['windup'], big['aftermath']) if big else (step_row['windup'], step_row['aftermath'])
    windup_f, after_f = round(windup_s * FPS), round(after_s * FPS)
    hit = row['hit'] + windup_f
    length = min(g.MAX_FRAMES, row['length'] + windup_f + after_f)
    hit = min(hit, length)
    hit_f = hit / length
    k = step_row['scale']
    count_k = step_row['scale']
    last = max([fr for _, fr in fact['templates']] + [fact['frames'], 1])
    seen, order = {}, []
    for t, fr in fact['templates']:
        r = form_row.get(t)
        if r is None or r['kind'] in ('stage', 'body'):
            continue
        # One piece for each DIFFERENT picture of the script (its own row of the parts table), not one for each form: two templates that
        # stand for the same form but differ (a ring and a bubble) are both played; the same row twice is one piece with its count.
        key = (r['form'], json.dumps(r, sort_keys=True))
        if key not in seen:
            seen[key] = [t, fr, 0, []]
            order.append(key)
        seen[key][2] += 1
        seen[key][3].append(fr)
    if not order:
        order = [('glow', '')]
        seen[('glow', '')] = ['', 0, 1, [0]]
    STEPS[mid] = steps_of(mid, fact)
    # a script that draws no picture: the forms of its graphics go out when the move starts (its frame 0)
    first_fr = min(fr for _, fr in fact['templates']) if fact['templates'] else 0
    splats = [fr for t, fr in fact['templates'] if form_row[t]['form'] == 'splat']
    hit_fr = max(splats) if splats else last
    plain = all(key[0] == 'splat' for key in order) or order == [('glow', '')]
    if mid in ADDED:
        names = ADDED[mid]['forms']          # a move whose Showdown animation draws no sprite keeps its pair's rows (the splat)
    elif plain:
        unknown = [t for t in fact['tags'] if t not in TAGS and t not in NO_FORM_TAGS]
        if unknown:
            raise SystemExit(f'{mid}: the graphics {unknown} give no form and are not in move-parts.json no_form_tags: decide them in tools/build_move_parts.py')
        names = [TAGS[t] for t in fact['tags'] if t in TAGS]
        names += [TASK_FORMS[t] for t in sorted(fact['all_tasks']) if t in TASK_FORMS]    # a task that draws a copy of a battler
    else:
        names = []
    SCREEN_ONLY.discard(mid)
    # MO-1: FireRed's script decides which parts a look has. A FireRed move whose script draws no picture and plays screen tasks has no
    # parts of its own: its look is those tasks (data/move-screen-tasks.json), and the wave a surf-wave task sweeps. A move with a staged look
    # of its own (move-big.json) keeps it; an added move (no script: MO-6) keeps its pair's tasks AND the type's signature and its step's
    # pieces, changed by rule until MO-4 passes.
    SCREEN_SCRIPT.discard(mid)
    if order == [('glow', '')] and not names and mid not in ADDED and set(fact['all_tasks']) & screen_tasks():
        SCREEN_SCRIPT.add(mid)      # its script (or its pair's) draws no picture: not a plain hit
        if mid not in BIG and not fact.get('like'):
            SCREEN_ONLY.add(mid)
    if names:
        kept = {key[0]: key for key in order if key != ('glow', '')}
        order = []
        for f in dict.fromkeys(names):
            if f in kept:
                order.append(kept[f])
                continue
            key = (f, json.dumps(forms[f], sort_keys=True))
            # The script's own timing: a form that goes out from the user starts when the script first draws anything; a form that lands
            # comes when the script draws its hit (its splat), the last picture of the script when it draws none.
            fr = first_fr if forms[f]['path'] in ('travel', 'arc', 'homing', 'at_user', 'inward') else hit_fr
            seen[key] = ['', fr, 1, [fr]]
            order.append(key)
        if mid not in ADDED:       # what the script draws of its own (its splat) stays, after the forms of its graphics
            order += [key for key in kept.values() if key not in order]
    extras = step_pieces(step_row['pieces'], hit_f, typ, lang, windup_f, length)
    if mid in SCREEN_ONLY:
        extras = []
        if 'AnimTask_CreateSurfWave' in fact['all_tasks']:
            extras = wave_pieces(hit_f, typ, lang, k, MUDDY_RGB if surf_wave_is_muddy(mid) else None)
    elif (own_recipe or row['recipe']) == 'wave' or 'AnimTask_CreateSurfWave' in fact['all_tasks']:
        extras += wave_pieces(hit_f, typ, lang, k)
    sigs = [] if mid in SCREEN_ONLY else [signature_piece(s, typ, lang, hit_f, length, k) for s in lang['signature']]
    room = MAX_PIECES - len(extras) - len(sigs)
    parts, first_mesh = [], True
    for key in order[:max(room, 1)]:
        form = key[0]
        spec = dict(forms[form])
        t, fr, n, frames_of = seen[key]
        if t:
            spec = dict(form_row[t])
        spec['path'] = spec.get('path', 'at_target')
        q = piece_of(form, spec, fr / last, hit_f, length, typ, lang, k, count_k * min(n, 3) ** 0.5, first_mesh and spec['kind'] == 'mesh')
        first_mesh = first_mesh and spec['kind'] != 'mesh'
        if q['kind'] == 'mesh' and n > 1 and spec['path'] not in ('orbit',):
            q['count'] = max(q.get('count', 1), min(n, 4))
            # The gap between the copies is the script's own: the delay between its createsprite calls (the median of the gaps), as a share
            # of the look; the fixed gap only where the copies share one frame.
            gaps = sorted(b - a for a, b in zip(sorted(set(frames_of)), sorted(set(frames_of))[1:]))
            q['lag'] = round(gaps[len(gaps) // 2] / length, 4) if gaps else 0.05
            q.setdefault('spread', 0.0)
        parts.append(q)
    if mid in SCREEN_ONLY:
        parts[:] = []          # no stand-in glow: the script draws nothing but what its tasks draw
    parts += sigs + extras
    if mid not in SCREEN_ONLY:
        fillers(parts, 4 if step_row['step'] == 1 else 5, hit_f, typ, lang, k)
    for p in parts:
        top = 0.97 if p['kind'] == 'emitter' else 1.0     # an emitter's particles are all gone before the look ends
        p['t0'] = round(min(p['t0'], top - 0.04), 3)
        p['t1'] = round(min(top, max(p['t1'], p['t0'] + 0.04)), 3)
    # the ceiling on particles alive at once: scale every emitter down together
    total = sum(p['count'] for p in parts if p['kind'] == 'emitter')
    if total > MAX_ALIVE:
        f = MAX_ALIVE / total
        for p in parts:
            if p['kind'] == 'emitter':
                p['count'] = max(1, int(p['count'] * f))
    # what lands on a target is at most as wide as the step allows
    cap = 0.5 * min(k, 1.6)
    for p in parts:
        if p['kind'] == 'mesh' and p['ref'] == 'target' and p['from'] == 'end' and p['to'] == 'end':
            grow = max(p['grow'])
            if p['r'] * grow > cap * 1.6:
                p['r'] = round(cap * 1.6 / grow, 4)
    shown = order[:max(room, 1)]
    CLOSING.pop(mid, None)
    if fact['templates']:
        r = form_row.get(max(fact['templates'], key=lambda tf: tf[1])[0])
        if r is not None and r['kind'] not in ('stage', 'body') and (r['form'], json.dumps(r, sort_keys=True)) in shown:
            CLOSING[mid] = shown.index((r['form'], json.dumps(r, sort_keys=True)))
    length = close_on_late_sounds(mid, parts, hit, length)
    return parts, hit, length, list(dict.fromkeys(key[0] for key in shown))


AXES = ('shape', 'count', 'path', 'origin', 'length')
JOINTS_BY = ['user.front', 'user.mouth', 'user.hand', 'user.center', 'user.shoot', 'user.head', 'user.feet']
SWAP_A = {'glow': 'sphere', 'sphere': 'glow', 'streak': 'cylinder', 'cylinder': 'streak', 'ring': 'slash', 'slash': 'ring', 'cone': 'sphere',
          'spark': 'shard', 'shard': 'spark', 'puff': 'soft', 'soft': 'puff', 'drop': 'spark', 'streak_p': 'spark', 'leaf': 'shard'}
SWAP_B = {'glow': 'ring', 'sphere': 'cone', 'streak': 'slash', 'cylinder': 'cone', 'ring': 'glow', 'slash': 'streak', 'cone': 'cylinder',
          'spark': 'drop', 'shard': 'leaf', 'puff': 'spark', 'soft': 'shard', 'drop': 'puff', 'leaf': 'soft'}
PICTURES = ('soft', 'spark', 'ring', 'puff', 'streak', 'drop', 'shard', 'leaf')


def axes_of(row):
    """What a viewer tells two looks apart by (MO-5): the shapes drawn, how many things there are, the ways they go, where they start
    from and how long the look is."""
    parts = row['parts']
    shape = sorted({p['shape'] if p['kind'] == 'mesh' else 'e:' + p['picture'] for p in parts})
    count = sum(p['count'] for p in parts if p['kind'] == 'emitter') + sum(p.get('count', 1) for p in parts if p['kind'] == 'mesh')
    path = sorted({(p['from'], p['to'], p.get('path', 'straight'), p.get('aim', ''), p.get('lift', 0)) for p in parts})
    origin = [row['start'], sorted({p['from'] for p in parts})]
    return {'shape': shape, 'count': count, 'path': path, 'origin': origin, 'length': row['length']}


def axes_differing(a, b):
    return sum(1 for k in AXES if a[k] != b[k])


def change(row, axis, i, script_frames):
    """One axis of a row changed, by the i-th value of its ladder (i from 1): a different shape, more things, another path, another
    start joint, a longer look. Never shortens anything of the script (MO-16)."""
    parts = row['parts']
    if axis == 'shape':
        table = SWAP_A if i % 2 else SWAP_B
        for p in parts:
            if p.get('plane') == 'ground':
                continue          # a step's shock ring stays a ring
            key = p['shape'] if p['kind'] == 'mesh' else p['picture']
            new = table.get(key, key)
            if row.get('recipe') in CONTACT and p['kind'] == 'mesh' and p['from'] == 'end' and p['to'] == 'end' and new not in ('slash', 'glow'):
                continue          # a hit of the body is never a dome or a cone (THE CONTACT RULE)
            if p['kind'] == 'mesh':
                p['shape'] = new if new in ('sphere', 'cone', 'ring', 'streak', 'cylinder', 'slash', 'glow') else p['shape']
            elif new in PICTURES:
                p['picture'] = new
                p['frames'] = 4 if new == 'puff' else 1
    elif axis == 'count':
        for p in parts:
            if p['kind'] == 'emitter':
                p['count'] = max(1, min(g.MAX_PARTICLES, round(p['count'] * (1 + 0.25 * i))))
            else:
                p['count'] = max(p.get('count', 1), 1 + i)
                p.setdefault('lag', 0.05)
                p.setdefault('spread', 0.0)
    elif axis == 'path':
        movers = ['straight', 'arc', 'homing']
        launched = [p for p in parts if p['from'] == 'start' and p['to'] == 'end']
        for p in launched:
            p['path'] = movers[(movers.index(p.get('path', 'straight')) + i) % 3]
            p['bend'] = round(0.2 + 0.1 * i, 2)
        if not launched:
            for p in parts:
                if p['kind'] == 'mesh' and p['from'] == 'end' and p['to'] == 'end':
                    if i % 2:
                        p['from'] = 'over'
                    else:
                        p['lift'] = round(0.3 * i, 2)
                    break
    elif axis == 'origin':
        at = JOINTS_BY.index(row['start']) if row['start'] in JOINTS_BY else 0
        row['start'] = JOINTS_BY[(at + i) % len(JOINTS_BY)]
    elif axis == 'length':
        old = row['length']
        new = min(g.MAX_FRAMES, old + 6 * i + min(script_frames // 8, 12))
        for p in parts:
            top = 0.97 if p['kind'] == 'emitter' else 1.0
            p['t0'] = round(p['t0'] * old / new, 3)
            p['t1'] = round(min(top, max(p['t1'] * old / new, p['t0'] + 0.04)), 3)
        row['length'] = new
    return row


def combos_for(fact):
    """The pairs of axes a move may be changed in, the ones its script is busiest in first (its sprites for the count, its frames for the
    length, its pictures for the path, its tasks for the origin, its pictures it may draw for the shape)."""
    busy = {'count': len(fact['templates']), 'length': fact['frames'], 'path': len(set(t for t, _ in fact['templates'])),
            'origin': len(fact['tasks']), 'shape': len(fact['all_templates'])}
    rank = sorted(AXES, key=lambda a: (-busy[a], AXES.index(a)))
    pairs = [(rank[i], rank[j]) for i in range(5) for j in range(i + 1, 5)]
    pairs.sort(key=lambda pr: rank.index(pr[0]) + rank.index(pr[1]))
    return pairs


def resolve(rows, bases, made, facts):
    """Make every pair of moves of one family (type and step) differ in two axes at least (MO-5), by changes that come from each
    script; the size nudge (`vary`) is the last resort and is counted."""
    order = sorted(made, key=lambda mid: ('like' in facts[mid], -len(facts[mid]['templates']), -facts[mid]['frames'], -len(facts[mid]['tasks']), mid))
    done = {}
    NUDGED.clear()
    for mid in order:
        n, step_row, parts, hit, length, used = made[mid]
        fam = (rows[mid]['type'], n)
        mates = [axes_of(done[o]) for o in done if (rows[o]['type'], made[o][0]) == fam]
        def view(parts_, row_):
            return {'parts': parts_, 'start': row_['start'], 'length': row_['length']}
        best = None
        for attempt in range(40):
            row = {'parts': json.loads(json.dumps(parts)), 'start': bases[mid]['start'], 'length': length, 'recipe': rows[mid]['recipe']}
            if attempt:
                pair = combos_for(facts[mid])[(attempt - 1) % 10]
                for axis in pair:
                    change(row, axis, 1 + (attempt - 1) // 10, facts[mid]['frames'])
            ax = axes_of(row)
            if all(axes_differing(ax, m) >= 2 for m in mates):
                best = row
                break
        if best is None:
            # the last resort: the size nudge on the plainest look, then the same changes again
            NUDGED.append(mid)
            row = {'parts': vary(parts, 1 + len(NUDGED) % 8), 'start': bases[mid]['start'], 'length': length}
            for axis in combos_for(facts[mid])[0]:
                change(row, axis, 1 + len(NUDGED), facts[mid]['frames'])
            best = row
        made[mid] = (n, step_row, best['parts'], hit, best['length'], used)
        rows[mid]['start'] = best['start']
        done[mid] = {'parts': best['parts'], 'start': best['start'], 'length': best['length']}


NUDGED = []   # the moves that needed the size nudge (a test says there are none)


def vary(parts, i):
    """The i-th visible change of the ladder (i from 1): a bigger part (x1.12, x1.25), more particles (x1.25, x1.5) and, from the
    fourth on, the whole look a little later (0.03 a rung); the three of them together are different for every i up to 8."""
    size = (1.0, 1.12, 1.25)[i % 3]
    more = (1.0, 1.25, 1.5)[i % 3]
    later = 0.03 * (i // 3)
    out = json.loads(json.dumps(parts))
    for p in out:
        if p['kind'] == 'mesh':
            p['r'] = round(p['r'] * size, 4)
        else:
            p['count'] = max(1, min(g.MAX_PARTICLES, round(p['count'] * more)))
        top = 0.97 if p['kind'] == 'emitter' else 1.0
        p['t0'] = round(min(p['t0'] + later, top - 0.04), 3)
        p['t1'] = round(min(top, max(p['t1'] + later, p['t0'] + 0.04)), 3)
    return out


def look_digest(parts):
    return hashlib.sha1(json.dumps(parts, sort_keys=True, separators=(',', ':')).encode()).hexdigest()[:12]


def settle(rows, made, facts):
    """MO-5 once more, on the rows as they are played: the rules that run after `resolve` (the hit's flash, the lead-in, a look that runs
    to its script's late sound) can leave two moves of a family alike again; the later of the two is changed in two axes as before."""
    order = sorted(made, key=lambda mid: ('like' in facts[mid], -len(facts[mid]['templates']), -facts[mid]['frames'], -len(facts[mid]['tasks']), mid))
    done = []
    for mid in order:
        fam = (rows[mid]['type'], rows[mid]['step'])
        mates = [axes_of(rows[o]) for o in done if (rows[o]['type'], rows[o]['step']) == fam]
        for attempt in range(40):
            if all(axes_differing(axes_of(rows[mid]), m) >= 2 for m in mates):
                break
            snapshot = json.loads(json.dumps({k: rows[mid][k] for k in ('parts', 'length', 'start')}))
            pair = combos_for(facts[mid])[attempt % 10]
            for axis in pair:
                change(rows[mid], axis, 1 + attempt // 10, facts[mid]['frames'])
            lead_in(rows[mid]['parts'], rows[mid]['hit'] / rows[mid]['length'])
            if all(axes_differing(axes_of(rows[mid]), m) >= 2 for m in mates):
                break
            rows[mid].update(snapshot)
        done.append(mid)


def apply(rows, modern, facts, parts_table, steps, languages):
    """Dress the 354 FireRed moves' rows in place (O1's data is what the game plays) and return the no-twins table (MO-4)."""
    import gen_move_big
    import gen_move_o3
    doc = gen_move_big.table(modern, lambda mid, m: step_of(mid, m['power'], m['category'], steps))
    BIG.clear()
    BIG.update(doc['moves'])
    LAST_BIG.clear()
    LAST_BIG.update(doc)
    form_row, forms = parts_table['templates'], parts_table['forms']
    TAGS.clear()
    TAGS.update(parts_table['tags'])
    TASK_FORMS.clear()
    TASK_FORMS.update(parts_table['task_forms'])
    NO_FORM_TAGS.clear()
    NO_FORM_TAGS.update(parts_table['no_form_tags'])
    ADDED.clear()
    ADDED.update(parts_table['added'])
    STEPS.clear()
    SCREEN_ONLY.clear()
    SCREEN_SCRIPT.clear()
    rung_rows, forms_of, made, bases = {}, {}, {}, {}
    # MO-6: the 182 added moves take the parts of the FireRed move nearest to them (`like`, the pairing of the sounds), in their own type's
    # language and their own step; the FireRed moves are made first, so their looks are what they were.
    every = dict(modern['moves'])
    every.update(modern['added_moves'])
    for mid in every:
        bases[mid] = dict(rows[mid])
    for mid, m in every.items():
        row, fact = rows[mid], facts[mid]
        like = fact.get('like')
        typ = m['type_name']
        lang = languages['types'][typ]
        n = step_of(mid, m['power'], m['category'], steps)
        step_row = steps['steps'][n - 1]
        made[mid] = (n, step_row) + compose(mid, fact, bases[like] if like else row, step_row, typ, lang, form_row, forms, row['recipe'])
        if row['recipe'] in CONTACT and row['end'].startswith('target.') and mid not in SCREEN_ONLY:
            contact_hit(made[mid][2], made[mid][3] / made[mid][4], typ, lang, row['size'], n)
            # the star replaces what landed on the target: the floor of parts is made up again (a split script has fewer left to keep)
            fillers(made[mid][2], 4 if n == 1 else 5, made[mid][3] / made[mid][4], typ, lang, step_row['scale'])
    # MO-5: moves of one family (a type's moves of one step) differ in at least two of shape, count, path, origin, length. Where the
    # script's own parts leave two moves alike, the one with the smaller script is changed in the two axes ITS script is busiest in.
    resolve(rows, bases, made, facts)
    own_colours = gen_move_o3.borrowed()
    for mid, m in every.items():
        row, fact = rows[mid], facts[mid]
        like = fact.get('like')
        typ = m['type_name']
        n, step_row, parts, hit, length, used = made[mid]
        recipe = rows[mid]['recipe']
        if not (recipe in CONTACT and rows[mid]['end'].startswith('target.')):
            if rows[mid]['end'].startswith('target.') and mid not in SCREEN_ONLY:
                hit_flash(parts, hit / length, languages['types'][m['type_name']])
            if recipe == 'bolt':
                jag_bolt(parts, hit / length)
            hold_through(parts)
        lead_in(parts, hit / length)
        base = bases[mid]
        like = fact.get('like')
        parts.extend(LATE.get(mid, [])[:max(0, MAX_PIECES - len(parts))])
        parts.extend(fill_gap_sounds(mid, parts, length)[:max(0, MAX_PIECES - len(parts))])
        if mid in own_colours:
            paint(parts, own_colours[mid]['rgb'])
        row['parts'], row['hit'], row['length'] = parts, hit, length
        row['step'], row['marks'], row['answer'] = n, step_row['marks'], step_row['answer']
        # MO-7, MO-8 (step O3): the striking part, and the way the target answers.
        row['motion'] = gen_move_o3.strike_of(mid, row['motion'], m['category'])
        row['reaction'] = gen_move_o3.answer_of(mid, fact, row['recipe'], typ)
        if like:
            row['like'] = like
        row['num'] = fact['num']
        stage = BIG.get(mid) or step_row
        row['windup'], row['aftermath'] = round(stage['windup'], 3), round(stage['aftermath'], 3)
        forms_of[mid] = used
        rung_rows[mid] = {
            'forms': [typ, n, used],
            'pictures': [[t for t, _ in fact['templates']]],
            'timing': [[fr for _, fr in fact['templates']], fact['frames']],
            'tasks': [fact['tasks'], sorted(fact['all_templates']), sorted(fact['all_tasks'])],
            'body': [base.get('body'), base.get('view'), base.get('size'), base.get('motion'), base.get('recipe')],
            'stage': [fact['backdrop'], fact['all_backdrop'], base.get('start'), base.get('end'), base.get('fast'), base.get('multi')],
            'parts': [look_digest(parts), hit, length],
        }
    settle(rows, made, facts)
    sig = {mid: '' for mid in rung_rows}
    level, undecided = {}, set(rung_rows)
    for depth, name in enumerate(LADDER, 1):
        for mid in rung_rows:
            sig[mid] += json.dumps(rung_rows[mid][name], sort_keys=True, separators=(',', ':')) + '|'
        everyone = Counter(sig.values())
        for mid in list(undecided):
            if everyone[sig[mid]] == 1:
                level[mid] = depth
                undecided.discard(mid)
    table = {}
    for mid, m in every.items():
        digest = hashlib.sha1(sig[mid].encode()).hexdigest()[:12]
        rows[mid]['signature'] = digest
        table[mid] = {'type': m['type_name'], 'step': rows[mid]['step'], 'power': m['power'],
                      'by_damage': m['category'] != 'Status' and m['power'] == 0 and mid not in OHKO,
                      'forms': forms_of[mid], 'steps': STEPS[mid], 'settled_at': level.get(mid, 0), 'signature': digest}
        if mid in SCREEN_SCRIPT:
            table[mid]['screen'] = True
        if facts[mid].get('like'):
            table[mid]['like'] = facts[mid]['like']
    LAST_TABLE.clear()
    LAST_TABLE.update(table)
    return table


def paint(parts, rgb):
    """A move of tools/move_borrow.json wears its own colour, not its type's: every mesh and every emitter of its look."""
    for q in parts:
        if q['kind'] == 'mesh':
            q['rgb'] = list(rgb)
        else:
            q['ramp'] = g.type_material(rgb)['ramp']


def table_doc(table):
    return {'format': 2, 'ladder': LADDER, 'nudged': list(NUDGED),
            'about': "Made by tools/gen_move_looks.py (with tools/gen_move_o1.py); never edited by hand. One row for each of FireRed's 354 "
                     "moves (MO-4): its step of strength, the forms of the kit its script's pictures stand for, and the signature that no "
                     "other move has. settled_at is the rung of the ladder (1 to 7) where the move became unlike every other; 0 means it never did.",
            'moves': table}


def load_files(root):
    j = lambda p: json.loads((root / p).read_text(encoding='utf-8'))
    facts = j('move-facts.json')['moves']
    import gen_move_o3
    # MO-6: an added move reads the script facts of the FireRed move nearest to it (the sounds' own pairing), marked `like`.
    for mid, like in gen_move_o3.pairs(root).items():
        facts[mid] = dict(facts[like], like=like)
    # O4 (MO-37): the game's own number of every move (what Let's Go's files are numbered by): a FireRed move's place in the table, an added
    # move's national number (tools/make_effects_moves.py has the same rule).
    modern = json.loads(Path(game_data.data_file('modern.json', root)).read_text(encoding='utf-8'))
    ids = list(json.loads(Path(game_data.data_file('battle_all.json', root)).read_text(encoding='utf-8'))['moves'])
    for mid in modern['moves']:
        facts[mid] = dict(facts[mid], num=ids.index(mid))
    for mid, row in modern['added_moves'].items():
        facts[mid] = dict(facts[mid], num=row['num'])
    return facts, j('move-parts.json'), j('move-steps.json'), j('move-languages.json')


if __name__ == '__main__':
    g.main(['gen_move_looks'] + sys.argv[1:])
