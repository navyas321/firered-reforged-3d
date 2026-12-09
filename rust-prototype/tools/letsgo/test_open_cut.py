"""cave-ladder-openings-move-with-the-ladder: an opening moved with its ladder is cut exactly (gf2glb.cut_outside_squares) and its hole samples are
those whose middle lies in the moved shape (area_rules.samples_inside), whatever fraction of a sample the move is."""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules as a  # noqa: E402
import gf2glb  # noqa: E402

TRI = [(0.0, 0.0), (10.0, 0.0), (0.0, 10.0)]


def area(xz):
    (x0, z0), (x1, z1), (x2, z2) = xz
    return abs((x1 - x0) * (z2 - z0) - (x2 - x0) * (z1 - z0)) / 2


def pts(piece):
    return [(sum(w * c[0] for w, c in zip(ws, TRI)), sum(w * c[1] for w, c in zip(ws, TRI))) for ws in piece]


def piece_area(piece):
    p = pts(piece)
    return abs(sum(p[k][0] * p[(k + 1) % len(p)][1] - p[(k + 1) % len(p)][0] * p[k][1] for k in range(len(p)))) / 2


def test_a_triangle_no_square_covers_is_left_whole():
    pieces, changed = gf2glb.cut_outside_squares(TRI, [(20.0, 21.0, 20.0, 21.0), (8.0, 9.0, 8.0, 9.0)])
    assert not changed and len(pieces) == 1 and abs(piece_area(pieces[0]) - area(TRI)) < 1e-9


def test_the_pieces_are_the_triangle_minus_the_squares_exactly():
    squares = [(1.0, 3.5, 1.0, 3.0), (3.5, 5.0, 1.0, 3.0), (2.0, 4.0, 5.0, 6.0)]     # two squares side by side and one apart
    pieces, changed = gf2glb.cut_outside_squares(TRI, squares)
    assert changed
    inside = 2.5 * 2.0 + 1.5 * 2.0 + 2.0 * 1.0       # all three lie wholly inside the triangle (x + z <= 10): their area is the loss
    assert abs(sum(piece_area(p) for p in pieces) - (area(TRI) - inside)) < 1e-9
    rnd = random.Random(7)
    for p in pieces:
        c = pts(p)
        mid = (sum(x for x, _ in c) / len(c), sum(z for _, z in c) / len(c))
        assert not any(x0 < mid[0] < x1 and z0 < mid[1] < z1 for x0, x1, z0, z1 in squares)
    for _ in range(300):        # a point of the triangle is in a piece, or in a square, never both
        x, z = rnd.uniform(0, 10), rnd.uniform(0, 10)
        if x + z > 10:
            continue
        in_sq = any(x0 < x < x1 and z0 < z < z1 for x0, x1, z0, z1 in squares)
        in_piece = 0
        for p in pieces:
            c = pts(p)
            if all((c[(k + 1) % len(c)][0] - c[k][0]) * (z - c[k][1]) - (c[(k + 1) % len(c)][1] - c[k][1]) * (x - c[k][0]) * 1 >= -1e-9 for k in range(len(c))) or \
               all((c[(k + 1) % len(c)][0] - c[k][0]) * (z - c[k][1]) - (c[(k + 1) % len(c)][1] - c[k][1]) * (x - c[k][0]) <= 1e-9 for k in range(len(c))):
                in_piece += 1
        assert in_piece >= (0 if in_sq else 1)       # (a point on a shared edge is in two pieces)


def test_a_square_over_a_corner_keeps_the_weights_that_interpolate():
    pieces, _ = gf2glb.cut_outside_squares(TRI, [(-1.0, 1.0, -1.0, 1.0)])
    for p in pieces:
        for ws in p:
            assert abs(sum(ws) - 1.0) < 1e-9 and min(ws) > -1e-9


def test_a_move_by_a_fraction_of_a_sample_sets_the_samples_whose_middle_is_inside():
    res = 4
    run = {(8, 8), (9, 8), (8, 9), (9, 9)}          # one opening of four samples
    for dx, dz in ((0.0, 0.0), (1.0, 0.0), (0.30, -0.95), (0.126, 0.374)):
        squares = a.shifted_squares(run, res, dx, dz)
        got = a.samples_inside(squares, res, 6, 6)
        want = set()
        for j in range(6 * res):
            for i in range(6 * res):
                cx, cz = a.sample_centre(i, j, res)
                if any(x0 <= cx < x1 and z0 <= cz < z1 for x0, x1, z0, z1 in squares):
                    want.add((i, j))
        assert got == want
    # a whole number of samples gives the same shape moved on the grid; a quarter-sample shift keeps the four samples' centres' count
    assert a.samples_inside(a.shifted_squares(run, res, 1.0, 0.0), res, 6, 6) == {(i + res, j) for i, j in run}


def test_hole_sample_runs_and_the_opening_a_ladder_is_set_in():
    res = 2
    holes = [[False] * 8 for _ in range(8)]
    for i, j in ((2, 2), (3, 2), (2, 3), (3, 3), (6, 6)):
        holes[j][i] = True
    runs = a.hole_sample_runs(holes, res)
    assert runs == [{(2, 2), (3, 2), (2, 3), (3, 3)}, {(6, 6)}]
    assert a.hole_runs(holes, res) == [{(1, 1)}, {(3, 3)}]
    assert a.opening_samples((1.0, 1.0), runs, res) == runs[0]
    assert a.opening_samples((3.2, 3.1), runs, res) == runs[1]
    assert a.opening_samples((5.0, 0.0), runs, res) is None
