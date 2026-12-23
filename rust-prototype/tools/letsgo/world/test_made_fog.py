"""Let's Go's fog volume as a zone's `fog`, in the zone's cells."""
from world import made_fog


def test_a_floor_s_fog_is_written_in_the_zone_s_cells():
    row = {'at': (1100.0, 0.0, 950.0),
           'fog': {'half': (1200.0, 1000.0, 1000.0), 'near': 970.0, 'far': 10000.0, 'colour': (0.541, 0.342, 0.71)}}
    assert made_fog.placed([None, row], (-2.0, -1.0)) == {'colour': [0.541, 0.342, 0.71], 'near': 9.7, 'far': 100.0,
                                                          'box': {'at': [13.0, 0.0, 10.5], 'half': [12.0, 10.0, 10.0]}}
    assert made_fog.placed([], (0.0, 0.0)) is None
