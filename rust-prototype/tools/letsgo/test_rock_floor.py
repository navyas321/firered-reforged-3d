"""h04 316/325 and BUG-03882d61 (rule P): the rock class's floor wears its named rock picture, whatever cliff picture the donor shows more of flat. Made-up faces."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stand_in  # noqa: E402


def flat(size):
    return ((0.0, 0.0, 0.0), (0.0, 0.0, size), (size, 0.0, 0.0))


def test_a_rock_picture_goes_before_a_cliff_strip_that_lies_wider():
    faces = [('cliff01_com', flat(9.0)), ('rock01_com', flat(2.0))]
    assert stand_in.class_pictures(faces, lambda m: [m], 'm', ['rock'])['rock'] == ('rock01_com', 'rock01_com')


def test_a_donor_with_no_flat_rock_picture_gets_the_named_one_never_its_cliff():
    assert stand_in.class_pictures([('cliff02_area02', flat(3.0))], lambda m: [m], 'm', ['rock'])['rock'] == ('rock01_com', None)
