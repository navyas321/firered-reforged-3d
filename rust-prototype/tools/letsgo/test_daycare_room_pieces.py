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


def plan(map_name):
    with open(os.path.join(PROTO, "room-plans.json"), encoding="utf-8") as f:
        return json.load(f)["rooms"][map_name]


def kind_of_cell(map_name, cell):
    return [p["kind"] for p in plan(map_name) if list(cell) in p["cells"]]


ROOMS = {"Route5_PokemonDayCare": ((7, 4), (8, 4), (7, 5), (8, 5)),
         "FourIsland_PokemonDayCare": ((8, 4), (9, 4), (8, 5), (9, 5))}


def test_in_both_day_cares_the_computers_top_cell_is_the_pc_of_the_cell_below():
    """The rule is over the tile ids (the names file): metatile 2e0 is the top of the Day Care's computer in every room of the tileset."""
    for m in ROOMS:
        assert kind_of_cell(m, (10, 1)) == ["PC"] and kind_of_cell(m, (10, 0)) == [], (m, kind_of_cell(m, (10, 0)), kind_of_cell(m, (10, 1)))
        assert not [p for p in plan(m) if p["kind"] == "machine"], m


def test_in_both_day_cares_the_cushioned_table_is_one_table_of_four_cells():
    """Metatiles 29d 29f 2a5 2a7 are FireRed's low table with its four cushions: a table, not the wall the id names in other tilesets."""
    for m, cells in ROOMS.items():
        tables = [p for p in plan(m) if p["kind"] == "table"]
        assert len(tables) == 1 and sorted(map(tuple, tables[0]["cells"])) == sorted(cells), (m, tables)


def test_the_window_and_the_pots_rows_hold_for_four_islands_day_care_too():
    """Same donor, same tileset and same tile ids on (6, 0) and the plant cells: one row each, read for both rooms, not a second hand row."""
    import sys
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import import_letsgo_rooms as R
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        corr = json.load(f)["corrections"]
    for m in ("Route5_PokemonDayCare", "FourIsland_PokemonDayCare"):
        mine = [c for c in corr if R.row_in(c, m)]
        assert any(c["at"] == [6, 0] and c["piece"].endswith("bm_window01") for c in mine), m
        assert any(c["at"] == [0, 5] and c["piece"].endswith("bm_plant01_03#6") for c in mine), m
    assert not [c for c in corr if c["map"] == "FourIsland_PokemonDayCare"], "no hand row of its own"


SECTION = "t007r05/t007r0503_00:r0503_counter#lumps10"      # the department store's counter section: a top and a front, 1.006 x 0.65 x 1.798 (the 1.3.0 files)


def test_four_islands_day_care_counter_is_the_department_stores_section_laid_whole_along_each_arm():
    """Not a whole counter of another building squeezed to 0.72: the room's counter kind IS the section, and on each of the plan's counter groups
    some quarter turn lays whole sections side by side, no piece scaled below 0.9, no counter cell left without one (the cells are the plan's groups)."""
    import sys
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import import_letsgo_rooms as R
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        kinds = json.load(f)["kinds"]
    for m in ("Route5_PokemonDayCare", "FourIsland_PokemonDayCare"):
        got = R.scoped(kinds["counter"], m).get("piece")
        assert got == SECTION, (m, got)      # Route 5's has no counter cell: the rule names the room's name, nothing is laid
    assert "piece" not in R.scoped(kinds["counter"], "FourIsland_Mart") and "piece" not in R.scoped(kinds["counter"], "CeladonCity_DepartmentStore_3F")
    u = R.UNIT
    e = ((0, 1.006 * u), (0, 0.65 * u), (0, 1.798 * u))
    groups = [p for p in plan("FourIsland_PokemonDayCare") if p["kind"] == "counter"]
    assert sorted(len(g["cells"]) for g in groups) == [2, 4]
    for g in groups:
        best = max((R.repeat_squeeze(e, q, tuple(g["size"])) for q in (0, 1)), key=lambda r: min(r[0], r[1]))
        assert min(best[0], best[1]) >= 0.9 and best[2], (g["cells"], best)
