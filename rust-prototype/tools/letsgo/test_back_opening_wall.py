"""door-slab-loose (BUG-9580f001): the doorway of a back way in starts at the house's own wall and goes inward. A made-up house front whose back wall lies
half a cell behind the face of the door's cell, under an eave that reaches the face and over a step at its foot."""
import building_backs as B
from test_cut_over_cells import made_building

FACE = (10.0, 8.5)      # the arrow walks south into the face; the house is behind it, at greater z


def quad(z, y0, y1, x0=8.0, x1=12.0):
    a, b, c, d = (x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)
    return [(a, b, c), (a, c, d)]


def test_the_wall_is_found_behind_the_eave_and_the_step():
    house = made_building(quad(9.0, 0.0, 2.0) + quad(8.5, 2.0, 2.3) + quad(8.55, 0.0, 0.2))
    assert abs(B.wall_at(house, FACE, (0, 1), 0.0) - 0.5) < 0.01


def test_a_wall_on_the_face_keeps_the_doorway_there():
    assert abs(B.wall_at(made_building(quad(8.5, 0.0, 2.0)), FACE, (0, 1), 0.0)) < 0.01


def test_nothing_at_door_height_moves_nothing():
    assert B.wall_at(made_building(quad(9.0, 2.0, 3.0)), FACE, (0, 1), 0.0) == 0.0
