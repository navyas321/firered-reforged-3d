"""Let's Go's fog volume as a zone's `fog`, in the zone's cells."""
import json

from world import haze


def test_a_floor_s_fog_is_written_in_the_zone_s_cells():
    row = {'at': (1100.0, 0.0, 950.0),
           'fog': {'half': (1200.0, 1000.0, 1000.0), 'near': 970.0, 'far': 10000.0, 'colour': (0.541, 0.342, 0.71)}}
    assert haze.placed([None, row], (-2.0, -1.0)) == {'colour': [0.541, 0.342, 0.71], 'near': 9.7, 'far': 100.0,
                                                          'box': {'at': [13.0, 0.0, 10.5], 'half': [12.0, 10.0, 10.0]}}
    assert haze.placed([], (0.0, 0.0)) is None


def test_a_zone_with_a_haze_read_off_a_frame_takes_it_as_its_fog_and_one_without_is_unchanged():
    """Let's Go's haze over a whole place is a pass of its engine whose figures are in no file: a row holds what was read off a frame.
    It fills the zone; `density`, the most it hides at `far`, stretches the far end, as the fog we draw reaches all it hides at its end."""
    table = {'wood': {'colour': [0.6, 0.8, 0.7], 'near': 10.0, 'far': 30.0, 'density': 0.5, 'read off a frame': 'made up'}}
    got = haze.zone_fog(None, 'wood', 40, 20, table)
    assert got == {'colour': [0.6, 0.8, 0.7], 'near': 10.0, 'far': 50.0, 'box': {'at': [20.0, 0.0, 10.0], 'half': [20.0, 1000.0, 10.0]}}
    assert haze.zone_fog(None, 'field', 40, 20, table) is None
    own = dict(colour=[1, 0, 1], near=1.0, far=2.0, box={})
    assert haze.zone_fog(own, 'wood', 40, 20, table) is own      # Let's Go's own volume is not painted over
    empty = {'wood': {'colour': None, 'near': None, 'far': None, 'density': None}}
    assert haze.zone_fog(None, 'wood', 40, 20, empty) is None      # not read yet: no figure of ours
    with open(haze.HAZE, encoding='utf-8') as fh:
        assert 'forest001' in json.load(fh)['zones']


def test_viridian_forest_and_the_cerulean_cave_s_floors_hold_the_veil_read_off_their_frames():
    for zone in ('forest001', 't004d0101', 't004d0102', 't004d0103'):
        fog = haze.zone_fog(None, zone, 40, 30, haze.rows())
        assert fog and fog['near'] < fog['far'] and all(0 <= c <= 1 for c in fog['colour']), zone
    assert haze.rows()['t004d0101']['colour'][2] > haze.rows()['t004d0101']['colour'][0], 'blue violet'
    assert haze.rows()['forest001']['colour'][1] > haze.rows()['forest001']['colour'][0], 'teal'


SEAFOAM = ('r020d0101', 'r020d0102', 'r020d0103', 'r020d0104_1', 'r020d0104_2', 'r020d0105_1', 'r020d0105_2')


def test_the_seafoam_floors_hold_the_pale_veil_read_off_their_frames():
    """Let's Go's cave is pale and misty at play's view, the floor round the player too; ours was navy."""
    for zone in SEAFOAM:
        fog = haze.zone_fog(None, zone, 40, 30, haze.rows())
        assert fog and fog['near'] < 10 < fog['far'], zone      # nothing on screen is clear of it
        red, green, blue = fog['colour']
        assert red < green <= blue and green > 0.7, 'pale cyan: %s' % zone


def test_the_forest_s_veil_adds_no_red():
    """BUG-06b96b5f: Let's Go's darkest tenth keeps its red with distance (12 near, 11 far) as green and blue are lifted; a red of
    59 would lift the far darks to about 32."""
    red = haze.rows()['forest001']['colour'][0]
    assert red <= 12.5 / 255, red


def test_the_dark_caves_go_black_with_depth():
    """BUG-5e1a7c86 (design/cave-fog-and-level-design-1231.md): Let's Go's dark caves lose light with depth; black from 8 to 19 cells
    (D-2352: by the stills' cameras the picture's top edge is at 18.0, not 15.7)."""
    for zone in ('r004d0101', 'r004d0102', 'r004d0103', 'r010d0101', 'r010d0102', 'r023d0101', 'r023d0102', 'r023d0103'):
        fog = haze.zone_fog(None, zone, 40, 30, haze.rows())
        assert fog and fog['colour'] == [0, 0, 0] and fog['near'] == 8.0 and abs(fog['far'] - 19.0) < 0.01, zone
        assert fog['box'] == {'at': [20.0, 0.0, 15.0], 'half': [20.0, 1000.0, 15.0]}, zone


def test_an_added_cave_takes_the_haze_of_the_cave_it_is_dressed_from():
    table = haze.rows()
    got = haze.zone_fog(None, 'lost_cave_room1', 40, 30, table, donor='r010d0101')
    assert got == haze.zone_fog(None, 'r010d0101', 40, 30, table)
    assert haze.zone_fog(None, 'icefall_cave_1f', 40, 30, table, donor='r020d0101') is None      # a pale row, read in rooms of its own
    assert haze.zone_fog(None, 'tanoby_key', 40, 30, table, donor='r011d0101') is None
    own = dict(table, lost_cave_room1=dict(table['r020d0101']))
    assert haze.zone_fog(None, 'lost_cave_room1', 40, 30, own, donor='r010d0101')['colour'] == table['r020d0101']['colour']


def test_diglett_s_cave_has_its_pale_sand_haze():
    """BUG-5e1a7c88: Let's Go's DIGLETT'S CAVE grows lighter with depth, toward a pale sand."""
    fog = haze.zone_fog(None, 'r011d0101', 40, 30, haze.rows())
    red, green, blue = fog['colour']
    assert 0.4 < red and red > green > blue, fog
    assert fog['near'] < 11 < fog['far']
    # (BUG-5e1a7c88: the sand's own light is 0.19 or more, its hue kept; it is whole at the picture's top, 18 cells of depth)
    linear = [((c + 0.055) / 1.055) ** 2.4 for c in (red, green, blue)]
    assert 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2] >= 0.19, fog
    assert abs(linear[1] / linear[0] - 0.695) < 0.01 and abs(linear[2] / linear[0] - 0.269) < 0.01, 'the hue: %s' % linear
    assert abs(fog['far'] - 18.0) < 0.05, fog
