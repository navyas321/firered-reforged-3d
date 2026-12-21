"""Rule F (vp-ground-drop, D-1273, D-1287 'All A', VP-GROUND-DESIGN section 3 and 4): after rule W, a drop of Let's Go's ground between cells FireRed has on
one level moves to FireRed's own wall, water or ledge. The smaller closed part (a pocket) takes the level of the side it joins; two open sides stay as
they are (S-31 eases them); a cell no walk can reach keeps Let's Go's ground. Hand-made tiles and grids, the real windows of the shipped 1.2.1 maps
(Route 22's hill row, Viridian's gym strip, Pewter's ledge gap, Route 22's north-east corner)."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import drop_ground as dg  # noqa: E402
import import_letsgo_field as f  # noqa: E402
import test_walk_ground as tw  # noqa: E402
import terrain  # noqa: E402
import walk_ground as wg  # noqa: E402

RES = 4
QUIET = lambda *_: None  # noqa: E731
JUMP_SOUTH = 0x3B
STAIRS = 0x2A


def grid_of(w, h, height):
    """A res-4 grid of w x h cells, each sample at height(x, z) of its tile coordinates."""
    return [[round(height((i + 0.5) / RES - 0.5, (j + 0.5) / RES - 0.5), 3) for i in range(w * RES)] for j in range(h * RES)]


def fm_of(rows, sides=(), stairs=(), warps=()):
    """A map of tiles; every ledge cell ('L') is jumped south; `stairs` cells have the rock stairs behaviour; `sides` the borders another map meets."""
    w = len(rows[0])
    behaviors = [JUMP_SOUTH if ch == 'L' else (STAIRS if (i % w, i // w) in stairs else 0) for i, ch in enumerate(''.join(rows))]
    return dict(id='t', tiles=rows, behaviors=behaviors, connections=[dict(direction=d, map='x', offset=0) for d in sides],
                warps=[dict(at=list(c), map='y', to=[0, 0]) for c in warps])


def cells_of(fm, skip=()):
    return wg.walk_cells(fm) - set(skip)


def samples_of(cells):
    return tw.samples_of(cells)


def ramps(fm, grid):
    """S-16 (c) as import_map lists it: walkable cells where the ground rises over three cells by more than a ledge's drop, no ledge in the run."""
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    out = []
    for z in range(h):
        for x in range(w):
            if fm['tiles'][z][x] in 'XWL':
                continue
            here = terrain.sample(RES, grid, x, z)
            for dx, dz in ((3, 0), (0, 3)):
                if x + dx < w and z + dz < h and fm['tiles'][z + dz][x + dx] not in 'XW' and not any(
                        fm['tiles'][z + k * (dz > 0)][x + k * (dx > 0)] == 'L' for k in range(4)):
                    if abs(terrain.sample(RES, grid, x + dx, z + dz) - here) > f.LEDGE_STEP:
                        out.append((x, z))
                        break
    return out


def values(grid, cells):
    return {grid[j][i] for i, j in samples_of(cells)}


def apply(fm, grid, **kw):
    return dg.apply(fm, grid, RES, cells_of(fm), **kw)


# ---- Route 22, hill row (design section 4, rule F, window 1)

def route22_hill():
    rows = ['XXXXXXL', '.......', '.......', '.......', 'XXXXXX.', 'XXXXXXL']      # x28-34, z3-8
    fm = fm_of(rows, sides=['left'])
    road = tw.quad(-0.5, 6.5, -0.5, 5.5, 3.5)
    top = tw.quad(1.4, 4.4, 3.2, 5.5, 5.0)      # a flat rock top at 5.00 over x 29.4-32.4 whose edge overhangs row 6
    wall = [((1.4, 3.5, 3.2), (1.4, 5.0, 3.2), (4.4, 3.5, 3.2)), ((4.4, 3.5, 3.2), (1.4, 5.0, 3.2), (4.4, 5.0, 3.2))]
    return fm, road + top + wall, tw.mask(7, 6, [])


def test_route_22_hill_row_reads_the_road_where_the_hill_top_overhangs_it():
    fm, tris, water = route22_hill()
    old, grid, changed, holes, cells = tw.rule_w(fm, tris, water)
    assert 5.0 in values(grid, [(x, 3) for x in range(1, 6)]), 'rule W alone leaves the overhang: the top faces up and is no water'
    after_w = [r[:] for r in grid]
    dg.apply(fm, grid, RES, cells)
    assert values(grid, [(x, 3) for x in range(1, 6)]) == {3.5}, 'cells (29..33,6) read the road on every sample'
    for z in (1, 2):
        assert [grid[j] for j in range(z * RES, z * RES + RES)] == [after_w[j] for j in range(z * RES, z * RES + RES)], 'rows 4 and 5 do not move'
    assert 5.0 in values(grid, [(x, 4) for x in range(1, 6)]) and all(
        grid[j][i] == old[j][i] for i, j in samples_of([(x, 4) for x in range(0, 6)])), 'the blocked cells (29..33,7) keep the hill at 5.00'
    f.level_walkable(fm, grid, RES, log=QUIET)
    assert f.riser_pairs(fm, grid, RES) == [] and ramps(fm, grid) == [], 'no ramp cell'


# ---- Viridian, gym strip (window 2): FireRed's ledge is two rows south of Let's Go's bank; the owner's answer 'All A' raises the two rows

GYM = ['X' * 19,                                  # x24-41 and a blocked x42; z3-13
       'XXXX' + '.' * 14 + 'X',
       '.' * 18 + 'X',
       '.' * 18 + 'X',
       '.' * 9 + 'XXXXXX' + '...' + 'X',
       '.' * 9 + 'XXXXXX' + '...' + 'X',
       'XXXXX....XXXXXX...X',
       'XXXXX...X..XXX....X',
       'XXXXX' + '.' * 13 + 'X',
       '...XXLLLLLLLLLLLLLX',
       '.' * 18 + 'X']


def gym():
    fm = fm_of(GYM, sides=['left'])
    # Let's Go: a terrace at 4.00 to z 9.9, a bank, the town at 3.50 south of it; no drop at the ledge row at all
    grid = grid_of(len(GYM[0]), len(GYM), lambda x, z: 4.0 if z + 3 < 9.9 else 3.5)
    return fm, grid


def test_viridian_gym_rows_between_the_bank_and_the_ledge_rise_to_the_gym_level_and_the_drop_falls_on_the_ledge():
    fm, grid = gym()
    old = [r[:] for r in grid]
    cells = cells_of(fm)
    pocket = [(x - 24, z - 3) for z in (10, 11) for x in range(29, 42) if (x - 24, z - 3) in cells]
    assert 3.5 in values(grid, pocket), "Let's Go has the town level on these rows"
    assert {terrain.sample(RES, grid, x - 24, 12 - 3) for x in range(29, 42)} == {3.5}, "and no drop at the ledge row"
    assert dg.apply(fm, grid, RES, cells)
    assert values(grid, pocket) == {4.0}, 'walked cells of rows 10 and 11, x29-41, read 4.00'
    assert values(grid, [(x - 24, 13 - 3) for x in range(24, 42)]) == {3.5}, 'row 13 stays 3.50'
    for x in range(29, 42):
        assert f.ledge_stepped(RES, grid, x - 24, 12 - 3, (0, 1)), x
    f.level_walkable(fm, grid, RES, log=QUIET)
    assert f.riser_pairs(fm, grid, RES) == [], 'no pair of side-by-side walked cells stands over the riser limit'
    before = [r[:] for r in grid]
    assert f.ledge_ground(fm, grid, RES, QUIET) == 0 and grid == before, 'the ledge is stepped: ledge_ground builds no ridge there'
    assert ramps(fm, grid) == []
    assert all(grid[j][i] == old[j][i] for i, j in samples_of([(x, z) for z in range(0, 6) for x in range(0, 18)])), 'the terrace does not move'


# ---- Pewter, ledge gap (window 3): both sides open, so a slope is right

def test_an_open_ledge_end_stays_a_slope():
    rows = ['.......', '.......', '.......', 'LL...XL', '.......', '.......']      # x14-20, z4-9
    fm = fm_of(rows, sides=['left', 'right', 'up', 'down'])
    grid = grid_of(7, 6, lambda x, z: 6.8 if z < 3.0 else 6.3)
    before = [r[:] for r in grid]
    assert apply(fm, grid) == set() and grid == before
    twin = [r[:] for r in grid]
    f.level_walkable(fm, grid, RES, log=QUIET)
    f.level_walkable(fm, twin, RES, log=QUIET)
    assert grid == twin


# ---- the pocket rule

STEP = ['XXXXXXXXXXXXXXXXX', 'X...............X', 'XXXXXXXXXXXXXXXXX']      # a closed strip: 3 cells, then 12


def test_the_smaller_pocket_gives():
    fm = fm_of(STEP)
    grid = grid_of(17, 3, lambda x, z: 3.0 if x < 3.5 else 4.0)
    old = [r[:] for r in grid]
    apply(fm, grid)
    assert values(grid, [(x, 1) for x in range(1, 4)]) == {4.0}, 'the 3 take the 12\'s level'
    assert all(grid[j][i] == old[j][i] for i, j in samples_of([(x, 1) for x in range(4, 16)]))
    assert all(grid[j][i] == old[j][i] for i, j in samples_of([(x, z) for z in (0, 2) for x in range(17)])), 'the walls keep their ground'


def test_an_open_side_never_gives_a_closed_pocket_does():
    fm = fm_of(['XXXXXXXXXXXXXXXXX', '................X', 'XXXXXXXXXXXXXXXXX'], sides=['left'])
    grid = grid_of(17, 3, lambda x, z: 3.0 if x < 3.5 else 4.0)
    old = [r[:] for r in grid]
    apply(fm, grid)
    assert all(grid[j][i] == old[j][i] for i, j in samples_of([(x, 1) for x in range(0, 4)])), 'the side that meets another map keeps its level'
    assert values(grid, [(x, 1) for x in range(4, 16)]) == {3.0}, 'the closed 12 take it'


def test_a_pocket_never_includes_the_first_row_at_a_border_another_map_meets():
    rows = ['XXXXXXXX', '.......X', 'XXXXXXXX']
    fm = fm_of(rows, sides=['left'])
    grid = grid_of(8, 3, lambda x, z: 3.0 if x < 2.5 else 4.0)      # the border side is the smaller part: it is open, so it does not give
    old = [r[:] for r in grid]
    apply(fm, grid)
    assert [row[0] for row in grid] == [row[0] for row in old]
    assert all(grid[j][i] == old[j][i] for i, j in samples_of([(x, 1) for x in range(0, 3)])), 'the border cells stay'
    assert values(grid, [(x, 1) for x in range(3, 7)]) == {3.0}
    shut = fm_of(rows)      # no map meets it: the same three cells are a closed pocket and give
    g2 = grid_of(8, 3, lambda x, z: 3.0 if x < 2.5 else 4.0)
    apply(shut, g2)
    assert values(g2, [(x, 1) for x in range(0, 7)]) == {4.0}


def test_a_stairs_cell_is_a_way_out_so_a_part_beside_one_is_no_pocket():
    rows = ['XXXXXXXXXXXXXXXXX', '................X', 'XXXXXXXXXXXXXXXXX']
    fm = fm_of(rows, stairs=[(0, 1)])
    grid = grid_of(17, 3, lambda x, z: 3.0 if x < 3.5 else 4.0)
    apply(fm, grid)
    assert values(grid, [(x, 1) for x in range(1, 4)]) == {3.0}, 'the cells beside the stairs keep their level: the stairs lead on'
    assert values(grid, [(x, 1) for x in range(4, 16)]) == {3.0}, 'the closed part takes theirs'
    shut = fm_of(rows)
    twin = grid_of(17, 3, lambda x, z: 3.0 if x < 3.5 else 4.0)
    apply(shut, twin)
    assert values(twin, [(x, 1) for x in range(1, 16)]) == {4.0}, 'with no stairs both parts are closed and the smaller gives'


def test_a_sample_the_caller_keeps_is_not_touched_and_is_no_wall():
    fm = fm_of(STEP)
    grid = grid_of(17, 3, lambda x, z: 3.0 if x < 3.5 else 4.0)
    before = [r[:] for r in grid]
    apply(fm, grid, keep=lambda i, j: i >= 16)      # a bridge deck on the right: the strip leads onto it
    assert grid == before


def test_a_real_slope_stays():
    fm = fm_of(['X' * 14, 'X' + '.' * 12 + 'X', 'X' * 14])
    grid = grid_of(14, 3, lambda x, z: 0.2 * x)      # 0.2 a cell: a hill the walk climbs; a quarter tile is 0.05
    before = [r[:] for r in grid]
    assert apply(fm, grid) == set() and grid == before


def test_no_closed_part_is_made_a_new_riser_by_a_neighbour_that_gives_later():
    # three closed parts in a row at 3.0, 3.6, 4.4: the smallest gives to the middle one, which gives to the biggest: all end at 4.4
    rows = ['X' * 20, 'X' + '.' * 18 + 'X', 'X' * 20]
    fm = fm_of(rows)
    grid = grid_of(20, 3, lambda x, z: 3.0 if x < 2.5 else (3.6 if x < 7.5 else 4.4))
    apply(fm, grid)
    assert values(grid, [(x, 1) for x in range(1, 19)]) == {4.4}


# ---- cells no walk can reach (question 3: the owner leaves Let's Go's hill there)

def world_pair():
    a = dict(id='a', tiles=['..X...', '..X.X.', 'XXX.X.', '....X.'], connections=[dict(direction='right', offset=0, map='b')], warps=[dict(at=[0, 0], map='c', to=[1, 1])])
    shut = {'b': dict(id='b', tiles=['XXX', 'XXX', 'XXX', 'XXX'], connections=[], warps=[])}
    opened = {'b': dict(id='b', tiles=['XXX', '...', '...', 'XXX'], connections=[], warps=[])}
    return a, shut, opened


EAST = {(3, 0), (4, 0), (5, 0), (3, 1), (5, 1), (3, 2), (5, 2), (0, 3), (1, 3), (2, 3), (3, 3), (5, 3)}


def test_a_cell_a_walk_reaches_is_one_joined_to_a_warp_or_to_a_cell_the_other_map_lets_one_step_on():
    a, shut, opened = world_pair()
    assert area_rules.reached(a, shut) == {(0, 0), (1, 0), (0, 1), (1, 1)}, 'the warp at (0,0): a map whose border cells are all walls gives no way in'
    assert area_rules.unreached(a, shut) == EAST
    got = area_rules.reached(a, opened)
    assert EAST <= got and area_rules.unreached(a, opened) == set(), "(5,1) and (5,2) face open cells of the other map: the whole stretch they join is reached"


def test_a_map_with_no_way_in_known_leaves_every_cell_reached():
    assert area_rules.unreached(dict(id='t', tiles=['..', '..'], connections=[], warps=[]), {}) == set()
    assert area_rules.unreached(dict(id='t', tiles=['..', '..']), None) == set()


NE_CORNER = {(45, 0), (46, 0), (47, 0), (43, 1), (45, 1), (46, 1), (47, 1), (43, 2), (47, 2), (43, 3), (44, 3), (45, 3), (43, 4), (44, 4), (45, 4), (46, 4), (47, 4)}


def test_route_22_north_east_corner_is_left_out_and_row_6_kept():
    import register_areas
    try:
        maps = register_areas.world()
    except FileNotFoundError as e:
        print('skipped:', e)
        return
    fm = maps['route22']
    assert area_rules.unreached(fm, maps) == NE_CORNER
    got = area_rules.reached(fm, maps)
    assert all((x, 6) in got for x in range(42, 48)) and not (NE_CORNER & got)


def test_on_a_cell_no_walk_reaches_rules_w_f_and_s31_change_no_sample():
    rows = ['XXXXXXXXXXXXXX', '..............', '..............', 'XXXXXXXXXXXXXX']
    fm = fm_of(rows, sides=['left'])
    lost = {(x, z) for x in range(7, 14) for z in (1, 2)}      # the right half: no walk reaches it, Let's Go's hill stands there
    grid = grid_of(14, 4, lambda x, z: 4.0 if x < 6.5 else 4.9)
    before = [r[:] for r in grid]
    assert (6, 1) in wg.walk_cells(fm, skip=lost) and not (wg.walk_cells(fm, skip=lost) & lost)
    dg.apply(fm, grid, RES, cells_of(fm, lost))
    f.level_walkable(fm, grid, RES, log=QUIET, skip=lost)
    assert grid == before
    f.level_walkable(fm, grid, RES, log=QUIET)
    assert grid != before, 'without the skip S-31 flattens the hill into the road, as 1.2.1 did'
    assert f.riser_pairs(fm, before, RES, skip=lost) == [] and f.riser_pairs(fm, before, RES)


def test_the_map_s_own_steps_without_its_seams_take_rule_f_and_the_skip_too():
    fm = fm_of(STEP)
    level = grid_of(17, 3, lambda x, z: 3.0 if x < 3.5 else 4.0)
    keep = [r[:] for r in level]
    still = f.without_seams(fm, level, RES, drop=lambda g: dg.apply(fm, g, RES, cells_of(fm)))
    assert level == keep, 'the level is not changed'
    assert values(still, [(x, 1) for x in range(1, 16)]) == {4.0}


# ---- the Setup row

def _row():
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    return json.load(open(os.path.join(root, 'a-drop-inside-one-level-falls-on-firereds-own-wall.json'), encoding='utf-8'))


def test_the_drop_row_names_the_maps_on_lets_gos_ground():
    row = _row()
    assert row['at'] == '1.2.2'
    assert sorted(row['areas']) == sorted(tw.LETSGO_GROUND_MAPS) and len(row['areas']) == 38
