"""BUG-32280478: FireRed's flat terrace drawn on Let's Go's ramp takes one height per run of one level (made-up maps, no game file needed)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as f  # noqa: E402
import terrain  # noqa: E402

RES = 4


def fm_of(rows, levels):
    """rows of tiles; `levels` the same shape of elevation digits: the cell word keeps the elevation in bits 12 to 15."""
    w = len(rows[0])
    cells = [int(levels[z][x]) << 12 for z in range(len(rows)) for x in range(w)]
    return {'id': 'seafoam_islands_b3f', 'tiles': rows, 'cells': cells, 'behaviors': [0] * (w * len(rows)), 'warps': [], 'connections': []}


def grid_of(w, h, height):
    return [[height((i + 0.5) / RES - 0.5, (j + 0.5) / RES - 0.5) for i in range(w * RES)] for j in range(h * RES)]


def worst_same_level_gap(fm, grid):
    tiles, cells = fm['tiles'], fm['cells']
    H, W = len(tiles), len(tiles[0])
    gap = 0.0
    for z in range(H):
        for x in range(W):
            for x2, z2 in ((x + 1, z), (x, z + 1)):
                if x2 < W and z2 < H and tiles[z][x] == '.' == tiles[z2][x2] and cells[z * W + x] >> 12 == cells[z2 * W + x2] >> 12:
                    gap = max(gap, abs(terrain.sample(RES, grid, x, z) - terrain.sample(RES, grid, x2, z2)))
    return gap


def test_a_terrace_laid_on_a_ramp_has_no_two_same_level_neighbours_far_apart():
    rows = ['.' * 9] * 3
    fm = fm_of(rows, ['444444444'] * 3)
    grid = grid_of(9, 3, lambda x, z: 0.2 * x)      # a ramp of 0.2 a cell: 1.6 over the run
    assert worst_same_level_gap(fm, grid) > 0.15
    assert max(terrain.sample(RES, grid, x, 1) for x in range(9)) - min(terrain.sample(RES, grid, x, 1) for x in range(9)) > 1.0
    f.level_terrace_runs(fm, grid, RES, log=lambda *_: None)
    assert worst_same_level_gap(fm, grid) <= 0.2


def test_two_levels_side_by_side_keep_their_own_heights():
    rows = ['.' * 8] * 2
    fm = fm_of(rows, ['11114444'] * 2)
    grid = grid_of(8, 2, lambda x, z: -0.8 if x < 3.5 else 1.0 + 0.1 * (x - 4))
    f.level_terrace_runs(fm, grid, RES, log=lambda *_: None)
    assert abs(terrain.sample(RES, grid, 1, 0) + 0.8) < 0.01      # the low level is untouched
    assert abs(terrain.sample(RES, grid, 5, 0) - terrain.sample(RES, grid, 7, 0)) < 0.01      # the high level is one height


def test_a_flat_run_and_a_wall_are_left_alone():
    rows = ['...X...'] * 2
    fm = fm_of(rows, ['4444444'] * 2)
    grid = grid_of(7, 2, lambda x, z: 0.5)
    before = [r[:] for r in grid]
    assert f.level_terrace_runs(fm, grid, RES, log=lambda *_: None) == 0
    assert grid == before
    assert len(f.terrace_runs(fm)) == 2      # the wall parts the run in two
