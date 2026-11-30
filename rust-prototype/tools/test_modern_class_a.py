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


def test_a_field_firered_has_no_command_for_leaves_the_move_out():
    _, left = run()
    assert 'overrideOffensivePokemon' in left['MOVE_BORROWED_FIST']


def test_the_rule_set_s_chain_is_read_whole():
    # The base entry is a plain priority hit; Let's Go's inherits gen 7's sure critical hit: left out.
    rows, left = run()
    assert 'MOVE_ZAPPY' not in rows and 'willCrit' in left['MOVE_ZAPPY']


def test_drain_and_its_row():
    rows, _ = run()
    r = rows['MOVE_SAPPY']
    assert r['effect'] == 'EFFECT_ABSORB' and r['power'] == 75 and r['type'] == 'TYPE_FIGHTING' and r['name'] == 'SAPPY'
    # FireRed's ABSORB moves are mostly without KING'S ROCK: the row too.
    assert r['flags'] == ['FLAG_MAKES_CONTACT', 'FLAG_MIRROR_MOVE_AFFECTED', 'FLAG_PROTECT_AFFECTED']


def test_kings_rock_as_most_of_firered_s_moves_with_the_effect():
    rows, _ = run()
    assert K in rows['MOVE_SPLASHY_DEF']['flags']        # DEFENSE_DOWN_HIT: 2 of 3 flagged
    assert K not in rows['MOVE_SPLASHY_SPD']['flags']    # SPECIAL_DEFENSE_DOWN_HIT: 1 of 2, a tie goes without
    assert ca.kings_rock_effects(FIRE) == {'EFFECT_DEFENSE_DOWN_HIT', 'EFFECT_HIT'}


def test_an_effect_no_firered_move_uses_is_not_taken():
    # A SP. ATK drop of two by a status move would be EFFECT_SPECIAL_ATTACK_DOWN_2, whose script is the plain hit's.
    _, left = run()
    assert 'no script of its own' in left['MOVE_GLUM_SPARK']


def test_two_extras_are_not_one_effect():
    _, left = run()
    assert left['MOVE_TWOFOLD'] == 'more than one extra'


def test_the_literal_reader():
    assert ca.literal("\t\ta: 'x',\n\t\tb: undefined, // c\n\t\tc: { d: [1, 2], },\n") == {'a': 'x', 'b': None, 'c': {'d': [1, 2]}}



def test_a_move_through_a_substitute_is_left_out():
    m = {'name': 'Roar Out', 'type': 'Normal', 'category': 'Special', 'basePower': 90, 'accuracy': 100, 'pp': 10,
         'target': 'allAdjacentFoes', 'flags': {'protect': 1, 'sound': 1, 'bypasssub': 1}}
    effect, why = ca.effect_of(m)
    assert effect is None and 'SUBSTITUTE' in why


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
    trap = dict(m, volatileStatus='partiallytrapped', flags={'protect': 1})
    effect, why = ca.effect_of(trap)
    assert effect is None and 'gTrappingMoves' in why

if __name__ == '__main__':
    tests = [f for n, f in sorted(globals().items()) if n.startswith('test_')]
    for t in tests:
        t()
    print(f'{len(tests)} ok')
