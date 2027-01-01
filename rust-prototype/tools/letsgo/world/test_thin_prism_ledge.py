"""A ledge's thin wall has two long faces, and on a cell line only one of them sees the floor drop (BUG-5e1a7cac): CELADON's Gym took the
level face's default, jumped east onto higher floor, and the strip behind it could never be left."""
import numpy as np

from world import grid
from world.zones import CELL


def face(x, z0, z1):
    """A north-south face of a jump prism at `x`, in cells."""
    a, b, c, d = [[x * CELL, -5.0, z0 * CELL], [x * CELL, -5.0, z1 * CELL], [x * CELL, 10.0, z1 * CELL], [x * CELL, 10.0, z0 * CELL]]
    return [[a, b, c], [a, c, d]]


def test_the_face_that_sees_the_drop_says_which_way_the_jump_goes():
    floor = [['floor'] * 4]
    for first, second in ((1.87, 1.47), (1.47, 1.87)):      # cell 1's middle reads as the low side: the other face lies on a level line
        walls = [('col_jump', np.array(face(first, 0, 1) + face(second, 0, 1)))]
        assert grid.ledges((0, 0), 4, 1, walls, [[50, 50, 100, 100]], floor) == {(1, 0): '<'}


def test_a_ledge_on_level_ground_is_still_jumped_east():
    walls = [('col_jump', np.array(face(1.87, 0, 1) + face(1.47, 0, 1)))]
    assert list(grid.ledges((0, 0), 4, 1, walls, [[50] * 4], [['floor'] * 4]).values()) == ['>']


def test_a_thin_wall_astride_a_cell_s_middle_writes_one_ledge_where_its_drop_is():
    """CELADON's Gym again: the faces at 7.13 and 7.53 made two ledge cells in a row, and the game takes the first of two for a wall."""
    floor = [['floor'] * 5]
    for faces in ((1.13, 1.53), (1.53, 1.13)):
        walls = [('col_jump', np.array(face(faces[0], 0, 1) + face(faces[1], 0, 1)))]
        assert grid.ledges((0, 0), 5, 1, walls, [[100, 50, 50, 50, 50]], floor) == {(1, 0): '>'}


def test_a_thin_wall_astride_a_cell_s_middle_on_level_ground_writes_one_ledge():
    walls = [('col_jump', np.array(face(1.13, 0, 1) + face(1.53, 0, 1)))]
    assert grid.ledges((0, 0), 5, 1, walls, [[50] * 5], [['floor'] * 5]) == {(1, 0): '>'}


def test_the_short_ends_of_the_thin_wall_are_no_ledge():
    a, b, c, d = [[1.13 * CELL, -5.0, 0], [1.53 * CELL, -5.0, 0], [1.53 * CELL, 10.0, 0], [1.13 * CELL, 10.0, 0]]
    walls = [('col_jump', np.array(face(1.13, 0, 1) + face(1.53, 0, 1) + [[a, b, c], [a, c, d]]))]
    assert grid.ledges((0, 0), 5, 2, walls, [[100, 50, 50, 50, 50]] * 2, [['floor'] * 5] * 2) == {(1, 0): '>'}
