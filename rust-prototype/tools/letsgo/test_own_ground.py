"""BUG-290053d1 (Route 7's Underground Path hut over an open pit): a building's own blocked cells that hold a pit get the building's floor. Made-up cells: no game file.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_own_ground.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402

RES = 2


def test_a_pit_in_a_buildings_own_cell_is_laid_at_its_floor_and_a_shallow_step_is_left():
    grid = [[0.0] * 6 for _ in range(2)]
    grid[0][0] = grid[1][0] = -1.0        # cell 0: a pit (Route 7's -1.0)
    grid[0][2] = -0.3                     # cell 1: a step a lift makes good: left
    mark = [[False] * 6 for _ in range(2)]
    laid = area_rules.lay_own_ground(mark, grid, RES, [(0, 0), (1, 0)], 0.0)
    assert laid == {(0, 0), (0, 1)}
    assert grid[0][0] == grid[1][0] == 0.0 and grid[0][2] == -0.3
    assert mark[0][0] and mark[1][0] and not mark[0][2]


def test_only_blocked_cells_by_the_building_are_its_own():
    fm = dict(tiles=['.XXW.'], behaviors=[0] * 5)
    assert area_rules.own_cells(fm, [1.0, 2.0], [0.0, 0.0]) == [(1, 0), (2, 0)]


def test_a_one_row_trench_in_a_plain_path_takes_the_level_beside_it_and_a_step_is_left():
    # Route 7 rows 8..10 at x 6: 0.02, -0.24, -0.05; a step (one side low) is no trench
    fm = dict(tiles=['..', '..', '..'], behaviors=[0] * 6)
    grid = [[0.02, 0.02], [-0.24, 0.02], [-0.05, -0.5]]
    mark = [[False] * 2 for _ in range(3)]
    assert area_rules.lay_trenches(fm, mark, grid, 1) == {(0, 1)}
    assert grid[1][0] == -0.05 and mark[1][0] and grid[1][1] == 0.02
