"""safari-cells part 2 (decided 12-21): a fence RUN (all its posts and rails in one line) that holds a sliver of 1 to 7 of a walked cell's 16 samples moves as one piece, at right
angles to its line, by at most 0.25 tile, when that clears the slivers and names no new cell; a run that cannot be cleared stays and says so; no sliver is cut off and no post
moves out of its line. Made-up maps, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_fence_runs.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402

GROUND = lambda x, z: 0.0
TILES = ['.......', 'XXXXXXX', '.......']           # the blocked row is row 1 (z 0.5 to 1.5)


def part(key, tris):
    xs = [v[0] for _, t in tris for v in t]
    zs = [v[2] for _, t in tris for v in t]
    bbox = (min(xs), max(xs), min(zs), max(zs))
    return dict(key=key, kind='fence', tris=tris, bbox=bbox, centre=((bbox[0] + bbox[1]) / 2, (bbox[2] + bbox[3]) / 2), low=0.0)


def rail(key, x0, x1, z, h=0.9):
    tris = []
    for zz in (z - 0.05, z + 0.05):
        tris += [('roadfence01_com', ((x0, 0.0, zz), (x1, 0.0, zz), (x1, h, zz))), ('roadfence01_com', ((x0, 0.0, zz), (x1, h, zz), (x0, h, zz)))]
    return part(key, tris)


def post(key, x, z, h=1.0, r=0.1):
    tris = []
    for (ax, az), (bx, bz) in (((x - r, z - r), (x + r, z - r)), ((x + r, z - r), (x + r, z + r)), ((x + r, z + r), (x - r, z + r)), ((x - r, z + r), (x - r, z - r))):
        tris += [('roadfence01_com', ((ax, 0.0, az), (bx, 0.0, bz), (bx, h, bz))), ('roadfence01_com', ((ax, 0.0, az), (bx, h, bz), (ax, h, az)))]
    return part(key, tris)


def run_at(z):
    """A fence run along the blocked row: a rail from x 1 to 5 and a post at each end, all in one line at z."""
    return [rail((0, 0), 1.0, 5.0, z), post((0, 1), 1.0, z), post((0, 2), 5.0, z)]


def slivers(parts, fm=None):
    fm = fm or dict(tiles=TILES)
    cells = {}
    for p in parts:
        for s in area_rules.standing_samples(p, GROUND):
            c = (s[0] // 4, s[1] // 4)
            if area_rules.walkable(fm, *c):
                cells.setdefault(c, set()).add(s)
    return {c: len(v) for c, v in cells.items()}


def test_a_fence_run_with_a_sliver_in_a_walked_cell_moves_as_one_piece_across_its_line():
    run = run_at(0.55)                       # its back edge reaches 0.1 into the walked row 0
    assert slivers(run), 'the run holds samples in a walked cell as it stands'
    res = area_rules.fence_run_moves(run, dict(tiles=TILES), GROUND)
    assert set(res['moved']) == {(0, 0), (0, 1), (0, 2)}, 'rails and posts move together'
    fits = {(f['dx'], f['dz']) for f in res['moved'].values()}
    assert len(fits) == 1, fits
    dx, dz = fits.pop()
    assert dx == 0.0 and 0 < dz <= 0.25, (dx, dz)
    assert slivers([area_rules.moved_part(p, res['moved'][p['key']]) for p in run]) == {}, 'no walked cell holds any of it now'


def test_a_fence_run_that_a_quarter_tile_cannot_clear_stays_and_says_so():
    run = [rail((0, 0), 1.0, 5.0, 0.15), rail((0, 3), 1.0, 5.0, 0.95), post((0, 1), 1.0, 0.55, r=0.45), post((0, 2), 5.0, 0.55, r=0.45)]
    assert slivers(run)
    res = area_rules.fence_run_moves(run, dict(tiles=TILES), GROUND)
    assert res['moved'] == {}
    assert len(res['notes']) == 1 and 'stays' in res['notes'][0], res['notes']


def test_a_run_that_holds_a_kept_cell_is_not_moved():
    run = run_at(0.55)
    res = area_rules.fence_run_moves(run, dict(tiles=TILES), GROUND, keep_cells={(1, 0)})
    assert res['moved'] == {} and res['notes'] == []


def test_a_lone_post_is_not_a_run_and_never_moves_out_of_its_line():
    lone = [post((0, 0), 2.0, 0.55)]
    assert slivers(lone)
    res = area_rules.fence_run_moves(lone, dict(tiles=TILES), GROUND)
    assert res['moved'] == {}


def test_a_run_with_no_sliver_is_left_alone_and_no_note_is_made():
    res = area_rules.fence_run_moves(run_at(1.0), dict(tiles=TILES), GROUND)
    assert res['moved'] == {} and res['notes'] == []


def test_a_move_that_would_name_a_new_cell_is_not_made():
    # a house wall stands in the open cell on the far side, so a slide toward it would name the cell (8 samples with the wall's); the run stays
    fm = dict(tiles=['.......', 'XXXXXXX', '.......'])
    wall = part((9, 9), [('wall', ((x0, 0.0, 1.6), (x0 + 1.0, 0.0, 1.6), (x0 + 1.0, 2.0, 1.6))) for x0 in (0.5, 1.5, 2.5, 3.5, 4.5)])
    run = run_at(0.55)
    res = area_rules.fence_run_moves(run, fm, GROUND, others=[wall])
    assert all(f['dz'] > 0 for f in res['moved'].values()) or res['moved'] == {}
    after = [area_rules.moved_part(p, res['moved'][p['key']]) if p['key'] in res['moved'] else p for p in run]
    assert not (area_rules.over_walked(after + [wall], fm, GROUND).keys() - area_rules.over_walked(run + [wall], fm, GROUND).keys())


def test_the_importer_moves_fence_runs_with_the_same_hand_as_props():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert 'area_rules.fence_run_moves(' in src and "md['shift'][key]" in src[src.index('def fence_run_fits'):]
    assert "'safari_zone_center': {(40, 6)}" in src, 'Safari (40,6) stays as it was left'


OPEN_TILES = ['.......', '.......', '.......']       # nothing FireRed blocks: a rail in the middle of a way


def test_a_rail_down_the_middle_of_open_cells_is_cut_away_not_left_standing():
    # Route 16: a rail along the centre of walked cells no quarter-tile slide clears; every side of its cells is walked, so it stands beside nothing FireRed blocks.
    run = run_at(1.0)
    fm = dict(tiles=OPEN_TILES)
    assert slivers(run, fm)
    res = area_rules.fence_run_moves(run, fm, GROUND)
    assert res['moved'] == {}
    expected = {t for p in run for _, t in p['tris']}
    assert expected and set(res['cut']) <= expected and len(res['cut']) >= len(expected) // 2, 'the rail and the posts over those cells go'
    assert any('cut away' in n for n in res['notes']), res['notes']


def test_a_fence_that_stays_beside_a_blocked_cell_is_not_cut():
    run = [rail((0, 0), 1.0, 5.0, 0.15), rail((0, 3), 1.0, 5.0, 0.95), post((0, 1), 1.0, 0.55, r=0.45), post((0, 2), 5.0, 0.55, r=0.45)]
    res = area_rules.fence_run_moves(run, dict(tiles=TILES), GROUND)
    assert res['cut'] == []


def test_a_rail_on_the_far_side_of_a_cell_from_its_blocked_neighbour_is_cut_away():
    # Route 16's north field (tour 1.3.0): rows 9 and 10 are walked, row 11 is FireRed's fence. The model's rail at z 9.5 lies on the line between the two walked rows:
    # its cell has a blocked side, but the rail is at the other side of the cell, so it stands across open ground.
    fm = dict(tiles=['.......', '.......', 'XXXXXXX'])
    run = [rail((0, 0), 1.0, 5.0, 0.53)]
    res = area_rules.fence_run_moves(run, fm, GROUND)
    assert res['cut'], res['notes']


def test_a_rail_on_the_side_of_a_cell_toward_its_blocked_neighbour_stays():
    fm = dict(tiles=['.......', '.......', 'XXXXXXX'])
    res = area_rules.fence_run_moves([rail((0, 0), 1.0, 5.0, 1.3)], fm, GROUND)
    assert res['cut'] == [], res['notes']


def test_the_importer_takes_the_run_cut_with_the_fence_cut():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "md['run_cut']" in src and "| set(md.get('run_cut') or ())" in src


def test_the_importers_two_fence_steps_cut_the_rail_on_a_made_up_map():
    # to the end of the step: fence_run_fits, then fence_trim_of, as scene_fits runs them
    import import_letsgo_field as ilf
    fm = dict(tiles=['.......', '.......', 'XXXXXXX'])
    md = dict(cave=False, shift={}, root=(0.0, 0.0, 1.0))
    aparts = [rail((0, 0), 1.0, 5.0, 0.53)]
    said = []
    aparts = ilf.fence_run_fits(md, aparts, fm, GROUND, said.append, 'm', set())
    cut = ilf.fence_trim_of(md, aparts, fm, GROUND, 'm') | set(md.get('run_cut') or ())
    assert cut and any('cut away' in line for line in said), said
