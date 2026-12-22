"""route18-model-seam: a map drawn by two Let's Go models whose grounds meet at a seam. join_heights keeps the sea models' step (SF-9h: the sea is one level)
and blends only the WALKED height over `rows` of the seam, so the model's own ground (and a transition card hanging past the seam) stood 0.17 over and under
what one walks on. seam_band gives the model's ground pieces in the band the walked height, as the map border's band does (D-1016 b)."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as F

RES = 4
W, H = 12, 4       # tiles; the seam at x 5.5 (Route 18's is at 34.5)


def models():
    def grid(v):
        return [[v] * (W * RES) for _ in range(H * RES)]
    a = dict(grid=grid(0.10), seam={'right': 5.5}, own_sea=True)
    b = dict(grid=grid(-0.26), seam={'left': 5.5}, own_sea=True)
    return [a, b]


def test_the_ground_beside_a_seam_takes_the_walked_height():
    ms = models()
    walked = F.join_heights(ms, RES, W, H)
    assert ms[1]['offset'] == 0.0, "two sea models are not shifted against each other: the step of 0.36 stays in the models"
    band_a, band_b = F.seam_band(ms[0], walked, RES), F.seam_band(ms[1], walked, RES)
    import terrain
    for x in (4.9, 5.4, 5.6, 6.2):
        for band, md in ((band_a, ms[0]), (band_b, ms[1])):
            own = terrain.sample_lerp(RES, md['grid'], x, 2.0) + md['offset']
            assert own + band(x, 2.0) == pytest.approx(terrain.sample_lerp(RES, walked, x, 2.0), abs=1e-9), (x, 'the ground reaches the walked height')
    assert band_a(5.8, 2.0) < -0.1, "model A's card hanging half a tile past the seam comes down onto the lower ground"
    assert abs(band_a(1.0, 2.0)) < 1e-9 and abs(band_b(10.0, 2.0)) < 1e-9, "farther than the band from the seam nothing moves"


def test_a_model_with_no_seam_has_no_band():
    md = dict(grid=[[0.0] * (W * RES) for _ in range(H * RES)], seam={}, own_sea=False, offset=0.0)
    assert F.seam_band(md, md['grid'], RES) is None
