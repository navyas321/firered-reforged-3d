"""The Mansion's columns are columns: FireRed draws them blocked, so no cell of them is a flight of steps, and each is a column. usage: python -m pytest"""
import json
import os

PROTO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))


def load(name):
    with open(os.path.join(PROTO, name), encoding="utf-8") as f:
        return json.load(f)


def test_the_mansion_s_ten_columns_are_pillars_from_its_own_model():
    """The Mansion's own model holds a column (hashira_01 / pillar_01): Let's Go's piece is taken, none is made."""
    kinds = [p["kind"] for p in load("room-plans.json")["rooms"]["PokemonMansion_1F"]]
    assert "stairs" not in kinds and kinds.count("pillar") == 10
    assert not [r for r in load("rooms.json")["made_by_rule"] if r["map"] == "PokemonMansion_1F" and r["kind"] == "pillar"]


def test_one_column_stands_on_a_column_s_cells_and_no_second_is_laid_on_the_rest():
    """A column is two or three of FireRed's cells and one thing: the cells its foot does not stand over get no fill (a second post or a block there)."""
    import room_cover
    assert "pillar" in room_cover.NOT_FILLED
