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
