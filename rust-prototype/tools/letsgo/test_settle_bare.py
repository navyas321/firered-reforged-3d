"""lavender-slab (BUG-65bc14c9): the grid under a sample the map no longer draws takes the ground beside it. Made-up grids, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import terrain  # noqa: E402


def test_a_removed_raised_strip_leaves_no_step_in_the_grid():
    # Lavender: a 2 x 3 block of samples read at 0.33 over a road at 3.92, taken away by the strip rule and marked bare (so the game draws ground there)
    grid = [[3.92] * 8 for _ in range(8)]
    bare = [(j, i) for j in range(3, 6) for i in range(2, 4)]
    for j, i in bare:
        grid[j][i] = 4.25
    holes = [[False] * 8 for _ in range(8)]
    for j, i in bare:
        holes[j][i] = True
    moved = terrain.settle_bare_grid(grid, holes, bare)
    assert len(moved) == 6 and all(abs(grid[j][i] - 3.92) < 1e-9 for j, i in bare)
    assert grid[0][0] == 3.92 and grid[7][7] == 3.92


def test_a_bare_sample_takes_the_nearest_ground_of_its_column_not_a_far_one():
    grid = [[0.0] * 3 for _ in range(6)]
    for j in range(4, 6):
        grid[j][1] = 1.0                      # a step further down the column
    grid[2][1] = 9.0                          # the removed piece
    holes = [[False] * 3 for _ in range(6)]
    holes[2][1] = True
    terrain.settle_bare_grid(grid, holes, [(2, 1)])
    assert grid[2][1] == 0.0                  # the row above (distance 1) beats the step (distance 2)


def test_a_sample_that_did_not_move_is_not_counted():
    grid = [[1.0] * 4 for _ in range(4)]
    holes = [[False] * 4 for _ in range(4)]
    holes[1][1] = True
    assert terrain.settle_bare_grid(grid, holes, [(1, 1)]) == []


def test_the_samples_under_a_removed_strip_are_the_ones_whose_middle_is_in_its_box():
    # res 4: sample i stands at x = (i + 0.5) / 4 - 0.5; a box x 1.0..1.5, z 2.0..2.5 holds the samples 6..8 by 10..12 (half a sample wider)
    got = terrain.samples_under([(1.0, 1.5, 2.0, 2.5)], 4, 5, 5)
    assert got and all(0.875 <= (i + 0.5) / 4 - 0.5 <= 1.625 and 1.875 <= (j + 0.5) / 4 - 0.5 <= 2.625 for j, i in got)
    assert (10, 6) in got and (0, 0) not in got and (19, 19) not in got


def test_only_the_samples_under_a_strip_are_settled_so_a_slope_the_model_left_a_hole_in_keeps_its_height():
    grid = [[0.0] * 6 for _ in range(6)]
    grid[1][1] = 0.3                      # under a removed strip
    grid[4][4] = 0.3                      # a hole of a sloped model: not ours
    holes = [[False] * 6 for _ in range(6)]
    holes[1][1] = holes[4][4] = True
    terrain.settle_bare_grid(grid, holes, [(1, 1)])
    assert grid[1][1] == 0.0 and grid[4][4] == 0.3


def test_the_setup_row_names_lavender_the_one_map_with_a_removed_strip():
    import json
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'removed-strips-leave-no-block-of-game-ground.json'), encoding='utf-8'))
    assert row['areas'] == ['lavender'] and row['at'] == '1.2.1'


# Lavender's own samples, read from the 1.2.1 made height file (rows z 15.12..18.38, columns x 4.6..7.4: res 4, the map 24 x 20 tiles) and the strip's box
# (the town model's part (49,304): x 6.05..6.65, z 15.86..18.31). The samples under the strip are HOLES already when bare_samples runs (the reshaped
# ground's footprint), so `bare` is empty there and 1.2.1 settled nothing.
LAV_J0, LAV_I0 = 61, 22
LAV_HOLES = [
    '000000000000',
    '000000000000',
    '000000000000',
    '011111111000',
    '001111111000',
    '000111111000',
    '000011111000',
    '011111111000',
    '001111111000',
    '000111111000',
    '000011111000',
    '000010100000',
    '000010000000',
]
LAV_GRID = [
    [3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919],
    [3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919],
    [3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919],
    [3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919, 3.919],
    [3.919, 3.919, 3.919, 3.919, 4.252, 4.252, 3.982, 3.919, 3.919, 3.919, 3.919, 3.919],
    [3.919, 3.919, 3.919, 3.919, 3.982, 3.982, 3.982, 3.919, 3.919, 3.919, 3.919, 3.919],
    [3.919, 3.919, 3.919, 3.919, 3.982, 3.982, 3.982, 3.919, 3.919, 3.919, 3.919, 3.919],
    [3.919, 3.919, 3.919, 3.919, 3.982, 3.982, 3.982, 3.919, 3.919, 3.919, 3.919, 3.919],
    [3.919, 3.919, 3.919, 3.919, 4.252, 4.252, 3.982, 3.919, 3.919, 3.919, 3.919, 3.919],
    [3.919, 3.919, 3.919, 3.919, 4.252, 4.252, 4.252, 3.919, 3.919, 3.919, 3.919, 3.919],
    [3.919, 3.919, 3.919, 3.919, 4.252, 4.252, 4.252, 3.919, 3.919, 3.919, 3.919, 3.919],
    [3.919, 3.919, 3.919, 3.919, 4.252, 4.252, 4.252, 3.919, 3.919, 3.919, 3.919, 3.919],
    [3.919, 3.919, 3.919, 3.919, 4.252, 4.252, 4.252, 3.919, 3.919, 3.919, 3.919, 3.919],
]
LAV_STRIP = (6.05, 6.65, 15.86, 18.31)


def _lavender():
    res, w, h = 4, 24, 20
    grid = [[3.919] * (w * res) for _ in range(h * res)]
    holes = [[False] * (w * res) for _ in range(h * res)]
    for r, (hr, gr) in enumerate(zip(LAV_HOLES, LAV_GRID)):
        for c, (hv, gv) in enumerate(zip(hr, gr)):
            holes[LAV_J0 + r][LAV_I0 + c] = hv == '1'
            grid[LAV_J0 + r][LAV_I0 + c] = gv
    return res, w, h, grid, holes


def _block_is_the_road(grid, targets):
    for j, i in targets:
        assert abs(grid[j][i] - 3.919) < 1e-9, f'sample ({j}, {i}) stands at {grid[j][i]}, the road is 3.919'
    assert max(max(row) for row in grid[:LAV_J0 + 3]) == 3.919      # nothing above the block moved or rose


def _settle_as_1_2_1_did(grid, holes, under):
    """The importer's call in 1.2.1: only the `bare` samples (dry, not a hole) under the strip; the donors are every non-hole sample."""
    bare = [s for s in under if not holes[s[0]][s[1]]]
    return terrain.settle_bare_grid(grid, holes, [b for b in bare if b in under])


def test_lavenders_own_hole_samples_under_the_removed_strip_take_the_road_height():
    res, w, h, grid, holes = _lavender()
    under = terrain.samples_under([LAV_STRIP], res, w, h)
    targets = sorted(s for s in under if holes[s[0]][s[1]])
    assert len(targets) > 12                      # the block is hole samples, and none of them is `bare` (not a hole)
    terrain.settle_bare_grid(grid, holes, targets, skip=under)
    _block_is_the_road(grid, targets)


def test_the_1_2_1_call_left_lavenders_block_at_the_strips_height():
    # the same real shape through the 1.2.1 call: it fails the check above on the block's height (4.252 over the road's 3.919)
    res, w, h, grid, holes = _lavender()
    under = terrain.samples_under([LAV_STRIP], res, w, h)
    targets = sorted(s for s in under if holes[s[0]][s[1]])
    assert _settle_as_1_2_1_did(grid, holes, under) == []
    try:
        _block_is_the_road(grid, targets)
    except AssertionError as e:
        assert '4.252' in str(e) and 'the road is 3.919' in str(e)
    else:
        raise AssertionError('the 1.2.1 call was expected to leave the block at the strips height')


def test_a_donor_under_the_strip_is_never_read_as_the_ground_beside_it():
    # a column whose nearest non-hole samples are under the strip (still at its height) reads past them to the road
    grid = [[0.0] * 3 for _ in range(7)]
    holes = [[False] * 3 for _ in range(7)]
    for j in (2, 3, 4):
        grid[j][1] = 0.33
    holes[3][1] = True
    skip = {(2, 1), (3, 1), (4, 1)}
    terrain.settle_bare_grid(grid, holes, [(3, 1)], skip=skip)
    assert grid[3][1] == 0.0


def test_the_setup_row_for_the_hole_samples_names_lavender_at_1_2_2():
    import json
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'removed-strips-leave-no-block-of-hole-ground.json'), encoding='utf-8'))
    assert row['areas'] == ['lavender'] and row['at'] == '1.2.2'
