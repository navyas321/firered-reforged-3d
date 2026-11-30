"""Tests for import_modern.py's added moves (MA-1, D-301) on small made-up files in Pokemon Showdown's own layout.
Run: python -I tools/test_import_modern.py"""
import pathlib
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import import_modern as im

MOVES = """export const Moves = {
\ttackle: {
\t\tnum: 33,
\t\tname: "Tackle",
\t\tbasePower: 40,
\t\taccuracy: 100,
\t\tpp: 35,
\t\ttype: "Normal",
\t\tcategory: "Physical",
\t\tpriority: 0,
\t},
\troost: {
\t\tnum: 355,
\t\tname: "Roost",
\t\tbasePower: 0,
\t\taccuracy: true,
\t\tpp: 5,
\t\ttype: "Flying",
\t\tcategory: "Status",
\t\tpriority: 0,
\t\tcondition: {
\t\t\tduration: 1,
\t\t},
\t},
\tmeteormash: {
\t\tnum: 309,
\t\tname: "Meteor Mash",
\t\tbasePower: 90,
\t\taccuracy: 90,
\t\tpp: 10,
\t\ttype: "Steel",
\t\tcategory: "Physical",
\t\tpriority: 0,
\t},
\tzippyzap: {
\t\tnum: 729,
\t\tname: "Zippy Zap",
\t\tbasePower: 80,
\t\taccuracy: 100,
\t\tpp: 10,
\t\ttype: "Electric",
\t\tcategory: "Physical",
\t\tpriority: 2,
\t\tisNonstandard: "LGPE",
\t},
\tmoonblast: {
\t\tnum: 585,
\t\tname: "Moonblast",
\t\tbasePower: 95,
\t\taccuracy: 100,
\t\tpp: 15,
\t\ttype: "Fairy",
\t\tcategory: "Special",
\t\tpriority: 0,
\t},
\tdoubleironbash: {
\t\tnum: 742,
\t\tname: "Double Iron Bash",
\t\tbasePower: 60,
\t\taccuracy: 100,
\t\tpp: 5,
\t\ttype: "Steel",
\t\tcategory: "Physical",
\t\tpriority: 0,
\t\tisNonstandard: "Past",
\t},
};
"""
MOD_EMPTY = "export const Moves = {\n};\n"
LG_MOVES = """export const Moves = {
\tzippyzap: {
\t\tinherit: true,
\t\tbasePower: 50,
\t\tisNonstandard: null,
\t},
};
"""
BD_MOVES = """export const Moves = {
\tdoubleironbash: {
\t\tinherit: true,
\t\tpp: 10,
\t\tisNonstandard: null,
\t},
};
"""
DEX = """export const Pokedex = {
\tpikachu: {
\t\tnum: 25,
\t\tname: "Pikachu",
\t},
\tpikachustarter: {
\t\tnum: 25,
\t\tname: "Pikachu-Starter",
\t\tforme: "Starter",
\t},
\traichualola: {
\t\tnum: 26,
\t\tname: "Raichu-Alola",
\t\tforme: "Alola",
\t},
\tmelmetal: {
\t\tnum: 809,
\t\tname: "Melmetal",
\t},
\tskarmory: {
\t\tnum: 227,
\t\tname: "Skarmory",
\t},
};
"""
LG_LEARN = """export const Learnsets = {
\tpikachu: {
\t\tlearnset: {
\t\t\ttackle: ["7L1"],
\t\t\troost: ["7M", "6M"],
\t\t},
\t},
\tpikachustarter: {
\t\tlearnset: {
\t\t\tzippyzap: ["7L1"],
\t\t},
\t},
\traichualola: {
\t\tlearnset: {
\t\t\tmeteormash: ["7T"],
\t\t\tdoubleironbash: ["7L1"],
\t\t},
\t},
\tmelmetal: {
\t\tlearnset: {
\t\t\tdoubleironbash: ["7L1"],
\t\t},
\t},
};
"""
BD_LEARN = """export const Learnsets = {
\tskarmory: {
\t\tlearnset: {
\t\t\troost: ["8L28"],
\t\t\tmoonblast: ["8M"],
\t\t\tdoubleironbash: ["8L40", "7L1"],
\t\t\tmeteormash: ["8M"],
\t\t},
\t},
};
"""


def run():
    with tempfile.TemporaryDirectory() as d:
        src = pathlib.Path(d)
        files = {'data/moves.ts': MOVES, 'data/mods/gen8/moves.ts': MOD_EMPTY, 'data/mods/gen7/moves.ts': MOD_EMPTY,
                 'data/mods/gen7letsgo/moves.ts': LG_MOVES, 'data/mods/gen8bdsp/moves.ts': BD_MOVES,
                 'data/mods/gen7letsgo/learnsets.ts': LG_LEARN, 'data/mods/gen8bdsp/learnsets.ts': BD_LEARN}
        for rel, text in files.items():
            (src / rel).parent.mkdir(parents=True, exist_ok=True)
            (src / rel).write_text(text, encoding='utf-8')
        dex = im.rows(DEX)
        species = {'SPECIES_PIKACHU': {'showdown': 'pikachu'}, 'SPECIES_SKARMORY': {'showdown': 'skarmory'}}
        return im.added_moves(src, dex, species)


def test_which_moves_and_whose():
    added = run()
    # TACKLE and METEOR MASH are FireRed's own (33, 309); RAICHU's Alolan form is not a FireRed kind; MELMETAL is not
    # 1 to 151 or 152 to 386.
    assert sorted(added) == ['MOVE_DOUBLE_IRON_BASH', 'MOVE_MOONBLAST', 'MOVE_ROOST', 'MOVE_ZIPPY_ZAP'], sorted(added)
    roost = added['MOVE_ROOST']
    # A way of another game does not count ("6M" for Let's Go's kind).
    assert roost['learned_by'] == [{'kind': 'SPECIES_SKARMORY', 'partner': False, 'game': 'bdsp', 'ways': ['8L28']},
                                   {'kind': 'SPECIES_PIKACHU', 'partner': False, 'game': 'letsgo', 'ways': ['7M']}], roost['learned_by']
    assert added['MOVE_ZIPPY_ZAP']['learned_by'] == [{'kind': 'SPECIES_PIKACHU', 'partner': True, 'game': 'letsgo', 'ways': ['7L1']}]
    assert added['MOVE_DOUBLE_IRON_BASH']['learned_by'][0]['ways'] == ['8L40']


def test_newest_numbers_else_the_rule_set_that_last_had_it():
    added = run()
    assert added['MOVE_ROOST']['from'] == 'gen9' and added['MOVE_ROOST']['accuracy'] is None and added['MOVE_ROOST']['pp'] == 5
    # Dropped from gen 9: Brilliant Diamond's own row laid over the base (pp 10), else Let's Go's (power 50).
    assert (added['MOVE_DOUBLE_IRON_BASH']['from'], added['MOVE_DOUBLE_IRON_BASH']['pp']) == ('gen8bdsp', 10)
    assert (added['MOVE_ZIPPY_ZAP']['from'], added['MOVE_ZIPPY_ZAP']['power'], added['MOVE_ZIPPY_ZAP']['priority']) == ('gen7letsgo', 50, 2)


def test_code_of_its_own():
    added = run()
    assert added['MOVE_ROOST']['code'] and not added['MOVE_ZIPPY_ZAP']['code']


def test_no_row_ships_without_a_type_number():
    """D-301 (A-32, A-111, EM-15): the type is read by its name; a row whose type has no number is named, and once the
    type list has FAIRY (the build that adds the type) no row may be left without one."""
    added = run()
    assert added['MOVE_MOONBLAST']['type_name'] == 'FAIRY'
    if 'Fairy' in im.TYPES:
        assert im.untyped(added) == [], f'rows with no type number: {im.untyped(added)}'
    else:
        assert im.untyped(added) == ['MOVE_MOONBLAST'], im.untyped(added)


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
            print('ok', name)
