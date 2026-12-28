"""Cape Brink's fins (BUG-5e1a7bc1): where two leaning courses meet at an inside corner, the one cut on the diagonal reached its own lean past
the corner, while the other stands only LEAN - PROUD behind it: the rest stuck out past its top as a blade."""
import made_ground
import make_zone
from world import made_edges
from test_made_edges import at_cells, banded_donor


def reach(ends):
    """How far past its run a one-cell length mitred at `ends` goes: (past its west end, past its east end), at any height."""
    model = banded_donor()      # a course that leans half a cell
    cut, (mid, _, _) = made_edges.straights(model, at_cells(model), 'cliff0', 1, 1, ends=ends)[0]
    xs = [p[0] for f in made_edges.faced(cut, at_cells(cut), 'cliff0') for p in f[6]]
    return round(mid - 0.5 - min(xs), 3), round(max(xs) - mid - 0.5, 3)


def test_a_mitred_end_goes_past_the_corner_no_further_than_the_other_course_stands_behind_it():
    back = made_ground.LEAN - make_zone.PROUD
    west, east = reach((False, True))
    assert abs(east - back) < 0.02 and west < 0.01, (west, east)
    west, east = reach((True, False))
    assert abs(west - back) < 0.02 and east < 0.01, (west, east)
