"""ledge-slabs (12-21): a ledge row has ONE bank (ledge_rule.one_bank), on the shapes of Route 4's two rows (made-up cells, no game files)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ledge_rule  # noqa: E402

SOUTH = (0, 1)
NEAR = [(x, 11, SOUTH) for x in range(3, 12)]      # Route 4's row 11: nine cells, the model's bank spans three of them (3, 4, 10)
FAR = [(x, 7, SOUTH) for x in range(3, 8)]         # row 7: five cells, the model's bank spans all of them


def test_a_row_the_model_gives_most_of_is_the_models_alone_ends_included():
    covered, cut = ledge_rule.one_bank(FAR + NEAR, [[x, 7] for x in range(3, 8)] + [[3, 11], [4, 11], [10, 11]])
    assert [c for c in covered if c[1] == 7] == [[x, 7] for x in range(3, 8)]
    assert cut == [[3, 11], [4, 11], [10, 11]]      # row 11 stays ours: the model's piece is cut from it
    assert not [c for c in covered if c[1] == 11]


def test_most_of_a_row_covered_makes_the_whole_row_covered():
    covered, cut = ledge_rule.one_bank(NEAR, [[x, 11] for x in range(3, 9)])      # six of nine
    assert covered == [[x, 11] for x in range(3, 12)] and cut == []


def test_two_runs_of_one_row_are_judged_apart():
    row = [(x, 5, SOUTH) for x in (1, 2, 3, 7, 8)]      # a gap between them
    covered, cut = ledge_rule.one_bank(row, [[1, 5], [2, 5], [7, 5]])
    assert covered == [[1, 5], [2, 5], [3, 5]] and cut == [[7, 5]]


def test_a_column_run_and_nothing_covered():
    east = [(4, z, (1, 0)) for z in range(2, 6)]
    assert ledge_rule.one_bank(east, []) == ([], [])
    assert ledge_rule.one_bank(east, [[4, 2], [4, 3], [4, 4]])[0] == [[4, z] for z in range(2, 6)]


def test_the_cut_zone_is_the_jump_zone_of_the_cell():
    zones = [(4, 11, SOUTH)]
    assert ledge_rule.in_cut_zone(zones, 4.2, 11.5) and ledge_rule.in_cut_zone(zones, 3.6, 11.0)
    assert not ledge_rule.in_cut_zone(zones, 4.2, 10.9) and not ledge_rule.in_cut_zone(zones, 4.2, 12.1) and not ledge_rule.in_cut_zone(zones, 5.0, 11.5)
