"""MA-2 (design BATTLE-modern-added-moves.md MM-4): the added moves that are one of FireRed's effects with numbers,
written as rows of FireRed's move table for the engine to run under Modern only (MM-1).

The effect is worked out from each added move's own entry in the pinned simulator source (Pokemon Showdown 51d66c4,
the files import_modern.py pins by hash): its secondary effect, the stat it changes and by how much, recoil, drain,
hits, critical ratio, a trap, recharge, by one rule for every move. The entry is read along the rule set the move is
taken from (MM-2: the base file, then each mod of import_modern's CHAINS laid over it, as Showdown's `inherit: true`
does). A move is left out, with the reason, when:
- the simulator gives it code of its own (Class C, MM-6);
- any link of its chain has a field outside SAFE (a switch, a forced switch, breaking PROTECT, another Pokemon's or
  stat's numbers, a sure critical hit, a side, field or slot condition, a heal: Class B, MM-5);
- its data needs more than FireRed's effect says, or FireRed's effect has no script of its own (no FireRed move uses
  it: EFFECT_SPECIAL_ATTACK_DOWN_2 points at the plain hit's script).
Never forced into the nearest effect.

import_modern.py calls class_a() and writes data/modern-class-a.json (counts in modern-provenance.json). By hand:
python -I tools/modern_class_a.py <pinned Showdown source> data   (reads data/modern.json and data/battle_all.json)
"""
import json
import re
import sys
from pathlib import Path

# Moves without code in the simulator that still need a SPECIALS row (a heal for the user's side; a poison with a stat change).
NO_CODE_SPECIALS = {
    'lifedew',
    'snowscape',
    'toxicthread',
}
STAT = {'atk': 'ATTACK', 'def': 'DEFENSE', 'spe': 'SPEED', 'spa': 'SPECIAL_ATTACK', 'spd': 'SPECIAL_DEFENSE',
        'accuracy': 'ACCURACY', 'evasion': 'EVASION'}
# Effects the engine authors itself (battle_data.rs: BattleScript_ModernOwn and the like), not FireRed's.
# added-moves-shields-guards: a status move's one raise of three stages on its user (the simulator's boost of 3, "rose drastically!") is
# EFFECT_<STAT>_UP_3, the engine's BattleScript_Modern<Stat>Up3 (FireRed's EFFECT_<STAT>_UP_2 script with 3 for its 2).
MODERN_EFFECTS = {
    'EFFECT_MODERN_CHILLY_RECEPTION',
    'EFFECT_MODERN_COPYCAT',
    'EFFECT_MODERN_DEFOG',
    'EFFECT_MODERN_FIXED',
    'EFFECT_MODERN_FLOWER_SHIELD',
    'EFFECT_MODERN_ON_HIT',
    'EFFECT_MODERN_OWN',
    'EFFECT_MODERN_PHANTOM',
    'EFFECT_MODERN_SHED_TAIL',
    'EFFECT_MODERN_SNOWSCAPE',
    'EFFECT_MODERN_TOXIC_THREAD',
    'EFFECT_SPECIAL_ATTACK_DOWN_2',
} | {f'EFFECT_{s}_UP_3' for s in STAT.values()}
# FireRed's stat ids (include/constants/battle.h STAT_ATK ... STAT_EVASION), for MA-3 part 2's extra changes.
STAT_ID = {'atk': 1, 'def': 2, 'spe': 3, 'spa': 4, 'spd': 5, 'accuracy': 6, 'evasion': 7}
# Showdown's order of a move's boosts (its boost table's key order), which the lines follow.
BOOST_ORDER = ['atk', 'def', 'spa', 'spd', 'spe', 'accuracy', 'evasion']


def stat_extras(boosts, user, chance=0):
    """MA-3 part 2 (MM-4: FireRed's effects given parameters): stat changes the engine runs after the move's script,
    each with FireRed's own stat lines; chance 0 is certain."""
    return [{'stat': STAT_ID[k], 'stages': boosts[k], 'user': user, 'chance': chance} for k in BOOST_ORDER if k in boosts]


STATUS_HIT = {'par': 'EFFECT_PARALYZE_HIT', 'psn': 'EFFECT_POISON_HIT', 'brn': 'EFFECT_BURN_HIT',
              'frz': 'EFFECT_FREEZE_HIT'}
# The simulator's targets as FireRed's (one battler a side: MM-8).
TARGET = {'normal': 'MOVE_TARGET_SELECTED', 'any': 'MOVE_TARGET_SELECTED', 'self': 'MOVE_TARGET_USER',
          'allAdjacentFoes': 'MOVE_TARGET_BOTH', 'allAdjacent': 'MOVE_TARGET_FOES_AND_ALLY',
          'randomNormal': 'MOVE_TARGET_RANDOM',
          # D-374: a condition on the foe's side, SPIKES' own target (STEALTH ROCK).
          'foeSide': 'MOVE_TARGET_OPPONENTS_FIELD',
          # added-moves-terrains: the whole field; FireRed's weather moves are MOVE_TARGET_USER.
          'all': 'MOVE_TARGET_USER',
          # added-moves-rooms-gravity-tailwind: TAILWIND's side is the user's own.
          # added-moves-shields-guards: a condition on the user's own side (QUICK GUARD, WIDE GUARD, AURORA VEIL), as REFLECT's.
          'allySide': 'MOVE_TARGET_USER',
          # added-moves-rest: a move on the user or its partner (ACUPRESSURE, LIFE DEW): the user in a single battle.
          'adjacentAllyOrSelf': 'MOVE_TARGET_USER', 'allies': 'MOVE_TARGET_USER',
          # added-moves-formula-rest: METAL BURST aims at whoever hit its user last (the engine picks it); the row's own target is the selected one.
          'scripted': 'MOVE_TARGET_SELECTED'}
# The simulator's flags FireRed's table has (MM-9: the others stay in Modern's table and nothing reads them).
FLAG = {'protect': 'FLAG_PROTECT_AFFECTED', 'mirror': 'FLAG_MIRROR_MOVE_AFFECTED', 'contact': 'FLAG_MAKES_CONTACT',
        'snatch': 'FLAG_SNATCH_AFFECTED', 'reflectable': 'FLAG_MAGIC_COAT_AFFECTED'}
# The raw fields a Class A move may have: numbers, names, flags and the extras effect_of reads.
SAFE = {'num', 'accuracy', 'basePower', 'category', 'name', 'pp', 'priority', 'flags', 'target', 'type', 'contestType',
        'isNonstandard', 'maxMove', 'zMove', 'critRatio', 'drain', 'recoil', 'multihit', 'secondary', 'secondaries',
        'self', 'boosts', 'volatileStatus', 'status', 'inherit'} | {'willCrit', 'breaksProtect', 'overrideDefensiveStat',
        'overrideOffensivePokemon', 'thawsTarget', 'selfSwitch', 'forceSwitch'}
# MA-3 part 1 (MM-5, ruled 2026-11-30): five simulator fields FireRed has no command for are Modern-only fields of the
# row, read at the FireRed command that already decides that point (the engine: critcalc, PROTECT's stop,
# calculate_base_damage, where the hit lands). FireRed's own rows never carry them.
CLASS_B_FIELDS = {'willCrit': 'will_crit', 'breaksProtect': 'breaks_protect', 'overrideDefensiveStat': 'defensive_stat',
                  'overrideOffensivePokemon': 'offensive_pokemon', 'thawsTarget': 'thaws_target'}
# A switch out with the hit (selfSwitch: U-TURN, VOLT SWITCH; forceSwitch: DRAGON TAIL, CIRCLE THROW) waits for the
# engine's switching against a trainer; a move reaches its end or is left out and counted, never a half move.
SWITCHING = {'selfSwitch', 'forceSwitch'}
TYPES = ['NORMAL', 'FIGHTING', 'FLYING', 'POISON', 'GROUND', 'ROCK', 'BUG', 'GHOST', 'STEEL', 'MYSTERY', 'FIRE', 'WATER',
         'GRASS', 'ELECTRIC', 'PSYCHIC', 'ICE', 'DRAGON', 'DARK', 'FAIRY']


def literal(text):
    """One entry of a Showdown data file (its fields, as `rows` returns them) as a dict. Only for entries without
    code: field values are numbers, strings, booleans, null/undefined, arrays and nested objects."""
    t = re.sub(r'//[^\n]*', '', text)
    t = re.sub(r"'([^'\"]*)'", r'"\1"', t)
    t = re.sub(r'\bundefined\b', 'null', t)
    t = re.sub(r'(?<=[{,\s])([A-Za-z_]\w*)\s*:', r'"\1":', t)
    t = re.sub(r',(\s*[}\]])', r'\1', '{' + t + '}')
    t = re.sub(r',\s*}$', '}', t)
    return json.loads(t)


def effect_of(m, raw_keys=()):
    """FireRed's effect that says this move's data exactly, or (None, the reason)."""
    if m.get('code'):
        return None, 'code of its own in the simulator'
    flags = m.get('flags') or {}
    # D-374 (design 2b, the parameter leftovers): through a SUBSTITUTE by the simulator's bypasssub flag (the sound
    # moves, PLAY NICE): a row field the engine reads at each place FireRed asks about the target's SUBSTITUTE.
    if flags.get('bypasssub'):
        m['_bypass_substitute'] = True
    # D-374 (MM-5): a switch with the hit is the engine's own switch after the move (Battle::forced_switch): the user
    # leaving (selfSwitch: U-TURN, VOLT SWITCH) or the target forced out (forceSwitch: DRAGON TAIL, CIRCLE THROW).
    if m.get('selfSwitch') is True:
        m['_self_switch'] = True
    if m.get('forceSwitch') is True:
        m['_force_switch'] = True
    if set(raw_keys) & SWITCHING and not (m.get('_self_switch') or m.get('_force_switch')):
        return None, f"a switch of its own kind ({sorted(set(raw_keys) & SWITCHING)})"
    other = sorted(set(raw_keys) - SAFE)
    if other:
        return None, 'fields FireRed has no command for: ' + ', '.join(other)
    if set(m.get('self') or {}) - {'boosts', 'volatileStatus'}:
        return None, f"the user's own extra {sorted(m['self'])}"
    sec = m.get('secondary') or {}
    secs = m.get('secondaries') or []
    if len(secs) > 1:
        flinch = [x for x in secs if x.get('volatileStatus') == 'flinch' and set(x) == {'chance', 'volatileStatus'}]
        status = [x for x in secs if set(x) == {'chance', 'status'} and x['status'] in STATUS_HIT]
        if len(secs) == 2 and len(flinch) == 1 and len(status) == 1 and not m.get('defrost'):
            # MA-3 part 2b: the status by FireRed's _HIT effect and its chance; the flinch, rolled apart, after the
            # script (the fangs).
            m['secondary'] = sec = status[0]
            m['_extra_secondaries'] = [{'effect': 'flinch', 'chance': flinch[0]['chance']}]
        else:
            return None, 'more than one secondary effect'
    if set(sec) - {'chance', 'status', 'boosts', 'volatileStatus', 'self'}:
        return None, f'a secondary FireRed has no effect for ({sorted(sec)})'
    selfb = (m.get('self') or {}).get('boosts')
    selfv = (m.get('self') or {}).get('volatileStatus')
    boosts = m.get('boosts')
    damaging = m.get('category') != 'Status'
    extras = [k for k in ('drain', 'recoil', 'multihit') if m.get(k)]
    crit = (m.get('critRatio') or 1) > 1
    vol = m.get('volatileStatus')
    if not damaging:
        if extras or sec or selfb or selfv or crit or vol or m.get('status'):
            return None, 'a status move with more than one stat change'
        if not boosts:
            return None, 'a status move without a stat change'
        if any(k not in STAT or v == 0 or abs(v) > (3 if len(boosts) == 1 and v > 0 else 2) for k, v in boosts.items()):
            return None, f'a stat change FireRed has no effect for ({boosts})'
        first = next(k for k in BOOST_ORDER if k in boosts)
        if len(boosts) > 1:
            # MA-3 part 2: the first change (Showdown's order) by FireRed's effect, the rest after the script.
            n = boosts[first]
            if (n > 0) != (m.get('target') == 'self'):
                return None, 'a raise on the foe or a drop on the user'
            m['_extras'] = stat_extras({k: v for k, v in boosts.items() if k != first}, m.get('target') == 'self')
            return f"EFFECT_{STAT[first]}_{'UP' if n > 0 else 'DOWN'}{'_2' if abs(n) == 2 else ''}", None
        (stat, n), = boosts.items()
        if stat not in STAT or n not in (-2, -1, 1, 2, 3):
            return None, f'a stat change FireRed has no effect for ({stat} {n})'
        if (n > 0) != (m.get('target') == 'self'):
            return None, 'a raise on the foe or a drop on the user'
        return f"EFFECT_{STAT[stat]}_{'UP' if n > 0 else 'DOWN'}{'_' + str(abs(n)) if abs(n) > 1 else ''}", None
    if boosts or m.get('status'):
        return None, "a damaging move with a status move's fields"
    # Damaging: at most one extra; a raised critical ratio alone, or with a poison chance (POISON TAIL's shape).
    kinds = len(extras) + bool(sec) + bool(selfb) + bool(selfv) + bool(vol)
    # D-374 (design 2b, the parameter leftovers: FLARE BLITZ): recoil with one secondary is the secondary's FireRed
    # effect (FLAME WHEEL's, which also thaws the user) with the recoil's share on the row, taken after the script.
    if extras == ['recoil'] and sec and kinds == 2:
        rest = {k: v for k, v in m.items() if k != 'recoil'}
        effect, why = effect_of(rest, raw_keys)
        if effect:
            m.update({k: v for k, v in rest.items() if k.startswith('_')})
            m['_recoil'] = m['recoil']
        return effect, why
    if kinds > 1:
        return None, 'more than one extra'
    if crit and kinds and not (sec.get('status') == 'psn' and set(sec) <= {'chance', 'status'}):
        return None, 'a raised critical ratio with another extra'
    if m.get('drain'):
        # MA-3 part 2b: a share other than a half rides on the row (DRAINING KISS 3/4), read where FireRed halves.
        if m['drain'] != [1, 2]:
            m['_drain'] = m['drain']
        return 'EFFECT_ABSORB', None
    if m.get('recoil'):
        r = m['recoil']
        if r == [1, 4]:
            return 'EFFECT_RECOIL', None
        if r in ([33, 100], [1, 3]):
            return 'EFFECT_DOUBLE_EDGE', None
        # MA-3 part 2b: another share rides on the row (HEAD SMASH 1/2), read where FireRed takes the recoil.
        m['_recoil'] = r
        return 'EFFECT_RECOIL', None
    if m.get('multihit'):
        return ('EFFECT_DOUBLE_HIT', None) if m['multihit'] == 2 else (None, f"{m['multihit']} hits")
    if selfb:
        if selfb == {'spa': -2}:
            return 'EFFECT_OVERHEAT', None
        if any(k not in STAT_ID or abs(v) > 2 for k, v in selfb.items()):
            return None, f"the user's own stat change {selfb}"
        # MA-3 part 2: a hit, then the user's own changes, certain (CLOSE COMBAT, HAMMER ARM, DRAGON ASCENT).
        m['_extras'] = stat_extras(selfb, True)
        return ('EFFECT_QUICK_ATTACK' if (m.get('priority') or 0) > 0 else 'EFFECT_HIT'), None
    if selfv:
        return ('EFFECT_RECHARGE', None) if selfv == 'mustrecharge' else (None, f'self {selfv}')
    if vol:
        # FireRed's trap picks its line by the move (gTrappingMoves: BIND, WRAP, FIRE SPIN, CLAMP, WHIRLPOOL, SAND
        # TOMB); an added trapping move names its own line (row's trap_line), which the engine's list of added lines
        # must hold (MM-11, MA-3 part 1).
        return ('EFFECT_TRAP', None) if vol == 'partiallytrapped' else (None, f'volatile {vol}')
    if sec:
        if len(set(sec) - {'chance'}) != 1:
            return None, f'a secondary FireRed has no effect for ({sorted(sec)})'
        if sec.get('status'):
            if sec['status'] == 'psn' and crit:
                return 'EFFECT_POISON_TAIL', None
            # A move that thaws its frozen user (the simulator's defrost flag) is FLAME WHEEL's EFFECT_THAW_HIT when it
            # burns (FireRed thaws the user only for that effect, battle_util.c 1315 and 1516); else it is left out.
            if flags.get('defrost'):
                return ('EFFECT_THAW_HIT', None) if sec['status'] == 'brn' else (None, 'thaws its user without a burn')
            return (STATUS_HIT[sec['status']], None) if sec['status'] in STATUS_HIT else (None, f"status {sec['status']}")
        if sec.get('volatileStatus') == 'confusion':
            return 'EFFECT_CONFUSE_HIT', None
        if sec.get('volatileStatus') == 'flinch':
            return 'EFFECT_FLINCH_HIT', None
        b = sec.get('boosts') or {}
        if len(b) == 1:
            (stat, n), = b.items()
            if stat in STAT and n == -1:
                return f'EFFECT_{STAT[stat]}_DOWN_HIT', None
        own = (sec.get('self') or {}).get('boosts')
        if set(sec) <= {'chance', 'boosts', 'self'} and bool(b) != bool(own) and set(sec.get('self') or {}) <= {'boosts'}:
            changes = own or b
            if all(k in STAT_ID and 0 < abs(v) <= 2 for k, v in changes.items()):
                # MA-3 part 2: a hit, then the change by the secondary's chance (CHARGE BEAM, POWER-UP PUNCH, FLAME
                # CHARGE on the user; ACID SPRAY's -2 on the target); 100 is certain.
                chance = sec.get('chance', 100)
                m['_extras'] = stat_extras(changes, bool(own), 0 if chance >= 100 else chance)
                m['_no_secondary_chance'] = True
                return ('EFFECT_QUICK_ATTACK' if (m.get('priority') or 0) > 0 else 'EFFECT_HIT'), None
        return None, f'secondary {sec}'
    if crit:
        return 'EFFECT_HIGH_CRITICAL', None
    # A plain hit; with priority it is QUICK ATTACK's (EFFECT_QUICK_ATTACK is EFFECT_HIT with the table's priority).
    return ('EFFECT_QUICK_ATTACK' if (m.get('priority') or 0) > 0 else 'EFFECT_HIT'), None


def flag_list(f):
    """A FireRed move's flags as a list (the table writes one flag as a string)."""
    return [f] if isinstance(f, str) else list(f or [])


def kings_rock_effects(fire_moves):
    """The effects whose FireRed damaging moves are mostly flagged for KING'S ROCK (a tie goes without): FireRed's
    own pattern by effect (MM-9), counted from its table. FireRed does not flag every damaging move: its drains, its
    status and stat-drop hits mostly go without, its recoil, high-critical, trap and plain hits with."""
    seen = {}
    for m in fire_moves.values():
        if not isinstance(m, dict) or not m.get('power'):
            continue
        n = seen.setdefault(m.get('effect'), [0, 0])
        n['FLAG_KINGS_ROCK_AFFECTED' in flag_list(m.get('flags'))] += 1
    return {e for e, (without, with_) in seen.items() if with_ > without}


def row(m, effect, sid, source, kings_rock=frozenset(), fixed_chance=None):
    flags = m.get('flags') or {}
    fire = [FLAG[f] for f in sorted(flags) if f in FLAG]
    # The sound flag is kept for SOUNDPROOF to read when it is built (FireRed lists sound moves by name).
    if flags.get('sound'):
        fire.append('FLAG_SOUND')
    # The pulse flag, for MEGA LAUNCHER (an added ability) under Modern.
    if flags.get('pulse'):
        fire.append('FLAG_PULSE')
    # The punch flag, for IRON FIST (an added ability) under Modern.
    if flags.get('punch'):
        fire.append('FLAG_PUNCH')
    # The failcopycat flag, for COPYCAT (moves.ts copycat onHit).
    if flags.get('failcopycat'):
        fire.append('FLAG_FAILS_COPYCAT')
    # The metronome flag, for METRONOME's draw (moves.ts metronome onHit filters the BASE moves.ts rows: the flag, and isNonstandard empty or 'Unobtainable'; the
    # older rule sets' rows laid over it reset isNonstandard, so class_a works it out from the base row alone as `_metronome`).
    if m.get('_metronome'):
        fire.append('FLAG_METRONOME')
    # KING'S ROCK: as most of FireRed's own damaging moves with the same effect (MM-9: FireRed's items).
    if m.get('category') != 'Status' and effect in kings_rock:
        fire.append('FLAG_KINGS_ROCK_AFFECTED')
    sec = m.get('secondary') or {}
    acc = m.get('accuracy')
    extra = {CLASS_B_FIELDS[k]: v for k, v in m.items() if k in CLASS_B_FIELDS and v not in (None, False)}
    if effect == 'EFFECT_TRAP':
        extra['trap_line'] = 'STRINGID_MODERN_TRAP_' + sid.upper()
    if m.get('_extras'):
        extra['extra_stat_changes'] = m['_extras']
    if m.get('_extra_secondaries'):
        extra['extra_secondaries'] = m['_extra_secondaries']
    if m.get('_drain'):
        extra['drain'] = m['_drain']
    if m.get('_recoil'):
        extra['recoil'] = m['_recoil']
    if m.get('_bypass_substitute'):
        extra['bypass_substitute'] = True
    if m.get('_self_switch'):
        extra['self_switch'] = True
    if m.get('_force_switch'):
        extra['force_switch'] = True
    return {**extra,
        'effect': effect, 'power': m.get('basePower') or 0, 'type': 'TYPE_' + m['type'].upper(),
        # FireRed's table writes 0 for a move that never misses.
        'accuracy': 0 if acc is True else acc, 'pp': m['pp'],
        # The simulator's chance; with none, the chance the effect itself carries in FireRed (every FireRed move with
        # it has the same one: EFFECT_TRAP's and EFFECT_OVERHEAT's 100), which its script's secondary reads.
        'secondaryEffectChance': 0 if m.get('_no_secondary_chance') else sec.get('chance', (fixed_chance or {}).get(effect, 0)),
        'target': TARGET[m.get('target')], 'priority': m.get('priority') or 0,
        'flags': fire, 'showdown': sid, 'from': source,
        # The name in the battle's lines, in capitals as FireRed writes its moves' (MM-11: the English name).
        'name': m['name'].upper(),
    }


def class_a(src, added, fire_moves):
    """The rows and the moves left with their reasons. `src` the pinned Showdown source, `added` import_modern's
    added moves (showdown id, from, code), `fire_moves` FireRed's move table (battle_all.json's moves)."""
    sys.path.insert(0, str(Path(__file__).parent))
    from import_modern import CHAINS, rows
    files = {'gen9': rows((src / 'data/moves.ts').read_text(encoding='utf-8'))}
    for chain in CHAINS.values():
        for mod in chain:
            files.setdefault(mod, rows((src / f'data/mods/{mod}/moves.ts').read_text(encoding='utf-8')))
    proved = {m.get('effect') for m in fire_moves.values() if isinstance(m, dict)}
    kings_rock = kings_rock_effects(fire_moves)
    chances = {}
    for fm in fire_moves.values():
        if isinstance(fm, dict):
            chances.setdefault(fm.get('effect'), set()).add(fm.get('secondaryEffectChance', 0))
    fixed_chance = {e: next(iter(c)) for e, c in chances.items() if len(c) == 1 and 0 not in c}
    out, left = {}, {}
    for name, a in sorted(added.items()):
        sid, source = a['showdown'], a['from']
        special = None
        if a['code'] or sid in NO_CODE_SPECIALS:
            special = special_of('\n'.join(files[f].get(sid, '') for f in ['gen9'] + CHAINS.get(source, [])))
            if special is None:
                left[name] = 'code of its own in the simulator'
                continue
        # The entry along its chain: each link's fields laid over the base's (Showdown's inherit), and every field
        # any link names counted for SAFE.
        m, keys = {}, set()
        for f in ['gen9'] + CHAINS.get(source, []):
            text = files[f].get(sid)
            if text is None:
                continue
            if special:
                text = strip_code(text)
            keys.update(re.findall(r'(?m)^\t\t(\w+):', text))
            m.update(literal(text))
        m.pop('inherit', None)
        base_text = strip_code(files['gen9'][sid]) if special else files['gen9'][sid]
        base_row = literal(base_text)
        m['_metronome'] = bool((base_row.get('flags') or {}).get('metronome')) and base_row.get('isNonstandard') in (None, 'Unobtainable')
        if (m.get('type') or '').upper() not in TYPES:
            left[name] = f"type {m.get('type')} has no number in the engine's types"
            continue
        if m.get('target') not in TARGET:
            left[name] = f"target {m.get('target')} (a partner or the field: MM-6, MM-8)"
            continue
        effect, why = effect_of(m, keys)
        if special:
            effect, why = special[0], None
            if (m.get('flags') or {}).get('bypasssub'):
                m['_bypass_substitute'] = True
        if effect and effect not in proved and effect not in MODERN_EFFECTS:
            effect, why = None, f'{effect} has no script of its own in FireRed (no FireRed move uses it)'
        if effect:
            out[name] = row(m, effect, sid, source, kings_rock, fixed_chance)
            if special:
                # A special may name no field at all (RAGING BULL is BRICK BREAK as it stands).
                for k, v in (special[1] if not special[1] or isinstance(special[1][0], tuple) else (special[1],)):
                    out[name][k] = v
        else:
            left[name] = why
    return out, left


# D-374 (design 2b): code the engine plays, recognised by the pinned source's own text. Each names the FireRed effect
# the row takes and its own part on the row (read by the engine); a move whose code matches none, or more than one,
# stays left.
SPECIALS = [
    # CLEAR SMOG (family 6): after the hit, the target's stat changes cleared (FireRed's HAZE, on the target alone).
    (r'onHit\(target\) \{\s*target\.clearBoosts\(\);', 'EFFECT_HIT', ('clear_target_stages', True)),
    # ROOST (family 3): RECOVER's heal; the user's FLYING type set aside until the turn ends (CF-4).
    (r"self: \{\s*volatileStatus: 'roost',", 'EFFECT_RESTORE_HP', ('roost', True)),
    # SUCKER PUNCH (family 5): fails unless the target chose a damaging move this turn and has not moved yet.
    (r"move\.category === 'Status' && move\.id !== 'mefirst'\) \|\| target\.volatiles\['mustrecharge'\]", 'EFFECT_QUICK_ATTACK',
     ('test', 'target_attacking')),
    # CELEBRATE (CF-7): no test and no effect: its own line in place of SPLASH's.
    (r"this\.add\('-activate', target, 'move: Celebrate'\)", 'EFFECT_SPLASH', ('line', 'STRINGID_MODERN_CELEBRATE')),
    # STEALTH ROCK (family 2): SPIKES' path (set on the foe's side, fails while up) with its own side condition and line.
    (r"sideCondition: 'stealthrock'", 'EFFECT_SPIKES', (('side_condition', 'stealthrock'), ('line', 'STRINGID_MODERN_STEALTH_ROCK'))),
    # added-moves-swaps-splits: a status move's own part (engine: `modernown`), said with its own line.
    (r"const atkSpa: BoostID\[\] = \['atk', 'spa'\];", 'EFFECT_MODERN_OWN', (('own', 'power_swap'), ('line', 'STRINGID_MODERN_POWER_SWAP'))),
    (r"const defSpd: BoostID\[\] = \['def', 'spd'\];", 'EFFECT_MODERN_OWN', (('own', 'guard_swap'), ('line', 'STRINGID_MODERN_GUARD_SWAP'))),
    (r"const newatk = Math\.floor", 'EFFECT_MODERN_OWN', (('own', 'power_split'), ('line', 'STRINGID_MODERN_POWER_SPLIT'))),
    (r"const newdef = Math\.floor", 'EFFECT_MODERN_OWN', (('own', 'guard_split'), ('line', 'STRINGID_MODERN_GUARD_SPLIT'))),
    (r"target\.setAbility\('insomnia'\)", 'EFFECT_MODERN_OWN', (('own', 'worry_seed'), ('line', 'STRINGID_MODERN_WORRY_SEED'))),
    (r"volatileStatus: 'powertrick'", 'EFFECT_MODERN_OWN', (('own', 'power_trick'), ('line', 'STRINGID_MODERN_POWER_TRICK'))),
    (r"this\.queue\.prioritizeAction\(action\);\s*this\.add\('-activate', target, 'move: After You'\)", 'EFFECT_MODERN_OWN', (('own', 'after_you'), ('line', 'STRINGID_MODERN_AFTER_YOU'))),
    (r"action\.order = 201", 'EFFECT_MODERN_OWN', (('own', 'quash'), ('line', 'STRINGID_MODERN_QUASH'))),
    (r"move\.flags\['failcopycat'\] \|\| move\.isZ", 'EFFECT_MODERN_COPYCAT', ('own', 'copycat')),
    (r"setAbility\('simple'\)", 'EFFECT_MODERN_OWN', (('own', 'simple_beam'), ('line', 'STRINGID_MODERN_SIMPLE_BEAM'))),
    (r"setAbility\(source\.ability, source\)", 'EFFECT_MODERN_OWN', (('own', 'entrainment'), ('line', 'STRINGID_MODERN_ENTRAINMENT'))),
    # ALLY SWITCH: the two allies trade places after the move (swapPosition; the odds counter of the allyswitch volatile on a repeat use).
    (r"this\.swapPosition\(pokemon, newPosition", 'EFFECT_MODERN_OWN', (('own', 'ally_switch'), ('line', 'STRINGID_MODERN_ALLY_SWITCH'))),
    # GASTRO ACID: the target's ability suppressed (volatileStatus 'gastroacid'; the engine drops the ability to none, the party's own comes back on leaving).
    (r"volatileStatus: 'gastroacid',", 'EFFECT_MODERN_OWN', (('own', 'gastro_acid'), ('line', 'STRINGID_MODERN_GASTRO_ACID'))),
    # PSYCHO SHIFT: the user's status given to the target (onTryHit: move.status = source.status), the user's cured; FireRed's own line for that.
    (r"move\.status = source\.status;", 'EFFECT_MODERN_OWN', (('own', 'psycho_shift'), ('line', 'STRINGID_PKMNSTATUSNORMAL'))),
    # SWITCHEROO: the simulator writes TRICK's code again with its own name: FireRed's TRICK, Dark.
    (r"'\[from\] move: Switcheroo'", 'EFFECT_TRICK', ('same_as', 'MOVE_TRICK')),
    (r"target\.setType\('Water'\)", 'EFFECT_MODERN_OWN', (('own', 'soak'), ('line', 'STRINGID_MODERN_SOAK'))),
    # SHED TAIL (D-1280, design GEN9-EIGHT-MOVES section 8): its own script (BattleScript_ModernShedTail), then the switch after the move (the generator's own
    # rule takes only `selfSwitch: true`, so this line carries the field); the newcomer keeps the substitute alone (engine: Battle::enter_keeping_substitute).
    (r"selfSwitch: 'shedtail'", 'EFFECT_MODERN_SHED_TAIL', (('own', 'shed_tail'), ('self_switch', True), ('line', 'STRINGID_MODERN_SHED_TAIL'))),
    # added-moves-terrains: a terrain of the field for five turns (engine: `modernown`, the three terrains' own conditions).
    # added-moves-rooms-gravity-tailwind: the rooms, gravity and tailwind (engine: `modernown`).
    (r"\tpseudoWeather: 'trickroom',", 'EFFECT_MODERN_OWN', (('own', 'trick_room'), ('line', 'STRINGID_MODERN_TRICK_ROOM'))),
    (r"\tpseudoWeather: 'magicroom',", 'EFFECT_MODERN_OWN', (('own', 'magic_room'), ('line', 'STRINGID_MODERN_MAGIC_ROOM'))),
    (r"\tpseudoWeather: 'wonderroom',", 'EFFECT_MODERN_OWN', (('own', 'wonder_room'), ('line', 'STRINGID_MODERN_WONDER_ROOM'))),
    (r"\tpseudoWeather: 'gravity',", 'EFFECT_MODERN_OWN', (('own', 'gravity'), ('line', 'STRINGID_MODERN_GRAVITY'))),
    (r"\tsideCondition: 'tailwind',", 'EFFECT_MODERN_OWN', (('own', 'tailwind'), ('line', 'STRINGID_MODERN_TAILWIND'))),
    (r"\tterrain: 'electricterrain',", 'EFFECT_MODERN_OWN', (('own', 'electric_terrain'), ('line', 'STRINGID_MODERN_ELECTRIC_TERRAIN'))),
    (r"\tterrain: 'grassyterrain',", 'EFFECT_MODERN_OWN', (('own', 'grassy_terrain'), ('line', 'STRINGID_MODERN_GRASSY_TERRAIN'))),
    (r"\tterrain: 'mistyterrain',", 'EFFECT_MODERN_OWN', (('own', 'misty_terrain'), ('line', 'STRINGID_MODERN_MISTY_TERRAIN'))),
    # added-moves-formula: a damaging move whose power (or hit) follows a formula, read by the engine from the row (`formula`: calculate_base_damage and
    # the accuracy and type tests; `after`: row_after). The simulator's own callback text picks the move.
    (r"BP doubled for no item", 'EFFECT_HIT', ('formula', 'acrobatics')),
    (r"\[40, 60, 80, 120, 150\]", 'EFFECT_HIT', (('formula', 'electro_ball'), ('power', 1))),
    (r"25 \* target\.getStat\('spe'\)", 'EFFECT_HIT', (('formula', 'gyro_ball'), ('power', 1))),
    (r"pokemonWeight >= targetWeight \* 5", 'EFFECT_HIT', (('formula', 'heavy_slam'), ('power', 1))),
    # GRASS KNOT is LOW KICK's table (FireRed's sWeightToDamageTable has the same limits), special.
    (r"targetWeight >= 2000", 'EFFECT_LOW_KICK', ('power', 1)),
    (r"positiveBoosts\(\)", 'EFFECT_HIT', ('formula', 'stored_power')),
    (r"target\.hasAbility\('comatose'\)", 'EFFECT_HIT', ('formula', 'hex')),
    (r"onBasePower\(basePower, pokemon, target\) \{\s*if \(target\.status === 'psn'", 'EFFECT_HIT', ('formula', 'venoshock')),
    (r"target\.hp \* 2 <= target\.maxhp", 'EFFECT_HIT', ('formula', 'brine')),
    (r"target\.hurtThisTurn", 'EFFECT_HIT', ('formula', 'assurance')),
    (r"p\.source === target && p\.damage > 0 && p\.thisTurn", 'EFFECT_HIT', ('formula', 'avalanche')),
    (r"Payback NOT boosted", 'EFFECT_HIT', ('formula', 'payback')),
    (r"moveLastTurnResult === false", 'EFFECT_HIT', ('formula', 'stomping_tantrum')),
    (r"pseudoWeather\.echoedvoice", 'EFFECT_HIT', ('formula', 'echoed_voice')),
    # ROUND: doubled behind another ROUND that got past BeforeMove (sourceEffect 'round'; moves.ts 15518-15525), in a single battle and a double one.
    (r"move\.sourceEffect === 'round'", 'EFFECT_HIT', ('formula', 'round')),
    (r"if \(type === 'Water'\) return 1;", 'EFFECT_FREEZE_HIT', ('formula', 'freeze_dry')),
    (r"move\.accuracy = 50;", 'EFFECT_CONFUSE_HIT', ('formula', 'hurricane')),
    (r"this\.boost\(\{ atk: 3 \}", 'EFFECT_HIT', ('after', 'fell_stinger')),
    (r"volatileStatus: 'smackdown'", 'EFFECT_HIT', ('after', 'smack_down')),
    (r"pokemon\.weighthg = Math\.max\(1, pokemon\.weighthg - 1000\)", 'EFFECT_SPEED_UP_2', ('after', 'autotomize')),
    # added-moves-formula-rest: the berry and item moves, and the fixed-damage and tested ones (`after`: row_after; `test`: before the move).
    (r"\[move\] Bug Bite", 'EFFECT_HIT', ('after', 'steal_eat')),
    (r"\[move\] Pluck", 'EFFECT_HIT', ('after', 'steal_eat')),
    (r"\[from\] move: Incinerate", 'EFFECT_HIT', ('after', 'burn_item')),
    (r"pokemon\.disableMove\('belch'\)", 'EFFECT_HIT', ('test', 'ate_berry')),
    (r"hasLastResort", 'EFFECT_HIT', ('test', 'last_resort')),
    (r"\[from\] move: Burn Up", 'EFFECT_HIT', (('test', 'fire_type'), ('after', 'burn_up'), ('thaws_user', True))),
    (r"target\.addVolatile\('throatchop'\)", 'EFFECT_HIT', ('after', 'throat_chop')),
    (r"const damage = pokemon\.hp;\s*pokemon\.faint\(\);", 'EFFECT_MODERN_FIXED', (('own', 'final_gambit'), ('power', 1))),
    # D-1280 (design GEN9-EIGHT-MOVES sections 2 to 5). RAGING BULL: BRICK BREAK's own word (the screens go before the hit); the type follows the
    # Paldean TAUROS forms, which this game does not have, so it stays NORMAL for every user.
    (r"case 'Tauros-Paldea-Combat':", 'EFFECT_BRICK_BREAK', ()),
    # RETALIATE: doubled when one of the user's side fainted in the turn just past (engine: Battle::fainted_last_turn).
    (r"pokemon\.side\.faintedLastTurn", 'EFFECT_HIT', ('formula', 'retaliate')),
    # RAGE FIST: 50 for every time the user was hit, at most 350, the count staying with the Pokemon (engine: Battle::times_hit).
    (r"pokemon\.timesAttacked", 'EFFECT_HIT', ('formula', 'rage_fist')),
    # AXE KICK: 30% confusion; when the move is used and reaches no target the user loses half its most HP (field `crash`, engine: row_after).
    (r"this\.dex\.conditions\.get\('Axe Kick'\)", 'EFFECT_CONFUSE_HIT', ('crash', [1, 2])),
    # D-1280, D-1287 (design GEN9-EIGHT-MOVES sections 6 and 7): snow beside hail; CHILLY RECEPTION is SNOWSCAPE then U-TURN's leaving.
    (r'name: "Snowscape"', 'EFFECT_MODERN_SNOWSCAPE', ('own', 'snowscape')),
    (r'name: "Chilly Reception"', 'EFFECT_MODERN_CHILLY_RECEPTION', (('own', 'chilly_reception'), ('self_switch', True))),
    (r"lastDamagedBy\.damage \* 1\.5", 'EFFECT_MODERN_FIXED', (('own', 'metal_burst'), ('test', 'metal_burst'), ('power', 1))),
    # FLING: the power is the thrown item's (data/fling-powers.json), the item lost, its effect on the target after the hit.
    (r"item\.fling\.basePower", 'EFFECT_HIT', (('test', 'fling'), ('formula', 'fling'), ('after', 'fling'), ('power', 1))),
    # PHANTOM FORCE: a two-turn move that vanishes (nothing hits it) and breaks through PROTECT.
    (r'name: "Phantom Force"', 'EFFECT_MODERN_PHANTOM', ('own', 'phantom_force')),
    # added-moves-shields-guards: the protecting, side and hazard moves (engine: `protected_from`, `modernown`, the side conditions, row_after).
    (r"volatileStatus: 'spikyshield'", 'EFFECT_PROTECT', ('after', 'spiky_shield')),
    (r"sideCondition: 'quickguard'", 'EFFECT_MODERN_OWN', (('own', 'quick_guard'), ('line', 'STRINGID_MODERN_QUICK_GUARD'))),
    (r"sideCondition: 'wideguard'", 'EFFECT_MODERN_OWN', (('own', 'wide_guard'), ('line', 'STRINGID_MODERN_WIDE_GUARD'))),
    (r"This move affects every Grass-type Pokemon in play", 'EFFECT_MODERN_FLOWER_SHIELD', ('own', 'flower_shield')),
    (r"volatileStatus: 'ragepowder'", 'EFFECT_FOLLOW_ME', ('own', 'rage_powder')),
    (r"sideCondition: 'auroraveil'", 'EFFECT_MODERN_OWN', (('own', 'aurora_veil'), ('line', 'STRINGID_MODERN_AURORA_VEIL'))),
    (r"sideCondition: 'stickyweb'", 'EFFECT_SPIKES', (('side_condition', 'stickyweb'), ('line', 'STRINGID_MODERN_STICKY_WEB'))),
    (r"sideCondition: 'toxicspikes'", 'EFFECT_SPIKES', (('side_condition', 'toxicspikes'), ('line', 'STRINGID_MODERN_TOXIC_SPIKES'))),
    (r"const removeTarget = \['reflect'", 'EFFECT_MODERN_DEFOG', ('own', 'defog')),
    (r"volatileStatus: 'laserfocus'", 'EFFECT_MODERN_OWN', (('own', 'laser_focus'), ('line', 'STRINGID_MODERN_LASER_FOCUS'))),
    (r"volatileStatus: 'aquaring'", 'EFFECT_MODERN_OWN', (('own', 'aqua_ring'), ('line', 'STRINGID_MODERN_AQUA_RING'))),
    # added-moves-rest: the heals, the one-stage moves and the slot condition.
    (r"const randomStat = this\.sample\(stats\)", 'EFFECT_MODERN_ON_HIT', ('own', 'acupressure')),
    (r"this\.modify\(target\.baseMaxhp, 0\.75\)", 'EFFECT_MODERN_ON_HIT', ('own', 'heal_pulse')),
    (r'name: "Life Dew"', 'EFFECT_MODERN_ON_HIT', ('own', 'life_dew')),
    (r"ally\.hasAbility\(\['plus', 'minus'\]\)", 'EFFECT_MODERN_ON_HIT', ('own', 'magnetic_flux')),
    (r"volatileStatus: 'magnetrise'", 'EFFECT_MODERN_OWN', (('own', 'magnet_rise'), ('line', 'STRINGID_MODERN_MAGNET_RISE'))),
    (r"target\.getStat\('atk', false, true\)", 'EFFECT_MODERN_ON_HIT', ('own', 'strength_sap')),
    (r"this\.boost\(\{ atk: -1, spa: -1, spe: -1 \}", 'EFFECT_MODERN_ON_HIT', ('own', 'venom_drench')),
    (r"slotCondition: 'healingwish'", 'EFFECT_MODERN_ON_HIT', ('own', 'healing_wish')),
    (r'name: "Toxic Thread"', 'EFFECT_MODERN_TOXIC_THREAD', ('own', 'toxic_thread')),
    (r"'\[from\] move: Reflect Type'", 'EFFECT_MODERN_OWN', (('own', 'reflect_type'), ('line', 'STRINGID_MODERN_REFLECT_TYPE'))),
]


def strip_code(text):
    """A code move's entry without its callbacks and its condition block, for its plain fields (SPECIALS only)."""
    out, skip, indent = [], False, '\t\t'
    for line in text.split('\n'):
        if skip:
            if line.startswith(indent + '}'):
                skip = False
            continue
        m = re.match(r'(\t\t\t?)\w+\(.*\) \{', line)
        if m or re.match(r'\t\tcondition: \{', line):
            skip = not line.rstrip().endswith('},')
            indent = m.group(1) if m else '\t\t'
            continue
        out.append(line)
    return '\n'.join(out)


def special_of(text):
    """(effect, (field, value)) for code that matches exactly one of SPECIALS, else None."""
    found = [(e, f) for p, e, f in SPECIALS if re.search(p, text)]
    return found[0] if len(found) == 1 else None


def document(rows_out, left):
    return json.dumps({
        'about': 'MA-2 (MM-4): the added moves that are FireRed effects with numbers, as rows of its move table; Modern '
                 'only (MM-1). Made by tools/modern_class_a.py from the pinned simulator (51d66c4); "left": the others '
                 'and why.',
        # the counts are made here from the two lists and nowhere else (no tracked file holds them: two changes adding a move never meet on a number)
        'counts': {'rows': len(rows_out), 'left': len(left)},
        'rows': rows_out, 'left': left}, indent=1, sort_keys=True, ensure_ascii=False) + '\n'


def main():
    src, data = Path(sys.argv[1]), Path(sys.argv[2])
    added = json.loads((data / 'modern.json').read_text(encoding='utf-8'))['added_moves']
    fire = json.loads((data / 'battle_all.json').read_text(encoding='utf-8'))['moves']
    rows_out, left = class_a(src, added, fire)
    (data / 'modern-class-a.json').write_text(document(rows_out, left), encoding='utf-8')
    print(f'{len(rows_out)} rows, {len(left)} left')


if __name__ == '__main__':
    main()
