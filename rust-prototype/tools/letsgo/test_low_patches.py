import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import area_rules  # noqa: E402


def fm(tiles, elevation=3):
    w = len(tiles[0])
    return dict(id='made', tiles=tiles, behaviors=[0] * (w * len(tiles)), cells=[elevation << 12] * (w * len(tiles)))


def flat(tiles, low, depth=-0.4):
    res = 2
    grid = [[0.0] * (len(tiles[0]) * res) for _ in range(len(tiles) * res)]
    for x, z in low:
        for j in range(z * res, (z + 1) * res):
            for i in range(x * res, (x + 1) * res):
                grid[j][i] = depth
    return res, grid


def test_a_low_patch_of_walked_cells_is_lifted_with_the_low_ground_beside_it_to_the_edge():
    """BUG-290053d1: the walked cells round Route 7's hut and the ground west of them lay under the level."""
    tiles = ['......', 'X.....', 'X.....', 'XX....']
    low = [(1, 1), (1, 2), (0, 1), (0, 2), (0, 3), (1, 3)]
    res, grid = flat(tiles, low)
    mark = [[False] * len(grid[0]) for _ in grid]
    laid = area_rules.lay_low_patches(fm(tiles), mark, grid, res)
    assert all(v == 0.0 for row in grid for v in row) and len(laid) == len(low) * res * res and mark[res][0]


def test_a_large_low_stretch_and_another_elevation_stay():
    tiles = ['.' * 8] * 16
    res, grid = flat(tiles, [(x, z) for x in range(8) for z in range(9, 16)])
    before = [row[:] for row in grid]
    assert area_rules.lay_low_patches(fm(tiles), [[False] * len(grid[0]) for _ in grid], grid, res) == set() and grid == before
    res, grid = flat(['....'], [(0, 0)])
    other = fm(['....'])
    other['cells'][0] = 4 << 12
    assert area_rules.lay_low_patches(other, [[False] * 8 for _ in grid], grid, res) == set()
