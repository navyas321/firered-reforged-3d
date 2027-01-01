"""BUG-5e1a7c5d, VIRIDIAN's Center: the doorway's black began at the wall's deepest face, and where the wall's front stands nearer
(wainscot, frame) a gap with a white wedge showed. Each black side begins, at every height, at the wall's own front there, a hair inside
the opening; the black ceiling at the front at door height."""
import pytest

import fourth_wall
from test_fourth_wall import _fourth, _quad, _write, _zone

NEAR = 0.167


def _room():
    """The made-up room of test_fourth_wall, its side walls' lower half NEAR further into the room than the upper."""
    def side(x, look):
        out = []
        for low, high, at in ((0, 1.0, x + look * NEAR), (1.0, 2.0, x)):
            out += _quad([(at, low, 4), (at, low, 1), (at, high, 1), (at, high, 4)] if look > 0 else [(at, low, 1), (at, low, 4), (at, high, 4), (at, high, 1)], (look, 0, 0))
        return out
    rail = lambda x0, x1: _quad([(x0, 2.0, 4), (x1, 2.0, 4), (x1, 2.0, 1), (x0, 2.0, 1)], (0, 1, 0))
    return _write([('floor01', _quad([(1, 0, 4), (6, 0, 4), (6, 0, 1), (1, 0, 1)], (0, 1, 0))),
                   ('wall01', side(1.0, 1) + side(6.0, -1) + _quad([(1, 0, 1), (6, 0, 1), (6, 2, 1), (1, 2, 1)], (0, 0, 1))),
                   ('wood01', rail(0.5, 1.0) + rail(6.0, 6.5)),
                   ('bm_combg01_01', _quad([(-5, 2.0, 1), (0.5, 2.0, 1), (0.5, 2.0, -5), (-5, 2.0, -5)], (0, 1, 0)))])


def test_each_black_side_begins_at_the_wall_s_own_front_at_every_height():
    got = _fourth(fourth_wall.add(_room(), _zone(doors=[(2, 4), (3, 4)])))
    south = [p for n, p, normal in got if n == 'wall01_fourthwall' and normal[2] < -0.9]
    assert min(c[2] for p in south for c in p) == pytest.approx(5 - NEAR, abs=1e-3), 'the made-up wall has two fronts'
    black = [(p, n) for name, p, n in got if name.startswith('bm_')]
    sides = [p for p, n in black if abs(n[0]) > 0.9]
    assert sorted({round(c[0], 3) for p in sides for c in p}) == [2.004, 3.996]
    for p in sides:
        low, high = min(c[1] for c in p), max(c[1] for c in p)
        front = min(c[2] for c in p)
        assert high <= 1 + 1e-4 or low >= 1 - 1e-4, ('no side spans both fronts', low, high)
        assert front == pytest.approx(5 - NEAR if high <= 1 + 1e-4 else 5.0, abs=1e-3), (low, high, front)
    assert {round(min(c[1] for c in p), 3) for p in sides} == {0, 1.0}
    roof = [p for p, n in black if n[1] < -0.9]
    assert roof and {round(min(c[2] for c in p), 3) for p in roof} == {5.0}, 'at door height the upper front'


def _walled(*fronts, beyond=0.0):
    """The made-up room, its south piece made by side walls of these fronts: [(low, high, how far nearer than the side's own line)]."""
    def side(x, look):
        out = []
        for low, high, near in fronts:
            at = x + look * near
            out += _quad([(at, low, 4), (at, low, 1), (at, high, 1), (at, high, 4)] if look > 0 else [(at, low, 1), (at, low, 4), (at, high, 4), (at, high, 1)], (look, 0, 0))
        return out
    rail = lambda x0, x1: _quad([(x0, 2.0, 4), (x1, 2.0, 4), (x1, 2.0, 1), (x0, 2.0, 1)], (0, 1, 0))
    return _write([('floor01', _quad([(1, 0, 4), (6, 0, 4), (6, 0, 1), (1, 0, 1)], (0, 1, 0))),
                   ('wall01', side(1.0, 1) + side(6.0, -1) + _quad([(1, 0, 1), (6, 0, 1), (6, 2, 1), (1, 2, 1)], (0, 0, 1))),
                   ('wood01', rail(0.5, 1.0) + rail(6.0, 6.5)),
                   ('bm_combg01_01', _quad([(-5, 2.0, 1), (0.5, 2.0, 1), (0.5, 2.0, -5), (-5, 2.0, -5)], (0, 1, 0)))])


def _face(low, high, z):
    return [[dict(POSITION=(x, y, z)) for x, y in corners] for corners in (((0, low), (1, low), (1, high)), ((0, low), (1, high), (0, high)))]


def test_a_height_with_no_face_takes_the_front_of_the_nearest_that_has_one():
    got = fourth_wall.fronts(_face(0, 1.0, 4.833) + _face(1.4, 1.9, 5.0), 0, 1, 2.2, 5.0)
    assert [(round(a, 3), round(b, 3), z) for a, b, z in got] == [(0, 1.2, 4.833), (1.2, 2.2, 5.0)], got


def test_a_side_with_no_face_at_its_foot_keeps_the_straight_edge_at_its_line():
    """CELADON's gym: a hedge stands on that side, no face of it under 0.95 at the cut: no outline to follow."""
    assert fourth_wall.fronts(_face(1.0, 1.9, 36.1), 0, 1, 2.2, 36.0) == [(0, 2.2, 36.0)]
    assert fourth_wall.fronts([], 0, 1, 2.2, 36.0) == [(0, 2.2, 36.0)]
