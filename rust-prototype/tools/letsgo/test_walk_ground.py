"""Rule W (vp-ground-walk-level, D-1273, VP-GROUND-DESIGN section 3 and 4): a walked cell reads Let's Go's up-facing ground that is not under its water;
a gap is filled from the nearest walk ground through walked cells, and is always a hole for the game. Hand-made tiles and triangles, the real windows
of the shipped 1.2.1 maps (Route 22's pond, Pewter's museum door, Celadon's pond)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as f  # noqa: E402
import scenery_kinds  # noqa: E402
import terrain  # noqa: E402
import walk_ground as wg  # noqa: E402

RES = 4
QUIET = lambda *_: None


def quad(x0, x1, z0, z1, y):
    """Two up-facing triangles over a rectangle (tile coordinates) at height y."""
    return [((x0, y, z0), (x0, y, z1), (x1, y, z0)), ((x1, y, z0), (x0, y, z1), (x1, y, z1))]


def fm_of(rows, **kw):
    return dict(dict(id='t', tiles=rows, connections=[], behaviors=[0] * (len(rows) * len(rows[0]))), **kw)


def mask(w, h, rects):
    """A sample mask (rows of booleans) of the rectangles (x0, x1, z0, z1) in tile coordinates."""
    return [[any(x0 <= (i + 0.5) / RES - 0.5 <= x1 and z0 <= (j + 0.5) / RES - 0.5 <= z1 for x0, x1, z0, z1 in rects) for i in range(w * RES)] for j in range(h * RES)]


def wanted_of(fm):
    cells = {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row) if c not in 'XWL'}
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    return cells, [[wg.sample_cell(i, j, RES) in cells for i in range(w * RES)] for j in range(h * RES)]


def old_read(tris, w, h):
    """terrain.heightmap's read of a triangle list: the highest of any ground triangle over a sample (no hole fill: 0.0 where none)."""
    W, H = w * RES, h * RES
    grid = [[-1e9] * W for _ in range(H)]
    for a, b, c in tris:
        for j, i, y in terrain.cover(a, b, c, RES, W, H):
            grid[j][i] = max(grid[j][i], y)
    return [[round(float(v), 3) if v > -1e8 else 0.0 for v in row] for row in grid]


def rule_w(fm, tris, water, **kw):
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    cells, wanted = wanted_of(fm)
    grid = old_read(tris, w, h)
    old = [r[:] for r in grid]
    walk = wg.walk_grid(tris, RES, w * RES, h * RES, wanted, water)
    changed, holes = wg.level(fm, grid, RES, walk, cells, **kw)
    return old, grid, changed, holes, cells


def samples_of(cells):
    return [(i, j) for (x, z) in cells for j in range(z * RES, z * RES + RES) for i in range(x * RES, x * RES + RES)]


def window(rows, x0, z0, w, h):
    """Tiles of a w x h map with `rows` (strings) at (x0, z0), everything else blocked."""
    out = [['X'] * w for _ in range(h)]
    for k, row in enumerate(rows):
        for m, c in enumerate(row):
            out[z0 + k][x0 + m] = c
    return [''.join(r) for r in out]


ROUTE22 = ['XXXXXXXXXX', 'XXXXXXXXXX', 'XX........', '..........', '..........', '........XX', 'LLWWWWWWXX', 'ggWWWWWWXX', 'ggWWWWWWXX', 'ggWWWWWWXX', 'gg......XX']


def route22():
    fm = fm_of(window(ROUTE22, 20, 2, 30, 13))
    tris = quad(19.5, 29.5, 1.5, 5.75, 3.5) + quad(21.9, 28.1, 5.75, 12.5, 2.5)
    water = mask(30, 13, [(21.9, 28.1, 5.75, 11.6)])
    return fm, tris, water


def test_route_22_pond_north_reads_the_land_and_not_the_bed():
    fm, tris, water = route22()
    old, grid, changed, holes, cells = rule_w(fm, tris, water)
    row = [(x, 6) for x in range(22, 29)] + [(x, 7) for x in range(22, 28)]
    got = {grid[j][i] for i, j in samples_of(row)}
    assert got == {3.5}, got
    assert 2.5 in {old[j][i] for i, j in samples_of(row)}, 'the old read took the bed on these cells'
    south = {(i, j) for i, j in samples_of(row) if (j + 0.5) / RES - 0.5 >= 5.75}
    assert south and south <= holes, 'the samples from z 5.75 on have no walk ground: walk holes, water mask or not'
    assert not any(((j + 0.5) / RES - 0.5) < 5.75 for i, j in holes if (i // RES, j // RES) in set(row))
    # S-31 finds nothing to ease and no pair of cells is a riser
    assert f.riser_pairs(fm, grid, RES) == []
    before = [r[:] for r in grid]
    assert f.level_walkable(fm, grid, RES, log=QUIET) == 0 and grid == before
    # the water cells keep what they read (2.5 bed), and the pond is capped by a shore at 3.5: a lake at 2.97 is not lowered
    wet = samples_of([(x, 9) for x in range(22, 28)])
    assert [grid[j][i] for i, j in wet] == [old[j][i] for i, j in wet] and 2.5 in {grid[j][i] for i, j in wet}
    ponds = {(x, z) for x in range(22, 28) for z in range(8, 12)}
    assert f.lake_cap(grid, RES, 0.0, ponds, {(x, 7) for x in range(22, 28)}) == 3.5 - f.LAKE_UNDER
    assert f.lake_cap(old, RES, 0.0, ponds, {(x, 7) for x in range(22, 28)}) < 2.97, 'the old read sank the cap under the lake'


def test_pewter_museum_door_reads_the_street():
    rows = ['XXXXXXX', 'XXXXXXX', 'XXX.XXX', 'LL...XL', '.......', '.......']
    fm = fm_of(window(rows, 14, 4, 21, 10))
    tris = quad(13.5, 16.5, 3.5, 6.5, 8.26) + quad(17.5, 20.5, 3.5, 6.5, 8.26) + quad(13.5, 20.5, 6.5, 9.5, 6.9)
    old, grid, changed, holes, cells = rule_w(fm, tris, mask(21, 10, []))
    door = [(17, 6)]
    assert {grid[j][i] for i, j in samples_of(door)} == {6.9}
    assert set(samples_of(door)) <= holes, 'nothing under the door cell: a walk hole'
    assert {grid[j][i] for i, j in samples_of([(16, 7), (17, 7), (18, 7)])} == {6.9}
    before = [r[:] for r in grid]
    assert f.level_walkable(fm, grid, RES, log=QUIET) == 0 and grid == before
    ledge = [(14, 7), (15, 7), (20, 7)]
    assert [grid[j][i] for i, j in samples_of(ledge)] == [old[j][i] for i, j in samples_of(ledge)], 'ledge cells read as the old read gives them'


def test_celadon_pond_south_reads_the_street_on_row_24():
    rows = ['.............'] * 3 + ['....WWWWWW...'] * 3 + ['.............'] * 3
    fm = fm_of(window(rows, 20, 18, 33, 27))
    tris = (quad(19.5, 32.5, 17.5, 20.5, 0.0) + quad(19.5, 23.5, 20.5, 26.5, 0.0) + quad(29.5, 32.5, 20.5, 26.5, 0.0)
            + quad(23.5, 29.5, 23.75, 26.5, 0.0) + quad(23.5, 29.5, 20.5, 23.75, -1.5))
    water = mask(33, 27, [(23.5, 29.5, 20.5, 23.75)])
    old, grid, changed, holes, cells = rule_w(fm, tris, water)
    row24 = [(x, 24) for x in range(20, 33)]
    assert {grid[j][i] for i, j in samples_of(row24)} == {0.0}
    assert min(old[j][i] for i, j in samples_of(row24)) == -1.5, 'the old read: the bed at z 23.62'
    lake = {(x, z) for x in range(24, 30) for z in range(21, 24)}
    shore = {(x, z) for z in (24,) for x in range(20, 33)}
    assert f.lake_cap(grid, RES, 0.0, lake, shore) == -f.LAKE_UNDER
    assert f.lake_cap(old, RES, 0.0, lake, shore) == -1.5 - f.LAKE_UNDER


def test_a_steep_face_is_no_walk_ground():
    fm = fm_of(['......'] * 3)
    bank = [((2.5, 3.5, -0.5), (3.5, 5.5, -0.5), (2.5, 3.5, 2.5)), ((3.5, 5.5, -0.5), (3.5, 5.5, 2.5), (2.5, 3.5, 2.5))]
    assert abs(terrain.signed_normal_y(bank[0])) < scenery_kinds.FLOOR_NORMAL
    old, grid, changed, holes, cells = rule_w(fm, quad(-0.5, 2.5, -0.5, 2.5, 3.5) + bank, mask(6, 3, []))
    assert max(old[1][i] for i in range(10, 14)) > 3.5, 'the old read took the bank'
    assert {grid[j][i] for i, j in samples_of(cells)} == {3.5}, 'the cell takes the walk ground on its side'


def test_a_real_slope_stays_as_the_old_read_gave_it():
    fm = fm_of(['.......'] * 3)
    tris = [t for x in range(7) for t in (((x - 0.5, 3.5 + 0.2 * x, -0.5), (x - 0.5, 3.5 + 0.2 * x, 2.5), (x + 0.5, 3.7 + 0.2 * x, -0.5)),
                                           ((x + 0.5, 3.7 + 0.2 * x, -0.5), (x - 0.5, 3.5 + 0.2 * x, 2.5), (x + 0.5, 3.7 + 0.2 * x, 2.5)))]
    assert terrain.signed_normal_y(tris[0]) > scenery_kinds.FLOOR_NORMAL
    old, grid, changed, holes, cells = rule_w(fm, tris, mask(7, 3, []))
    assert grid == old and not changed and not holes, 'a hill the walk goes up is its own ground'


def test_blocked_water_and_ledge_cells_read_as_the_old_read_sample_for_sample():
    fm, tris, water = route22()
    old, grid, changed, holes, cells = rule_w(fm, tris, water)
    h, w = len(grid), len(grid[0])
    for j in range(h):
        for i in range(w):
            if wg.sample_cell(i, j, RES) not in cells:
                assert grid[j][i] == old[j][i], (i, j)


def test_a_walk_hole_takes_the_level_it_reaches_through_walked_cells_never_across_a_wall():
    fm = fm_of(['..X....'])
    tris = quad(-0.5, 1.5, -0.5, 0.5, 3.0) + quad(5.5, 6.5, -0.5, 0.5, 6.0)
    old, grid, changed, holes, cells = rule_w(fm, tris, mask(7, 1, []))
    assert {grid[j][i] for i, j in samples_of([(3, 0), (4, 0), (5, 0)])} == {6.0}
    assert {old[j][i] for i, j in samples_of([(3, 0)])} == {0.0}
    assert {grid[j][i] for i, j in samples_of([(0, 0), (1, 0)])} == {3.0}
    assert set(samples_of([(3, 0), (4, 0), (5, 0)])) <= holes


def test_a_walked_cell_no_walk_can_take_a_level_for_is_left_as_it_is():
    fm = fm_of(['..X.'])
    old, grid, changed, holes, cells = rule_w(fm, quad(-0.5, 1.5, -0.5, 0.5, 3.0), mask(4, 1, []))
    assert [grid[0][i] for i in range(12, 16)] == [old[0][i] for i in range(12, 16)] and not (set(samples_of([(3, 0)])) & changed)
    assert not (set(samples_of([(3, 0)])) & holes)


def test_a_sample_the_caller_keeps_or_that_is_not_its_models_is_not_touched():
    fm, tris, water = route22()
    old, grid, changed, holes, cells = rule_w(fm, tris, water, keep=lambda i, j: True)
    assert grid == old and not changed and not holes
    old, grid, changed, holes, cells = rule_w(fm, tris, water, own=lambda i, j: False)
    assert grid == old and not changed and not holes


def test_the_walked_cells_leave_out_ledge_and_stairs_cells():
    fm = fm_of(['.L.X', '.W.s'], behaviors=[0, 0, 0, 0, 0, 0, 0, 0x2A])
    assert wg.walk_cells(fm) == {(0, 0), (2, 0), (0, 1), (2, 1)}


# the Setup row: the maps that stand on Let's Go's ground (VP-GROUND-DESIGN section 5)
LETSGO_GROUND_MAPS = ['celadon', 'cerulean', 'cinnabar_island', 'fuchsia', 'indigo_plateau', 'lavender', 'pallet', 'pewter', 'route3', 'route4', 'route6',
                      'route7', 'route9', 'route10', 'route11', 'route12', 'route13', 'route14', 'route15', 'route16', 'route17', 'route18', 'route20',
                      'route21_north', 'route21_south', 'route22', 'route23', 'route24', 'route25', 'safari_zone_center', 'safari_zone_east',
                      'safari_zone_north', 'safari_zone_west', 'saffron', 'saffron_connection', 'vermilion', 'viridian', 'viridian_forest']


def _walk_row():
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    return json.load(open(os.path.join(root, 'a-walked-cell-reads-only-the-walk-ground.json'), encoding='utf-8'))


def test_the_walk_ground_row_names_the_maps_on_lets_gos_ground():
    row = _walk_row()
    assert row['at'] == '1.2.2'
    assert sorted(row['areas']) == sorted(LETSGO_GROUND_MAPS)
    assert len(LETSGO_GROUND_MAPS) == 38


def test_the_model_reader_gives_the_ground_triangles_in_tiles_and_leaves_out_other_kinds():
    mesh = dict(polys=[dict(material=0, faces=[0, 1, 2]), dict(material=1, faces=[0, 1, 2])])
    m = dict(groups=[dict(mesh=0, bone=0)], meshes=[mesh], materials=[dict(name='grass01_com'), dict(name='tree01_com')], bones=[dict(name='g', parent=-1)])
    pts = [(0.0, 1.0, 0.0), (0.0, 1.0, 10.0), (10.0, 1.0, 0.0)]
    real = terrain.decode_vertices
    terrain.decode_vertices = lambda mesh_: (3, {0: pts})
    try:
        got = wg.walk_tris(m, (5.0, 7.0, 0.1), 20, 20)
    finally:
        terrain.decode_vertices = real
    assert len(got) == 1, 'the ground material only'
    a, b, c = got[0]
    assert (a[0], a[1], a[2]) == (5.0, 0.1, 7.0) and (c[0], c[2]) == (6.0, 7.0), got
    assert terrain.signed_normal_y(got[0]) > scenery_kinds.FLOOR_NORMAL, 'the winding the importer reads is up'


def gap_steps(grid, holes, hand):
    """The pairs of four-neighbour samples, one of them a hole, whose heights differ by more than `hand`: a sheet that stands a step over or under the
    ground beside it."""
    h, w = len(grid), len(grid[0])
    out = []
    for j in range(h):
        for i in range(w):
            if not holes[j][i]:
                continue
            for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                a, b = i + di, j + dj
                if 0 <= a < w and 0 <= b < h and abs(grid[j][i] - grid[b][a]) > hand:
                    out.append(((i, j), (a, b)))
    return out


def test_a_gap_between_a_path_and_a_hill_blends_from_the_one_to_the_other_and_does_not_step():
    fm = fm_of(['.' * 9])
    tris = quad(-0.5, 1.5, -0.5, 0.5, 3.0) + quad(6.5, 8.5, -0.5, 0.5, 6.0)
    old, grid, changed, holes, cells = rule_w(fm, tris, mask(9, 1, []))
    gap = [grid[0][i] for i in range(2 * RES - RES // 2, 7 * RES - RES // 2)]
    assert all(3.0 <= v <= 6.0 for v in gap), gap
    assert gap == sorted(gap) and gap[0] < 3.6 and gap[-1] > 5.4, gap
    assert max(b - a for a, b in zip(gap, gap[1:])) < 0.5, 'a flat step from the path to the hill: %s' % gap
    mark = [[(i, j) in holes for i in range(9 * RES)] for j in range(RES)]
    assert not gap_steps(grid[:RES], mark, 0.5)


def test_a_gap_beside_a_hill_top_does_not_take_the_hills_level_over_a_path():
    fm = fm_of(['........', '........'])
    tris = quad(-0.5, 7.5, -0.5, 0.5, 3.0) + quad(5.5, 7.5, 0.5, 1.5, 6.0)
    old, grid, changed, holes, cells = rule_w(fm, tris, mask(8, 2, []))
    gap = [(i, j) for (i, j) in samples_of([(x, 1) for x in range(0, 4)]) if (i, j) in holes]
    assert gap and max(grid[j][i] for i, j in gap) < 4.5, 'the gap far from the hill reads the path'
    assert min(grid[j][i] for i, j in gap) >= 3.0 - 1e-9


def test_the_made_route_22_has_no_hole_quad_a_hand_over_or_under_the_ground_beside_it():
    import json
    base = os.environ.get('FIRERED_MADE_LETSGO')
    path = os.path.join(base, 'route22_height.json') if base else ''
    if not os.path.exists(path):
        import pytest
        pytest.skip('no made Route 22 height file (FIRERED_MADE_LETSGO)')
    h = json.load(open(path))
    holes = [[c == '1' for c in row] for row in h['holes']]
    assert not gap_steps(h['grid'], holes, 0.3)


def walk_gap_maps(base):
    import walk_ground
    """The maps whose made height file has a walk hole on a walked cell, where Rule W runs (not a cave, not a harbour): the plan of the blend."""
    import json
    import area_rules
    import import_letsgo_field as importer
    world = importer.world()
    out = []
    for mid in sorted(world):
        path = os.path.join(base, mid + '_height.json')
        fm = world[mid]
        if not os.path.exists(path) or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND' or area_rules.harbour(fm) or mid in importer.HARBOURS:
            continue
        h = json.load(open(path))
        res, rows = h['res'], h.get('holes') or []
        cells = walk_ground.walk_cells(fm)
        if any(c == '1' and walk_ground.sample_cell(i, j, res) in cells for j, row in enumerate(rows) for i, c in enumerate(row)):
            out.append(mid)
    return out


def test_every_map_with_a_walk_gap_is_named_by_a_setup_row_of_the_blend():
    """The blend runs on every map with a gap (Route 7, Route 3 and the rest as much as Route 22); Setup remakes only the maps a row names."""
    import glob
    import json
    base = os.environ.get('FIRERED_MADE_LETSGO')
    if not base or not os.path.exists(os.path.join(base, 'route22_height.json')):
        import pytest
        pytest.skip('no made height files (FIRERED_MADE_LETSGO)')
    named = set()
    recipes = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    for path in glob.glob(os.path.join(recipes, 'a-gap-in-the-walk-ground-*.json')):
        named |= set(json.load(open(path))['areas'])
    assert [m for m in walk_gap_maps(base) if m not in named] == []
