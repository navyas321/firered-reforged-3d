"""A fall out of the rock is drawn as a slope of water, its shut cells too, and the pocket it walls in stays a fall."""
import added_cells
import made_ground
from test_added_cells import place, zone


def test_a_fall_s_shut_cells_are_a_slope_of_water_and_its_pocket_is_not_closed():
    rows = ['###', '###', '###', '...', '###']
    got = added_cells.applied(place(['   '] * 5, {(x, z): 0x13 for x in range(3) for z in (1, 2, 3)}), zone(rows))
    faces = made_ground.surface(made_ground.laid(got), {'r': 1})
    roles = {faces[2 * x + i, 2 * z + j][1] for x in range(3) for z in (1, 2, 3) for i in (0, 1) for j in (0, 1)}
    assert roles == {'waterfall'}
