"""h04 316/325 (BUG-2cf6cddb): the rock class's floor takes a rock picture before a cliff picture, though the donor shows more of the cliff's flat. Made-up faces."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stand_in  # noqa: E402


def flat(size):
    return ((0.0, 0.0, 0.0), (0.0, 0.0, size), (size, 0.0, 0.0))


def test_a_rock_picture_goes_before_a_cliff_strip_that_lies_wider():
    faces = [('cliff01_com', flat(9.0)), ('rock01_com', flat(2.0))]
    assert stand_in.class_pictures(faces, lambda m: [m], 'm', ['rock'])['rock'][0] == 'rock01_com'


def test_a_donor_with_no_rock_picture_keeps_its_flat_cliff_one():
    assert stand_in.class_pictures([('cliff02_area02', flat(3.0))], lambda m: [m], 'm', ['rock'])['rock'][0] == 'cliff02_area02'
