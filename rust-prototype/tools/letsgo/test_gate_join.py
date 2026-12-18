"""BUG-70e70b97 (design ROUTE16-GATE-REVIEW, G1-G6): the mirror join's rules, on stubs."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gate_join as J
import scene_ground as G
from test_cut_over_cells import made_building

REC = object()


def door(opening, cx, cz):
    return dict(opening=opening, centre=(cx, cz))


def fm_of(rows, warps=(), signs=(), npcs=()):
    return dict(tiles=rows, warps=[dict(at=w) for w in warps], signs=[dict(at=s) for s in signs], npcs=[dict(at=n) for n in npcs])


# FireRed's Route 16 gate row (x 18..30): a sealed row (22..25) between two blocked cells, doors at (20, 13) and (27, 13)
ROWS = ['....X.........', '.XXXXXXXXXXX..', '...X....X.....', '.XXXXXXXXXXX..', '..............']


def test_g1_opposite_doors_of_one_model_whose_centres_agree():
    a, b = (REC, door('left', 23.275, 10.75)), (REC, door('right', 25.725, 10.75))
    assert J.twin_doors(a, b)
    assert not J.twin_doors(a, (REC, door('right', 25.725, 11.0))), 'centres 0.25 apart across the door axis'
    assert not J.twin_doors(a, (REC, door('left', 25.725, 10.75))), 'both open the same way'
    assert not J.twin_doors(a, (object(), door('right', 25.725, 10.75))), 'another model'
    assert not J.twin_doors(a, a), 'a door is not its own twin'


def test_g2_a_sealed_row_between_the_entries_is_free_but_not_with_a_warp_sign_or_person_on_it_or_at_a_map_edge():
    fm = fm_of(ROWS)
    cells_a, cells_b = [(0, 2)], [(13, 2)]
    got = J.sealed_cells(fm, cells_a, cells_b)
    assert got == [(4, 2), (5, 2), (6, 2), (7, 2)], got
    for kw in (dict(warps=[(5, 2)]), dict(signs=[(5, 2)]), dict(npcs=[(5, 2)])):
        assert not J.sealed_cells(fm_of(ROWS, **kw), cells_a, cells_b), kw


def test_g2_a_component_that_leaves_the_box_is_not_sealed():
    rows = ['..............', '.XXXXXXXXXXX..', '...X....X.....', '.XXXX.XXXXXX..', '..............']      # (5, 3) opens the row to row 4
    assert not [c for c in J.sealed_cells(fm_of(rows), [(0, 2)], [(13, 2)]) if c[1] == 2]


def test_g3_one_fit_only_when_scale_and_axes_agree_nothing_is_covered_and_the_floor_is_no_steeper_than_the_ground():
    pa = dict(scale=0.85, axis=(1.0, 0.9), dy=0.274, cells=[])
    pb = dict(pa, dy=0.275)
    fit = J.common_fit(pa, pb, (20.5, 13.0), (26.5, 13.0), 0)
    assert abs(fit['mid'] - 0.2745) < 1e-9 and abs(fit['slope'] - 0.001 / 6) < 1e-9, fit
    # the upper gate: lifts 0.027 apart
    assert abs(J.common_fit(dict(pa, dy=-0.154), dict(pb, dy=-0.127), (20.5, 6.0), (26.5, 6.0), 0)['slope'] - 0.027 / 6) < 1e-9
    # Route 18's two gates: lifts 0.745 apart over 6 tiles, a slope of 0.124 per tile: one floor that follows the ground
    r18 = J.common_fit(dict(pa, dy=-0.6), dict(pb, dy=0.145), (41.5, 9.0), (47.5, 9.0), 0)
    assert abs(r18['slope'] - 0.745 / 6) < 1e-9 and abs(r18['mid'] - (-0.2275)) < 1e-9, r18
    assert J.common_fit(dict(pa, dy=-1.0), dict(pb, dy=0.145), (41.5, 9.0), (47.5, 9.0), 0) is None, 'a floor steeper than 0.15 a tile is no fit'
    # the other way round along the axis: the slope keeps its sign along the axis
    assert J.common_fit(dict(pb, dy=0.145), dict(pa, dy=-0.6), (47.5, 9.0), (41.5, 9.0), 0)['slope'] == r18['slope']
    assert J.common_fit(pa, dict(pb, scale=0.8), (0, 0), (6, 0), 0) is None and J.common_fit(pa, dict(pb, axis=(0.9, 1.0)), (0, 0), (6, 0), 0) is None
    assert J.common_fit(pa, dict(pb, cells=[(20, 12)]), (0, 0), (6, 0), 0) is None and J.common_fit(pa, None, (0, 0), (6, 0), 0) is None
    assert J.common_fit(pa, dict(pb, cut=((20, 12),)), (0, 0), (6, 0), 0) is None, 'a copy cut by pieces is no clean fit'
    assert J.common_fit(pa, pb, (3, 0), (3, 5), 0) is None, 'two faces on one line along the axis: no run'


def test_g1_two_models_that_are_one_building_are_twins_too():
    ra, rb = object(), object()
    ext_a, ext_b = ((39.24, 44.76), (7.51, 12.49)), ((45.74, 51.26), (6.51, 11.49))      # Route 18's two gates: same size, each in its own area model
    a, b = (ra, door('left', 40.77, 10.0)), (rb, door('right', 49.73, 9.0))
    assert J.twin_doors(a, b, ext_a, ext_b)
    assert not J.twin_doors(a, b), 'two models and no extents: not twins'
    assert not J.twin_doors(a, b, ext_a, ((45.74, 52.0), (6.51, 11.49))), 'another size'
    assert not J.twin_doors(a, (rb, door('right', 49.73, 9.5)), ext_a, ext_b), 'the centres are not at the same place of their buildings'
    assert J.extent([dict(tris=[('m', ((1.0, 0.0, 2.0), (3.0, 1.0, 5.0), (2.0, 0.0, 4.0)))])]) == ((1.0, 3.0), (2.0, 5.0))


def test_g4_the_plane_is_half_way_between_the_door_faces_and_each_half_keeps_its_own_side():
    plane, keeps = J.plane_of((20.5, 13.0), (26.5, 13.0), 0)
    assert plane == 23.5 and keeps == ('low', 'high')
    assert J.plane_of((26.5, 13.0), (20.5, 13.0), 0) == (23.5, ('high', 'low'))
    assert J.cell_kept((23, 13), 0, 23.5, 'low') and not J.cell_kept((24, 13), 0, 23.5, 'low')
    assert J.cell_kept((24, 13), 0, 23.5, 'high') and not J.cell_kept((23, 13), 0, 23.5, 'high')
    assert J.cell_kept((23, 13), 0, 23.0, 'low') and J.cell_kept((23, 13), 0, 23.0, 'high'), 'a plane through a cell: both halves have it'


# a symmetric gate: a wall in the plane z = 0, x 0..4, 3 high, and a roof strip over it (x -0.5..4.5, y 3)
def gate(at):
    wall = [[(0, 0, 0), (4, 0, 0), (4, 3, 0)], [(0, 0, 0), (4, 3, 0), (0, 3, 0)]]
    roof = [[(-0.5, 3, -1), (4.5, 3, -1), (4.5, 3, 1)], [(-0.5, 3, -1), (4.5, 3, 1), (-0.5, 3, 1)]]
    return made_building([[(v[0] + at[0], v[1], v[2] + at[1]) for v in t] for t in wall + roof], at=at)


def test_g4_g6_two_halves_of_a_symmetric_gate_meet_edge_to_edge():
    a, b = gate((0.0, 0.0)), gate((2.0, 0.0))      # door faces at x 0 and x 6: the plane is x 3
    ta, tb = G.world_tris(a), G.world_tris(b)
    assert G.mirror_match(ta, tb, 0, 3.0) >= J.MIRROR_SHARE
    G.clip_at_plane(a, 0, 3.0, 'low')
    G.clip_at_plane(b, 0, 3.0, 'high')
    ta, tb = G.world_tris(a), G.world_tris(b)
    assert max(v[0] for t in ta for v in t) <= 3.0 + 1e-4 and min(v[0] for t in tb for v in t) >= 3.0 - 1e-4
    ok, n = G.seam_matches(G.open_edges_on_plane(ta, 0, 3.0), G.open_edges_on_plane(tb, 0, 3.0), J.SEAM_TOL)
    assert n > 0 and ok == n, (ok, n)


def test_g6_a_gate_that_is_not_symmetric_or_a_seam_that_does_not_meet_is_refused():
    a = gate((0.0, 0.0))
    lopsided = made_building([[(2, 0, 0), (6, 0, 0), (6, 3, 0)], [(2, 0, 0), (6, 3, 0), (2, 3, 0)]], at=(2.0, 0.0))      # no roof
    assert G.mirror_match(G.world_tris(a), G.world_tris(lopsided), 0, 3.0) < J.MIRROR_SHARE
    b = gate((2.0, 0.0))
    higher = made_building([[(2, 0, 0), (6, 0, 0), (6, 3.5, 0)], [(2, 0, 0), (6, 3.5, 0), (2, 3.5, 0)]], at=(2.0, 0.0))
    G.clip_at_plane(a, 0, 3.0, 'low')
    G.clip_at_plane(higher, 0, 3.0, 'high')
    ok, n = G.seam_matches(G.open_edges_on_plane(G.world_tris(a), 0, 3.0), G.open_edges_on_plane(G.world_tris(higher), 0, 3.0), J.SEAM_TOL)
    assert ok < n, 'a wall 0.5 higher than its twin leaves the seam open'
    assert b


def test_a_part_with_nothing_left_keeps_a_triangle_without_area_and_the_file_reads_again():
    a = gate((0.0, 0.0))
    before, after = G.clip_at_plane(a, 0, -10.0, 'high')      # the plane is under the whole building: everything stays
    assert before == after
    G.clip_at_plane(a, 0, -10.0, 'low')      # nothing on the low side: one degenerate triangle per part
    assert all(G.scene_fit._area([list(v) for v in t]) < 1e-9 for t in G.world_tris(a))


def test_a_slope_shears_a_half_about_the_plane_and_leaves_the_plane_where_it_is():
    a = gate((0.0, 0.0))
    before = G.world_tris(a)
    G.shear_y(a, 0, 3.0, 0.1)
    after = G.world_tris(a)
    for tb, ta in zip(before, after):
        for vb, va in zip(tb, ta):
            assert abs(va[1] - (vb[1] + 0.1 * (vb[0] - 3.0))) < 1e-4 and abs(va[0] - vb[0]) < 1e-5
    G.shear_y(a, 0, 3.0, 0.0)      # no slope: the file is left as it is
    b = gate((2.0, 0.0))
    G.shear_y(b, 0, 3.0, 0.1)
    G.shear_y(a, 0, 3.0, -0.1)      # (a was sheared +0.1 above: back to flat)
    G.clip_at_plane(a, 0, 3.0, 'low')
    G.clip_at_plane(b, 0, 3.0, 'high')
    ok, n = G.seam_matches(G.open_edges_on_plane(G.world_tris(a), 0, 3.0), G.open_edges_on_plane(G.world_tris(b), 0, 3.0), J.SEAM_TOL)
    assert n > 0 and ok == n, 'both halves have their plane edge at the plane lift: the seam meets whatever the slope'


def test_vertical_doors_use_the_z_of_the_faces():
    """A gate whose doors face along z (AXIS 'up'/'down' = 2): the faces are (x, z) pairs, so the plane is read at index 1 (Route 12's road012_3_00 doorway
    crashed with an IndexError on face[2])."""
    assert J.AXIS['down'] == 2
    plane, keeps = J.plane_of((10.0, 20.5), (10.0, 26.5), 2)
    assert plane == 23.5 and keeps == ('low', 'high')
    assert J.plane_of((10.0, 26.5), (10.0, 20.5), 2) == (23.5, ('high', 'low'))
    pa = dict(scale=0.85, axis=(1.0, 0.9), dy=0.274, cells=[])
    pb = dict(pa, dy=0.4)
    assert J.common_fit(pa, pb, (10.0, 20.5), (10.0, 26.5), 2)['slope'] > 0


def test_only_gates_are_joined():
    assert J.gate_pair(dict(kind='gate'), dict(kind='gate'))
    assert not J.gate_pair(dict(kind='house'), dict(kind='house')), 'two houses of one model facing each other are no gatehouse'
    assert not J.gate_pair(dict(kind='gate'), dict(kind='house'))


def test_route16_lower_gate_halves_that_stop_short_are_stretched_to_the_plane_but_never_over_15_percent():
    # BUG-70e70b97: Route 16's lower gate (one model, doors 1.66 apart; FireRed's faces 20.5 and 26.5, the plane 23.5): west half ends at 23.19, east
    # half starts at 23.81, each 0.31 short. On today's rule both halves stop short and the join is refused; the stretch (about each half's own door
    # face) takes each to the plane, by 1.12, and a half that would need more than D-595's 15% keeps today's outcome.
    plane = J.plane_of((20.5, 13.0), (26.5, 13.0), 0)[0]
    assert plane == 23.5
    west = J.stretch_needed(20.5, 23.19, plane, 'low')
    east = J.stretch_needed(26.5, 23.81, plane, 'high')
    assert west is not None and abs(west - east) < 1e-9 and 1.11 < west < 1.13
    assert 20.5 + (23.19 - 20.5) * west > plane and 26.5 - (26.5 - 23.81) * east < plane, 'each stretched half reaches past the plane'
    assert J.stretch_needed(20.5, 22.5, plane, 'low') is None, 'needs 1.5: over the 15% bound: not joined'
    assert J.stretch_needed(20.5, 24.0, plane, 'low') == 1.0, 'a half that reaches the plane is not stretched'
    assert J.STRETCH_MAX == 1.15


def test_mirror_reflects_a_building_in_the_plane_and_keeps_its_faces_outward():
    a = gate((0.0, 0.0))
    before = G.world_tris(a)
    G.mirror_glb(a, 0, 3.0)
    after = G.world_tris(a)
    assert len(before) == len(after)
    for tb, ta in zip(before, after):
        # each triangle's vertices are the reflected ones, the winding reversed (vertex 1 and 2 swap)
        want = [(6.0 - v[0], v[1], v[2]) for v in (tb[0], tb[2], tb[1])]
        for vw, va in zip(want, ta):
            assert all(abs(p - q) < 1e-4 for p, q in zip(vw, va)), (vw, va)
    G.mirror_glb(a, 0, 3.0)      # twice: back where it was
    for tb, ta in zip(before, G.world_tris(a)):
        assert all(abs(p - q) < 1e-4 for vb, va in zip(tb, ta) for p, q in zip(vb, va))


def test_g1_one_door_used_from_both_ends_joins_only_when_asked_and_cells_mirror_in_the_plane():
    d = door('left', 20.98, 13.0)
    assert not J.twin_doors((REC, d), (REC, d)), 'one door is not two doors, as before'
    assert J.twin_doors((REC, d), (REC, d), one_door_both_ends=True)
    assert J.mirror_cell((20, 13), 0, 23.5) == (27, 13) and J.mirror_cell((20, 13), 2, 13.5) == (20, 14)


def test_the_parts_of_a_mirrored_placement_land_on_the_reflected_world_points():
    import import_letsgo_field as F
    tri = ('wall', ((0.0, 0.0, 0.0), (4.0, 0.0, 0.0), (4.0, 3.0, 1.0)))
    pl = dict(scale=0.75, src=(1.0, 2.0), dst=(20.0, 13.0), axis=(0.9, 1.0))
    plane = 23.5
    world = lambda v, k=pl['scale']: (pl['dst'][0] + k * 0.9 * (v[0] - pl['src'][0]), pl['dst'][1] + k * (v[2] - pl['src'][1]))
    out = F.mirrored_parts([dict(tris=[tri])], pl, 0, plane)[0]['tris'][0][1]
    for v, m in zip((tri[1][0], tri[1][2], tri[1][1]), out):
        assert abs(world(m)[0] - (2 * plane - world(v)[0])) < 1e-9 and abs(world(m)[1] - world(v)[1]) < 1e-9 and m[1] == v[1]


def _gate_entry(cell, kind='gate'):
    return dict(map='m', kind=kind, cells=[cell])


def test_two_doors_on_one_row_are_one_building_when_the_blocked_cells_above_and_below_the_open_row_join_them():
    # BUG-70e70b97, the real cause (the route16 one-map log: the pair (20,13)/(27,13) is dropped at one_building=False): both entries are on one row, so the
    # box their cells span is that row alone, and Route 16's lower gate has an open (sealed) row between its two end walls (X....X): the walk over blocked
    # cells never reaches the other door. The blocked rows of the gatehouse above and below join them. FireRed's gatehouse is 6 wide and 4 deep.
    import import_letsgo_field as ilf
    fm = dict(tiles=ROWS)
    a, b = _gate_entry((2, 2)), _gate_entry((9, 2))
    assert ilf.one_building(fm, a, b), 'the gatehouse rows above and below the open row make it one building'
    open_ground = dict(tiles=['..............', '..............', '...X....X.....', '..............', '..............'])
    assert not ilf.one_building(open_ground, a, b), 'two end walls with open ground round them are not one building'
    solid_row = dict(tiles=['..............', '..............', '..XXXXXXXX....', '..............', '..............'])
    assert ilf.one_building(solid_row, a, b), 'a row of blocked cells between the doors still joins them (as before)'
    assert not ilf.one_building(fm, a, dict(_gate_entry((9, 2)), map='other')), 'another map: never'
    far = dict(tiles=['XXXXXXXXXXXXXX', 'X............X', 'X..X....X....X', 'X............X', 'XXXXXXXXXXXXXX'])
    assert not ilf.one_building(far, a, b), 'a wall two rows away is another building: only the row beside the doors counts'


def test_the_setup_row_names_route16_the_one_map_where_a_pair_of_doors_is_newly_one_building():
    # measured over every map's entries (world_fit.entries): of the pairs of entries of one map, only Route 16's (20,13)/(27,13) changes outdoors
    # (the pairs the check also changes are inside Saffron's Gym and the Celadon Condo, which this importer does not make).
    import json
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'route16-lower-gate-doors-are-one-building-for-the-join.json'), encoding='utf-8'))
    assert row['areas'] == ['route16'] and row['at'] == '1.2.0'
