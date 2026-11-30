"""Tests for held_items_rank.py on small made-up files in the original's own layout. Run: python -I tools/test_held_items_rank.py"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import held_items_rank as h

EFFECTS = """#define HOLD_EFFECT_NONE 0
#define HOLD_EFFECT_RESTORE_HP 1
#define HOLD_EFFECT_FIGHTING_POWER 2
#define HOLD_EFFECT_LEFTOVERS 3
"""
ITEMS = {"items": [
    {"itemId": "ITEM_NONE", "holdEffect": "HOLD_EFFECT_NONE"},
    {"itemId": "ITEM_ORAN_BERRY", "holdEffect": "HOLD_EFFECT_RESTORE_HP"},
    {"itemId": "ITEM_BLACK_BELT", "holdEffect": "HOLD_EFFECT_FIGHTING_POWER"},
    {"itemId": "ITEM_LEFTOVERS", "holdEffect": "HOLD_EFFECT_LEFTOVERS"},
    {"itemId": "ITEM_NUGGET", "holdEffect": "HOLD_EFFECT_NONE"},
]}
# A one-line dummy party first: it must not take in the party after it.
PARTIES = """static const struct TrainerMonNoItemDefaultMoves sParty_Dummy[] = {DUMMY_TRAINER_MON};

static const struct TrainerMonItemDefaultMoves sParty_Koichi[] = {
    {
        .lvl = 37,
        .species = SPECIES_HITMONLEE,
        .heldItem = ITEM_BLACK_BELT,
    },
    {
        .lvl = 37,
        .species = SPECIES_HITMONCHAN,
        .heldItem = ITEM_BLACK_BELT,
    },
};

static const struct TrainerMonItemCustomMoves sParty_Koichi2[] = {
    {
        .lvl = 45,
        .species = SPECIES_MACHOKE,
        .heldItem = ITEM_BLACK_BELT,
        .moves = {MOVE_KARATE_CHOP, MOVE_NONE, MOVE_NONE, MOVE_NONE},
    },
};

static const struct TrainerMonItemDefaultMoves sParty_Left[] = {
    {
        .lvl = 5,
        .species = SPECIES_EKANS,
        .heldItem = ITEM_ORAN_BERRY,
    },
};
"""
TRAINERS = """    [TRAINER_DUMMY] =
    {
        .party = NO_ITEM_DEFAULT_MOVES(sParty_Dummy),
    },
    [TRAINER_KOICHI] =
    {
        .party = ITEM_DEFAULT_MOVES(sParty_Koichi),
    },
    [TRAINER_KOICHI_2] =
    {
        .party = ITEM_CUSTOM_MOVES(sParty_Koichi2),
    },
    [TRAINER_LEFT] =
    {
        .party = ITEM_DEFAULT_MOVES(sParty_Left),
    },
"""
SCRIPT = "\ttrainerbattle_single TRAINER_KOICHI, Text_Intro, Text_Defeat\n"
VS_SEEKER = """static const struct RematchData sRematches[] = {
   { {TRAINER_KOICHI, TRAINER_KOICHI_2}, MAP(MAP_SAFFRON_CITY_DOJO) },
};
"""
SPECIES = """    [SPECIES_ODDISH] =
    {
        .itemCommon = ITEM_NONE,
        .itemRare = ITEM_ORAN_BERRY,
    },

    [SPECIES_SNORLAX] =
    {
        .itemCommon = ITEM_LEFTOVERS,
        .itemRare = ITEM_LEFTOVERS,
    },
"""
WILD = {"wild_encounter_groups": [{"encounters": [
    {"base_label": "sRoute1_FireRed", "land_mons": {"mons": [{"species": "SPECIES_ODDISH"}]}},
    {"base_label": "sRoute1_LeafGreen", "land_mons": {"mons": [{"species": "SPECIES_SNORLAX"}]}},
]}]}


def ranked():
    effects = h.hold_effects(EFFECTS)
    return h.rank(effects, h.item_effects(ITEMS), h.trainers(TRAINERS), h.parties(PARTIES),
                  h.battled([SCRIPT], VS_SEEKER), h.wild_items(SPECIES), h.firered_wild_species(WILD))


def test_a_dummy_party_takes_in_nothing():
    p = h.parties(PARTIES)
    assert p["sParty_Dummy"] == []
    assert [s for s, _ in p["sParty_Koichi"]] == ["SPECIES_HITMONLEE", "SPECIES_HITMONCHAN"]
    assert p["sParty_Koichi2"] == [("SPECIES_MACHOKE", "ITEM_BLACK_BELT")], "a moves list inside a member"


def test_a_rematch_team_is_battled():
    used = h.battled([SCRIPT], VS_SEEKER)
    assert {"TRAINER_KOICHI", "TRAINER_KOICHI_2"} <= used and "TRAINER_LEFT" not in used


def test_the_columns_and_the_order():
    order, rows, names = ranked()
    assert order == ["HOLD_EFFECT_FIGHTING_POWER", "HOLD_EFFECT_RESTORE_HP", "HOLD_EFFECT_LEFTOVERS"]
    fp, hp, lo = (rows[e] for e in order)
    assert (fp["battled_mons"], fp["battled_trainers"]) == (3, 2)
    assert (hp["battled_mons"], hp["unused_mons"], hp["wild_kinds_firered"], hp["wild_kinds_all"]) == (0, 1, 1, 1)
    assert (lo["wild_kinds_firered"], lo["wild_kinds_all"]) == (0, 2), "LeafGreen's wild kinds are not FireRed's"
    assert names["HOLD_EFFECT_RESTORE_HP"] == {"ITEM_ORAN_BERRY"}
    assert "HOLD_EFFECT_NONE" not in order, "a Nugget holds no effect"


def test_the_report_names_how_it_was_made():
    text = h.report(*ranked(), "made-up")
    assert "held_items_rank.py --pokefirered" in text and "| 1 | FIGHTING_POWER | BLACK_BELT | 3 | 2 | 0 | 0 | 0 |" in text


if __name__ == "__main__":
    for name, f in list(globals().items()):
        if name.startswith("test_"):
            f()
            print("ok", name)
