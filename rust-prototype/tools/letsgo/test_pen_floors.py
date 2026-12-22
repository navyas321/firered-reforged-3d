"""fuchsia-pens-black (BUG-f9d22097): the zoo's pens had the model's pit, a tile down, for walking ground: the floor read as a black hole. A MAPS row
names the pens' cells (`pens`); their sunk dry samples take the ground round the pens and are drawn by the game."""
import inspect

import import_letsgo_field as ilf


def made():
    res = 2
    fm = dict(tiles=['.....', '...W.', '.....'])
    grid = [[-0.25] * 10 for _ in range(6)]
    for j in range(2, 4):
        for i in range(2, 8):
            grid[j][i] = -1.25      # the pit: cells x 1..3 of row 1
    return res, fm, grid, [[False] * 10 for _ in range(6)]


def test_the_dry_floor_of_a_pen_comes_up_to_the_ground_round_it_and_the_games_ground_is_drawn_there():
    res, fm, grid, holes = made()
    ilf.pen_floors(fm, grid, holes, res, [(1, 1, 3, 1)])
    for j in range(2, 4):
        for i in range(2, 6):
            assert grid[j][i] == -0.25 and holes[j][i], (i, j)
        for i in (6, 7):      # the pond's cell: its bed stays under its water
            assert grid[j][i] == -1.25 and not holes[j][i], (i, j)
    assert not any(holes[0]) and grid[0] == [-0.25] * 10


def test_a_map_with_no_pens_is_as_it_was_and_fuchsia_names_its_own():
    res, fm, grid, holes = made()
    before = [row[:] for row in grid]
    ilf.pen_floors(fm, grid, holes, res, ())
    assert grid == before and not any(any(r) for r in holes)
    assert ilf.MAPS['fuchsia']['pens'] == ((5, 7, 18, 10),)
    src = inspect.getsource(ilf)
    assert src.index("pen_floors(fm, grid, holes, res, MAPS") < src.index('ground_final = terrain.GridGround(res, grid)      #')      # before anything is stood on it
