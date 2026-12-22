"""fences-one-rule, design reports/design-fences-1222.md section 4: the plan on made-up maps."""
import fence_plan as F

FENCE = 5


def fm_of(rows):
    """'F' a fence cell (blocked, a fence metatile), 'X' blocked, '.' walked."""
    w = len(rows[0])
    return dict(id='t', tiles=[r.replace('F', 'X') for r in rows], cells=[FENCE if c == 'F' else 0 for r in rows for c in r], behaviors=[0] * (w * len(rows)),
                connections=[], fence_metatiles=[FENCE], signs=[], props=[])


def rail(i, x0, x1, z, thick=0.06):
    return dict(id=i, box=(x0, x1, z - thick / 2, z + thick / 2))


def flat(x, z):
    return 0.0


def test_rows_first_then_columns_joined_at_the_corner_and_a_gate_parts_two_runs():
    fm = fm_of(['XXXXXXXXX',
                'XFFFXFFXX',
                'XFXXXXXXX',
                'XFXXXXXXX',
                'XXXXXXXXX'])
    fm['tiles'][1] = 'XXXX.XXXX'
    got = F.runs(F.fence_cells(fm))
    assert [(r['axis'], r['cells']) for r in got] == [(0, [(1, 1), (2, 1), (3, 1)]), (0, [(5, 1), (6, 1)]), (1, [(1, 1), (1, 2), (1, 3)])]


def test_two_rows_one_above_the_other_are_two_runs():
    got = F.runs(F.fence_cells(fm_of(['XXXXX', 'XFFFX', 'XFFFX', 'XXXXX'])))
    assert [r['axis'] for r in got] == [0, 0]


def test_a_run_the_model_serves_whole_stays_and_one_short_of_a_cell_is_made_whole():
    fm = fm_of(['XXXXXXXX', 'XFFFXXXX', 'XXXXXXXX', 'XFFFXXXX', 'XXXXXXXX'])
    pieces = [rail('a', 0.6, 3.4, 1.7), rail('b', 0.6, 2.6, 3.0)]      # a: the whole row, 0.7 off its line; b: not the last cell (Route 25)
    got = F.fence_plan(fm, pieces, flat)
    assert [r['source'] for r in got['runs']] == ['model', 'made']
    assert got['taken'] == {'b'}, 'every piece given to a made run goes, whole'
    assert {got['cells'][(x, 1)] for x in (1, 2, 3)} == {'model'} and {got['cells'][(x, 3)] for x in (1, 2, 3)} == {'made'}


def test_every_fence_cell_has_one_source():
    fm = fm_of(['XXXXXXXX', 'XFFFXFXX', 'XFXXXXXX', 'XFXXXXXX', 'XXXXXXXX'])
    got = F.fence_plan(fm, [], flat)
    assert set(got['cells']) == F.fence_cells(fm) and set(got['cells'].values()) == {'made'}


def test_a_made_run_starts_and_ends_with_a_post_and_two_runs_that_meet_end_on_the_corners_one_post():
    fm = fm_of(['XXXXXX', 'XFFFXX', 'XFXXXX', 'XFXXXX', 'XXXXXX'])
    got = F.fence_plan(fm, [], flat)
    row, col = got['runs']
    assert (row['posts'][0][0], row['posts'][0][2]) == (1.0, 1.0), 'no stub past the corner: the row ends at its post'
    assert (round(row['posts'][-1][0], 3), row['posts'][-1][2]) == (3.4, 1.0), 'the free end is as it was'
    assert (col['posts'][0][0], col['posts'][0][2]) == (1.0, 1.0), 'the column starts at the corner cell middle: the one post the two share'
    for r in (row, col):
        ends = {a for a, _, _ in r['spans']} | {b for _, b, _ in r['spans']}
        assert ends == set(range(len(r['posts'])))
        assert all(F.STRETCH[0] - 1e-9 <= k <= F.STRETCH[1] + 1e-9 for _, _, k in r['spans'])


def test_a_row_the_column_meets_at_either_end_stops_there_and_a_column_in_its_middle_cuts_nothing():
    got = F.fence_plan(fm_of(['XXXXXXX', 'XFFFFFX', 'XXXFXFX', 'XXXFXFX', 'XXXXXXX']), [], flat)
    row = got['runs'][0]
    assert (row['posts'][0][0], round(row['posts'][-1][0], 3)) == (0.6, 5.0), 'the T in the middle leaves the left end; the corner at the right cuts it'
    up = F.fence_plan(fm_of(['XXXXX', 'XFXXX', 'XFXXX', 'XFFFX', 'XXXXX']), [], flat)['runs']
    assert (up[0]['posts'][0][0], up[0]['posts'][0][2]) == (1.0, 3.0), 'a column from above joins the same way'


def test_a_row_keeps_its_end_where_the_column_that_meets_it_is_the_models():
    fm = fm_of(['XXXXXX', 'XFFFXX', 'XFXXXX', 'XFXXXX', 'XXXXXX'])
    column = dict(id='c', box=(0.97, 1.03, 1.5, 3.4))
    got = F.fence_plan(fm, [column], flat)
    assert [r['source'] for r in got['runs']] == ['made', 'model']
    assert got['runs'][0]['posts'][0][0] == 0.6


def test_the_post_two_runs_share_is_laid_once():
    import fence_glb
    got = F.fence_plan(fm_of(['XXXXXX', 'XFFFXX', 'XFXXXX', 'XFXXXX', 'XXXXXX']), [], flat)
    posts = dict(fence_glb.sources(got['runs'], lambda run: ('post', 'span', 1.0)))['post']
    assert len(posts) == len(set(posts)) and posts.count((1.0, 0.0, 1.0)) == 1


def test_every_post_stands_on_the_ground_under_it_on_both_sides_of_a_step():
    fm = fm_of(['XXXXXXXX', 'XFFFFFXX', 'XXXXXXXX'])
    step = lambda x, z: 0.5 if x > 2.9 else 0.0
    got = F.fence_plan(fm, [], step)
    assert all(y == step(x, z) for x, y, z in got['runs'][0]['posts']) and {y for _, y, _ in got['runs'][0]['posts']} == {0.0, 0.5}


def test_a_model_fence_on_a_walked_cell_or_across_a_gate_is_not_kept():
    fm = fm_of(['XXXXXXXX', 'XFFXFFXX', '........'])
    fm['tiles'][1] = 'XXX.XXXX'
    across_the_gate = [rail('a', 0.5, 5.5, 1.0)]
    got = F.fence_plan(fm, across_the_gate, flat)
    assert got['taken'] == {'a'} and [r['source'] for r in got['runs']] == ['made', 'made']
    assert not any(2.5 < p[0] < 3.5 for r in got['runs'] for p in r['posts']), 'nothing over the gate'
    on_the_path = [rail('b', 0.5, 2.5, 1.7, thick=0.4)]
    assert 'b' in F.fence_plan(fm, on_the_path, flat)['taken']


def test_a_piece_of_no_run_stays_as_scenery_unless_it_lies_on_a_walked_cell():
    fm = fm_of(['XXXXXXXX', 'XXXXXXXX', '........'])
    got = F.fence_plan(fm, [rail('off', 1.0, 3.0, 0.0), rail('on', 1.0, 3.0, 2.0)], flat)
    assert got['taken'] == {'on'}


def test_the_fence_goes_along_the_face_of_a_thing_in_its_line_and_only_a_full_cell_has_none():
    fm = fm_of(['XXXXXXXX', 'XFFFFFXX', 'XXXXXXXX'])
    got = F.fence_plan(fm, [], flat, faces={(3, 1): 1.4})
    posts = [(round(p[0], 2), round(p[2], 2)) for p in got['runs'][0]['posts']]
    assert (2.5, 1.0) in posts and (2.5, 1.4) in posts and (3.5, 1.4) in posts and (3.5, 1.0) in posts, 'one line, stepping round the face, posts and all'
    assert got['cells'][(3, 1)] == 'made' and not got['log']
    got = F.fence_plan(fm, [], flat, faces={(3, 1): None})
    assert got['cells'][(3, 1)] == 'none' and got['log'] and got['cells'][(4, 1)] == 'made'


def test_a_made_run_is_laid_from_one_donor_posts_unscaled_and_rails_from_post_foot_to_post_foot():
    donor = dict(post=[((-0.1, 0.0, 0.0), (0.1, 0.0, 0.0), (0.0, 0.4, 0.0))], span=[((0.0, 0.3, -0.02), (1.2, 0.3, -0.02), (1.2, 0.3, 0.02))], length=1.2)
    run = dict(posts=[(2.0, 0.0, 1.0), (2.0, 0.5, 2.0)], spans=[(0, 1, 1.0 / 1.2)])      # along z, up a step
    tris = F.lay(run, donor)
    posts, rail_tri = tris[:2], tris[2]
    assert [round(max(v[0] for v in t) - min(v[0] for v in t), 3) for t in posts] == [0.2, 0.2], 'a post keeps its size'
    assert sorted({round(v[2], 3) for v in rail_tri}) == [1.0, 2.0], 'stretched onto the line between the two posts'
    assert sorted({round(v[1], 3) for v in rail_tri}) == [0.3, 0.8], 'its end on each post stands at that post\'s foot plus the rail height'
    assert all(abs(v[0] - 2.0) <= 0.021 for v in rail_tri)


def test_the_face_of_a_thing_in_the_line_is_found_inside_the_cell_and_a_full_cell_has_none():
    found = F.runs({(1, 1), (2, 1), (3, 1), (4, 1)})
    half_cell = (1.5, 2.5, 0.0, 1.2)          # over cell (2, 1) from the north to 0.2 past its middle
    whole_cell = (2.5, 3.5, 0.4, 1.6)         # over all of cell (3, 1)
    beside = (3.5, 4.5, 1.2, 1.6)             # in cell (4, 1), clear of the line
    assert F.faces(found, [half_cell, whole_cell, beside]) == {(2, 1): 1.3, (3, 1): None}


def test_a_donor_is_a_post_and_one_span_cut_at_the_post_middles():
    post = lambda x: [((x - 0.1, 0.0, 5.0), (x + 0.1, 0.0, 5.0), (x, 0.4, 5.0))]
    rail_tris = [((0.9, 0.3, 5.0), (4.1, 0.3, 5.0), (4.1, 0.32, 5.0))]      # one long rail past both end posts
    d = F.donor_from(post(1.0) + post(2.5) + post(4.0) + rail_tris)
    assert d['length'] == 1.5 and len(d['post']) == 1
    assert sorted({v[0] for t in d['span'] for v in t}) <= [0.0, 1.5] and max(v[0] for t in d['span'] for v in t) == 1.5
    assert sorted(round(v[0], 3) for v in d['post'][0]) == [-0.1, 0.0, 0.1], 'the post about its own foot'
    panel = F.donor_from([((2.0, 0.0, 3.0), (4.0, 0.0, 3.0), (4.0, 0.4, 3.0))])
    assert panel['post'] == [] and panel['length'] == 2.0


def test_the_row_names_a_map_only_where_the_plan_changes_what_it_shows():
    import fence_plan_maps as M
    fm = fm_of(['XXXXXXXX', 'XFFFXXXX', 'XXXXXXXX'])
    served = [rail('a', 0.6, 3.4, 1.0)]
    assert M.changes(fm, served, set()) == []
    assert M.changes(fm, served, {(2, 1)}) == ['cell in the walls file']
    assert M.changes(fm, [], set()) == ['made run']
    assert M.changes(fm_of(['XXXX', 'XXXX']), [], set()) == []


def test_a_span_placed_by_its_scale_and_turn_ends_on_the_next_post():
    def turned(q, v):
        x, y, z, w = q
        t = (2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0]))
        return (v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0])
    for end in ((3.0, 0.0, 2.0), (2.0, 0.5, 3.0), (1.0, -0.5, 2.0), (2.0, 0.0, 1.0), (2.8, 0.3, 2.6)):
        run = dict(posts=[(2.0, 0.0, 2.0), end], spans=[(0, 1, 1.0)])
        posts, spans = F.placements(run, 1.2)
        x, y, z, k, q = spans[0]
        got = turned(q, (1.2 * k[0], 0.0, 0.0))
        assert all(abs(o + g - e) < 1e-9 for o, g, e in zip((x, y, z), got, end)), (end, got)
        assert abs(turned(q, (0.0, 0.0, 1.0))[1]) < 1e-9, 'the rail is not rolled onto its side'
        assert posts == run['posts']


def test_the_models_triangles_are_read_as_joined_pieces_with_their_boxes():
    post = lambda x: [((x - 0.1, 0.0, 1.0), (x + 0.1, 0.0, 1.0), (x, 0.4, 1.1))]
    got = F.model_pieces(post(1.0) + post(2.0))
    assert [len(p['tris']) for p in got] == [1, 1] and [p['box'] for p in got] == [(0.9, 1.1, 1.0, 1.1), (1.9, 2.1, 1.0, 1.1)]


def _box(x0, x1, y0, y1, z0, z1):
    """A closed box as triangles (the two ends and the top and foot are enough to join its eight corners into one group)."""
    p = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
    return [(p[0], p[1], p[3]), (p[0], p[3], p[2]), (p[4], p[5], p[7]), (p[4], p[7], p[6]), (p[0], p[4], p[5]), (p[0], p[5], p[1]), (p[2], p[6], p[7]), (p[2], p[7], p[3])]


def test_a_posts_cap_is_not_the_second_post():
    """Route 2's fence, measured: a post, its flat cap and a second shell of the post stand within 0.04 of one another (the span came out 0.021 long and the
    fence was stretched by thousands); the next post is a span on."""
    tris = (_box(1.50, 1.74, 5.44, 6.05, 49.95, 50.19) + _box(1.50, 1.78, 6.04, 6.05, 49.95, 50.23) + _box(1.54, 1.78, 5.39, 6.00, 49.99, 50.23)
            + _box(1.64, 3.14, 5.91, 5.99, 50.05, 50.13) + _box(1.64, 3.14, 5.71, 5.79, 50.05, 50.13) + _box(3.00, 3.24, 5.44, 6.05, 49.95, 50.19))
    d = F.donor_parts(tris)
    assert d['axis'] == 0 and d['post'] is not None and abs(d['length'] - 1.5) < 0.05, d['length']


def test_two_posts_on_two_lines_at_one_place_give_no_length_of_nothing():
    """Route 25's fence, measured: two posts at x 40.65..40.85 on two rows, rails running east (the span's length was 0.0 and the import stopped)."""
    tris = (_box(40.65, 40.85, 8.94, 9.63, 10.39, 10.49) + _box(40.65, 40.85, 8.94, 9.63, 14.95, 15.05)
            + _box(40.75, 42.25, 9.04, 9.15, 10.41, 10.47) + _box(40.75, 60.75, 9.04, 9.15, 14.97, 15.03))
    d = F.donor_parts(tris)
    assert d['length'] >= 0.4, d['length']
    run = dict(cells=[(1, 1)], posts=[(1.0, 0.0, 1.0), (2.0, 0.0, 1.0)], spans=[(0, 1, 1.0)])
    F.placements(run, d['length'])
    import pytest
    with pytest.raises(ValueError):
        F.placements(run, 0.0)


def test_a_made_run_is_laid_again_by_the_donors_own_length():
    lines = [[(0.6, 0.0), (6.6, 0.0)]]
    made = F.relay(dict(axis=0, cells=[], source='made', lines=lines), 1.0, flat)
    assert len(made['spans']) == 6
    long = F.relay(made, 3.0, flat)
    assert len(long['spans']) == 2 and all(F.STRETCH[0] <= k <= F.STRETCH[1] for *_, k in long['spans'])
