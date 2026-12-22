"""vp-ground-cut (rule D of FB\\design\\VP-GROUND-DESIGN.md): moved ground is cut exactly at the outline of the marked samples, a wall goes or stays
with its top, a blocked cell keeps its ground. The windows are the design's section 4 (a Route 22 / Viridian ground triangle a tile wide, a hill's
top at 5.00 and its wall)."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import ground_cut  # noqa: E402
import terrain  # noqa: E402

RES = 4
TRI = [(31.4, 7.1), (32.4, 7.1), (31.4, 8.1)]            # one ground triangle of the real size (Viridian: x 31.4..32.4, z 7.1..8.1)


def mark_of(width, height, on):
    return [[on(i, j) for i in range(width * RES)] for j in range(height * RES)]


def corners(piece):
    return [(sum(w * c[0] for w, c in zip(ws, TRI)), sum(w * c[1] for w, c in zip(ws, TRI))) for ws in piece]


def poly_area(p):
    return abs(sum(p[k][0] * p[(k + 1) % len(p)][1] - p[(k + 1) % len(p)][0] * p[k][1] for k in range(len(p)))) / 2


def test_the_cut_is_exact_along_the_outline_of_the_mark():
    # marked samples: x under 32.0 (sample i <= 129), z over the triangle's rows
    mark = mark_of(40, 12, lambda i, j: i <= 129 and 28 <= j <= 36)
    squares = [(float(a), float(b), float(c), float(d)) for a, b, c, d in ground_cut.mark_squares(mark, RES)]
    pieces, changed = gf2glb.cut_outside_squares(TRI, squares)
    assert changed
    kept = sum(poly_area(corners(p)) for p in pieces)
    whole = 0.5
    cut = 0.5 - 0.08                                       # the part with x < 32.0: all but the legs-0.4 triangle at the far corner
    assert kept + cut == pytest.approx(whole, abs=1e-9) and kept == pytest.approx(0.08, abs=1e-9), kept
    for p in pieces:
        for x, z in corners(p):
            assert x >= 32.0 - 1e-9, "no kept vertex lies inside the mark: %s" % ((x, z),)


def test_the_holes_are_the_marked_samples_and_no_other():
    mark = mark_of(40, 12, lambda i, j: 126 <= i <= 129 and 30 <= j <= 33)
    holes = ground_cut.holes_of_mark(mark)
    assert holes == mark and holes is not mark
    assert sum(sum(r) for r in holes) == 16, "the 16 marked samples, not the ones under a whole one-tile triangle"


def hill():
    """A hill's top at 5.00 over x 31..32 (two triangles), its wall down the top's west edge (x = 31) to the town at 3.50, and the lower ground."""
    top = [[(31, 5, 7), (32, 5, 7), (31, 5, 8)], [(32, 5, 7), (32, 5, 8), (31, 5, 8)]]
    wall = [[(31, 5, 7), (31, 5, 8), (31, 3.5, 7)], [(31, 5, 8), (31, 3.5, 8), (31, 3.5, 7)]]
    low = [[(30, 3.5, 7), (31, 3.5, 7), (30, 3.5, 8)], [(31, 3.5, 7), (31, 3.5, 8), (30, 3.5, 8)]]
    return top + wall + low


def covered_by(squares):
    def inside(x, z):
        return any(x0 <= x <= x1 and z0 <= z <= z1 for x0, x1, z0, z1 in squares)
    return lambda tri: all(inside(p[0], p[2]) for p in tri)


def test_a_wall_goes_with_its_top_and_stays_with_it():
    tris = hill()
    # the mark under the wall only (x 30.5 .. 31.25): the top stays, so the wall stays: neither is left alone
    under_wall = mark_of(40, 12, lambda i, j: 122 <= i <= 125 and 26 <= j <= 34)
    sq = [tuple(map(float, s)) for s in ground_cut.mark_squares(under_wall, RES)]
    assert ground_cut.walls_that_go(tris, covered_by(sq)) == set()
    # the mark under the top (x 30.5 .. 32.5): the top is cut away whole, so the wall goes with it
    under_top = mark_of(40, 12, lambda i, j: 122 <= i <= 131 and 26 <= j <= 34)
    sq = [tuple(map(float, s)) for s in ground_cut.mark_squares(under_top, RES)]
    gone = ground_cut.walls_that_go(tris, covered_by(sq))
    assert gone == {2, 3}, gone
    for t in tris[:2]:                                     # and the top is cut to nothing by the same outline
        xz = [(p[0], p[2]) for p in t]
        pieces, changed = gf2glb.cut_outside_squares(xz, sq)
        assert changed and sum(poly_area([tuple(sum(w * c[k] for w, c in zip(ws, xz)) for k in (0, 1)) for ws in piece]) for piece in pieces) == pytest.approx(0, abs=1e-9)
    # the lower ground is no wall: whatever the mark, it is not in the answer
    assert not ({4, 5} & gone)


def test_a_wall_with_no_top_under_it_is_not_judged_by_its_own_place():
    # a wall alone (nothing flat meets it): it stays, whatever the mark under it
    wall = hill()[2:4]
    everything = mark_of(40, 12, lambda i, j: True)
    sq = [tuple(map(float, s)) for s in ground_cut.mark_squares(everything, RES)]
    assert ground_cut.walls_that_go(wall, covered_by(sq)) == set()


def test_a_blocked_cell_keeps_its_ground():
    # cell (10, 10) is walked and moved; the mark is one sample wider, into the blocked cell (11, 10) beside it
    moved = mark_of(16, 16, lambda i, j: 40 <= i <= 44 and 40 <= j <= 43)       # the sample columns 40..43 are cell 10, 44 is cell 11's first
    walked = lambda cx, cz: (cx, cz) == (10, 10)
    mark = ground_cut.walk_only(moved, RES, walked)
    assert not any(on for row in mark for i, on in enumerate(row) if i // RES == 11), "no sample of the blocked cell is marked: none is a hole"
    assert all(mark[j][i] for j in range(40, 44) for i in range(40, 44)), "the walked cell's own samples stay marked"
    assert sum(sum(r) for r in ground_cut.holes_of_mark(mark)) == 16
    # no triangle of the blocked cell is cut: a tile-wide triangle over cell (11, 10) (x 10.6 .. 11.4)
    sq = [tuple(map(float, s)) for s in ground_cut.mark_squares(mark, RES)]
    pieces, changed = gf2glb.cut_outside_squares([(10.6, 9.6), (11.4, 9.6), (10.6, 10.4)], sq)
    assert not changed, 'the blocked cell is not cut'


def test_things_are_not_ground_so_the_cut_does_not_take_them():
    # the cut is made on ground materials only (the scene pass's `cut_ground`): a tree, a hedge and a fence are none
    for name in ("tree001_newsha1|tree19_01_com__tree19_02_com__tree", "tree06_01|tree06_01", "roadfence01_com|roadfence01_com"):
        assert not terrain.is_ground(name, False), name


def test_the_setup_row_names_the_38_maps_that_stand_on_lets_gos_ground():
    # VP-GROUND-DESIGN section 4/5: the rule holds on every map on Let's Go's ground, and each of the 38 has redrawn ground on walked cells in 1.2.1
    here = os.path.dirname(os.path.abspath(__file__))
    path = os.path.join(here, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'moved-ground-is-cut-at-its-outline.json')
    import json
    row = json.load(open(path, encoding='utf-8'))
    listed = ("celadon cerulean cinnabar_island fuchsia indigo_plateau lavender pallet pewter route3 route4 route6 route7 route9 route10 route11 route12 "
              "route13 route14 route15 route16 route17 route18 route20 route21_north route21_south route22 route23 route24 route25 safari_zone_center "
              "safari_zone_east safari_zone_north safari_zone_west saffron saffron_connection vermilion viridian viridian_forest").split()
    assert row['id'] == 'moved-ground-is-cut-at-its-outline'
    assert len(listed) == 38 and sorted(row['areas']) == sorted(listed)


def test_a_layer_past_the_edge_goes_with_the_ground_that_carried_it():
    # Route 22's north-east corner: the hill inside the map was pulled down and cut (marked); its layers at 5.5, 6.5, 7.5 stand just past the north edge
    w, h = 48, 16
    grid = [[4.5] * (w * RES) for _ in range(h * RES)]
    mark = mark_of(w, h, lambda i, j: 172 <= i <= 187 and j <= 12)          # x 42.5 .. 46.5, z -0.5 .. 2.75
    for y in (5.5, 6.5, 7.5):
        assert ground_cut.layer_past_edge_goes(mark, grid, RES, w, h, 44.0, -1.2, y), y
    assert not ground_cut.layer_past_edge_goes(mark, grid, RES, w, h, 44.0, -1.2, 4.6), "a layer on the level of the ground it stands on stays"
    assert not ground_cut.layer_past_edge_goes(mark, grid, RES, w, h, 30.0, -1.2, 6.5), "over an edge sample that is not marked it stays"
    assert not ground_cut.layer_past_edge_goes(mark, grid, RES, w, h, 44.0, 1.0, 6.5), "inside the map is judged by the cut, not here"


def test_a_grass_card_goes_whole_with_the_ground_it_stands_on_and_is_never_left_as_a_sliver():
    # card-with-its-ground: a card (a tuft laid on the lawn) over the mark goes whole by its middle, as an encounter grass goes by its cell; a card cut along the
    # mark's outline left a strip a fifth of a tile wide: a loose card beside the hedge (Route 16's lawn edge). Squares: x under 32.0.
    mark = mark_of(40, 12, lambda i, j: i <= 129 and 28 <= j <= 36)
    squares = [(float(a), float(b), float(c), float(d)) for a, b, c, d in ground_cut.mark_squares(mark, RES)]
    across = [(31.8, 7.2), (32.4, 7.2), (31.8, 7.8)]          # reaches over the edge x = 32.0, its middle (32.0) is on it
    over = [(31.0, 7.2), (31.8, 7.2), (31.0, 7.8)]            # wholly over the mark
    clear = [(33.0, 7.2), (33.5, 7.2), (33.0, 7.8)]           # wholly past it
    mid_in = [(31.6, 7.2), (32.2, 7.2), (31.6, 7.8)]          # middle at x 31.8: inside
    mid_out = [(32.0, 7.2), (32.6, 7.2), (32.0, 7.8)]         # middle at x 32.2: outside, its edge on the outline
    assert gf2glb.card_cut(over, squares) == ([], True)
    assert gf2glb.card_cut(mid_in, squares) == ([], True), "a card whose middle is over the mark goes whole, not cut to a sliver"
    assert gf2glb.card_cut(clear, squares) == ([[(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)]], False)
    pieces, changed = gf2glb.card_cut(mid_out, squares)
    assert not changed and len(pieces) == 1, "a card whose middle is past the mark stays whole"
    assert gf2glb.card_cut(across, squares)[1] is not None


def test_a_card_of_two_triangles_is_judged_once_and_never_cut_along_its_diagonal():
    # card-with-its-ground: one tuft of two triangles sharing its diagonal; their own middles lie on either side of the mark's edge (x 32.0), the card's
    # middle (all four corners) at x 32.0 + 0.1: the whole card stays; moved over, the whole card goes.
    mark = mark_of(40, 12, lambda i, j: i <= 129 and 28 <= j <= 36)
    squares = [(float(a), float(b), float(c), float(d)) for a, b, c, d in ground_cut.mark_squares(mark, RES)]
    def card(x0):
        pts = {0: (x0, 7.3), 1: (x0 + 0.6, 7.3), 2: (x0 + 0.6, 7.9), 3: (x0, 7.9)}
        return [(0, 1, 2), (0, 2, 3)], pts
    for x0, goes in ((31.75, False), (31.2, True)):
        tris, pts = card(x0)
        mids = gf2glb.card_middles(tris, lambda v: pts[v])
        assert mids[0] == mids[1], "both triangles take the card's one middle"
        assert mids[0][0] == pytest.approx(x0 + 0.3)
        out = [gf2glb.card_cut([pts[v] for v in t], squares, m) for t, m in zip(tris, mids)]
        assert out[0][1] == out[1][1] == goes, (x0, out)
    tris, pts = card(31.75)
    own = [gf2glb.card_cut([pts[v] for v in t], squares)[1] for t in tris]
    assert own[0] != own[1], "judged by its own middle each, the two triangles of this card part (the fault)"
