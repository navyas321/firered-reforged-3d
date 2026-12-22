"""The riser skirt wears a cliff's picture, never a ladder's (Diglett's Cave north: the wall round the ladder's plate wore `ladder001_r023d01`).
usage: python -m pytest test_skirt_look.py
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import riser_skirt  # noqa: E402


def test_a_skirt_never_wears_a_ladders_picture():
    upright = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0))
    uv = ((0.0, 0.0), (1.0, 0.0), (0.0, 1.0))
    faces = [('ladder001_r023d01|ladder001_r023d01', upright, uv, 'n')] * 3 + [('cliff01_r011d01|cliff01_r011d01', upright, uv, 'n')]
    plate = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0))
    looks = riser_skirt.Looks({'a.glb': faces}, {id(plate): ('a.glb', 'n')})
    face = (None, None, None, None, None, None, None, None, plate)
    assert looks.of(face, lambda f: None) == ('a.glb', 'cliff01_r011d01|cliff01_r011d01')
