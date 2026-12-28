"""A shut-cell rule never takes a cell FireRed puts a thing or a way on (BUG-5e1a7bd7, Navel Rock's gate, seen 12-28): the rock went
over the two round boulders beside the gate and the sand lanes behind them."""
import made_ground

# FireRed's sand lane ('s') runs north of a boulder ('#', listed) through rock ('r'); the gate's sand lies south of it
ZONE = dict(kind='route',
            cells=['#####',
                   '#.###',
                   '#.###',
                   '#####',
                   '...##'],
            walls=['rrrrr',
                   'r rrr',
                   'r rrr',
                   'rrrrr',
                   '   rr'],
            floor=['     ',
                   ' s   ',
                   ' s   ',
                   '     ',
                   'sss  '],
            floor_kinds={'s': 'sand'},
            boulders=[[1, 3, 1, 1]])


def test_a_lane_drawn_behind_a_boulder_is_not_closed_into_rock():
    assert made_ground.closed(dict(ZONE))['cells'][1:3] == ['#.###', '#.###']


def test_a_drawn_boulder_is_no_rock_of_the_ground():
    assert (1, 3) not in made_ground.rocks(dict(ZONE))


def test_the_lane_and_the_boulder_are_named_for_the_unseen_walls():
    assert made_ground.boulder_lanes(ZONE) >= {(1, 1), (1, 2), (1, 3)}


def test_a_walk_inside_a_cliff_that_firered_draws_as_rock_is_still_closed():
    bare = dict(ZONE, floor=['     '] * 5, boulders=[])
    assert made_ground.closed(bare)['cells'][1:3] == ['#####', '#####']
