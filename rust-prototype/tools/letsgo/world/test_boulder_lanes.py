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


def test_a_cliff_s_sand_foot_beside_a_boulder_s_sand_is_no_lane():
    """Kindle Road (7,68..74): the lanes were read on the laid zone, where every shut sand cell has sand written on it, and the cliff's foot
    lay flat as part of a boulder's lane (BUG-5e1a7bd7)."""
    zone = dict(kind='route', cells=['####', '####', '####', '#...'], walls=['rrrr', 'rrrr', 'rrrr', 'r   '], tops=['TTTT', '    ', '    ', '    '],
                floor=['    ', '    ', '    ', ' sss'], floor_kinds={'s': 'sand'}, heights=[[331] * 4] * 4, boulders=[[0, 3, 1, 1]])
    _, faces = made_ground.rock_field(made_ground.laid(zone))
    assert all(faces[x, 2][0] == faces[x, 1][0] > 3.81 for x in (1, 2, 3)), faces
    assert (0, 3) not in faces
