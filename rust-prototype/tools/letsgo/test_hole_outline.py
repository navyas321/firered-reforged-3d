"""sevii-lawn-holes: a water hole in a made lawn has ONE outline: its corner cells eased, and the lid, the bank face and the bed all take their rim from it."""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402
import hole_outline  # noqa: E402
import stand_in  # noqa: E402
import wet_rules  # noqa: E402
import world_fit  # noqa: E402

# a 3 x 3 pond in a lawn of 7 x 7: its cells (2..4, 2..4)
TILES = ['.' * 7] * 2 + ['..WWW..'] * 3 + ['.' * 7] * 2
LEVEL = -0.5
E = hole_outline.EASE
HOLE = {(x, z) for z in (2, 3, 4) for x in (2, 3, 4)}


def rnd(p):
    return (round(p[0], 3), round(p[1], 3))


def test_a_holes_four_outer_corner_cells_are_eased_and_no_other_cell():
    got = hole_outline.eased_corners(TILES, HOLE)
    assert got == {(2, 2): [(-1, -1)], (4, 2): [(1, -1)], (4, 4): [(1, 1)], (2, 4): [(-1, 1)]}
    assert hole_outline.eased_corners(['...', '.W.', '...'], {(1, 1)}) == {(1, 1): [(-1, -1), (1, -1), (1, 1), (-1, 1)]}


def test_a_corner_beside_a_blocked_cell_or_another_water_cell_is_eased_only_with_land_on_one_side():
    assert hole_outline.eased_corners(['W..', '...'], {(0, 0)}) == {(0, 0): [(1, 1)]}          # the map's edge: only the corner inside the map
    assert hole_outline.eased_corners(['.X.', '.W.', '...'], {(1, 1)}) == {(1, 1): [(-1, -1), (1, -1), (1, 1), (-1, 1)]}      # rock on one side, land on the other
    assert hole_outline.eased_corners(['XX.', 'XW.', 'X..'], {(1, 1)}) == {(1, 1): [(1, -1), (1, 1), (-1, 1)]}     # rock on both sides of a corner: no land, none
    assert hole_outline.eased_corners(['...', '.WW', '...'], {(1, 1), (2, 1)})[(1, 1)] == [(-1, -1), (-1, 1)]     # water beside it


def test_a_hole_walled_by_rock_is_eased_where_land_or_rock_meets_it():
    # a hole like Six Island's: rock round it, land on the west
    rows = ['XXXXXXXXXXXXXXXX', 'XXXXXXX...XXXXXX', 'XXXX...WWWXXXXXX', 'XXXXXXXWWXXXXXXX']
    got = hole_outline.eased_corners(rows, {(7, 2), (8, 2), (9, 2), (7, 3), (8, 3)})
    assert got.get((7, 2)) == [(-1, -1)]                   # land to the west (6, 2) and to the north (7, 1)
    assert hole_outline.eased_corners(['...', 'X.X', 'XWX'], {(1, 2)}) == {(1, 2): [(-1, -1), (1, -1)]}      # land to the north, rock to both sides


def test_the_lid_triangle_beside_rock_takes_the_class_of_the_land_on_its_other_side():
    tiles = ['.X.', '.W.', '...']
    fm = dict(tiles=tiles, behaviors=[0] * 9, cells=[1] * 9)
    got = stand_in.class_quads(fm, lambda x, z: 0.0, eased=hole_outline.eased_corners(tiles, {(1, 1)}))
    assert set(got) == {'grass'} and len([q for q in got['grass'] if q[2] == q[3]]) == 4


def test_the_outline_of_an_eased_cell_cuts_its_corner_across():
    assert hole_outline.cell_outline((5, 5), [(1, 1)]) == [(4.5, 4.5), (5.5, 4.5), (5.5, 5.0), (5.0, 5.5), (4.5, 5.5)]
    assert hole_outline.cell_outline((5, 5)) == [(4.5, 4.5), (5.5, 4.5), (5.5, 5.5), (4.5, 5.5)]


def lid(tiles=TILES):
    fm = dict(tiles=tiles, behaviors=[0] * (len(tiles) * len(tiles[0])), cells=[1] * (len(tiles) * len(tiles[0])))
    return stand_in.class_quads(fm, lambda x, z: 0.0, eased=hole_outline.eased_corners(tiles, HOLE))


def triangles(quads):
    return [q for q in quads if q[2] == q[3]]


def test_the_lid_has_a_triangle_over_each_eased_corner():
    quads = lid()['grass']
    tris = triangles(quads)
    assert len(tris) == 4
    for q in tris:
        assert {(rnd((x, z))) for x, _, z in q[:3]} <= {(1.5, 1.5), (2.0, 1.5), (1.5, 2.0), (4.0, 1.5), (4.5, 1.5), (4.5, 2.0), (4.5, 4.0), (4.5, 4.5), (4.0, 4.5), (1.5, 4.0), (1.5, 4.5), (2.0, 4.5)}


def ring_of(tiles=TILES, cells=HOLE):
    levels = {c: LEVEL for c in cells}
    eased = hole_outline.eased_corners(tiles, cells)
    return wet_rules.bank_faces(tiles, levels, lambda x, z: [0.28], None, ponds=frozenset(cells), eased=eased)


def test_the_bank_ring_of_an_eased_hole_is_whole_with_a_diagonal_face_at_each_corner():
    faces = ring_of()
    diagonals = [f for f in faces if f[5][0] and f[5][1]]
    assert len(diagonals) == 4
    ends = {}
    for a, b, *_ in faces:
        for p in (rnd(a), rnd(b)):
            ends[p] = ends.get(p, 0) + 1
    assert set(ends.values()) == {2}          # every end meets exactly one other face: no gap, nothing doubled
    # 4 sides of 3 cells, each cut short at both ends, plus 4 diagonals
    assert len(faces) == 12 + 4


def bed(tiles=TILES, cells=HOLE):
    eased = hole_outline.eased_corners(tiles, cells)
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'bed.glb')
        hr.write_walk(p, [(c, 'soil05_com') for c in sorted(cells)], {}, [], [[0.0] * 8], 1, flat={c: -0.8 for c in cells}, cuts=eased)
        return [[(round(v[0], 3), round(v[2], 3)) for v in t] for _, t in world_fit.glb_triangles(p)]


def test_the_bed_has_each_eased_corner_cut_off_and_no_more():
    tris = bed()
    pts = {p for t in tris for p in t}
    for k in ((1.5, 1.5), (4.5, 1.5), (4.5, 4.5), (1.5, 4.5)):
        assert k not in pts
    for k in ((1.5, 2.0), (2.0, 1.5), (4.0, 1.5), (4.5, 2.0), (4.5, 4.0), (4.0, 4.5), (2.0, 4.5), (1.5, 4.0)):
        assert k in pts
    area = sum(abs((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])) / 2 for t in tris)
    assert abs(area - (9 - 4 * E * E / 2)) < 1e-6


def test_the_lid_the_bank_and_the_bed_share_one_outline():
    faces = ring_of()
    ring = {rnd(a) for a, *_ in faces} | {rnd(b) for _, b, *_ in faces}
    bed_pts = {p for t in bed() for p in t}
    lid_pts = {rnd((x, z)) for q in triangles(lid()['grass']) for x, _, z in q[:3]}
    cuts = set(ring)
    assert cuts <= bed_pts                                    # the bank's every end is a corner of the bed
    assert {p for p in lid_pts if p not in {(1.5, 1.5), (4.5, 1.5), (4.5, 4.5), (1.5, 4.5)}} <= cuts      # the lid's triangles meet it at the cut points
    # the bed's outer ring is the bank's ring: every bed point on the hole's border is a ring point
    border = {p for p in bed_pts if p[0] in (1.5, 4.5) or p[1] in (1.5, 4.5)}
    assert border == {p for p in ring if p[0] in (1.5, 4.5) or p[1] in (1.5, 4.5)}


def test_only_a_made_lawn_is_eased_never_a_cave_nor_a_map_of_the_donors_ground():
    assert wet_rules.eased_of({'sevii': {'donor': 'x'}}, TILES, HOLE)
    assert wet_rules.eased_of({'sevii': {'donor': 'x'}, 'cave': True}, TILES, HOLE) is None
    assert wet_rules.eased_of({}, TILES, HOLE) is None
