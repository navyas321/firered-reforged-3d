"""An added room's walls made by rule (design-added-places M6): flat faces on the north, west and east, a sill under the camera's line on the
south (nothing fades: D-1550), and a lift in the look of the room its door leads to."""
import math

from world import made_rooms

#  a room two cells deep: walls round its floor
ROOM = ['#####', '#...#', '#...#', '#####']


def test_the_south_row_is_a_sill_under_the_cameras_line():
    pitch = 26.0
    quads = made_rooms.walls(ROOM, 2.0, pitch)
    by_cell = {}
    for cell, _, corners, _ in quads:
        by_cell.setdefault(cell, []).extend(p for p, _ in corners)
    feet = 2.5      # the middle of the floor's southmost row
    for x in (1, 2, 3):
        for px, y, z in by_cell[(x, 3)]:
            assert y <= (z - feet) * math.tan(math.radians(pitch)) + 1e-9, 'a player on the floor north of it is seen'
        assert max(y for _, y, _ in by_cell[(x, 3)]) > 0.1, 'a blocked cell still shows something'
    for cell in ((2, 0), (0, 1), (4, 2)):
        assert max(y for _, y, _ in by_cell[cell]) == 2.0, 'north, west and east stand whole'
    assert (0, 0) not in by_cell, 'a corner that touches no floor shows no face'


def test_a_lift_wears_the_room_its_door_leads_to():
    zones = {'x_elevator': {'doors': [{'to': 'x_1f'}]}, 'x_1f': {'doors': [{'to': 'x_elevator'}, {'to': 't_shop'}]},
             't_shop': {'source': {'room': 't_shop'}, 'doors': []}, 'y_elevator': {'doors': [{'to': 'y_hall'}]}, 'y_hall': {'source': {'room': 'hall'}, 'doors': []}}
    assert made_rooms.donor('y_elevator', zones) == {'room': 'hall'}
    assert made_rooms.donor('x_elevator', zones) == {'room': 't_shop'}, 'through an added floor to the building Let\'s Go has'
    assert made_rooms.donor('x_elevator', {'x_elevator': {'doors': []}}) is None


def test_the_walls_are_one_model_in_the_donors_material():
    source = ({'textures': ['t'], 'materials': [{'name': 'floor'}, {'name': 'wall'}]}, ['floor settings', 'wall settings'])
    model, settings = made_rooms.model_of(made_rooms.walls(ROOM, 2.0, 26.0), 1, source)
    assert model['materials'] == [{'name': 'wall'}] and settings == ['wall settings']
    mesh = model['meshes'][0]
    assert max(mesh['polys'][0]['faces']) == len(mesh['data']) // 32 - 1
