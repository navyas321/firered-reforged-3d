"""BUG-5e1a7c5d: a side wall whose upper part stands back from its plane (a panel in a frame, as most rooms of Let's Go's have) left a slit at
each south corner: the side wall stopped on the south line and the south wall's face, a finger behind that line, began at the side wall's plane
(RED's home turned south, a thin dark line up the corner)."""
import fourth_wall
import test_fourth_wall as made

BACK = 0.05


def _model():
    """The made-up room with each side wall's upper part BACK behind its plane (which the lower, larger part sets)."""
    def side(x, look, low, high):
        four = [(x, low, 4), (x, low, 1), (x, high, 1), (x, high, 4)] if look > 0 else [(x, low, 1), (x, low, 4), (x, high, 4), (x, high, 1)]
        return made._quad(four, (look, 0, 0))
    parts = [('floor01', made._quad([(1, 0, 4), (6, 0, 4), (6, 0, 1), (1, 0, 1)], (0, 1, 0))),
             ('wall01', side(1.0, 1, 0, 1.6) + side(1 - BACK, 1, 1.6, 2) + side(6.0, -1, 0, 1.6) + side(6 + BACK, -1, 1.6, 2)
              + made._quad([(1, 0, 1), (6, 0, 1), (6, 2, 1), (1, 2, 1)], (0, 0, 1))),
             ('wood01', made._quad([(0.5, 2.0, 4), (1.0, 2.0, 4), (1.0, 2.0, 1), (0.5, 2.0, 1)], (0, 1, 0))
              + made._quad([(6.0, 2.0, 4), (6.5, 2.0, 4), (6.5, 2.0, 1), (6.0, 2.0, 1)], (0, 1, 0))),
             ('bm_combg01_01', made._quad([(-5, 2.0, 1), (0.5, 2.0, 1), (0.5, 2.0, -5), (-5, 2.0, -5)], (0, 1, 0)))]
    return made._write(parts)


def test_the_south_wall_and_the_side_walls_meet_behind_their_faces():
    got = made._fourth(fourth_wall.add(_model(), made._zone()))
    south = [p for n, p, normal in got if n == 'wall01_fourthwall' and normal[2] < -0.9]
    deep = max(c[2] for p in south for c in p)
    assert deep >= 5 + BACK - 1e-4, 'the upper part stands back on the south too'
    for way, out in ((1, 1.0 - BACK), (-1, 6.0 + BACK)):
        upper = [p for n, p, normal in got if n == 'wall01_fourthwall' and normal[0] * way > 0.9 and min(c[1] for c in p) >= 1.6 - 1e-4]
        assert max(c[2] for p in upper for c in p) >= deep - 1e-4, 'the side wall reaches the south wall\'s face'
        ends = [c[0] for p in south for c in p if c[1] >= 1.6 - 1e-4]
        assert (min(ends) <= out + 1e-4 if way > 0 else max(ends) >= out - 1e-4), 'the south wall reaches the side wall\'s face'
