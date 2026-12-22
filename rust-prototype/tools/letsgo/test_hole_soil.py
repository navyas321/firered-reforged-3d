"""hole-picture: where the importer cuts the model's ground and the game draws a hole's sample, the game wears what the model's own ground showed there: the soil
weight (the vertex colour's red channel, as the soil layer reads it) at the sample's middle, 0 (lawn) to 9 (whole dirt), and nothing where the model had no ground.
The models are built in the mesh form gf2glb.decode_vertices reads (as test_stood_on_ground does), with a colour attribute (type 7)."""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import terrain  # noqa: E402

GRASS = 'greenblend01_com'
ROOF = 'roof02_01_area03'
RES = 4
ROOT = (0.0, 0.0, 1.0)


def model(quads):
    """quads: [(material, x0, x1, weight at x0, weight at x1, y)] over z -0.5..0.5 (one cell tall), facing up; each is two triangles."""
    pts, polys, mats = [], [], []
    for k, (name, x0, x1, w0, w1, y) in enumerate(quads):
        base = len(pts)
        pts += [(x0, y, -0.5, w0), (x0, y, 0.5, w0), (x1, y, -0.5, w1), (x1, y, 0.5, w1)]
        polys.append(dict(material=k, faces=[base + i for i in (0, 1, 2, 2, 1, 3)]))
        mats.append(dict(name=name))
    data = b''.join(struct.pack('<3f4B', x, yy, z, int(round(w * 255)), 0, 0, 255) for x, yy, z, w in pts)
    mesh = dict(attrs=[dict(type=0, fmt=0, count=3), dict(type=7, fmt=3, count=4)], data=data, polys=polys)
    return dict(groups=[dict(mesh=0, bone=0)], meshes=[mesh], materials=mats, bones=[dict(name='x', parent=-1)])


def weights(quads, **kw):
    return terrain.soil_weights(model(quads), ROOT, 3, 1, RES, **kw)


def column(w, i):
    return [row[i] for row in w]


def test_a_lawn_sample_is_0_and_a_dirt_sample_is_9():
    w = weights([(GRASS, -0.5, 0.5, 0.18, 0.18, 0.0), (GRASS, 0.5, 2.5, 1.0, 1.0, 0.0)])
    assert set(column(w, 0)) == {2}, w          # 0.18 * 9 = 1.6: the lawn's weight, never dirt
    assert set(column(w, 3)) == {2}
    assert set(column(w, 5)) == {9} and set(column(w, 11)) == {9}


def test_a_sample_the_model_has_no_ground_on_has_none():
    w = weights([(GRASS, -0.5, 0.5, 1.0, 1.0, 0.0)])
    assert set(column(w, 0)) == {9}
    assert set(column(w, 8)) == {None}


def test_the_weight_is_blended_across_a_triangle():
    w = weights([(GRASS, -0.5, 2.5, 0.0, 1.0, 0.0)])
    row = w[0]
    assert row[0] < row[6] < row[11], row       # rises along the quad
    assert row[0] == 0 and row[11] == 9


def test_a_roof_is_no_ground_and_the_higher_surface_wins():
    w = weights([(ROOF, -0.5, 2.5, 1.0, 1.0, 3.0)])
    assert all(v is None for row in w for v in row)
    w = weights([(GRASS, -0.5, 2.5, 1.0, 1.0, 0.0), (GRASS, -0.5, 2.5, 0.0, 0.0, 0.5)])
    assert set(column(w, 4)) == {0}, w          # the upper surface covers the lower


def test_a_hole_sample_wears_the_first_models_weight_and_none_where_no_model_had_ground():
    import ground_cut
    holes = [[True, True, False, True]]
    g1 = [[9, None, 5, None]]
    g2 = [[1, 3, 2, None]]
    rows = ground_cut.hole_soil_rows(holes, [g1, g2], 1, [lambda x, z: True, lambda x, z: True])
    assert rows == ['935.'], rows          # sample 0 the first model's 9, sample 1 the second's 3, sample 2 is kept beside a hole and wears its model's 5 (lime-squares), sample 3 no ground
    # a model's weight past its seam does not count
    rows = ground_cut.hole_soil_rows(holes, [g1, g2], 1, [lambda x, z: x > 0.9, lambda x, z: True])
    assert rows == ['135.'], rows
    assert ground_cut.hole_soil_rows([[False]], [[[9]]], 1, [lambda x, z: True]) is None


def test_an_unmarked_sample_of_a_marked_hole_wears_its_nearest_weight_and_a_hole_alone_stays_to_the_cell():
    import ground_cut
    holes = [[True, True, True, True, False, True]]      # a hole of four samples, a gap, a hole of one
    grid = [[9, None, None, 2, None, None]]
    rows = ground_cut.hole_soil_rows(holes, [grid], 1, [lambda x, z: True])
    assert rows == ['9922..'], rows      # the two between wear their nearer marked neighbour; the gap is no hole and the lone sample has no weight in its own hole


def test_a_hole_rim_meets_the_models_edge_and_eases_down_to_the_walked_height():
    import ground_cut
    holes = [[False] + [True] * 6 + [False]]      # one row: a hole of six samples between two that are no hole
    over = [[None, 0.32, 0.30, 0.30, 0.30, 0.30, 0.32, None]]
    rows = ground_cut.hole_rim_rows(holes, over)
    # the two rim samples stand 0.32 over, each next one 0.125 lower, the middle two 0.07 over
    assert rows == ['.' + chr(48 + 32) + chr(48 + 20) + chr(48 + 7) + chr(48 + 7) + chr(48 + 20) + chr(48 + 32) + '.'], rows


def test_a_rim_within_near_or_over_most_or_with_no_model_ground_is_drawn_at_the_walked_height():
    import ground_cut
    holes = [[False, True, True, False]]
    assert ground_cut.hole_rim_rows(holes, [[None, 0.1, 0.1, None]]) is None       # within 0.125: freed whole by near_holes, not a pit
    assert ground_cut.hole_rim_rows(holes, [[None, 0.9, 0.9, None]]) is None       # a wall of the model's, not a pit
    assert ground_cut.hole_rim_rows(holes, [[None, None, None, None]]) is None


def _v(rows):
    return [None if c == '.' else (ord(c) - 48) * 0.01 for c in rows[0]]


def test_a_ring_sample_carries_the_models_height():
    import ground_cut
    rows = ground_cut.hole_rim_rows([[False, True, True, False]], [[0.06, None, None, 0.06]])
    assert rows == ['6..6'], rows


def test_a_ring_sample_under_the_walk_is_zero_and_far_off_is_none():
    import ground_cut
    holes = [[False, True, True, False]]
    assert ground_cut.hole_rim_rows(holes, [[-0.04, None, None, -0.04]]) == ['0..0']
    for o in (-0.2, 0.6, None):
        assert ground_cut.hole_rim_rows(holes, [[o, None, None, o]]) is None, o


def test_a_cells_middle_never_rises_over_near_and_an_outer_sample_over_a_quarter():
    import ground_cut
    holes = [[False, False, False, True, True, True, True, True]]      # cell 0 is blocked (samples 0-3), cell 1 is walked (4-7); res 4
    over = [[None, None, None, 0.5, None, None, None, None]]
    rows = ground_cut.hole_rim_rows(holes, over, (), 4, lambda c: c == (1, 0))
    v = [x or 0.0 for x in _v(rows)]
    assert [round(x, 2) for x in v[3:7]] == [0.5, 0.25, 0.12, 0.0], v      # a bank on the blocked cell stays whole; on the walked one 0.25, 0.125, 0, 0


def test_one_blocked_side_does_not_shut_the_hole():
    import ground_cut
    holes = [[False] + [True] * 6 + [False]]
    over = [[0.3, 0.3, None, None, None, None, 0.3, 0.3]]
    rows = ground_cut.hole_rim_rows(holes, over, {(7, 0)})      # paving beside the last ring sample: it and the sample beside it get nothing
    assert rows[0][1] != '.' and rows[0][0] != '.', rows
    assert rows[0][6] == '.' and rows[0][7] == '.', rows


def test_a_ledge_a_stairs_cell_and_water_get_no_ring():
    import ground_cut
    holes = [[False, True, True, False]]
    assert ground_cut.hole_rim_rows(holes, [[0.05, None, None, 0.05]], {(0, 0), (3, 0)}) is None


def test_the_walked_height_is_not_written():
    import ground_cut
    holes = [[False, True, True, False]]
    over = [[0.06, 0.3, 0.3, 0.06]]
    before = [list(r) for r in over], [list(r) for r in holes]
    ground_cut.hole_rim_rows(holes, over)
    assert ([list(r) for r in over], [list(r) for r in holes]) == before


def test_the_ring_round_a_hole_in_dirt_is_dirt_to_the_end_of_the_step():
    """lime-squares (Route 4's wedge): a hole of one sample in the middle of dirt. The eight kept samples round it wear the dirt too, a sample further out wears none;
    a hole with no weight of its own is still left to its cell though the ring round it has one."""
    import ground_cut
    holes = [[x == 2 and z == 2 for x in range(5)] for z in range(5)]
    rows = ground_cut.hole_soil_rows(holes, [[[9] * 5 for _ in range(5)]], 1, [lambda x, z: True])
    assert rows == ['.....', '.999.', '.999.', '.999.', '.....'], rows
    bare = [[None if x == 2 and z == 2 else 9 for x in range(5)] for z in range(5)]
    rows = ground_cut.hole_soil_rows(holes, [bare], 1, [lambda x, z: True])
    assert rows == ['.....', '.999.', '.9.9.', '.999.', '.....'], rows


def test_a_hole_takes_the_weight_of_the_ground_it_touches_and_its_own_a_tile_in():
    # Route 16's join: lawn (0) beside a sandy hole (6)
    import ground_cut
    holes = [[False] + [True] * 6]
    rows = ground_cut.hole_soil_rows(holes, [[[0, 6, 6, 6, 6, 6, 6]]], 4, [lambda x, z: True])
    assert rows == ['0235666'], rows
