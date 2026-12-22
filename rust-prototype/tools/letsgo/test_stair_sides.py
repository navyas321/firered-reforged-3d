"""seafoam-b3f-133: a cave's stair cut had no sides, so RED stood over black gaps between the ice and the treads."""
import inspect

import import_letsgo_field as ilf


def test_each_side_of_the_cut_that_stands_under_the_ground_beside_it_gets_a_face_up_to_it():
    # one stair cell (2, 2) at height 0; the ground west and east of it is 1.0, south of it level (the flight's foot), north another stair cell
    tops = [((1.5, 1.5, 2.5, 2.5, 0.0), 'floor')]
    ground = lambda x, z: 0.0 if z > 2.5 else 1.0
    got = ilf.stair_sides(tops, {(2, 2), (2, 1)}, ground)
    assert sorted(got) == [(1.5, 1.5, 1.5, 2.5, 0.0, 1.0), (2.5, 1.5, 2.5, 2.5, 0.0, 1.0)]


def test_the_treads_maker_lays_the_sides():
    assert 'stair_sides(' in inspect.getsource(ilf.cave_treads)
