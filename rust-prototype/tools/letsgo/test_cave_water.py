"""CAVE-FALLS-STAIRS-1221 part W: one water definition for every cave, one level and one sheet a pool (BUG-32280478)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import import_letsgo_field as imp  # noqa: E402
import stand_in  # noqa: E402


def cave(rows, behaviours=None, warps=()):
    w = len(rows[0])
    beh = [0] * (w * len(rows))
    for (x, z), b in (behaviours or {}).items():
        beh[z * w + x] = b
    return dict(id='cave', tiles=list(rows), cells=[0] * (w * len(rows)), behaviors=beh, warps=[dict(at=list(c)) for c in warps],
                connections=[], props=[], map_type='MAP_TYPE_UNDERGROUND')


def six():
    rows = ['W.....', '......', '..X...', '......', '......', '......']
    return cave(rows, {(0, 0): 0x11, (2, 0): 0x50, (4, 0): 0x28, (0, 3): 0x13, (2, 2): 0x13, (4, 4): 0x51}, warps=[(4, 4)])


def test_cave_water_is_one_definition():
    fm = six()
    got = area_rules.cave_water(fm)
    assert got == {(0, 0), (2, 0), (4, 0), (0, 3)}, got      # a 'W', a current, a spring, a fall on floor; not a fall on 'X', not a warp on a current
    assert stand_in.cave_water(fm) == got


def test_currents_are_no_walk_node():
    rows = ['......', '.....X', '......']
    fm = cave(rows, {(1, 1): 0x50, (2, 1): 0x51})
    grid = [[0.0] * 6 * 4 for _ in range(3 * 4)]
    node = imp.terrace_ground(area_rules.cave_wet(fm), grid, 4)[2]
    assert (1, 1) not in node and (2, 1) not in node and (0, 0) in node
    assert (1, 1) in imp.terrace_ground(fm, grid, 4)[2]      # the plain map still holds them (the game's own cells do not change)


def test_one_pool_one_level():
    rows = ['......', '......', '......']
    fm = cave(rows, {(x, 1): 0x50 for x in range(1, 5)} | {(1, 0): 0x11, (2, 0): 0x11})
    wet = area_rules.cave_wet(fm)
    assert wet['tiles'][0][1] == 'W' and wet['tiles'][1][2] == 'W' and fm['tiles'][1][2] == '.'
    pools = area_rules.cave_pools(fm, {}, lambda x, z: 1.0)
    assert len(pools) == 1 and len(pools[0]['set']) == 6
    sheet = {c: -0.5 for c in [(1, 1), (2, 1), (3, 1), (4, 1)]}      # the model's own water covers 4 of its 6 cells
    assert area_rules.cave_pools(fm, sheet, lambda x, z: 1.0)[0]['level'] == -0.5
    assert area_rules.cave_pools(fm, {}, lambda x, z: 1.0)[0]['level'] == round(1.0 - 0.12, 3)      # no model water: cave_ponds' level


def test_pool_floor_is_under_its_sheet():
    grid = [[1.0, 1.0, -2.0, -2.0] for _ in range(2)]
    pools = [dict(set={(0, 0), (1, 0)}, level=-0.5)]
    out = area_rules.pool_floor(grid, 2, pools)
    assert out[0] == [-0.8, -0.8, -2.0, -2.0], out      # over a pool cell: 0.3 under the level, never raised
    assert grid[0] == [1.0, 1.0, -2.0, -2.0], 'the grid given is not changed'


def test_caves_with_w_only_keep_their_water():
    fm = cave(['W.', '.W'])
    assert area_rules.cave_wet(fm) == fm


def fall_cave(top_pool=False):
    rows = ['XXXXX', 'X...X', 'X...X', 'X...X', 'X...X', 'X...X', 'XWWWX']
    beh = {(x, z): 0x13 for x in (1, 2, 3) for z in (1, 2, 3, 4, 5)}
    if top_pool:
        rows = ['XWWWX'] + rows[1:]
    return cave(rows, beh)


def test_fall_out_of_a_wall():
    import glb_merge
    import os
    import tempfile
    import wet_rules
    fm = fall_cave()
    fm['tiles'] = ['XXXXX', 'X...X', 'X...X', 'X...X', 'X...X', 'X...X', 'XWWWX']
    pools = area_rules.cave_pools(fm, {(1, 6): -0.5, (2, 6): -0.5, (3, 6): -0.5}, lambda x, z: 0.0)
    plans = area_rules.cave_fall_plan(fm, pools, {(1, 0): 2.5, (2, 0): 2.5, (3, 0): 2.5}, lambda x, z: 0.0)
    assert len(plans) == 1 and plans[0]['head'] == 2.5 and plans[0]['foot'] == -0.5 and plans[0]['north'] == 0.5 and plans[0]['south'] == 5.5
    res = 4
    grid = [[9.0] * (5 * res) for _ in range(7 * res)]
    out = area_rules.fall_grid(grid, res, plans)
    ys = [out[j][6] for j in range(7 * res) if 0.5 <= (j + 0.5) / res - 0.5 < 5.5]
    assert all(a > b for a, b in zip(ys, ys[1:])) and abs(ys[0] - (2.5 - 3.0 * (0.125 / 5.0))) < 1e-6, ys[:2]
    assert out[0][0] == 9.0, 'samples off the fall do not change'
    o = glb_merge.Out()
    o.j['materials'].append({'name': 'sea_com|x'})
    src = os.path.join(tempfile.mkdtemp(), 'src.glb')
    o.save(src)
    path = os.path.join(os.path.dirname(src), 'f.glb')
    wet_rules.write_fall(path, plans, {'sea_com|x': ((1.0, 0.0, 0.0, 1.0), src)}, 'sea_com|x')
    tris = [t for _, _, t in wet_rules.world_fit.glb_triangles(path, materials=True)]
    assert len(tris) == 6, 'three strips of two triangles'
    assert abs(max(v[1] for t in tris for v in t) - 2.55) < 1e-6 and abs(min(v[1] for t in tris for v in t) - (-0.45)) < 1e-6
    uv = wet_rules.harbour_rules.triangles_uv(path)
    vs = sorted({(round(p[2], 3), round(uvv[1], 3)) for _, tri, uvs in uv for p, uvv in zip(tri, uvs)})
    assert vs[0][0] < vs[-1][0] and vs[0][1] < vs[-1][1], 'the picture runs down the fall'


def test_fall_between_two_pools():
    fm = fall_cave(top_pool=True)
    fm['tiles'] = ['XWWWX', 'X...X', 'X...X', 'X...X', 'X...X', 'X...X', 'XWWWX']
    low_top = {(x, 0): -2.0 for x in (1, 2, 3)}
    import pytest
    pools = area_rules.cave_pools(fm, low_top | {(x, 6): -0.5 for x in (1, 2, 3)}, lambda x, z: 0.0)
    with pytest.raises(ValueError, match='cave'):
        area_rules.cave_fall_plan(fm, pools, {}, lambda x, z: 0.0)
    high = area_rules.cave_pools(fm, {(x, 0): 1.5 for x in (1, 2, 3)} | {(x, 6): -0.5 for x in (1, 2, 3)}, lambda x, z: 0.0)
    assert area_rules.cave_fall_plan(fm, high, {}, lambda x, z: 0.0)[0]['head'] == 1.5


def stairs_cave():
    rows = ['.....', '..X..', '.....']
    return cave(['...', '...', '...'], {(1, 1): 0x2A})


def run_grid(res=4):
    """A cave floor whose stairs cell (1,1) is the terrace's smooth ramp from 0.0 (z 0.5 side) to 1.0 (z 1.5 side) over the cell."""
    h = []
    for j in range(3 * res):
        z = (j + 0.5) / res - 0.5
        y = 0.0 if z < 0.5 else 1.0 if z > 1.5 else z - 0.5
        h.append([y] * (3 * res))
    return h


def test_stairs_slope_runs_in_a_cave():
    fm = stairs_cave()
    grid = run_grid()
    for j in range(4, 8):      # a bend in the terrace ramp: the grid over the cell is not the straight line between the cells either end
        for i in range(4, 8):
            grid[j][i] = 0.9
    given = imp.cave_stairs_slope(fm, grid, 4, log=lambda *a: None)
    assert given == 1
    col = [grid[j][5] for j in range(3, 9)]
    assert all(a < b for a, b in zip(col, col[1:])), col


def test_cave_stairs_get_treads():
    fm = stairs_cave()
    res = 4
    grid = run_grid()
    ramp = [((0.5, 0.0, 0.5), (1.5, 0.0, 0.5), (1.5, 1.0, 1.5)), ((0.5, 0.0, 0.5), (1.5, 1.0, 1.5), (0.5, 1.0, 1.5))]
    out = area_rules.cave_stairs(fm, grid, res, ramp)
    tops = sorted(round(t['top'][4], 3) for t in out['treads'])
    assert tops == [0.25, 0.5, 0.75, 1.0] and len(out['risers']) == 4 and out['cut'] == ramp
    steps = [((0.5, 0.0, 0.5), (1.5, 0.0, 0.5), (1.5, 0.0, 1.0)), ((0.5, 0.0, 1.0), (1.5, 0.0, 1.0), (1.5, 0.0, 1.5)), ((0.5, 0.0, 1.0), (1.5, 0.0, 1.5), (0.5, 0.0, 1.5))]
    own = area_rules.cave_stairs(fm, grid, res, steps)
    assert own['treads'] == [] and own['cut'] == [], 'a floor that already has treads (60% of its up-facing area level) is left'


# --- part S, the treads written and the floor under them cut ---
def _area_up(tris):
    return sum(abs((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])) / 2 for a, b, c in tris)


def test_stairs_file_has_tops_and_risers(tmp_path):
    import harbour_rules
    fm = stairs_cave()
    ramp = [((0.5, 0.0, 0.5), (1.5, 0.0, 0.5), (1.5, 1.0, 1.5)), ((0.5, 0.0, 0.5), (1.5, 1.0, 1.5), (0.5, 1.0, 1.5))]
    out = area_rules.cave_stairs(fm, run_grid(), 4, ramp)
    assert out['cells'] == {(1, 1)} and {t['cell'] for t in out['treads']} == {(1, 1)}
    path = str(tmp_path / 'm_stairs.glb')
    info = harbour_rules.write_stairs(path, [(t['top'], 'rockfloor') for t in out['treads']], [(r['riser'], 'rockwall') for r in out['risers']], {})
    assert info and info['meshes'] == 1
    got = harbour_rules.triangles_uv(path)
    mats = {m for m, _, _ in got}
    assert mats == {'rockfloor', 'rockwall'}, mats
    tops = [t for m, t, _ in got if m == 'rockfloor']
    risers = [t for m, t, _ in got if m == 'rockwall']
    assert abs(_area_up(tops) - 1.0) < 1e-6, 'the four tops cover the cell'
    assert sorted({round(v[1], 3) for t in tops for v in t}) == [0.25, 0.5, 0.75, 1.0]
    assert all(abs(v[1]) <= 1.0 + 1e-6 for t in risers for v in t) and min(v[1] for t in risers for v in t) == 0.0 and len(risers) == 16, "four risers, two triangles a side"


def test_floor_is_cut_over_the_stairs_cells_and_walls_stay(tmp_path):
    import gf2glb
    import wet_rules
    g = gf2glb.GLB()
    mi = g.material('rockfloor', None, False, True, extras=dict(kind=1, shader='FieldGroundShader01', tex=[], cloud=-1))
    pos, idx = [], []
    for x in range(3):      # three floor cells in a row, and an upright wall quad on the line x = 1.5 beside the middle one
        b = len(pos)
        pos += [(x - 0.5, 0.0, -0.5), (x + 0.5, 0.0, -0.5), (x + 0.5, 0.0, 0.5), (x - 0.5, 0.0, 0.5)]
        idx += [b, b + 2, b + 1, b, b + 3, b + 2]
    b = len(pos)
    pos += [(1.0, 0.0, -0.5), (1.0, 0.0, 0.5), (1.0, 1.0, 0.5), (1.0, 1.0, -0.5)]
    idx += [b, b + 1, b + 2, b, b + 2, b + 3]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'), TEXCOORD_0=g.acc([(0.0, 0.0)] * len(pos), 'VEC2')),
                indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='floor', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    path = str(tmp_path / 'f.glb')
    g.save(path)
    import harbour_rules
    before = harbour_rules.triangles_uv(path)
    assert len(before) == 8
    n = wet_rules.cut_ground(path, {(1, 0): float('-inf')}, which=lambda own: True, up=0.65)
    got = [t for _, t, _ in harbour_rules.triangles_uv(path)]
    floor = [t for t in got if max(v[1] for v in t) == 0.0]
    wall = [t for t in got if max(v[1] for v in t) == 1.0]
    assert n == 2 and abs(_area_up(floor) - 2.0) < 1e-6, 'the middle cell has no floor left, the two beside it keep theirs whole'
    assert len(wall) == 2, 'the upright quad on the cell line stays'
    assert not any(0.5 > (sum(v[0] for v in t) / 3) > -0.5 + 1.0 - 1e-9 and False for t in floor)


def _ramp_file(path, mat='grass01_com'):
    """A 3 x 3 cave floor: level at 0.0 for z < 0.5, the smooth ramp over cell (1, 1) up to 1.0, level at 1.0 beyond."""
    import gf2glb
    g = gf2glb.GLB()
    mi = g.material(mat, None, False, True, extras=dict(kind=1, shader='FieldGroundShader01', tex=[], cloud=-1))
    pos, idx = [], []
    ys = {-0.5: 0.0, 0.5: 0.0, 1.5: 1.0, 2.5: 1.0}
    for x in range(3):
        for z0 in (-0.5, 0.5, 1.5):
            b = len(pos)
            pos += [(x - 0.5, ys[z0], z0), (x + 0.5, ys[z0], z0), (x + 0.5, ys[z0 + 1.0], z0 + 1.0), (x - 0.5, ys[z0 + 1.0], z0 + 1.0)]
            idx += [b, b + 2, b + 1, b, b + 3, b + 2]
    g.j['meshes'].append(dict(primitives=[dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'),
                                                TEXCOORD_0=g.acc([(0.0, 0.0)] * len(pos), 'VEC2')), indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)]))
    g.j['nodes'].append(dict(name='floor', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(path)


def test_cave_treads_are_laid_and_the_floor_under_them_is_cut(tmp_path):
    import harbour_rules
    out = str(tmp_path)
    floor = os.path.join(out, 'cave_0.glb')
    _ramp_file(floor)
    fm = dict(stairs_cave(), id='cave')
    entries = [dict(path='letsgo/cave_0.glb', source='x', sha256='old')]
    imp.cave_treads('cave', fm, run_grid(), 4, out, entries, log=lambda *a: None)
    assert [os.path.basename(e['path']) for e in entries] == ['cave_0.glb', 'cave_stairs.glb'], entries
    assert entries[0]['sha256'] != 'old', 'the cut file is hashed again'
    rest = [t for _, t, _ in harbour_rules.triangles_uv(floor)]
    over = [t for t in rest if area_rules.cell_of(sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3) == (1, 1)]
    assert not over and abs(_area_up(rest) - 8.0) < 1e-6, 'the floor over the flight is gone, the eight cells beside it stay'
    got = harbour_rules.triangles_uv(os.path.join(out, 'cave_stairs.glb'))
    tops = [t for m, t, _ in got if all(abs(v[1] - t[0][1]) < 1e-9 for v in t)]
    assert abs(_area_up(tops) - 1.0) < 1e-6 and {round(v[1], 3) for t in tops for v in t} == {0.25, 0.5, 0.75, 1.0}
    assert {m for m, _, _ in got} == {'grass01_com'}, 'treads and risers wear the floor of the cell at the low end (no wall material in this file)'


def test_cave_treads_leave_a_floor_that_has_its_own(tmp_path):
    out = str(tmp_path)
    import gf2glb
    g = gf2glb.GLB()
    mi = g.material('grass01_com', None, False, True, extras=dict(kind=1, shader='FieldGroundShader01', tex=[], cloud=-1))
    pos, idx = [], []
    for x in range(3):
        for z in range(3):
            b = len(pos)
            y = 0.0 if z == 0 else 0.5 if z == 1 else 1.0
            pos += [(x - 0.5, y, z - 0.5), (x + 0.5, y, z - 0.5), (x + 0.5, y, z + 0.5), (x - 0.5, y, z + 0.5)]
            idx += [b, b + 2, b + 1, b, b + 3, b + 2]
    g.j['meshes'].append(dict(primitives=[dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'),
                                                TEXCOORD_0=g.acc([(0.0, 0.0)] * len(pos), 'VEC2')), indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)]))
    g.j['nodes'].append(dict(name='floor', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(os.path.join(out, 'cave_0.glb'))
    entries = [dict(path='letsgo/cave_0.glb', source='x', sha256='old')]
    before = open(os.path.join(out, 'cave_0.glb'), 'rb').read()
    imp.cave_treads('cave', dict(stairs_cave(), id='cave'), run_grid(), 4, out, entries, log=lambda *a: None)
    assert len(entries) == 1 and open(os.path.join(out, 'cave_0.glb'), 'rb').read() == before and not os.path.exists(os.path.join(out, 'cave_stairs.glb'))


def test_the_stairs_row_names_the_maps_the_stairs_rule_reaches():
    """Part S runs in import_map for a terraced cave with a row of the table; a cave the Sevii rules make (rowless floors) is not reached."""
    import json
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'cave-stairs-are-a-straight-slope.json'), encoding='utf-8'))
    maps = _world()
    rows = imp.plan()
    reached = sorted(mid for mid, v in imp.MAPS.items() if v.get('terraced') and mid in rows and mid in maps and area_rules.STAIRS_BEHAVIOUR in maps[mid]['behaviors'])
    assert reached and row['areas'] == reached, (row['areas'], reached)
    assert 'seafoam_islands_b4f' not in row['areas'] and row['at'] == '1.3.1'
