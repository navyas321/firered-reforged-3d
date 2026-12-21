"""Tests for import_modern.py's added moves (MA-1, D-301) on small made-up files in Pokemon Showdown's own layout.
Run: python -I tools/test_import_modern.py"""
import pathlib
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / 'letsgo'))
import game_data  # noqa: E402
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
\twavecrash: {
\t\tnum: 834,
\t\tname: "Wave Crash",
\t\tbasePower: 120,
\t\taccuracy: 100,
\t\tpp: 10,
\t\ttype: "Water",
\t\tcategory: "Physical",
\t\tpriority: 0,
\t\trecoil: [33, 100],
\t},
\taxekick: {
\t\tnum: 853,
\t\tname: "Axe Kick",
\t\tbasePower: 120,
\t\taccuracy: 90,
\t\tpp: 10,
\t\ttype: "Fighting",
\t\tcategory: "Physical",
\t\tpriority: 0,
\t\tonMoveFail(target, source, move) {
\t\t},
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
\tfloatyzap: {
\t\tnum: 900,
\t\tname: "Floaty Zap",
\t\tbasePower: 90,
\t\taccuracy: 100,
\t\tpp: 15,
\t\ttype: "Electric",
\t\tcategory: "Physical",
\t\tpriority: 0,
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
\t\t\tzippyzap: ["7M"],
\t\t},
\t},
\tpikachustarter: {
\t\tlearnset: {
\t\t\tzippyzap: ["7L1"],
\t\t\tfloatyzap: ["7L1"],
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


MAIN_LEARN = """export const Learnsets = {
\tpikachu: {
\t\tlearnset: {
\t\t\ttackle: ["9L1", "7L1"],
\t\t\twavecrash: ["9L30"],
\t\t\taxekick: ["9L40"],
\t\t\troost: ["9M"],
\t\t},
\t},
};
"""


def run():
    with tempfile.TemporaryDirectory() as d:
        src = pathlib.Path(d)
        files = {'data/moves.ts': MOVES, 'data/mods/gen8/moves.ts': MOD_EMPTY, 'data/mods/gen7/moves.ts': MOD_EMPTY,
                 'data/mods/gen7letsgo/moves.ts': LG_MOVES, 'data/mods/gen8bdsp/moves.ts': BD_MOVES,
                 'data/learnsets.ts': MAIN_LEARN, 'data/mods/gen7letsgo/learnsets.ts': LG_LEARN, 'data/mods/gen8bdsp/learnsets.ts': BD_LEARN}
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
    # (WAVE CRASH and AXE KICK: Scarlet/Violet's list gives them to PIKACHU at 30 and 40, D-1280; ROOST by a machine only is no level-up)
    assert sorted(added) == ['MOVE_AXE_KICK', 'MOVE_DOUBLE_IRON_BASH', 'MOVE_MOONBLAST', 'MOVE_ROOST', 'MOVE_WAVE_CRASH', 'MOVE_ZIPPY_ZAP'], sorted(added)
    roost = added['MOVE_ROOST']
    # A way of another game does not count ("6M" for Let's Go's kind).
    assert roost['learned_by'] == [{'kind': 'SPECIES_SKARMORY', 'partner': False, 'game': 'bdsp', 'ways': ['8L28']},
                                   {'kind': 'SPECIES_PIKACHU', 'partner': False, 'game': 'letsgo', 'ways': ['7M']}], roost['learned_by']
    assert added['MOVE_ZIPPY_ZAP']['learned_by'] == [{'kind': 'SPECIES_PIKACHU', 'partner': False, 'game': 'letsgo', 'ways': ['7M']},
                                                     {'kind': 'SPECIES_PIKACHU', 'partner': True, 'game': 'letsgo', 'ways': ['7L1']}]
    # D-355: a move only the partner PIKACHU or EEVEE learns is not added at all.
    assert 'MOVE_FLOATY_ZAP' not in added
    assert added['MOVE_DOUBLE_IRON_BASH']['learned_by'][0]['ways'] == ['8L40']


def test_a_move_the_newest_level_up_list_gives_is_added_d_1280():
    """D-1280 ("Add"): a Gen 9 level-up move of a kind numbered 1 to 386 that neither Let's Go nor Brilliant Diamond has is an added move, numbered by
    the newest generation, whether or not the engine builds it yet (the engine's ADDED_NOT_ON_ENGINE names those, and they are owed at their levels)."""
    added = run()
    wc = added['MOVE_WAVE_CRASH']
    assert (wc['num'], wc['from'], wc['power'], wc['pp'], wc['type_name']) == (834, 'gen9', 120, 10, 'WATER')
    assert wc['learned_by'] == [{'kind': 'SPECIES_PIKACHU', 'partner': False, 'game': 'newest', 'ways': ['9L30']}]
    assert added['MOVE_AXE_KICK']['code'] and added['MOVE_AXE_KICK']['num'] == 853
    # a move a game's list already gave keeps that game's learn rows only (ROOST: Brilliant Diamond's and Let's Go's), no second row for the newest
    assert all(w['game'] != 'newest' for w in added['MOVE_ROOST']['learned_by'])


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


def test_names_in_firered_capitals():
    """MA-W (MM-11): each added row carries its English name in FireRed's capitals."""
    added = run()
    assert added['MOVE_ZIPPY_ZAP']['name'] == 'ZIPPY ZAP' and added['MOVE_ROOST']['name'] == 'ROOST'


def test_letsgo_level_up_lists():
    """MA-W (MM-13): a kind 1 to 151's Let's Go list by level, FireRed's moves and added ones by their constants; other
    ways ("7M"), other games' ways and other forms (the partner, the Alolan form) are left out; "7L0" is level 1."""
    with tempfile.TemporaryDirectory() as d:
        src = pathlib.Path(d)
        learn = LG_LEARN.replace('\t\t\ttackle: ["7L1"],', '\t\t\ttackle: ["7L1"],\n\t\t\tmoonblast: ["7L30", "8L9"],\n\t\t\tmeteormash: ["7L0", "7L12"],')
        (src / 'data/mods/gen7letsgo').mkdir(parents=True)
        (src / 'data/mods/gen7letsgo/learnsets.ts').write_text(learn, encoding='utf-8')
        dex = im.rows(DEX)
        species = {'SPECIES_PIKACHU': {'showdown': 'pikachu'}, 'SPECIES_SKARMORY': {'showdown': 'skarmory'}}
        added = {'MOVE_MOONBLAST': {'showdown': 'moonblast'}}
        out = im.letsgo_level_up(src, dex, species, ['MOVE_NONE', 'MOVE_TACKLE', 'MOVE_METEOR_MASH'], added)
    assert out == {'SPECIES_PIKACHU': [[1, 'MOVE_TACKLE'], [1, 'MOVE_METEOR_MASH'], [12, 'MOVE_METEOR_MASH'], [30, 'MOVE_MOONBLAST']]}, out


FIRE_MOVES = """export const Moves = {
\tcharm: {
\t\tnum: 204,
\t\tname: "Charm",
\t\tbasePower: 0,
\t\taccuracy: 100,
\t\tpp: 20,
\t\ttype: "Fairy",
\t\tcategory: "Status",
\t\tpriority: 0,
\t},
\tcurse: {
\t\tnum: 174,
\t\tname: "Curse",
\t\tbasePower: 0,
\t\taccuracy: true,
\t\tpp: 10,
\t\ttype: "Ghost",
\t\tcategory: "Status",
\t\tpriority: 0,
\t},
};
"""


def test_firered_s_fairy_moves_are_fairy_under_modern():
    """D-308 1 (A-111): CHARM, SWEET KISS and MOONLIGHT are FAIRY under Modern: type_name FAIRY and the placeholder,
    named by untyped() with the added moves, never NORMAL; CURSE is GHOST with its number (the newest games')."""
    rows = im.rows(FIRE_MOVES)
    out = {'MOVE_CHARM': im.fire_move_row('charm', rows['charm']), 'MOVE_CURSE': im.fire_move_row('curse', rows['curse'])}
    # FAIRY has its number since MB-7 (18); before, the placeholder -1.
    fairy = im.TYPES.index('Fairy') if 'Fairy' in im.TYPES else -1
    assert (out['MOVE_CHARM']['type'], out['MOVE_CHARM']['type_name']) == (fairy, 'FAIRY'), out['MOVE_CHARM']
    assert (out['MOVE_CURSE']['type'], out['MOVE_CURSE']['type_name']) == (im.TYPES.index('Ghost'), 'GHOST')
    assert out['MOVE_CURSE']['accuracy'] is None
    assert im.untyped(out) == ([] if fairy != -1 else ['MOVE_CHARM'])
    # The whole generated table, when there is one: all thirteen FAIRY rows are named (three FireRed, ten added).
    table = pathlib.Path(game_data.data_file('modern.json', pathlib.Path(__file__).resolve().parent.parent))
    if table.exists() and 'Fairy' not in im.TYPES:
        import json
        t = json.loads(table.read_text(encoding='utf-8'))
        fire, added = im.untyped(t['moves']), im.untyped(t.get('added_moves', {}))
        assert fire == ['MOVE_CHARM', 'MOVE_MOONLIGHT', 'MOVE_SWEET_KISS'], fire
        assert len(fire) + len(added) == 13, (fire, added)



def test_an_added_ability_whose_number_the_engine_cannot_hold_stops_the_import():
    """The planner's condition on D-376 step 3's numbers: a number above a byte stops the import with its line."""
    with tempfile.TemporaryDirectory() as d:
        src = pathlib.Path(d)
        (src / 'data').mkdir()
        (src / 'data/abilities.ts').write_text('export const Abilities = {\n\tfuture: {\n\t\tname: "Future",\n\t\tnum: 300,\n\t},\n};\n', encoding='utf-8')
        saved = im.ADDED_ABILITIES
        im.ADDED_ABILITIES = ('future',)
        try:
            im.added_abilities(src)
        except SystemExit as e:
            assert 'does not fit' in str(e), e
        else:
            raise AssertionError('an added ability numbered 300 was taken')
        finally:
            im.ADDED_ABILITIES = saved

def test_meltan_and_melmetal_are_read_from_the_pinned_rows_with_their_moves_left_out_when_the_game_lacks_them():
    """0.25.0 (D-540): the two added kinds by the source's own rows: number, stats in FireRed's order, type, the ability by name,
    height in decimetres and weight in hectograms, Let's Go's level-up list; a move the game has no number for is left out and listed."""
    dex_text = (
        'export const Pokedex = {\n'
        '\tmeltan: {\n\t\tnum: 808,\n\t\tname: "Meltan",\n\t\ttypes: ["Steel"],\n\t\tbaseStats: { hp: 46, atk: 65, def: 65, spa: 55, spd: 35, spe: 34 },\n'
        '\t\tgender: "N",\n'
        '\t\tabilities: { 0: "Magnet Pull" },\n\t\theightm: 0.2,\n\t\tweightkg: 8,\n\t},\n'
        '\tmelmetal: {\n\t\tnum: 809,\n\t\tname: "Melmetal",\n\t\ttypes: ["Steel"],\n\t\tbaseStats: { hp: 135, atk: 143, def: 143, spa: 80, spd: 65, spe: 34 },\n'
        '\t\tgender: "N",\n'
        '\t\tabilities: { 0: "Iron Fist" },\n\t\theightm: 2.5,\n\t\tweightkg: 800,\n\t},\n};\n')
    learn_text = (
        'export const Learnsets = {\n'
        '\tmeltan: {\n\t\tlearnset: {\n\t\t\tharden: ["7L1"],\n\t\t\tthundershock: ["7L27"],\n\t\t\tflashcannon: ["7M", "7L45"],\n\t\t},\n\t},\n'
        '\tmelmetal: {\n\t\tlearnset: {\n\t\t\tharden: ["7L1"],\n\t\t\tdoubleironbash: ["7L72"],\n\t\t\tthunderpunch: ["7M", "7L1", "7L0"],\n\t\t},\n\t},\n};\n')
    with tempfile.TemporaryDirectory() as d:
        src = pathlib.Path(d)
        (src / 'data/mods/gen7letsgo').mkdir(parents=True)
        (src / 'data/mods/gen7letsgo/learnsets.ts').write_text(learn_text, encoding='utf-8')
        fire = ['MOVE_NONE', 'MOVE_HARDEN', 'MOVE_THUNDER_SHOCK', 'MOVE_THUNDER_PUNCH']
        out, left = im.added_species(src, im.rows(dex_text), fire, {'MOVE_FLASH_CANNON': {'showdown': 'flashcannon'}})
    assert sorted(out) == ['SPECIES_MELMETAL', 'SPECIES_MELTAN'], sorted(out)
    meltan, melmetal = out['SPECIES_MELTAN'], out['SPECIES_MELMETAL']
    assert (meltan['num'], meltan['base_stats'], meltan['types'], meltan['abilities']) == (808, [46, 65, 65, 34, 55, 35], [8, 8], ['Magnet Pull'])
    assert (meltan['height_dm'], meltan['weight_hg'], melmetal['height_dm'], melmetal['weight_hg']) == (2, 80, 25, 8000)
    assert meltan['letsgo_level_up'] == [[1, 'MOVE_HARDEN'], [27, 'MOVE_THUNDER_SHOCK'], [45, 'MOVE_FLASH_CANNON']], meltan['letsgo_level_up']
    assert melmetal['letsgo_level_up'] == [[1, 'MOVE_HARDEN'], [1, 'MOVE_THUNDER_PUNCH'], [1, 'MOVE_THUNDER_PUNCH']] or melmetal['letsgo_level_up'] == [[1, 'MOVE_HARDEN'], [1, 'MOVE_THUNDER_PUNCH']], melmetal['letsgo_level_up']
    assert left == [['melmetal', 'doubleironbash']], left
    assert meltan['gender'] == melmetal['gender'] == 'N', 'genderless, as the source says'
    assert melmetal['abilities'] == ['Iron Fist'] and 'ironfist' in im.ADDED_ABILITIES


def test_every_kind_learns_by_the_newest_list_it_has_d_1277():
    """D-1277: every kind numbered 1 to 386 (no forms) takes the newest games' level-up list it has, Scarlet/Violet's, else Sword/Shield's, else
    Brilliant Diamond's, else Gen 7's, named per kind; a move the game lacks is left out and listed; the starters' override stays on top."""
    dex_text = "export const Pokedex = {\n" + "".join(
        f'\t{k}: {{\n\t\tnum: {n},\n\t\tname: "{k}",\n{extra}\t}},\n' for k, n, extra in (
            ('charmander', 4, ''), ('pidgey', 16, ''), ('zubat', 41, ''), ('weedle', 13, ''), ('ditto', 132, ''),
            ('chikorita', 152, ''), ('pikachustarter', 25, '\t\tforme: "Starter",\n'), ('melmetal', 809, ''))) + "};\n"
    def learn(rows):
        return "export const Learnsets = {\n" + "".join(
            f'\t{k}: {{\n\t\tlearnset: {{\n' + "".join(f'\t\t\t{m}: [{", ".join(chr(34) + w + chr(34) for w in ways)}],\n' for m, ways in moves.items()) + '\t\t},\n\t},\n'
            for k, moves in rows.items()) + "};\n"
    main = learn({
        'charmander': {'scratch': ['9L1', '8L1'], 'ember': ['9L4', '7L7'], 'wavecrash': ['9L30']},
        'pidgey': {'tackle': ['9L1', '8L1'], 'gust': ['8L5', '7L5'], 'wingattack': ['9L0']},
        'zubat': {'leechlife': ['8L1', '7L1'], 'supersonic': ['8L4', '7M']},
        'weedle': {'poisonsting': ['7L1'], 'stringshot': ['7L1'], 'bugbite': ['8M']},
        'ditto': {'transform': ['9L1']},
        'chikorita': {'tackle': ['9L1'], 'razorleaf': ['9L12', '7L12']},
        'pikachustarter': {'tackle': ['9L1']},
        'melmetal': {'tackle': ['9L1']},
    })
    bdsp = learn({'weedle': {'poisonsting': ['8L1'], 'stringshot': ['8L1'], 'bugbite': ['8L15']}, 'zubat': {'bite': ['8L9']}})
    with tempfile.TemporaryDirectory() as d:
        src = pathlib.Path(d)
        (src / 'data/mods/gen8bdsp').mkdir(parents=True)
        (src / 'data/learnsets.ts').write_text(main, encoding='utf-8')
        (src / 'data/mods/gen8bdsp/learnsets.ts').write_text(bdsp, encoding='utf-8')
        dex = im.rows(dex_text)
        species = {f'SPECIES_{k.upper()}': {'showdown': k} for k in ('charmander', 'pidgey', 'zubat', 'weedle', 'ditto', 'chikorita', 'pikachustarter', 'melmetal')}
        fire = ['MOVE_NONE', 'MOVE_SCRATCH', 'MOVE_EMBER', 'MOVE_TACKLE', 'MOVE_GUST', 'MOVE_WING_ATTACK', 'MOVE_LEECH_LIFE', 'MOVE_SUPERSONIC', 'MOVE_POISON_STING',
                'MOVE_STRING_SHOT', 'MOVE_TRANSFORM', 'MOVE_RAZOR_LEAF', 'MOVE_BITE']
        out, left, sources = im.newest_level_up(src, dex, species, fire, {'bugbite': {}} and {'MOVE_BUG_BITE': {'showdown': 'bugbite'}})
    assert sorted(out) == ['SPECIES_CHARMANDER', 'SPECIES_CHIKORITA', 'SPECIES_DITTO', 'SPECIES_PIDGEY', 'SPECIES_WEEDLE', 'SPECIES_ZUBAT'], 'kinds 1 to 386, no forms'
    assert sources == {'SPECIES_CHARMANDER': 'Scarlet/Violet', 'SPECIES_CHIKORITA': 'Scarlet/Violet', 'SPECIES_DITTO': 'Scarlet/Violet', 'SPECIES_PIDGEY': 'Scarlet/Violet',
                       'SPECIES_ZUBAT': 'Sword/Shield', 'SPECIES_WEEDLE': 'Brilliant Diamond/Shining Pearl'}, sources
    assert out['SPECIES_CHARMANDER'] == [[1, 'MOVE_SCRATCH'], [4, 'MOVE_EMBER'], [10, 'MOVE_METAL_CLAW']], 'the newest list, wave crash left out, the override on top'
    assert left == [['SPECIES_CHARMANDER', 'wavecrash']], left
    assert out['SPECIES_PIDGEY'] == [[1, 'MOVE_TACKLE'], [1, 'MOVE_WING_ATTACK']], 'a kind with a Gen 9 list takes only it (GUST is Gen 8 and 7 only)'
    assert out['SPECIES_ZUBAT'] == [[1, 'MOVE_LEECH_LIFE'], [4, 'MOVE_SUPERSONIC']], "Sword/Shield's, not Brilliant Diamond's BITE"
    assert out['SPECIES_WEEDLE'] == [[1, 'MOVE_POISON_STING'], [1, 'MOVE_STRING_SHOT'], [15, 'MOVE_BUG_BITE']], "Brilliant Diamond's, not Gen 7's"
    assert out['SPECIES_CHIKORITA'] == [[1, 'MOVE_TACKLE'], [12, 'MOVE_RAZOR_LEAF']], 'a kind above 151 takes the newest list too'


def test_an_import_that_changes_nothing_leaves_the_files_it_writes_alone():
    """A build or a run that changes nothing must not change a tracked file: a file holding the text already (with the CRLF a checkout makes)
    is not rewritten, so git does not list it; a file that differs is written, with LF."""
    import os
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        path = os.path.join(d, 'x.json')
        with open(path, 'wb') as f:
            f.write(b'{"a": 1}\r\n')
        before = os.stat(path)
        im.write(path, '{"a": 1}')
        after = os.stat(path)
        assert (after.st_mtime_ns, after.st_size) == (before.st_mtime_ns, before.st_size), 'the same text was written again'
        im.write(path, '{"a": 2}')
        assert open(path, 'rb').read() == b'{"a": 2}\n'


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
            print('ok', name)
