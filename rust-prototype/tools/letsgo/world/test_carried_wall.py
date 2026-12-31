"""BUG-5e1a7c5d (SILPH 4F's loose plate): the length that carries a side wall on to the south wall is as deep as that wall's own top and no
deeper: the south wall's piece turned to the side kept its whole depth, and its top stood past a thinner wall's edge as a loose plate."""
import fourth_wall
from test_fourth_wall import _fourth, _quad, _write, _zone


def room(east_edge):
    """The made-up room of test_fourth_wall with a top of 0.5 on the west wall and one out to `east_edge` on the east, whose face stands at 6."""
    side = lambda x, look: _quad([(x, 0, 4), (x, 0, 1), (x, 2, 1), (x, 2, 4)] if look > 0 else [(x, 0, 1), (x, 0, 4), (x, 2, 4), (x, 2, 1)], (look, 0, 0))
    rail = lambda x0, x1: _quad([(x0, 2.0, 4), (x1, 2.0, 4), (x1, 2.0, 1), (x0, 2.0, 1)], (0, 1, 0))
    return _write([('floor01', _quad([(1, 0, 4), (6, 0, 4), (6, 0, 1), (1, 0, 1)], (0, 1, 0))),
                   ('wall01', side(1.0, 1) + side(6.0, -1) + _quad([(1, 0, 1), (6, 0, 1), (6, 2, 1), (1, 2, 1)], (0, 0, 1))),
                   ('wood01', rail(0.5, 1.0) + rail(6.0, east_edge)),
                   ('bm_combg01_01', _quad([(-5, 2.0, 1), (0.5, 2.0, 1), (0.5, 2.0, -5), (-5, 2.0, -5)], (0, 1, 0)))])


def carried_east(data):
    """How far east the carried length's faces reach: those between the side wall's end (z 4) and the south wall's line (z 5)."""
    faces = [p for n, p, normal in _fourth(data) if n.startswith('wood01') and all(c[0] >= 6.0 - 1e-4 and 4 - 1e-4 <= c[2] <= 5 + 1e-4 for c in p)]
    assert faces, 'the top is carried on'
    return max(c[0] for p in faces for c in p)


def test_the_carried_top_stops_at_the_side_wall_s_own_edge():
    assert carried_east(fourth_wall.add(room(6.3), _zone())) <= 6.3 + 1e-4
    assert abs(carried_east(fourth_wall.add(room(6.5), _zone())) - 6.5) < 1e-4, 'a wall as deep as the piece keeps it whole'
