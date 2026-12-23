"""rooms-read-c: the microscope FireRed shows on a small stand is made by rule in its one cell: the stand, then the foot, arm, tube and eyepiece over it.
usage: python -m pytest test_microscope_made.py"""
import os

import import_letsgo_rooms as rooms


def test_a_microscope_on_its_stand_fills_no_more_than_its_cell(tmp_path):
    size, ys = rooms.MAKERS['microscope'](os.path.join(str(tmp_path), 'm.glb'), 1, 1)
    assert size[0] <= 1.0 and size[2] <= 1.0, size      # across and deep: the height is ys
    assert ys[0] == 0.0, ys
    assert 0.9 <= ys[1] <= 1.3, ys      # a stand to the table's height with the microscope over it
