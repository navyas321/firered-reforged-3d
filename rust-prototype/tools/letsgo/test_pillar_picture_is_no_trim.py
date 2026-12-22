"""gamecorner-corner-post (BUG-3a83712e): the Game Corners' runner-up wall material is Let's Go's pillar picture, and as the wall's trim it stood a thin wooden
post at the end of every wall run, where FireRed has none. Made-up areas; no game file."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as R  # noqa: E402


def test_a_pillars_picture_is_no_wall_trim(monkeypatch):
    def made(second):
        band = {'x_wall01_x': (0.0, 250.0), second: (0.0, 250.0)}
        return lambda model, texdir: ({'x_wall01_x': 77.0, second: 23.0}, {}, band, {})
    monkeypatch.setattr(R, 'cells_per_repeat', lambda span, t: 1.0)
    monkeypatch.setattr(R, 'wall_measure', made('x_pillar01_x'))
    assert R.wall_trim(None, '') is None
    monkeypatch.setattr(R, 'wall_measure', made('x_frame01_x'))
    assert R.wall_trim(None, '')['texture'] == 'x_frame01_x'
