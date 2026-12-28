"""BUG-5e1a7bc7, Mt. Ember: plain brown blocks stood on the long stair past the way out (cells (29,2) and (29,6)): the pass that stands a wall
where nothing is seen put it on the lying stair. All places made up."""
from world import made_ground, make_zone


def lane():
    """A road out to the north: a door at (1,3), the flight's cells above it shut and floored as stairs."""
    return dict(kind='route', cells=['#.#', '###', '###', '...', '...'], floor=['   ', ' x ', ' x ', '   ', '   '], floor_kinds={'x': 'stairs'},
                doors=[dict(id='z:door:0', cells=[[1, 3]], dir='north')])


def test_no_wall_stands_on_a_stair_that_lies_past_a_way_out():
    zone = lane()
    assert made_ground.shut_flights(zone) == {(1, 2), (1, 1)}
    assert make_zone.kept_open(zone, [(1, 1), (1, 2), (0, 2)]) == [(0, 2)]
