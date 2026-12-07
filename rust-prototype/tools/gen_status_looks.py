"""Writes status-looks.json: the parts (the kit's, as every move's look wears them) of FireRed's status condition animations
(B_ANIM_STATUS_*, gBattleAnims_StatusConditions) and of the trapped turn (B_ANIM_TURN_TRAP, General_TurnTrap), one row each.
Authored here by reading each script of data/battle_anim_scripts.s (what it creates, how many, how far apart, where on the Pokemon);
the screen tasks (shakes, colour washes) are data/move-screen-tasks.json's, read from the same scripts. Run: python -I tools/gen_status_looks.py"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]


def mesh(shape, frm, to, t0, t1, r, grow=(1, 1), alpha=(1, 1), **kw):
    p = {'kind': 'mesh', 'shape': shape, 'from': frm, 'to': to, 't0': t0, 't1': t1, 'r': r, 'ref': 'user', 'grow': list(grow),
         'alpha': list(alpha), 'min_screen': 0.03}
    p.update(kw)
    return p


def emit(frm, to, t0, t1, count, life, speed, spread, size, picture, alpha=(1, 0), aim='up', gravity=0.0, frames=1, white=0.0, area=0.0):
    return {'kind': 'emitter', 'from': frm, 'to': to, 't0': t0, 't1': t1, 'count': count, 'life': life, 'speed': speed, 'spread': spread,
            'size': list(size), 'alpha': list(alpha), 'ref': 'user', 'aim': aim, 'gravity': gravity, 'picture': picture, 'frames': frames,
            'trail': False, 'white': white, 'rises': False, 'dense': False, 'inward': False, 'area': area, 'min_screen': 0.03}


def row(kind, start, end, length, why, parts):
    return {'recipe': 'aura', 'type': kind, 'size': 'small', 'start': start, 'end': end, 'body': 'spot', 'motion': 'plain', 'fast': False,
            'hit': length, 'length': length, 'dir': 1, 'multi': False, 'two_turn': False, 'why': why, 'parts': parts, 'view': 'user', 'push': 0.0}


ROWS = {
    # Status_Burn: three BurnFlame sprites, four frames apart, lick up the Pokemon.
    'B_ANIM_STATUS_BRN': row('FIRE', 'user.center', 'user.feet', 48, 'Status_Burn: three flames', [
        mesh('glow', 'start', 'start', 0.0, 0.95, 0.5, grow=(0.8, 1.1), alpha=(0.0, 0.5), pulse=True, white=0.15),
        emit('end', 'start', 0.00, 0.35, 9, 0.45, 0.5, 50, (0.26, 0.14), 'puff', gravity=-0.4, frames=4, white=0.2, area=0.35),
        emit('end', 'start', 0.14, 0.49, 9, 0.45, 0.5, 50, (0.26, 0.14), 'puff', gravity=-0.4, frames=4, white=0.2, area=0.35),
        emit('end', 'start', 0.28, 0.63, 9, 0.45, 0.5, 50, (0.26, 0.14), 'puff', gravity=-0.4, frames=4, white=0.2, area=0.35),
        emit('start', 'start', 0.10, 0.85, 14, 0.5, 0.6, 40, (0.09, 0.02), 'spark', gravity=-0.3, white=0.3, area=0.3),
    ]),
    # Status_Poison: no sprite in FireRed: the Pokemon shakes and its colours cycle purple (the screen tasks).
    'B_ANIM_STATUS_PSN': row('POISON', 'user.center', 'user.feet', 65, 'Status_Poison: a shake and a purple cycle only', []),
    # Status_Paralysis (ElectricityEffect): eight small bolts, two frames apart, over the Pokemon, and a shake.
    'B_ANIM_STATUS_PRZ': row('ELECTRIC', 'user.over', 'user.feet', 51, 'Status_Paralysis: sparks of electricity', [
        mesh('glow', 'mid', 'mid', 0.0, 0.8, 0.5, grow=(0.9, 1.1), alpha=(0.0, 0.35), pulse=True, white=0.3),
        mesh('streak', 'start', 'end', 0.03, 0.17, 0.045, alpha=(1, 0.6), jag=0.16, count=6, white=0.7),
        mesh('streak', 'start', 'end', 0.22, 0.36, 0.045, alpha=(1, 0.6), jag=0.2, count=6, white=0.7),
        mesh('streak', 'start', 'end', 0.41, 0.55, 0.045, alpha=(1, 0.6), jag=0.16, count=6, white=0.7),
        mesh('streak', 'start', 'end', 0.60, 0.74, 0.045, alpha=(1, 0.6), jag=0.2, count=6, white=0.7),
        emit('mid', 'mid', 0.0, 0.85, 22, 0.2, 1.2, 180, (0.14, 0.03), 'spark', aim='out', white=0.5, area=0.35),
    ]),
    # Status_Sleep: two letter Z, thirty frames apart, rise from the Pokemon's head.
    'B_ANIM_STATUS_SLP': row('FLYING', 'user.center', 'user.over', 80, 'Status_Sleep: two Z', [
        emit('end', 'end', 0.00, 0.03, 1, 0.9, 0.22, 20, (0.2, 0.34), 'zed', white=0.55, area=0.05),
        emit('end', 'end', 0.45, 0.48, 1, 0.9, 0.22, 20, (0.2, 0.34), 'zed', white=0.55, area=0.05),
    ]),
    # Status_Freeze: the ice cube task closes an ice cube round the Pokemon.
    'B_ANIM_STATUS_FRZ': row('ICE', 'user.center', 'user.over', 70, 'Status_Freeze: an ice cube', [
        mesh('glow', 'start', 'start', 0.0, 0.14, 0.9, grow=(0.5, 1.2), alpha=(0.9, 0.0), white=0.9),
        mesh('glow', 'start', 'start', 0.0, 0.2, 0.62, grow=(1.5, 1.0), alpha=(0.0, 0.9), white=0.35, picture='cube'),
        mesh('glow', 'start', 'start', 0.2, 1.0, 0.62, grow=(1.0, 1.0), alpha=(0.9, 0.75), white=0.35, picture='cube'),
        emit('start', 'start', 0.0, 0.12, 14, 0.4, 0.9, 180, (0.12, 0.03), 'shard', aim='out', gravity=0.6, white=0.5),
        emit('start', 'start', 0.25, 0.9, 10, 0.45, 0.1, 180, (0.12, 0.02), 'spark', aim='up', white=0.7, area=0.4),
    ]),
    # Status_Infatuation: three magenta hearts, fifteen frames apart, rise over the Pokemon.
    'B_ANIM_STATUS_INFATUATION': row('FAIRY', 'user.center', 'user.over', 70, 'Status_Infatuation: three hearts', [
        emit('end', 'end', 0.00, 0.04, 1, 0.8, 0.2, 10, (0.2, 0.3), 'heart', white=0.1, area=0.0),
        emit('end', 'end', 0.22, 0.26, 1, 0.8, 0.2, 10, (0.2, 0.3), 'heart', white=0.1, area=0.14),
        emit('end', 'end', 0.44, 0.48, 1, 0.8, 0.2, 10, (0.2, 0.3), 'heart', white=0.1, area=0.14),
    ]),
    # Status_Confusion: five ducks circle the Pokemon's head.
    'B_ANIM_STATUS_CONFUSION': row('ELECTRIC', 'user.over', 'user.over', 90, 'Status_Confusion: five ducks circle the head', [
        mesh('glow', 'start', 'start', 0.0, 1.0, 0.11, alpha=(1.0, 1.0), count=5, spread=0.3, spin=1.5, white=0.2, picture='duck', min_screen=0.04),
    ]),
    # Status_Curse: a ghostly spirit rises over the dimmed Pokemon, which shakes.
    'B_ANIM_STATUS_CURSED': row('GHOST', 'user.center', 'user.over', 50, 'Status_Curse: a ghostly spirit', [
        mesh('sphere', 'start', 'start', 0.0, 1.0, 0.6, alpha=(0.0, 0.4), pulse=True, blend='dark'),
        mesh('glow', 'start', 'end', 0.05, 0.9, 0.3, grow=(0.8, 1.2), alpha=(0.0, 1.0), pulse=True, white=0.25, picture='ghost', min_screen=0.05),
        emit('start', 'start', 0.1, 0.8, 14, 0.5, 0.35, 60, (0.16, 0.1), 'puff', alpha=(0.7, 0), gravity=-0.2, frames=4, area=0.35),
    ]),
    # Status_Nightmare: a little devil hovers over the dimmed Pokemon, which shakes.
    'B_ANIM_STATUS_NIGHTMARE': row('FIGHTING', 'user.center', 'user.over', 50, 'Status_Nightmare: a devil', [
        mesh('sphere', 'start', 'start', 0.0, 1.0, 0.6, alpha=(0.0, 0.45), pulse=True, blend='dark'),
        mesh('glow', 'end', 'end', 0.05, 0.9, 0.26, grow=(0.8, 1.1), alpha=(0.0, 1.0), pulse=True, white=0.15, picture='devil', min_screen=0.05),
        emit('end', 'start', 0.1, 0.8, 12, 0.45, 0.3, 40, (0.1, 0.02), 'spark', aim='down', white=0.2, area=0.3),
    ]),
    # General_TurnTrap, by the trapping move (AnimTask_GetTrappedMoveAnimId); all on the trapped Pokemon.
    # Status_BindWrap: tendrils draw tight round the Pokemon and it shakes.
    'B_ANIM_TURN_TRAP_BIND': row('GRASS', 'user.center', 'user.feet', 45, 'Status_BindWrap: tendrils close round it', [
        mesh('ring', 'start', 'start', 0.0, 0.7, 0.62, grow=(1.3, 0.78), alpha=(0.95, 0.95), plane='ground', count=3, lag=0.12, white=0.1, lift=0.0, offy=0.0),
        mesh('ring', 'start', 'start', 0.0, 0.7, 0.58, grow=(1.3, 0.74), alpha=(0.95, 0.95), plane='screen', count=2, lag=0.2, white=0.1),
        emit('start', 'start', 0.2, 0.7, 10, 0.4, 0.5, 120, (0.1, 0.03), 'leaf', aim='out', gravity=0.5, area=0.3),
    ]),
    # Status_FireSpin: six small flames circle the Pokemon, which is shaken.
    'B_ANIM_TURN_TRAP_FIRE_SPIN': row('FIRE', 'user.feet', 'user.over', 70, 'Status_FireSpin: a ring of fire', [
        mesh('glow', 'start', 'end', 0.0, 1.0, 0.16, grow=(1.0, 0.8), alpha=(0.95, 0.95), pulse=True, count=8, spread=0.5, spin=2.0, white=0.2, min_screen=0.04),
        emit('start', 'end', 0.05, 0.9, 24, 0.5, 0.4, 40, (0.2, 0.1), 'puff', gravity=-0.3, frames=4, white=0.2, area=0.5),
    ]),
    # Status_Whirlpool: a ring of water, a blue wash and the shake.
    'B_ANIM_TURN_TRAP_WHIRLPOOL': row('WATER', 'user.feet', 'user.over', 75, 'Status_Whirlpool: a ring of water', [
        mesh('ring', 'start', 'start', 0.0, 1.0, 0.6, grow=(0.6, 1.3), alpha=(0.8, 0.0), plane='ground', count=3, lag=0.2, white=0.2),
        mesh('glow', 'start', 'end', 0.0, 1.0, 0.15, grow=(1.0, 0.8), alpha=(0.95, 0.95), pulse=True, count=8, spread=0.5, spin=2.5, white=0.3, picture='soft', min_screen=0.04),
        emit('start', 'end', 0.05, 0.9, 22, 0.5, 0.4, 40, (0.12, 0.05), 'drop', gravity=0.2, white=0.2, area=0.5),
    ]),
    # Status_Clamp: two jaws close on the Pokemon, with an impact.
    'B_ANIM_TURN_TRAP_CLAMP': row('WATER', 'user.center', 'user.feet', 45, 'Status_Clamp: two jaws bite', [
        mesh('slash', 'start', 'start', 0.0, 0.5, 0.55, grow=(1.4, 0.7), alpha=(0.0, 1.0), count=2, spread=0.4, white=0.45, roll=0.0),
        mesh('glow', 'start', 'start', 0.22, 0.6, 0.45, grow=(0.4, 1.3), alpha=(1.0, 0.0), white=0.8),
        emit('start', 'start', 0.22, 0.3, 12, 0.3, 1.8, 180, (0.12, 0.03), 'spark', aim='out', gravity=1.5, white=0.6),
    ]),
    # Status_SandTomb: swirling dirt round the Pokemon under a sand-coloured wash, and the shake.
    'B_ANIM_TURN_TRAP_SAND_TOMB': row('GROUND', 'user.feet', 'user.over', 75, 'Status_SandTomb: swirling dirt', [
        mesh('glow', 'start', 'end', 0.0, 1.0, 0.15, grow=(1.0, 0.8), alpha=(0.9, 0.9), pulse=True, count=8, spread=0.5, spin=2.0, white=0.1, min_screen=0.04),
        emit('start', 'end', 0.05, 0.9, 26, 0.5, 0.4, 40, (0.2, 0.1), 'puff', gravity=-0.2, frames=4, area=0.5),
    ]),
}

DOC = {'about': 'Made by tools/gen_status_looks.py; never edited by hand. The parts of the status conditions and of the trapped turn: one row each, in the same parts as a move.', 'rows': ROWS}

if __name__ == '__main__':
    (ROOT / 'status-looks.json').write_text(json.dumps(DOC, indent=1) + '\n', encoding='utf-8', newline='\n')
    print(len(ROWS), 'rows')
