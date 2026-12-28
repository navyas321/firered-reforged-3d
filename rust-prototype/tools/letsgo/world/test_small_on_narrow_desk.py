"""BUG-5e1a7bd8, Silph 7F: four desk machines stood on the front rim of the reception desk and one ran past its end through the book stand.
A small thing stands whole on a top, in nothing, clear of what already stands there. All places made up."""
from world import make_zone

HALF = (0.3, 0.29)


def top(x0, x1, z0, z1, y):
    return [[(x0, y, z0), (x1, y, z0), (x1, y, z1)], [(x0, y, z0), (x1, y, z1), (x0, y, z1)]]


DESK = top(11.05, 15.0, 6.92, 7.65, 0.65) + top(11.2, 11.75, 7.05, 7.4, 1.0)      # the desk's top and the book stand on it


def box(x, z, spot):
    cx, cz = x + 0.5 + spot[0], z + 0.5 + spot[1]
    return cx - HALF[0], cx + HALF[0], cz - HALF[1], cz + HALF[1]


def test_four_machines_stand_whole_on_the_desk_beside_the_stand_and_beside_each_other():
    taken = []
    for x in (11, 12, 13, 14):
        spot = make_zone.small_stand(DESK, x, 7, 0.65, HALF, taken)
        assert spot is not None, x
        x0, x1, z0, z1 = box(x, 7, spot)
        assert x0 >= 11.75 and x1 <= 15.0 and z0 >= 6.92 and z1 <= 7.65, (x, x0, x1, z0, z1)
        assert not any(x0 < b and x1 > a and z0 < d and z1 > c for a, b, c, d in taken), (x, taken)
        taken.append((x0, x1, z0, z1))


def test_a_thing_too_big_for_the_top_has_no_place_on_it():
    assert make_zone.small_stand(top(0, 4, 0, 0.3, 0.65), 1, 0, 0.65, HALF) is None
