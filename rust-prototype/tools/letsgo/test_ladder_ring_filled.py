"""diglett-black-pit (12-21): the ground round a cave ladder is the game's fill, only the ladder's own cell stays open.
MC-3 cleared the holes of the ladder's whole 3 x 3 cells (`ladder_cells`) so the game would not fill "Let's Go's opening round a ladder". Where the model has
NO floor round the ladder's shaft (Diglett's Cave south entrance: the shaft floor and the rungs only), that left a black pit three cells wide. The opening is
the ladder's own cell; the ring round it is floor like any other hole. Made-up grid, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402

RES = 2


def grid(w, h):
    return [[True] * (w * RES) for _ in range(h * RES)]


def cells_open(holes, w, h):
    """The cells with at least one sample still a hole."""
    return {(x, z) for z in range(h) for x in range(w) if any(holes[z * RES + j][x * RES + i] for j in range(RES) for i in range(RES))}


def test_the_ladders_own_cell_stays_open_and_the_ring_is_filled_by_the_game():
    holes = grid(6, 6)
    ring = {(x, z) for x in (1, 2, 3) for z in (2, 3, 4)}
    out = area_rules.ladder_opening_holes(holes, RES, ring, {(2, 3)})
    open_ = cells_open(out, 6, 6)
    assert (2, 3) not in open_, "the opening the ladder stands in is not filled"
    assert all(c in open_ for c in ring - {(2, 3)}), "the ring round it is a hole the game fills"
    assert (0, 0) in open_ and (5, 5) in open_, "cells away from the ladder are untouched"


def test_a_ring_cell_of_two_ladders_one_cell_apart_clears_both_own_cells_only():
    holes = grid(8, 5)
    ring = {(x, 2) for x in (0, 1, 2, 3, 4, 5)}
    out = area_rules.ladder_opening_holes(holes, RES, ring, {(1, 2), (4, 2)})
    open_ = cells_open(out, 8, 5)
    assert (1, 2) not in open_ and (4, 2) not in open_
    assert {(0, 2), (2, 2), (3, 2), (5, 2)} <= open_


def test_the_input_grid_is_not_changed():
    holes = grid(4, 4)
    area_rules.ladder_opening_holes(holes, RES, {(1, 1)}, {(1, 1)})
    assert all(all(row) for row in holes)


def test_the_row_names_the_cave_maps_with_a_bare_ring_in_the_1_3_0_files():
    """Read over the made files of every cave map with a ladder (read only): a walkable ring cell with no hole sample and under half covered by the model."""
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    row = json.load(open(os.path.join(root, 'the-ground-round-a-cave-ladder-is-floor.json'), encoding='utf-8'))
    assert row['at'] == '1.3.1' and len(row['areas']) == 17
    assert 'digletts_cave_south_entrance' in row['areas']


def test_the_importer_clears_only_the_ladders_own_cells():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "area_rules.ladder_opening_holes(holes, res, ladder_cells, {tuple(l['warp']) for l in ladders_kept})" in src
