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
    assert set(grid.ledges((0, 0), 4, 1, walls, [[50] * 4], [['floor'] * 4]).values()) == {'>'}
