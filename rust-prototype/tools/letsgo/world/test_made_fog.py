"""Let's Go's fog volume as a zone's `fog`, in the zone's cells."""
import json

from world import made_fog


def test_a_floor_s_fog_is_written_in_the_zone_s_cells():
    row = {'at': (1100.0, 0.0, 950.0),
           'fog': {'half': (1200.0, 1000.0, 1000.0), 'near': 970.0, 'far': 10000.0, 'colour': (0.541, 0.342, 0.71)}}
    assert made_fog.placed([None, row], (-2.0, -1.0)) == {'colour': [0.541, 0.342, 0.71], 'near': 9.7, 'far': 100.0,
                                                          'box': {'at': [13.0, 0.0, 10.5], 'half': [12.0, 10.0, 10.0]}}
    assert made_fog.placed([], (0.0, 0.0)) is None


def test_a_zone_with_a_haze_read_off_a_frame_takes_it_as_its_fog_and_one_without_is_unchanged():
    """Let's Go's haze over a whole place is a pass of its engine whose figures are in no file: a row holds what was read off a frame.
    It fills the zone; `density`, the most it hides at `far`, stretches the far end, as the fog we draw reaches all it hides at its end."""
    table = {'wood': {'colour': [0.6, 0.8, 0.7], 'near': 10.0, 'far': 30.0, 'density': 0.5, 'read off a frame': 'made up'}}
    got = made_fog.zone_fog(None, 'wood', 40, 20, table)
    assert got == {'colour': [0.6, 0.8, 0.7], 'near': 10.0, 'far': 50.0, 'box': {'at': [20.0, 0.0, 10.0], 'half': [20.0, 1000.0, 10.0]}}
    assert made_fog.zone_fog(None, 'field', 40, 20, table) is None
    own = dict(colour=[1, 0, 1], near=1.0, far=2.0, box={})
    assert made_fog.zone_fog(own, 'wood', 40, 20, table) is own      # Let's Go's own volume is not painted over
    empty = {'wood': {'colour': None, 'near': None, 'far': None, 'density': None}}
    assert made_fog.zone_fog(None, 'wood', 40, 20, empty) is None      # not read yet: no figure of ours
    with open(made_fog.HAZE, encoding='utf-8') as fh:
        assert 'forest001' in json.load(fh)['zones']
