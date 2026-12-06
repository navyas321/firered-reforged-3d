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
                'DARK': 'shadow', 'GHOST': 'shadow', 'POISON': 'puddle', 'PSYCHIC': 'dust', 'DRAGON': 'scorch', 'STEEL': 'static', 'FAIRY': 'dust',
                'NORMAL': 'dust', 'FIGHTING': 'crack', 'FLYING': 'dust', 'BUG': 'cut_grass'}
# The marks: what a hit leaves ON THE GROUND (MO-21, MO-30): a scuff, a scorch or a splash, broken up (a torn edge and flecks), lying flat in its own
# colour, drawn by the kit's "scuff" picture. `rgb` is the colour it is drawn in, a damaged ground's, never a light: a mark takes colour away from the
# ground or stains it, it does not glow (a pale even ring under a Pokemon that survived the hit read as a halo). r is a part of the height of the
# target, alpha runs over the mark's life (FADE_SECS). The two without an `rgb` are the Mega scene's own field (MO-28), not hit marks.
MARKS = {
    'scorch': dict(r=0.7, blend='dark', alpha=[0.7, 0.0], white=0.0, rgb=[0.10, 0.07, 0.05]),
    'scorch_long': dict(r=1.1, blend='dark', alpha=[0.7, 0.0], white=0.0, rgb=[0.10, 0.07, 0.05]),
    'scorch_sign': dict(r=0.9, blend='dark', alpha=[0.75, 0.0], white=0.0, rgb=[0.10, 0.07, 0.05]),
    'puddle': dict(r=0.6, blend='dark', alpha=[0.55, 0.0], white=0.0, rgb=[0.10, 0.20, 0.32]),
    'frost': dict(r=0.8, blend='dark', alpha=[0.6, 0.0], white=0.0, rgb=[0.30, 0.42, 0.52]),
    'crack': dict(r=0.8, blend='dark', alpha=[0.7, 0.0], white=0.0, rgb=[0.12, 0.10, 0.09]),
    'cut_grass': dict(r=0.7, blend='dark', alpha=[0.6, 0.0], white=0.0, rgb=[0.17, 0.31, 0.09]),
    'static': dict(r=0.6, blend='dark', alpha=[0.65, 0.0], white=0.0, rgb=[0.13, 0.11, 0.05]),
    'shadow': dict(r=0.7, blend='dark', alpha=[0.6, 0.0], white=0.0, rgb=[0.09, 0.06, 0.13]),
    'dust': dict(r=0.5, blend='dark', alpha=[0.5, 0.0], white=0.0, rgb=[0.42, 0.33, 0.24]),
    # The Mega scene's field (MO-28): light on the ground and a ring of wind in the grass.
    'light': dict(r=1.1, blend='add', alpha=[0.6, 0.0], white=0.8),
    'wind': dict(r=1.5, blend='add', alpha=[0.35, 0.0], white=0.5),
}
# The legendary each signature move is its own (MO-28): its camera starts on that one's face. The move is the event whoever uses it (SMEARGLE
# too), but only the legendary gets the extra shot. Matched on the species' name.
LEGEND = {'MOVE_AEROBLAST': ['LUGIA'], 'MOVE_SACRED_FIRE': ['HO_OH', 'HO-OH', 'HOOH'], 'MOVE_DOOM_DESIRE': ['JIRACHI'], 'MOVE_PSYCHO_BOOST': ['DEOXYS'],
          'MOVE_LUSTER_PURGE': ['LATIOS'], 'MOVE_MIST_BALL': ['LATIAS']}
FADE_SECS = 2.0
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
