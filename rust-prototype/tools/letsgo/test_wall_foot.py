"""cave-wall-foot: the foot of a cave wall on a cell's edge is not taken for a wall standing on the walked cell (a made-up map)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules

# one walked row (z = 0) with the wall's row behind it (z = 1)
FM = dict(tiles=['.....', 'XXXXX'])


def test_a_foot_triangle_just_inside_the_walked_cell_is_the_walls():
    # Mt. Moon B2F's two halves of a one-tile run of foot, on the edge at z = 0.5: two corners at the foot (0.43, 0.40) and one up the face (0.60)
    low = [(1.5, 0.43), (2.5, 0.40), (2.5, 0.60)]      # middle 0.02 inside the walked cell
    assert area_rules.wall_foot_beside(FM, low)


def test_a_wall_standing_on_the_walked_cell_still_goes():
    assert not area_rules.wall_foot_beside(FM, [(1.5, 0.0), (2.5, 0.0), (2.0, 0.2)]), 'in the middle of the cell'
    assert not area_rules.wall_foot_beside(FM, [(1.6, 0.42), (2.4, 0.44), (2.0, 0.48)]), 'near the edge but never over it'
    assert not area_rules.wall_foot_beside(dict(tiles=['.....', '.....']), [(1.5, 0.43), (2.5, 0.40), (2.5, 0.60)]), 'the neighbour is walked too'
