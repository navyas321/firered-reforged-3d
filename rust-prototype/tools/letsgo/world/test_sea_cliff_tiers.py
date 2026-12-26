"""One body of rock: its tops stand in FireRed's drawn order, a course for one wall row."""
import made_ground
from test_made_ground import rock_zone


def tiered(upper, lower, walls, under='r'):
    """A top over a column of rock over a top: heights of the upper and the lower row, `walls` the south-wall mark of the middle row."""
    zone = rock_zone(['...', '###', '###', '###', '...'], [[0] * 3, [upper] * 3, [0] * 3, [lower] * 3, [0] * 3])
    zone['tops'] = ['   ', 'TTT', '   ', 'TTT', '   ']
    if walls is not None:
        zone['south_walls'] = ['   ', '   ', walls * 3, '   ', '   ']
    return zone


def test_a_top_over_firered_s_south_wall_stands_a_course_over_the_top_under_it():
    tops, _ = made_ground.rock_field(tiered(0, 100, 'S'))
    assert tops[1, 3] == 2.0 and tops[1, 1] == 3.0


def test_tops_no_wall_row_orders_stand_level():
    tops, _ = made_ground.rock_field(tiered(50, 0, ' '))
    assert tops[1, 1] == tops[1, 3] == 1.5


def test_where_the_tiles_do_not_split_every_top_stands_where_it_stood():
    tops, _ = made_ground.rock_field(tiered(50, 0, None))
    assert (tops[1, 1], tops[1, 3]) == (1.5, 1.0)


def test_every_top_stands_a_course_for_each_south_wall_row_under_it():
    """Three tops over one another, one wall row under each: each a course over the next."""
    zone = rock_zone(['...', '###', '###', '###', '###', '###', '...'], [[0] * 3] * 7)
    zone['tops'] = ['   ', 'TTT', '   ', 'TTT', '   ', 'TTT', '   ']
    zone['south_walls'] = ['   ', '   ', 'SSS', '   ', 'SSS', '   ', '   ']
    tops, _ = made_ground.rock_field(zone)
    assert (tops[1, 5], tops[1, 3], tops[1, 1]) == (1.0, 2.0, 3.0)


def test_the_maker_says_how_many_of_a_place_s_tops_rose():
    zone = tiered(0, 100, 'S')
    assert made_ground.risen(zone) == (1, 2)
    assert made_ground.risen(tiered(50, 0, None)) == (0, 2)
