"""cave-ladder-openings-move-with-the-ladder: an opening moved with its ladder is cut exactly (gf2glb.cut_outside_squares) and its hole samples are
those whose middle lies in the moved shape (area_rules.samples_inside), whatever fraction of a sample the move is."""
from fractions import Fraction
import math
import os
import random
import pytest
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules as a  # noqa: E402
import gf2glb  # noqa: E402
import import_letsgo_field as importer  # noqa: E402

TRI = [(0.0, 0.0), (10.0, 0.0), (0.0, 10.0)]


def area(xz):
    (x0, z0), (x1, z1), (x2, z2) = [(Fraction(x), Fraction(z)) for x, z in xz]
    return abs((x1 - x0) * (z2 - z0) - (x2 - x0) * (z1 - z0)) / 2


def pts(piece, tri=TRI):
    return [(sum(Fraction(w) * Fraction(c[0]) for w, c in zip(ws, tri)), sum(Fraction(w) * Fraction(c[1]) for w, c in zip(ws, tri))) for ws in piece]


def piece_area(piece, tri=TRI):
    p = pts(piece, tri)
    return abs(sum(p[k][0] * p[(k + 1) % len(p)][1] - p[(k + 1) % len(p)][0] * p[k][1] for k in range(len(p)))) / 2


def total(pieces, tri=TRI):
    return sum(piece_area(p, tri) for p in pieces)


def test_a_triangle_no_square_covers_is_left_whole():
    pieces, changed = gf2glb.cut_outside_squares(TRI, [(20.0, 21.0, 20.0, 21.0), (8.0, 9.0, 8.0, 9.0)])
    assert not changed and len(pieces) == 1 and total(pieces) == area(TRI)


def test_a_square_that_only_touches_the_triangle_changes_nothing_with_no_tolerance():
    # along the leg, at a corner, and along the far edge: an overlap of exactly no area is no overlap, however small the square
    for sq in ((-2.0, 0.0, 2.0, 4.0), (-1.0, 0.0, -1.0, 0.0), (5.0, 6.0, 5.0, 6.0), (0.0, 1e-9, 20.0, 21.0)):
        pieces, changed = gf2glb.cut_outside_squares(TRI, [sq])
        assert not changed and total(pieces) == area(TRI), sq
    # a sliver far below any tolerance that does overlap is cut
    pieces, changed = gf2glb.cut_outside_squares(TRI, [(-1.0, 1e-9, 2.0, 3.0)])
    assert changed and total(pieces) < area(TRI)


def test_the_pieces_are_the_triangle_minus_the_squares_exactly():
    squares = [(1.0, 3.5, 1.0, 3.0), (3.5, 5.0, 1.0, 3.0), (2.0, 4.0, 5.0, 6.0)]     # two squares side by side and one apart
    pieces, changed = gf2glb.cut_outside_squares(TRI, squares)
    assert changed
    inside = Fraction(5, 2) * 2 + Fraction(3, 2) * 2 + 2 * 1       # all three lie wholly inside the triangle (x + z <= 10): their area is the loss
    assert abs(float(total(pieces) - (area(TRI) - inside))) < 1e-9      # the cut is exact; only the returned float weights round
    for p in pieces:
        c = pts(p)
        mid = (sum(x for x, _ in c) / len(c), sum(z for _, z in c) / len(c))
        assert not any(x0 < mid[0] < x1 and z0 < mid[1] < z1 for x0, x1, z0, z1 in squares)


def test_a_square_that_splits_a_triangle_leaves_the_rest_exactly():
    pieces, changed = gf2glb.cut_outside_squares(TRI, [(4.0, 7.0, 2.0, 5.0)])     # its far corner (7, 5) lies outside: x + z > 10 for part of it
    assert changed
    # x in [4, 5]: z runs 2 to 5 (3 high, 1 wide); x in [5, 7]: the edge z = 10 - x falls from 5 to 3, so the height above z = 2 goes 3 to 1 (a trapezoid, 2 wide)
    overlap = Fraction(3) + Fraction(3 + 1, 2) * 2
    assert abs(float(total(pieces) - (area(TRI) - overlap))) < 1e-9


def test_a_triangle_wholly_inside_a_square_is_removed():
    pieces, changed = gf2glb.cut_outside_squares(TRI, [(-1.0, 11.0, -1.0, 11.0)])
    assert changed and pieces == []


def test_a_square_over_a_corner_keeps_the_weights_that_interpolate():
    pieces, _ = gf2glb.cut_outside_squares(TRI, [(-1.0, 1.0, -1.0, 1.0)])
    for p in pieces:
        for ws in p:
            assert abs(sum(ws) - 1.0) < 1e-9 and min(ws) > -1e-9


def test_the_squares_of_a_shape_share_their_edges_exactly():
    run = {(8, 8), (9, 8), (8, 9)}
    for dx, dz in ((0.30, -0.95), (0.1, 0.7)):
        sq = a.shifted_squares(run, 4, dx, dz)
        by = {(i, j): s for (i, j), s in zip(sorted(run), sq)}
        assert by[(8, 8)][1] == by[(9, 8)][0]          # the right edge of one is the left edge of the next, the same number
        assert by[(8, 8)][3] == by[(8, 9)][2]


def test_a_centre_that_sits_on_an_edge_belongs_to_the_square_it_starts():
    res = 4
    # a move by half a sample puts the shape's edges on the samples' middles: half open, each middle is in exactly one square
    run = {(8, 8), (9, 8)}
    got = a.samples_inside(a.shifted_squares(run, res, 0.125, 0.0), res, 6, 6)
    assert got == run          # each middle is in the square that starts at it, and in no other


def test_a_move_by_a_fraction_of_a_sample_sets_the_samples_whose_middle_is_inside():
    res = 4
    run = {(8, 8), (9, 8), (8, 9), (9, 9)}          # one opening of four samples
    for dx, dz in ((0.0, 0.0), (1.0, 0.0), (0.30, -0.95), (0.126, 0.374)):
        squares = a.shifted_squares(run, res, dx, dz)
        got = a.samples_inside(squares, res, 6, 6)
        want = set()
        for j in range(6 * res):
            for i in range(6 * res):
                cx, cz = a.exact_centre(i, j, res)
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


def test_a_ladder_touching_two_openings_is_not_pairable_and_no_pick_by_distance_is_made():
    res = 2
    holes = [[False] * 12 for _ in range(12)]
    for i, j in ((2, 2), (3, 2), (6, 2), (7, 2)):
        holes[j][i] = True
    runs = a.hole_sample_runs(holes, res)
    assert len(runs) == 2
    # a ladder on the cell between the two runs: the 3x3 reaches both: two candidates, so no opening (whichever side it leans to)
    assert len(a.opening_candidates((1.9, 1.0), runs, res)) == 2
    assert a.opening_samples((1.9, 1.0), runs, res) is None
    assert a.opening_samples((2.1, 1.0), runs, res) is None
    # a ladder that reaches one run only is set in it
    assert a.opening_samples((0.0, 1.0), runs, res) == {(2, 2), (3, 2)}


def test_a_re_cut_face_under_an_opening_is_cut_out_piece_by_piece_and_a_face_no_opening_touches_stays_whole():
    # Victory Road 3F: a ground face the import re-cuts (soil split) or re-dresses lies under a moved opening. Its pieces are cut, the opening's
    # square stays empty, and what is left is exactly the face minus the square, standing on the face's own corners and new corners.
    pos = [(0.0, 0.0, 0.0), (4.0, 0.0, 0.0), (0.0, 0.0, 4.0)]
    made = []

    def mix(tri, ws):
        for q in range(3):
            if ws[q] == 1.0:
                return tri[q]
        pos.append(tuple(sum(ws[q] * pos[tri[q]][r] for q in range(3)) for r in range(3)))
        made.append(len(pos) - 1)
        return len(pos) - 1

    whole = (0, 1, 2)
    assert gf2glb.cut_piece_triangles(whole, pos, [(9.0, 10.0, 9.0, 10.0)], mix) == [whole] and not made
    pieces = gf2glb.cut_piece_triangles(whole, pos, [(0.0, 1.0, 0.0, 1.0)], mix)
    assert made and len(pieces) > 1 and whole not in pieces
    got = sum(area([(pos[v][0], pos[v][2]) for v in tr]) for tr in pieces)
    assert got == 8.0 - 1.0, got
    for tr in pieces:
        xs = [pos[v][0] for v in tr]; zs = [pos[v][2] for v in tr]
        cx, cz = sum(xs) / 3, sum(zs) / 3
        assert not (0.0 < cx < 1.0 and 0.0 < cz < 1.0), 'a piece stands in the opening'


def test_a_vertex_mixed_from_corners_that_were_themselves_added_takes_their_pictures_and_colour_from_the_added_tables():
    # Victory Road 3F: the pieces of a re-cut face have NEW vertices (ids from n_old on) as corners; their pictures and colour are in uv_ext /
    # col_ext, not in the mesh's own tables, which they run past.
    n_old = 2
    pos = [(0.0, 0.0, 0.0), (2.0, 0.0, 0.0), (0.0, 0.0, 2.0)]
    nrm = [(0.0, 1.0, 0.0)] * 3
    colr = [0.0, 1.0, 1.0]
    src = {1: None, 3: [(0.0, 0.0), (1.0, 0.0)], 4: None, 7: [(255, 0, 0, 255), (0, 255, 0, 255)]}
    uv_ext = {3: [(0.0, 1.0)], 4: [(0.0, 1.0)]}   # vertex 2 was added: picture (0, 1)
    col_ext = [(0.0, 0.0, 1.0, 1.0)]               # and wears blue
    i = gf2glb.mix_vertex((0, 1, 2), (0.5, 0.0, 0.5), pos, nrm, colr, uv_ext, col_ext, src, n_old)
    assert i == 3 and pos[3] == (0.0, 0.0, 1.0)
    assert uv_ext[3][1] == (0.0, 0.5) and uv_ext[4][1] == (0.0, 0.5)
    assert col_ext[1] == (0.5, 0.0, 0.5, 1.0)
    assert colr[3] == 0.5


def _made_cave(feet):
    """A made cave floor as the importer holds it: a model with one opening (samples (2,2) (3,2) (2,3) (3,3) at two samples a tile, the tile (1,1)), and a
    ladder standing in it at `feet[0]` (and one more per further foot, each with its own part)."""
    holes = [[False] * 24 for _ in range(24)]
    for i, j in ((2, 2), (3, 2), (2, 3), (3, 3)):
        holes[j][i] = True
    md = dict(res=2, holes=holes, root=(3.0, -2.0), shift={}, row={'model': 'made_cave'})
    lads = [dict(centre=f, parts=[dict(key=('ladder', k))]) for k, f in enumerate(feet)]
    return md, lads


def test_the_importers_own_path_moves_a_ladder_with_its_opening_in_a_made_cave():
    md, lads = _made_cave([(1.0, 1.0)])
    warps = [((6, 5), 'made_cave_b1f')]
    moves, none = a.ladder_moves(lads, warps)
    assert moves == {0: ((6, 5), (5.0, 4.0))} and none == []
    sruns = a.hole_sample_runs(md['holes'], md['res'])
    keep, kept, open_cells, ladder_cells, logs = set(), [], set(), set(), []
    importer.move_ladders_with_their_openings('made_cave_1f', md, lads, moves, warps, sruns, 12, 12, logs.append, keep, kept, open_cells, ladder_cells, {'checked': False})
    # the ladder moves by exactly the warp's offset, in the model's own units
    assert md['shift'] == {('ladder', 0): (5.0 / importer.SCALE, 4.0 / importer.SCALE)} and keep == {('ladder', 0)}
    # the opening went with it: the four samples moved by ten and eight samples are holes, and the cut squares are the opening's shape moved
    assert {(i, j) for j in range(24) for i in range(24) if md['holes'][j][i]} >= {(12, 10), (13, 10), (12, 11), (13, 11)}
    assert len(md['open_cut']) == 4 and open_cells == {(6, 5)}
    assert kept == [dict(warp=[6, 5], to='made_cave_b1f', move=[5.0, 4.0], model='made_cave', opening_moved=True)]
    assert ladder_cells == set()   # the ring round the old cells is not kept: the ladder left its opening and took it along


def test_a_ladder_set_in_no_opening_keeps_nothing_drawn_and_one_in_its_opening_keeps_that_opening_in_a_made_cave():
    # Seafoam B2F (33, 5), Cerulean Cave 1F (33, 1): a crack of the ground beside a ladder that stands in no opening is filled like any other.
    md, lads = _made_cave([(9.0, 9.0)])   # the made cave's one opening is the tile (1, 1): this ladder is nowhere near it
    warps = [((9, 9), 'made_cave_b1f')]
    moves, _ = a.ladder_moves(lads, warps)
    sruns = a.hole_sample_runs(md['holes'], md['res'])
    keep, kept, open_cells, ladder_cells = set(), [], set(), set()
    importer.move_ladders_with_their_openings('made_cave_1f', md, lads, moves, warps, sruns, 12, 12, lambda *_: None, keep, kept, open_cells, ladder_cells, {'checked': False})
    assert ladder_cells == set() and open_cells == set()
    assert kept[0]['opening_moved'] is False
    # A ladder that stands in its opening and is not moved out of it keeps the opening's own cell: the tile (1, 1), not the nine round it.
    md, lads = _made_cave([(1.0, 1.0)])
    warps = [((1, 1), 'made_cave_b1f')]
    moves, _ = a.ladder_moves(lads, warps)
    sruns = a.hole_sample_runs(md['holes'], md['res'])
    ladder_cells = set()
    importer.move_ladders_with_their_openings('made_cave_1f', md, lads, moves, warps, sruns, 12, 12, lambda *_: None, set(), [], set(), ladder_cells, {'checked': False})
    assert ladder_cells == {(1, 1)}


def test_two_ladders_in_one_opening_stop_the_import_by_name_in_a_made_cave():
    md, lads = _made_cave([(1.0, 1.0), (1.0, 1.25)])
    warps = [((6, 5), 'made_cave_b1f'), ((8, 8), 'made_cave_b2f')]
    moves, _ = a.ladder_moves(lads, warps)
    sruns = a.hole_sample_runs(md['holes'], md['res'])
    with pytest.raises(ValueError, match='both stand in one opening'):
        importer.move_ladders_with_their_openings('made_cave_1f', md, lads, moves, warps, sruns, 12, 12, lambda *_: None, set(), [], set(), set(), {'checked': False})


def test_a_ladder_touching_two_openings_stops_the_import_by_name_in_a_made_cave():
    md, lads = _made_cave([(1.0, 1.0)])
    md['holes'][5][5] = True   # a second, separate run of hole samples in the eight cells round the ladder's cell
    warps = [((6, 5), 'made_cave_b1f')]
    moves, _ = a.ladder_moves(lads, warps)
    sruns = a.hole_sample_runs(md['holes'], md['res'])
    assert len(sruns) == 2
    with pytest.raises(ValueError, match='more than one opening'):
        importer.move_ladders_with_their_openings('made_cave_1f', md, lads, moves, warps, sruns, 12, 12, lambda *_: None, set(), [], set(), set(), {'checked': False})


def test_a_ladder_left_without_its_opening_is_named_with_the_reason_in_the_error():
    left = [dict(floor='f', warp=[7, 17], way='down', moved=0.0, why='the moved shape holds no sample of the ground')]
    with pytest.raises(a.LadderOpeningError, match=r'\[7, 17\]: the moved shape holds no sample of the ground'):
        a.check_left_openings('f', left, {'checked': True, 'left': []})


def test_a_moved_opening_that_stands_apart_from_its_old_place_is_the_one_opening_at_the_warp_in_a_made_cave():
    # Seafoam B2F: the opening moved by a tile on a diagonal leaves a gap to the old place (two runs round the warp cell until the old place is read as floor). The old place is floor again, so
    # the runs read after the move must not count it: the warp cell has ONE opening (the moved one), the ladder has not left it, nothing is listed.
    md, lads = _made_cave([(1.0, 1.0)])
    warps = [((2, 2), 'made_cave_b1f')]
    moves, none = a.ladder_moves(lads, warps)
    assert moves == {0: ((2, 2), (1.0, 1.0))} and none == []
    sruns = a.hole_sample_runs(md['holes'], md['res'])
    importer.move_ladders_with_their_openings('made_cave_1f', md, lads, moves, warps, sruns, 12, 12, lambda *_: None, set(), [], set(), set(), {'checked': True, 'left': []})


def test_another_hole_of_the_ground_near_the_warp_is_not_the_ladders_opening_in_a_made_cave():
    # Seafoam B2F (32, 4): the ground has one more hole round the warp cell that no ladder stands in. The moved opening is the run that holds the moved
    # shape; the other hole does not make 'two runs round the warp cell'.
    md, lads = _made_cave([(1.0, 1.0)])
    md['holes'][7][7] = True
    warps = [((2, 2), 'made_cave_b1f')]
    moves, none = a.ladder_moves(lads, warps)
    sruns = a.hole_sample_runs(md['holes'], md['res'])
    importer.move_ladders_with_their_openings('made_cave_1f', md, lads, moves, warps, sruns, 12, 12, lambda *_: None, set(), [], set(), set(), {'checked': True, 'left': []})


def test_a_moved_shape_with_no_sample_of_the_ground_is_listed_with_its_own_reason_in_a_made_cave():
    md, lads = _made_cave([(1.0, 1.0)])
    warps = [((30, 30), 'made_cave_b1f')]
    moves, _ = a.ladder_moves(lads, warps)
    sruns = a.hole_sample_runs(md['holes'], md['res'])
    with pytest.raises(importer.area_rules.LadderOpeningError, match='the moved shape holds no sample of the ground'):
        importer.move_ladders_with_their_openings('made_cave_1f', md, lads, moves, warps, sruns, 12, 12, lambda *_: None, set(), [], set(), set(), {'checked': True, 'left': []})


def _made_floor(opening, feet):
    """A made cave floor of 24 x 24 samples (two to a tile) with the hole samples `opening` and a ladder at each of `feet` (each with its own part)."""
    holes = [[False] * 24 for _ in range(24)]
    for i, j in opening:
        holes[j][i] = True
    md = dict(res=2, holes=holes, root=(3.0, -2.0), shift={}, row={'model': 'made_cave'})
    return md, [dict(centre=f, parts=[dict(key=('ladder', k))]) for k, f in enumerate(feet)]


def test_a_ladder_that_stays_in_its_opening_is_listed_when_another_ladders_opening_lands_beside_it_in_a_made_cave():
    # Ladder 0 stands at its warp cell (1, 1), in its opening (an L of samples). Ladder 1 takes its own opening (the four samples at (16, 16)) to the
    # warp (6, 4): it lands in the cells round ladder 0's warp, apart from its run, so there are two openings round it and none is its own.
    md, lads = _made_floor([(2, 2), (2, 3), (2, 4), (3, 4), (16, 16), (17, 16), (16, 17), (17, 17)], [(1.0, 1.0), (8.0, 8.0)])
    warps = [((1, 1), 'made_cave_b1f'), ((6, 4), 'made_cave_b2f')]
    moves = {0: ((1, 1), (0, 0)), 1: ((6, 4), (-6, -8))}
    sruns = a.hole_sample_runs(md['holes'], md['res'])
    with pytest.raises(importer.area_rules.LadderOpeningError, match=r'\[1, 1\]: no one opening at the warp cell \(2 runs round it\)'):
        importer.move_ladders_with_their_openings('made_cave_1f', md, lads, moves, warps, sruns, 12, 12, lambda *_: None, set(), [], set(), set(), {'checked': True, 'left': []})


def test_a_moved_shape_that_is_not_all_in_the_opening_at_the_warp_is_listed_with_the_count_in_a_made_cave():
    # A C-shaped opening (five samples) moved by (-1.3, +0.05) tiles: the samples whose middle lies in the moved shape are not all in the one run at the warp.
    md, lads = _made_floor([(2, 2), (2, 3), (2, 4), (3, 4), (3, 2)], [(1.0, 1.0)])
    warps = [((7, 2), 'made_cave_b1f')]
    moves = {0: ((7, 2), (-1.3, 0.05))}
    sruns = a.hole_sample_runs(md['holes'], md['res'])
    with pytest.raises(importer.area_rules.LadderOpeningError, match=r'\[7, 2\]: \d+ of \d+ samples of the moved shape are not in the opening at the warp cell'):
        importer.move_ladders_with_their_openings('made_cave_1f', md, lads, moves, warps, sruns, 12, 12, lambda *_: None, set(), [], set(), set(), {'checked': True, 'left': []})
