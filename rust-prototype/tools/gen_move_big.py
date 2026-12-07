"""0.26.0 step O2 (design MOVES-animation-overhaul.md section 5, MO-18 to MO-28): the BIG MOMENTS table, move-big.json.

Which moves are big is a RULE (MO-18), never a hand list: every move of step 4 or 5 (power 100 and over), the four one-hit knock-outs and the
six signature moves. The table gives each its camera STYLE (MO-20), its HOLD in frames (MO-22), the time it ADDS (MO-27: a wind-up before the
hit and an aftermath after it, 0.6 s at the most) and the MARK it leaves on the ground (MO-21, BS-7). The six moves the design names get their
own staging, the knock-outs the close shot, the two blasts the pull back; the critical hit, the faint and the hit that ends a battle are
moments of their own. Written by tools/gen_move_looks.py (the generator's own run), never by hand.
"""
import json

OHKO = ('MOVE_FISSURE', 'MOVE_GUILLOTINE', 'MOVE_HORN_DRILL', 'MOVE_SHEER_COLD')
SIGNATURE = ('MOVE_AEROBLAST', 'MOVE_SACRED_FIRE', 'MOVE_DOOM_DESIRE', 'MOVE_PSYCHO_BOOST', 'MOVE_LUSTER_PURGE', 'MOVE_MIST_BALL')
BLASTS = ('MOVE_EXPLOSION', 'MOVE_SELF_DESTRUCT')
# The six moves of section 5's table: (style, added seconds, the frames of the hold, what stays on the ground).
NAMED = {
    'MOVE_HYPER_BEAM': ('shoulder', 0.6, 4, 'scorch_long'),
    'MOVE_BLIZZARD': ('low_wide', 0.6, 4, 'frost'),
    'MOVE_FIRE_BLAST': ('ring_front', 0.6, 4, 'scorch_sign'),
    'MOVE_THUNDER': ('sky', 0.6, 4, 'static'),
    'MOVE_EARTHQUAKE': ('ground', 0.4, 4, 'crack'),
    'MOVE_SOLAR_BEAM': ('sun', 0.6, 4, 'scorch'),
}
# What stays on the ground after a move of this type (MO-21): a scorch after fire, a puddle after water, frost after ice, a crack after
# ground, cut grass, dust where a Pokemon lands or falls, static after lightning.
MARK_OF_TYPE = {'FIRE': 'scorch', 'WATER': 'puddle', 'ICE': 'frost', 'GROUND': 'crack', 'ROCK': 'crack', 'GRASS': 'cut_grass', 'ELECTRIC': 'static',
                'DARK': 'shadow', 'GHOST': 'shadow', 'POISON': 'puddle', 'PSYCHIC': 'ring', 'DRAGON': 'scorch', 'STEEL': 'static', 'FAIRY': 'ring',
                'NORMAL': 'dust', 'FIGHTING': 'crack', 'FLYING': 'dust', 'BUG': 'cut_grass'}
# The marks: a flat disc each, one piece (MO-30), drawn as a filled disc on the ground (a scorch drawn as a thin ring read as a halo round the
# Pokemon, the owner's find of 2026-12-07); only the marks that ARE a ring (`ring=True`: the PSYCHIC ring, the Mega scene's wind) use the kit's ring. r is a part of the height of the target, alpha runs
# over the mark's 8 seconds, `blend` is "dark" for the ones that take light away.
MARKS = {
    'scorch': dict(r=0.7, blend='dark', alpha=[0.75, 0.0], white=0.0),
    'scorch_long': dict(r=1.1, blend='dark', alpha=[0.75, 0.0], white=0.0),
    'scorch_sign': dict(r=0.9, blend='dark', alpha=[0.8, 0.0], white=0.0),
    'puddle': dict(r=0.6, blend='add', alpha=[0.55, 0.0], white=0.3),
    'frost': dict(r=0.8, blend='add', alpha=[0.7, 0.0], white=0.7),
    'crack': dict(r=0.8, blend='dark', alpha=[0.7, 0.0], white=0.0),
    'cut_grass': dict(r=0.7, blend='add', alpha=[0.5, 0.0], white=0.1),
    'static': dict(r=0.6, blend='add', alpha=[0.6, 0.0], white=0.5),
    'shadow': dict(r=0.7, blend='dark', alpha=[0.6, 0.0], white=0.0),
    'ring': dict(r=0.6, blend='add', alpha=[0.5, 0.0], white=0.4, ring=True),
    'dust': dict(r=0.5, blend='add', alpha=[0.45, 0.0], white=0.6),
    # The Mega scene's field (MO-28): light on the ground and a ring of wind in the grass.
    'light': dict(r=1.1, blend='add', alpha=[0.6, 0.0], white=0.8),
    'wind': dict(r=1.5, blend='add', alpha=[0.35, 0.0], white=0.5, ring=True),
}
# The legendary each signature move is its own (MO-28): its camera starts on that one's face. The move is the event whoever uses it (SMEARGLE
# too), but only the legendary gets the extra shot. Matched on the species' name.
LEGEND = {'MOVE_AEROBLAST': ['LUGIA'], 'MOVE_SACRED_FIRE': ['HO_OH', 'HO-OH', 'HOOH'], 'MOVE_DOOM_DESIRE': ['JIRACHI'], 'MOVE_PSYCHO_BOOST': ['DEOXYS'],
          'MOVE_LUSTER_PURGE': ['LATIOS'], 'MOVE_MIST_BALL': ['LATIAS']}
FADE_SECS = 1.0
MOST_MARKS = 6


def category(mid):
    if mid in NAMED:
        return 'named'
    if mid in OHKO:
        return 'ko'
    if mid in BLASTS:
        return 'blast'
    if mid in SIGNATURE:
        return 'signature'
    return 'big'


def table(modern, steps_of):
    """The big moves: `steps_of(mid)` is the move's step 1 to 5 (gen_move_o1.step_of). Returns the document."""
    moves = {}
    every = dict(modern['moves'])
    every.update(modern.get('added_moves', {}))
    for mid, m in every.items():
        step = steps_of(mid, m)
        if step < 4 and mid not in OHKO and mid not in SIGNATURE:
            continue
        cat = category(mid)
        typ = m['type_name']
        mark = MARK_OF_TYPE[typ]
        if cat == 'named':
            style, added, hold, mark = NAMED[mid]
        elif cat == 'ko':
            style, added, hold = 'close_target', 0.6, 6
            mark = 'crack' if typ in ('GROUND', 'ICE') else mark
        elif cat == 'blast':
            style, added, hold = 'pull_back', 0.6, 4
            mark = 'scorch'
        else:
            style, added, hold = 'three', 0.6 if step == 5 or cat == 'signature' else 0.45, 4
        moves[mid] = {'category': cat, 'style': style, 'hold': hold, 'windup': round(added * 0.4, 3), 'aftermath': round(added * 0.6, 3),
                      'mark': mark, 'face': cat == 'signature', 'type': typ}
        if cat == 'signature':
            moves[mid]['legend'] = LEGEND[mid]
    return {
        'format': 1,
        'about': 'Made by tools/gen_move_big.py (run by tools/gen_move_looks.py); never edited by hand. The big moves of MO-18 by rule, with the '
                 'staging of design section 5 (camera style, hold in frames, wind-up and aftermath in seconds, the mark left on the ground), the '
                 'marks, and the three other moments (a critical hit, a faint, the hit that ends a battle).',
        'fade_secs': FADE_SECS, 'most_marks': MOST_MARKS, 'ease_secs': 0.3,
        'moments': {
            'crit': {'hold': 6, 'added': 0.25, 'push': 0.10, 'mark': 'dust'},
            'faint': {'hold': 0, 'added': 0.0, 'mark': 'dust'},
            'ending': {'hold': 10, 'slow_secs': 0.3, 'added': 0.5},
            # The Mega scene (MO-28): a slow quarter circle round the Pokemon, light and a ring of wind on the ground, 0.3 s (18 frames) still as the
            # sphere breaks; it adds nothing (it stays inside its own 5 s).
            'mega': {'hold': 18, 'added': 0.0, 'orbit': 1.5708, 'marks': ['light', 'wind']},
        },
        'marks': MARKS,
        'mark_of_type': MARK_OF_TYPE,
        'moves': moves,
    }
