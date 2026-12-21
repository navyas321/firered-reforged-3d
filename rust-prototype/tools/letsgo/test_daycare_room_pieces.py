"""daycare-room-pieces (R4, 12-21): the Route 5 Day Care drew black flat panes for windows (the pane lump of a Silph Co. window, no frame), one long
flat bush of Route 5's outdoor model over its three plant cells, and Trainer Tower's machine over cell (10,0), which FireRed's own tile shows is the top of the computer. Its row names, as the neighbouring
houses' rows do: the window WITH its frame (Pewter's house window), a one-cell potted plant laid once per cell (the lobby's), the PC kind for the
computer's top, and the table kind for the cushioned table."""
import json
import os

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
MAP = "Route5_PokemonDayCare"


def rows():
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        return [c for c in json.load(f)["corrections"] if c["map"] == MAP]


def at(cell):
    return [c for c in rows() if c["at"] == list(cell)]


def test_both_windows_wear_their_frame():
    for cell in ((1, 0), (6, 0)):
        got = at(cell)
        assert got and got[0]["piece"] == "t003r02/t003r0201_00:bm_window01", (cell, got)


def test_each_plant_cell_run_is_a_potted_plant_laid_once_per_cell():
    for cell in ((0, 5), (11, 6)):
        got = at(cell)
        assert got and got[0]["piece"].endswith("bm_plant01_03#6") and got[0]["piece_cells"] == [1, 1], (cell, got)


def test_the_computers_top_cell_is_the_pc_and_the_cushioned_table_is_a_table():
    got = at((10, 0))
    assert got and got[0]["kind"] == "PC", got
    for cell in ((7, 4), (8, 4), (7, 5), (8, 5)):
        got = at(cell)
        assert got and got[0]["kind"] == "table", (cell, got)
