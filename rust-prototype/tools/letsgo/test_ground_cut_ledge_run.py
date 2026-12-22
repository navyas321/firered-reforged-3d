"""vp-ledge-run-one-drawer: a ledge run has one drawer (the mark is closed between its first and last marked sample). Route 22's shape made up: a south-drop run
in row 15 over x 20..38, three marked stretches in the band z 15.25..16 with two gaps."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import ground_cut  # noqa: E402

RES = 4
W, H = 40, 20


def fm_with(ledge_cells, drop=0x3b):
    tiles = [['.'] * W for _ in range(H)]
    beh = [0] * (W * H)
    for x, z in ledge_cells:
        tiles[z][x] = 'L'
        beh[z * W + x] = drop
    return dict(tiles=[''.join(r) for r in tiles], behaviors=beh)


def blank():
    return [[False] * (W * RES) for _ in range(H * RES)]


def stretch(mark, x0, x1, rows):
    for j in rows:
        for i in range(int((x0 + 0.5) * RES), int((x1 + 0.5) * RES)):
            mark[j][i] = True


def test_the_band_rows_are_the_ones_the_rule_names():
    # the middle of sample row j is (j + 0.5) / 4 - 0.5
    assert [(j + 0.5) / RES - 0.5 for j in (63, 64, 65)] == [15.375, 15.625, 15.875]


BAND = (63, 64, 65)


def run_row():
    return [(( 0, 1), 15, 20, 38)]


def walked_all(x, z):
    return True


def test_three_marked_stretches_with_two_gaps_become_one_stretch():
    m = blank()
    stretch(m, 29.25, 30.25, BAND)
    stretch(m, 32.25, 33.75, BAND)
    stretch(m, 34.5, 35.25, BAND)
    got = ground_cut.close_ledge_runs(m, RES, run_row(), walked_all)
    for j in BAND:
        cols = [i for i, on in enumerate(got[j]) if on]
        assert cols == list(range(min(cols), max(cols) + 1)), 'one stretch in row %d' % j
        assert (min(cols), max(cols)) == (int((29.25 + 0.5) * RES), int((35.25 + 0.5) * RES) - 1), 'nothing outside the first and last marked sample'
    assert got[62] == m[62] and got[66] == m[66], 'rows outside the band are unchanged'


def test_the_cut_then_takes_the_bank_inside_the_closed_stretch():
    m = blank()
    stretch(m, 29.25, 30.25, BAND)
    stretch(m, 32.25, 33.75, BAND)
    got = ground_cut.close_ledge_runs(m, RES, run_row(), walked_all)
    squares = ground_cut.mark_squares(got, RES)
    tri = [(30.4, 15.45), (31.9, 15.45), (31.9, 15.60)]          # a bank strip in the gap x 30.25..32.25, z 15.44..15.61
    pieces, changed = gf2glb.cut_outside_squares(tri, squares)
    assert changed and not pieces, 'the whole strip stood under the closed stretch: nothing of it is left'
    before, changed0 = gf2glb.cut_outside_squares(tri, ground_cut.mark_squares(m, RES))
    assert not changed0 and before, 'with the mark as it was, the strip stood whole'


def test_a_run_with_no_mark_is_unchanged_and_a_cell_that_is_no_ledge_is_never_crossed():
    m = blank()
    assert ground_cut.close_ledge_runs(m, RES, run_row(), walked_all) == m
    stretch(m, 29.25, 30.25, BAND)
    stretch(m, 36.25, 37.25, BAND)
    got = ground_cut.close_ledge_runs(m, RES, [((0, 1), 15, 20, 30)], walked_all)      # the run ends at x 30: the stretch at 36 is not its own
    assert got == m


def test_two_runs_side_by_side_with_a_walkable_gap_stay_two():
    m = blank()
    stretch(m, 26.0, 26.5, BAND)
    stretch(m, 29.25, 30.25, BAND)
    fm = fm_with([(x, 15) for x in range(20, 27)] + [(x, 15) for x in range(29, 39)])
    runs = ground_cut.ledge_runs(fm)
    assert sorted(runs) == [((0, 1), 15, 20, 26), ((0, 1), 15, 29, 38)]
    got = ground_cut.close_ledge_runs(m, RES, runs, walked_all)
    gap = [i for i in range(int((27 + 0.5) * RES), int((28.5 + 0.5) * RES)) if got[64][i]]
    assert gap == [], 'the gap cells 27 and 28 are no ledge: nothing there is marked'


def test_an_unwalked_sample_is_not_marked():
    m = blank()
    stretch(m, 29.25, 30.25, BAND)
    stretch(m, 32.25, 33.75, BAND)
    got = ground_cut.close_ledge_runs(m, RES, run_row(), lambda x, z: x != 31)
    assert not any(got[64][i] for i in range(int((30.5 + 0.5) * RES), int((31.5 + 0.5) * RES)))


def test_after_keep_covered_the_closure_makes_a_run_one_piece_and_the_order_matters():
    """holes-paving (keep_covered) takes the samples the model covers at walking height out of the mark; the closure runs after it, so a run whose
    middle the model covers, marked at both ends, is one marked piece. Turned round (closure first) the covered samples stay out."""
    m = blank()
    stretch(m, 29.25, 30.25, BAND)
    stretch(m, 32.25, 33.75, BAND)
    stretch(m, 30.25, 32.25, BAND)                       # the middle, marked as the cut found it
    covered = [[False] * (W * RES) for _ in range(H * RES)]
    for j in BAND:
        for i in range(int((30.5 + 0.5) * RES), int((31.5 + 0.5) * RES)):
            covered[j][i] = True
    runs = run_row()
    right = ground_cut.close_ledge_runs(ground_cut.without_freed(m, covered), RES, runs, walked_all)
    wrong = ground_cut.without_freed(ground_cut.close_ledge_runs(m, RES, runs, walked_all), covered)
    for j in BAND:
        cols = [i for i, on in enumerate(right[j]) if on]
        assert cols == list(range(min(cols), max(cols) + 1)), 'one piece after both steps, in this order'
        assert not all(wrong[j][i] for i in range(int((30.5 + 0.5) * RES), int((31.5 + 0.5) * RES))), 'turned round, the covered samples stay out'
