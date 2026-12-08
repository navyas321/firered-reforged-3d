"""Tests of fit_item_view.read on a synthetic ball icon: the numbers come out of the picture, none is put in.
Run: python -I test_fit_item_view.py"""
import math
import os
import sys
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fit_item_view as F


def icon():
    im = np.zeros((32, 32, 4))
    yy, xx = np.mgrid[:32, :32]
    disc = np.hypot(xx - 15.5, yy - 15.5) <= 9
    grey = lambda v: np.array([v, v, v, 1.0]) * 255
    im[disc] = grey(0.3)                                    # the lower half and the outline
    upper = disc & (yy < 14) & (np.hypot(xx - 15.5, yy - 15.5) < 7.2)
    im[upper] = grey(0.5)                                   # the upper half's darkest level
    im[upper & (xx < 14) & (yy < 12)] = grey(0.8)           # the lit level
    im[10:12, 10:12] = grey(1.0)                            # the painted highlight
    im[18:21, 14:17] = grey(1.0)                            # the button
    im[..., 3] = np.where(disc, 255, 0)
    return im


class Fit(unittest.TestCase):
    def test_the_view_is_read_off_the_icon(self):
        v = F.read(icon())
        self.assertAlmostEqual(v['fill'], 18 / 32, places=3)
        # the button's middle is at (15, 19): (-0.5, 3.5) from the disc's middle, in radii of 9 (the box is 18 wide)
        bx, by = -0.5 / 9, -3.5 / 9
        self.assertAlmostEqual(math.sin(math.radians(v['yaw'])), bx, places=2)
        self.assertAlmostEqual(-math.cos(math.radians(v['yaw'])) * math.sin(math.radians(v['pitch'])), by, places=2)


if __name__ == '__main__':
    unittest.main()
