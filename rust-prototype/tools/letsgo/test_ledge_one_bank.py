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


def _piece(x0, x1, z0, z1, y0, y1):
    """Two triangles sharing an edge: a slanted quad from the foot (y0, z0) to the top (y1, z1)."""
    a, b, c, d = (x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1)
    return [[a, b, c], [a, c, d]]


RUN = [(x, 7, SOUTH) for x in range(20, 25)]      # five cells, the model's bank gives none of them: the game's face is alone
FLAT = lambda x, z: 7.0


def _caps(*pieces):
    tris = [t for p in pieces for t in p]
    return ledge_rule.end_caps(tris, RUN, [], FLAT)


def test_a_cap_in_the_cell_beside_the_run_goes_whole():
    cap = _piece(18.8, 19.2, 6.8, 7.5, 6.5, 6.9)
    caps = _caps(cap)
    assert len(caps) == 1 and caps[0][:4] == (18.8, 19.2, 6.8, 7.5)


def test_a_wall_that_starts_in_the_same_cell_and_runs_on_stays():
    wall = _piece(15.0, 19.2, 6.8, 7.5, 6.5, 6.9)
    assert _caps(wall) == []


def test_a_cap_as_high_as_a_wall_stays_and_a_piece_inside_the_row_is_not_an_end_cap():
    assert _caps(_piece(18.8, 19.2, 6.8, 7.5, 6.5, 7.6)) == []
    assert _caps(_piece(21.8, 22.2, 6.8, 7.5, 6.5, 6.9)) == []


def test_the_far_end_too_and_a_row_the_model_gives_has_no_caps():
    assert len(_caps(_piece(24.8, 25.2, 6.8, 7.5, 6.5, 6.9))) == 1
    tris = _piece(18.8, 19.2, 6.8, 7.5, 6.5, 6.9)
    assert ledge_rule.end_caps(tris, RUN, [[x, 7] for x in range(20, 24)], FLAT) == []


def test_a_short_piece_with_an_open_end_whose_top_falls_is_a_wedge_and_goes_even_past_the_cell():
    wedge = _piece(17.4, 19.2, 6.8, 7.5, 6.5, 6.9)      # 1.8 long, runs past the cell beside the run, its far end open and low
    caps = _caps(wedge)
    assert len(caps) == 1 and caps[0][:4] == (17.4, 19.2, 6.8, 7.5)


def test_a_piece_that_meets_another_stands_up_or_is_long_stays():
    wedge = _piece(17.4, 19.2, 6.8, 7.5, 6.5, 6.9)
    meets = wedge + _piece(15.0, 17.5, 6.8, 7.5, 6.5, 6.9)      # another piece's corner within 0.3 of its open end: a wall meets a wall
    assert _caps(meets) == []
    assert _caps(_piece(17.4, 19.2, 6.8, 7.5, 6.5, 7.6)) == []      # the top does not run down to the ground
    assert _caps(_piece(13.0, 19.2, 6.8, 7.5, 6.5, 6.9)) == []      # 6.2 long: a wall
