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
