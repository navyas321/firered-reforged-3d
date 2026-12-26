"""A fall's sheet and foot lie over the ground under them: on the ground's own plane the ground is drawn and the fall is not seen."""
from world import made_effects
import made_ground
from test_made_ground import rock_zone


def cape():
    """Water over three fall cells over water, as Cape Brink's: heights in hundredths."""
    zone = dict(rock_zone(['.~.', '...', '...', '...', '.~.'], [[300] * 3, [275] * 3, [225] * 3, [175] * 3, [150] * 3]), zone='made')
    zone['floor'] = ['ggg', 'gag', 'gag', 'gag', 'ggg']
    zone['floor_kinds'] = {'g': 'grass', 'a': 'waterfall'}
    return zone


def ground(zone, z):
    """The made slope's height under the fall at z (the ground's corner heights of the fall quarters)."""
    points = [p for q in made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass')['waterfall'] for p in q if abs(p[2] - z) < 1e-6]
    return max(p[1] for p in points)


def test_the_sheet_and_the_foot_lie_over_the_ground_under_them():
    zone = cape()
    (row,) = made_effects.falls_rows(zone)
    (top, top_z), (foot, foot_z) = row['top'], row['foot']
    for z in (1.5, 2.0, 2.5, 3.0, 3.5):
        sheet = top + (foot - top) * (z - top_z) / (foot_z - top_z)
        assert sheet > ground(zone, z) + 0.02, (z, sheet, ground(zone, z))
    assert row['at'][1] >= ground(zone, foot_z) + 0.1
