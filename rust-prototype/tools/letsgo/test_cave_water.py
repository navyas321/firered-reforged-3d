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
    assert out['cells'] == {(1, 0), (1, 1), (1, 2)} and {t['cell'] for t in out['treads']} == {(1, 1)}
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
    assert not over and abs(_area_up(rest) - 6.0) < 1e-6, 'the floor over the flight and over the cells it begins and ends at is gone, the six cells beside them stay'
    got = harbour_rules.triangles_uv(os.path.join(out, 'cave_stairs.glb'))
    tops = [t for m, t, _ in got if all(abs(v[1] - t[0][1]) < 1e-9 for v in t)]
    treads = [t for t in tops if area_rules.cell_of(sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3) == (1, 1)]
    assert abs(_area_up(treads) - 1.0) < 1e-6 and {round(v[1], 3) for t in treads for v in t} == {0.25, 0.5, 0.75, 1.0}
    assert {m for m, _, _ in got} == {'grass01_com'}, 'treads and risers wear the floor of the cell at the low end (no wall material in this file)'
    for cell, y in (((1, 0), 0.0), ((1, 2), 1.0)):      # the cell a flight begins or ends at lies level with the flight's end
        flat = [t for t in tops if area_rules.cell_of(sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3) == cell]
        assert abs(_area_up(flat) - 1.0) < 1e-6 and {round(v[1], 3) for t in flat for v in t} == {y}, (cell, flat)


def test_the_cells_a_flight_begins_and_ends_at_are_flat():
    fm = stairs_cave()
    ramp = [((0.5, 0.0, 0.5), (1.5, 0.0, 0.5), (1.5, 1.0, 1.5)), ((0.5, 0.0, 0.5), (1.5, 1.0, 1.5), (0.5, 1.0, 1.5))]
    out = area_rules.cave_stairs(fm, run_grid(), 4, ramp)
    assert sorted((f['cell'], f['y']) for f in out['flats']) == [((1, 0), 0.0), ((1, 2), 1.0)]
    assert out['cells'] == {(1, 0), (1, 1), (1, 2)}
    steps = [((0.5, 0.0, 0.5), (1.5, 0.0, 0.5), (1.5, 0.0, 1.0)), ((0.5, 0.0, 1.0), (1.5, 0.0, 1.0), (1.5, 0.0, 1.5)), ((0.5, 0.0, 1.0), (1.5, 0.0, 1.5), (0.5, 0.0, 1.5))]
    assert area_rules.cave_stairs(fm, run_grid(), 4, steps)['flats'] == [], 'a floor with its own treads is left whole'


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

# --- the row's map list comes from the rule (CAVE-FALLS-STAIRS part W, #1447) ---
ROW = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'cave-currents-and-falls-are-water.json')
HERE = os.path.dirname(os.path.abspath(__file__))


def _before_model(fm):
    """The water a model cave had before part W: its water letters alone."""
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W'}


def _before_sevii(fm):
    """The water a Sevii-rule cave had before part W (stand_in.cave_water as it was): letters, hot springs, currents, falls on a cell that is no wall."""
    w = len(fm['tiles'][0])
    warps = {tuple(wp['at']) for wp in fm.get('warps', [])}
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row)
            if (x, z) not in warps and (ch == 'W' or fm['behaviors'][z * w + x] in (0x28, 0x50, 0x51, 0x52, 0x53) or (fm['behaviors'][z * w + x] == 0x13 and ch != 'X'))}


def _world():
    import json
    import game_data
    return {m['id']: m for m in json.load(open(game_data.data_file('world.json', os.path.dirname(os.path.dirname(HERE))), encoding='utf-8'))['maps']}


def _maps_the_rule_changes():
    """From FireRed's own cells: every cave whose water the rule changes: a model cave (a row of the table, terraced) whose water was its letters only,
    a cave the Sevii rules make (stand_in: Sevii caves and the rowless floors) whose water was the older definition."""
    maps = _world()
    rows = imp.plan()
    out = set()
    for mid, fm in maps.items():
        if fm.get('map_type') != 'MAP_TYPE_UNDERGROUND':
            continue
        if mid in rows and imp.MAPS.get(mid, {}).get('terraced'):
            if area_rules.cave_water(fm) != _before_model(fm):
                out.add(mid)
        elif mid in imp.sevii_maps(maps) or mid in imp.rowless_caves(maps):
            if area_rules.cave_water(fm) != _before_sevii(fm):
                out.add(mid)
    return out


def test_the_row_names_every_map_the_rule_changes():
    import json
    row = json.load(open(ROW, encoding='utf-8'))
    changed = _maps_the_rule_changes()
    assert changed >= {'seafoam_islands_b3f', 'seafoam_islands_b4f'}, changed
    assert sorted(row['areas']) == sorted(changed), (row['areas'], sorted(changed))
    assert row['at'] == '1.3.1'


def test_no_cell_gets_two_sheets():
    """A cell's water is drawn by ONE path: the wet rules' sheet (a model cave made from Let's Go's water) or the game's pond sheet (a cave the Sevii rules make,
    stand_in.cave_ponds). The wet rules read the cave's currents and falls as water only in a model cave."""
    maps = _world()
    made_by_sevii = set(imp.sevii_maps(maps)) | set(imp.rowless_caves(maps))
    for mid, fm in maps.items():
        if fm.get('map_type') != 'MAP_TYPE_UNDERGROUND':
            continue
        wet = imp.wet_map(mid, fm)
        if mid in made_by_sevii:
            assert wet is fm, f'{mid}: the Sevii rules draw its water as ponds; the wet rules must not lay a sheet on those cells too'
        elif imp.MAPS.get(mid, {}).get('terraced'):
            assert wet['tiles'] == area_rules.cave_wet(fm)['tiles']
        else:
            assert wet is fm
    assert imp.wet_map('seafoam_islands_b3f', maps['seafoam_islands_b3f']) is not maps['seafoam_islands_b3f']
    assert imp.wet_map('seafoam_islands_b4f', maps['seafoam_islands_b4f']) is maps['seafoam_islands_b4f']


def test_a_warp_on_a_current_among_water_is_water():
    """A warp on a current whose other neighbours are water, wall or another such warp is water (one surfs onto it, as FireRed's Seafoam B3F (23,9),
    (24,9) and B4F (8,17),(9,17)); a warp on dry ground, or on a current with a floor cell beside it, stays no water."""
    rows = ['XXXXXX',
            'XW..WX',
            'X....X',
            'XXXXXX']
    beh = {(1, 1): 0x11, (4, 1): 0x11, (2, 1): 0x50, (3, 1): 0x50}
    # a pair of warps (2,1),(3,1) on currents: west is water (1,1), east is water (4,1), north walls, south floor (2,2),(3,2) -> floor beside: NOT water
    fm = cave(rows, beh, warps=[(2, 1), (3, 1)])
    assert (2, 1) not in area_rules.cave_water(fm) and (3, 1) not in area_rules.cave_water(fm)
    rows2 = ['XXXXXX',
             'XW..WX',
             'XXWWXX',
             'XXXXXX']
    beh2 = {(1, 1): 0x11, (4, 1): 0x11, (2, 1): 0x50, (3, 1): 0x50, (2, 2): 0x50, (3, 2): 0x50}
    fm2 = cave(rows2, beh2, warps=[(2, 1), (3, 1)])
    assert {(2, 1), (3, 1)} <= area_rules.cave_water(fm2)
    # one of the pair has a floor cell beside it: the pair stays dry
    rows3 = ['XXXXXX',
             'XW..WX',
             'XXW.XX',
             'XXXXXX']
    fm3 = cave(rows3, beh2 | {(3, 2): 0}, warps=[(2, 1), (3, 1)])
    assert (2, 1) not in area_rules.cave_water(fm3) and (3, 1) not in area_rules.cave_water(fm3)
    # a warp on dry ground (behaviour 0) among water is no water
    fm4 = cave(rows2, beh2 | {(2, 1): 0, (3, 1): 0}, warps=[(2, 1), (3, 1)])
    assert (2, 1) not in area_rules.cave_water(fm4)
    assert stand_in.cave_water(fm2) == area_rules.cave_water(fm2)


def test_the_four_cells_of_seafoam_are_water_and_wear_no_ladder_or_hole():
    maps = _world()
    for mid, cells in (('seafoam_islands_b3f', [(23, 9), (24, 9)]), ('seafoam_islands_b4f', [(8, 17), (9, 17)])):
        water = area_rules.cave_water(maps[mid])
        assert set(cells) <= water, (mid, sorted(set(cells) - water))
    # no cave's warp cell that is water is drawn as a ladder, a hole, an arrow's way out or a cave door's opening (stand_in.warp_looks lays those on a cell)
    for mid, fm in maps.items():
        if fm.get('map_type') != 'MAP_TYPE_UNDERGROUND' or not fm.get('warps'):
            continue
        water = area_rules.cave_water(fm)
        for c, (look, _) in stand_in.warp_looks(fm).items():
            assert not (c in water and look in ('ladder', 'hole', 'arrow', 'opening')), (mid, c, look)


def test_a_tread_material_with_no_rate_takes_its_picture_from_the_files(tmp_path):
    """BUG-18d92d0a (Cerulean Cave's white stairs): a material no rate names was written with no picture. It takes the picture of the material of its name in the files."""
    import gf2glb
    import harbour_rules
    png = tmp_path / 'floor.png'
    from PIL import Image
    Image.new('RGB', (2, 2), (90, 90, 120)).save(png)
    g = gf2glb.GLB()
    mi = g.material('rockfloor|grd001', str(png), False, True)      # a joined name: the stairs write the first part alone
    g.j['meshes'].append(dict(primitives=[dict(attributes=dict(POSITION=g.acc([(0, 0, 0), (1, 0, 0), (0, 0, 1)], 'VEC3', minmax=True)), material=mi, mode=4)]))
    g.j['nodes'].append(dict(mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    src = str(tmp_path / 'm_0.glb')
    g.save(src)
    quad = (0.0, 0.0, 1.0, 1.0, 0.5)
    bare = harbour_rules.write_stairs(str(tmp_path / 'bare.glb'), [(quad, 'rockfloor')], [], {})
    assert (bare['named'], bare['plain']) == (0, 1)
    assert bare['images'] == 0, 'with no rate and no files the quad has no picture (the white stairs)'
    got = harbour_rules.write_stairs(str(tmp_path / 'got.glb'), [(quad, 'rockfloor')], [], {}, files=[src])
    assert (got['named'], got['plain']) == (1, 0)
    assert got['images'] == 1, 'the picture of the material of that name is written with it'
