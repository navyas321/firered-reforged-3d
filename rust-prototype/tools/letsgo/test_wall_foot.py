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


def test_the_drop_steps_answer_from_the_models_own_units_on_a_made_up_map():
    # the step as the importer asks it: the middle and corners in model units (scale 2, moved by 1 and 0), a floor key, and a cell nobody walks
    foot = (0.5, 0.3, 0.215, [(0.25, 0.215), (0.75, 0.2), (0.75, 0.3)])      # tiles: x 1.5..2.5, z 0.43..0.60
    middle = (0.5, 0.3, 0.05, [(0.25, 0.0), (0.75, 0.0), (0.5, 0.1)])
    assert not area_rules.wall_on_floor_goes(FM, (2, 0), foot, set(), 2.0, 1.0, 0.0), 'the foot of the wall beside the cell stays'
    assert area_rules.wall_on_floor_goes(FM, (2, 0), middle, set(), 2.0, 1.0, 0.0), 'a wall in the middle of the walked cell goes'
    assert not area_rules.wall_on_floor_goes(FM, (2, 0), middle, {(0.5, 0.3, 0.05)}, 2.0, 1.0, 0.0), 'a floor stays'
    assert not area_rules.wall_on_floor_goes(FM, (2, 1), middle, set(), 2.0, 1.0, 0.0), 'on a cell nobody walks nothing is taken'
