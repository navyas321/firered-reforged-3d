"""Tests for modern_class_a.py (MA-2, MM-4) on small made-up files in Pokemon Showdown's own layout.
Run: python -I tools/test_modern_class_a.py"""
import pathlib
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import modern_class_a as ca

BASE = """export const Moves = {
\tsplashydef: {
\t\tnum: 710,
\t\taccuracy: 100,
\t\tbasePower: 85,
\t\tcategory: "Physical",
\t\tname: "Splashy Def",
\t\tpp: 10,
\t\tpriority: 0,
\t\tflags: { contact: 1, protect: 1, mirror: 1, metronome: 1 },
\t\tsecondary: {
\t\t\tchance: 20,
\t\t\tboosts: {
\t\t\t\tdef: -1,
\t\t\t},
\t\t},
\t\ttarget: "normal",
\t\ttype: "Water",
\t\tcontestType: "Cool",
\t},
\tsplashyspd: {
\t\tnum: 711,
\t\taccuracy: 100,
\t\tbasePower: 80,
\t\tcategory: "Special",
\t\tname: "Splashy Spd",
\t\tpp: 10,
\t\tpriority: 0,
\t\tflags: { protect: 1, mirror: 1 },
\t\tsecondary: {
\t\t\tchance: 10,
\t\t\tboosts: {
\t\t\t\tspd: -1,
\t\t\t},
\t\t},
\t\ttarget: "normal",
\t\ttype: "Water",
\t},
\tborrowedfist: {
\t\tnum: 712,
\t\taccuracy: 100,
\t\tbasePower: 95,
\t\tcategory: "Physical",
\t\tname: "Borrowed Fist",
\t\tpp: 15,
\t\tpriority: 0,
\t\tflags: { contact: 1, protect: 1, mirror: 1 },
\t\toverrideOffensivePokemon: 'target',
\t\ttarget: "normal",
\t\ttype: "Dark",
\t},
\tzappy: {
\t\tnum: 713,
\t\taccuracy: 100,
\t\tbasePower: 80,
\t\tcategory: "Physical",
\t\tisNonstandard: "LGPE",
\t\tname: "Zappy",
\t\tpp: 10,
\t\tpriority: 2,
\t\tflags: { contact: 1, protect: 1, mirror: 1 },
\t\ttarget: "normal",
\t\ttype: "Electric",
\t},
\tsappy: {
\t\tnum: 714,
\t\taccuracy: 100,
\t\tbasePower: 75,
\t\tcategory: "Physical",
\t\tname: "Sappy",
\t\tpp: 10,
\t\tpriority: 0,
\t\tflags: { contact: 1, protect: 1, mirror: 1, punch: 1 },
\t\tdrain: [1, 2],
\t\ttarget: "normal",
\t\ttype: "Fighting",
\t},
\tflipout: {
\t\tnum: 717,
\t\taccuracy: 100,
\t\tbasePower: 70,
\t\tcategory: "Physical",
\t\tname: "Flip Out",
\t\tpp: 20,
\t\tpriority: 0,
\t\tflags: { contact: 1, protect: 1, mirror: 1 },
\t\tselfSwitch: true,
\t\ttarget: "normal",
\t\ttype: "Bug",
\t},
\tglumspark: {
\t\tnum: 715,
\t\taccuracy: 100,
\t\tbasePower: 0,
\t\tcategory: "Status",
\t\tname: "Glum Spark",
\t\tpp: 15,
\t\tpriority: 0,
\t\tflags: { protect: 1, reflectable: 1, mirror: 1 },
\t\tboosts: {
\t\t\tspa: -2,
\t\t},
\t\ttarget: "normal",
\t\ttype: "Electric",
\t},
\ttwofold: {
\t\tnum: 716,
\t\taccuracy: 100,
\t\tbasePower: 70,
\t\tcategory: "Physical",
\t\tname: "Twofold",
\t\tpp: 10,
\t\tpriority: 0,
\t\tflags: { contact: 1, protect: 1, mirror: 1 },
\t\trecoil: [1, 4],
\t\tsecondary: {
\t\t\tchance: 10,
\t\t\tstatus: 'par',
\t\t},
\t\ttarget: "normal",
\t\ttype: "Electric",
\t},
};
"""
EMPTY = 'export const Moves: {[k: string]: ModdedMoveData} = {\n};\n'
GEN7 = """export const Moves: {[k: string]: ModdedMoveData} = {
\tzappy: {
\t\tinherit: true,
\t\tbasePower: 50,
\t\twillCrit: true,
\t\tsecondary: undefined, // no inherit
\t},
};
"""
LETSGO = """export const Moves: {[k: string]: ModdedMoveData} = {
\tzappy: {
\t\tinherit: true,
\t\tisNonstandard: null,
\t},
};
"""
ADDED = {
    'MOVE_SPLASHY_DEF': {'showdown': 'splashydef', 'from': 'gen9', 'code': False},
    'MOVE_SPLASHY_SPD': {'showdown': 'splashyspd', 'from': 'gen9', 'code': False},
    'MOVE_BORROWED_FIST': {'showdown': 'borrowedfist', 'from': 'gen9', 'code': False},
    'MOVE_ZAPPY': {'showdown': 'zappy', 'from': 'gen7letsgo', 'code': False},
    'MOVE_SAPPY': {'showdown': 'sappy', 'from': 'gen9', 'code': False},
    'MOVE_FLIP_OUT': {'showdown': 'flipout', 'from': 'gen9', 'code': False},
    'MOVE_GLUM_SPARK': {'showdown': 'glumspark', 'from': 'gen9', 'code': False},
    'MOVE_TWOFOLD': {'showdown': 'twofold', 'from': 'gen9', 'code': False},
}
K = 'FLAG_KINGS_ROCK_AFFECTED'
# A made-up FireRed table: ABSORB's damaging moves mostly without KING'S ROCK, DEFENSE_DOWN_HIT's mostly with,
# SPECIAL_DEFENSE_DOWN_HIT's a tie (goes without); a status move's flag never counts.
FIRE = {m: {'effect': e, 'power': p, 'flags': f} for m, e, p, f in [
    ('MOVE_IRON_TAIL', 'EFFECT_DEFENSE_DOWN_HIT', 100, [K, 'FLAG_PROTECT_AFFECTED']),
    ('MOVE_ROCK_SMASH', 'EFFECT_DEFENSE_DOWN_HIT', 20, K),
    ('MOVE_CRUSH', 'EFFECT_DEFENSE_DOWN_HIT', 60, 'FLAG_PROTECT_AFFECTED'),
    ('MOVE_CRUNCH', 'EFFECT_SPECIAL_DEFENSE_DOWN_HIT', 80, [K]),
    ('MOVE_ACID', 'EFFECT_SPECIAL_DEFENSE_DOWN_HIT', 40, []),
    ('MOVE_ABSORB', 'EFFECT_ABSORB', 20, []),
    ('MOVE_MEGA_DRAIN', 'EFFECT_ABSORB', 40, ['FLAG_PROTECT_AFFECTED']),
    ('MOVE_GIGA_DRAIN', 'EFFECT_ABSORB', 60, [K]),
    ('MOVE_TACKLE', 'EFFECT_HIT', 35, [K]),
    ('MOVE_QUICK_ATTACK', 'EFFECT_QUICK_ATTACK', 40, []),
    ('MOVE_WRAP', 'EFFECT_TRAP', 15, [K]), ('MOVE_BIND', 'EFFECT_TRAP', 15, [K]),
    ('MOVE_GLARE_ISH', 'EFFECT_ABSORB', 0, [K]), ('MOVE_GLARE_ISH2', 'EFFECT_ABSORB', 0, [K])]}


def run():
    with tempfile.TemporaryDirectory() as d:
        src = pathlib.Path(d)
        (src / 'data').mkdir()
        (src / 'data/moves.ts').write_text(BASE, encoding='utf-8')
        for mod, text in (('gen8', EMPTY), ('gen8bdsp', EMPTY), ('gen7', GEN7), ('gen7letsgo', LETSGO)):
            (src / f'data/mods/{mod}').mkdir(parents=True)
            (src / f'data/mods/{mod}/moves.ts').write_text(text, encoding='utf-8')
        return ca.class_a(src, ADDED, FIRE)


def test_the_stat_a_secondary_lowers_decides_the_effect():
    rows, _ = run()
    # LIQUIDATION's case: a DEFENSE drop is EFFECT_DEFENSE_DOWN_HIT, never CRUNCH's SP. DEF one.
    assert rows['MOVE_SPLASHY_DEF']['effect'] == 'EFFECT_DEFENSE_DOWN_HIT'
    assert rows['MOVE_SPLASHY_DEF']['secondaryEffectChance'] == 20
    assert rows['MOVE_SPLASHY_SPD']['effect'] == 'EFFECT_SPECIAL_DEFENSE_DOWN_HIT'


def test_a_class_b_field_and_a_switch_ride_on_the_row():
    rows, left = run()
    # MA-3 part 1: the target's ATTACK (FOUL PLAY's field) is a Modern-only field of the row.
    assert rows['MOVE_BORROWED_FIST']['offensive_pokemon'] == 'target'
    assert rows['MOVE_BORROWED_FIST']['effect'] == 'EFFECT_HIT'
    # D-374 (MM-5): a switch with the hit is the engine's switch after the move, a row field.
    assert rows['MOVE_FLIP_OUT'].get('self_switch') is True, rows.get('MOVE_FLIP_OUT', left.get('MOVE_FLIP_OUT'))


def test_the_rule_set_s_chain_is_read_whole():
    # The base entry is a plain priority hit; Let's Go's inherits gen 7's sure critical hit and power 50.
    rows, _ = run()
    assert rows['MOVE_ZAPPY']['will_crit'] is True and rows['MOVE_ZAPPY']['power'] == 50
    assert rows['MOVE_ZAPPY']['effect'] == 'EFFECT_QUICK_ATTACK'


def test_drain_and_its_row():
    rows, _ = run()
    r = rows['MOVE_SAPPY']
    assert r['effect'] == 'EFFECT_ABSORB' and r['power'] == 75 and r['type'] == 'TYPE_FIGHTING' and r['name'] == 'SAPPY'
    # FireRed's ABSORB moves are mostly without KING'S ROCK: the row too, and the punch flag of a punching drain move (IRON FIST).
    assert r['flags'] == ['FLAG_MAKES_CONTACT', 'FLAG_MIRROR_MOVE_AFFECTED', 'FLAG_PROTECT_AFFECTED', 'FLAG_PUNCH'], r['flags']  # a punch (IRON FIST reads it)


def test_kings_rock_as_most_of_firered_s_moves_with_the_effect():
    rows, _ = run()
    assert K in rows['MOVE_SPLASHY_DEF']['flags']        # DEFENSE_DOWN_HIT: 2 of 3 flagged
    assert K not in rows['MOVE_SPLASHY_SPD']['flags']    # SPECIAL_DEFENSE_DOWN_HIT: 1 of 2, a tie goes without
    assert ca.kings_rock_effects(FIRE) == {'EFFECT_DEFENSE_DOWN_HIT', 'EFFECT_HIT', 'EFFECT_TRAP'}


def test_an_effect_no_firered_move_uses_is_not_taken():
    # A SP. ATK drop of two by a status move is EFFECT_SPECIAL_ATTACK_DOWN_2: FireRed's script for it is the plain hit's, so the row takes it only
    # because the engine gives it a script of its own (MODERN_EFFECTS, added-moves-rest).
    rows, left = run()
    assert 'MOVE_GLUM_SPARK' not in left and rows['MOVE_GLUM_SPARK']['effect'] == 'EFFECT_SPECIAL_ATTACK_DOWN_2'


def test_recoil_with_a_secondary_is_the_secondary_s_effect_with_the_share():
    # D-374 (design 2b, FLARE BLITZ's shape): recoil and one secondary are the secondary's FireRed effect, the recoil's
    # share on the row (taken after the script).
    # The fixture's FireRed table has no move with EFFECT_PARALYZE_HIT, so the row is left for that reason: the
    # effect chosen is the secondary's (the real FLARE BLITZ row is EFFECT_THAW_HIT with recoil [33, 100]).
    _, left = run()
    assert left['MOVE_TWOFOLD'].startswith('EFFECT_PARALYZE_HIT'), left['MOVE_TWOFOLD']


def test_the_literal_reader():
    assert ca.literal("\t\ta: 'x',\n\t\tb: undefined, // c\n\t\tc: { d: [1, 2], },\n") == {'a': 'x', 'b': None, 'c': {'d': [1, 2]}}



def test_a_move_through_a_substitute_carries_the_flag():
    # D-374 (design 2b): the simulator's bypasssub is a row field the engine reads (BOOMBURST, BUG BUZZ...).
    m = {'name': 'Roar Out', 'type': 'Normal', 'category': 'Special', 'basePower': 90, 'accuracy': 100, 'pp': 10,
         'target': 'allAdjacentFoes', 'flags': {'protect': 1, 'sound': 1, 'bypasssub': 1}}
    effect, why = ca.effect_of(m)
    assert effect == 'EFFECT_HIT' and m.get('_bypass_substitute'), (effect, why)


def test_a_move_that_thaws_its_user_is_flame_wheel_s_effect():
    m = {'name': 'Hot Slide', 'type': 'Fire', 'category': 'Physical', 'basePower': 60, 'accuracy': 100, 'pp': 20,
         'target': 'normal', 'flags': {'contact': 1, 'protect': 1, 'defrost': 1}, 'secondary': {'chance': 100, 'status': 'brn'}}
    assert ca.effect_of(m) == ('EFFECT_THAW_HIT', None)
    cold = dict(m, secondary={'chance': 30, 'status': 'par'})
    assert ca.effect_of(cold)[0] is None


def test_the_sound_flag_is_kept_and_a_trap_is_left_out():
    m = {'name': 'Hum', 'type': 'Normal', 'category': 'Special', 'basePower': 60, 'accuracy': 100, 'pp': 15,
         'target': 'normal', 'flags': {'protect': 1, 'sound': 1}}
    assert 'FLAG_SOUND' in ca.row(m, 'EFFECT_HIT', 'hum', 'gen9')['flags']
    # MA-3 part 1: a trap is EFFECT_TRAP, its own line named on the row.
    trap = dict(m, volatileStatus='partiallytrapped', flags={'protect': 1})
    assert ca.effect_of(trap) == ('EFFECT_TRAP', None)


def test_an_effect_s_own_fixed_chance_is_taken_when_the_move_has_none():
    # FireRed's trapping moves all carry 100 (their script's secondary reads it): a trapping row with no simulator
    # secondary takes it, and names its own trap line.
    m = {'name': 'Swarm', 'type': 'Bug', 'category': 'Special', 'basePower': 20, 'accuracy': 100, 'pp': 20,
         'target': 'normal', 'flags': {'protect': 1}}
    r = ca.row(m, 'EFFECT_TRAP', 'swarm', 'gen9', set(), {'EFFECT_TRAP': 100})
    assert r['secondaryEffectChance'] == 100 and r['trap_line'] == 'STRINGID_MODERN_TRAP_SWARM'
    # A move with a chance of its own keeps it.
    m2 = dict(m, secondary={'chance': 30, 'status': 'par'})
    assert ca.row(m2, 'EFFECT_PARALYZE_HIT', 'zap', 'gen9', set(), {'EFFECT_TRAP': 100})['secondaryEffectChance'] == 30


def test_shares_and_a_second_secondary_ride_on_the_row():
    base = {'type': 'Fire', 'category': 'Physical', 'basePower': 65, 'accuracy': 95, 'pp': 15, 'target': 'normal',
            'flags': {'protect': 1, 'contact': 1}}
    fang = dict(base, name='Hot Bite', secondaries=[{'chance': 10, 'status': 'brn'}, {'chance': 10, 'volatileStatus': 'flinch'}])
    assert ca.effect_of(fang) == ('EFFECT_BURN_HIT', None)
    assert ca.row(fang, 'EFFECT_BURN_HIT', 'hotbite', 'gen9')['extra_secondaries'] == [{'effect': 'flinch', 'chance': 10}]
    kiss = dict(base, name='Sweet Sip', drain=[3, 4])
    assert ca.effect_of(kiss) == ('EFFECT_ABSORB', None) and ca.row(kiss, 'EFFECT_ABSORB', 'sweetsip', 'gen9')['drain'] == [3, 4]
    smash = dict(base, name='Rock Butt', recoil=[1, 2])
    assert ca.effect_of(smash) == ('EFFECT_RECOIL', None) and ca.row(smash, 'EFFECT_RECOIL', 'rockbutt', 'gen9')['recoil'] == [1, 2]
    two_status = dict(base, name='Mixed', secondaries=[{'chance': 10, 'status': 'brn'}, {'chance': 10, 'status': 'par'}])
    assert ca.effect_of(two_status)[0] is None

def test_the_generated_header_counts_are_the_lists_lengths():
    # the counts are made from the two lists in one place (document); no tracked file holds a number two changes could both edit
    import json
    doc = json.loads(ca.document({'a': {}, 'b': {}, 'c': {}}, {'d': 'why'}))
    assert doc['counts'] == {'rows': 3, 'left': 1}
    assert doc['counts'] == {'rows': len(doc['rows']), 'left': len(doc['left'])}


def test_the_effect_and_special_lists_are_one_entry_per_line_and_sorted():
    # two changes that each add an entry must not edit the same line, and a merge that interleaves them stays in order
    src = pathlib.Path(ca.__file__).read_text(encoding='utf-8').replace('\r\n', '\n')
    for name in ('NO_CODE_SPECIALS', 'MODERN_EFFECTS'):
        start = src.index(name + ' = {\n')
        body = src[start:src.index('\n}', start)].split('\n')[1:]
        entries = [line.strip().rstrip(',').strip("'") for line in body]
        assert all(line.startswith("    '") and line.endswith("',") for line in body), name + ': one quoted entry per line'
        assert entries == sorted(entries) and len(entries) == len(set(entries)), name + ': sorted, no entry twice'


if __name__ == '__main__':
    tests = [f for n, f in sorted(globals().items()) if n.startswith('test_')]
    for t in tests:
        t()
    print(f'{len(tests)} ok')
