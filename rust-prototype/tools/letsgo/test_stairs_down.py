"""The made flight going down wears the room's own wall picture as the flight going up does (room-stairs-grey, BUG-1f1cbd9d). Made-up files."""
from PIL import Image

import import_letsgo_rooms as rooms
import world_fit


def test_the_made_flight_down_wears_the_rooms_wall_picture(tmp_path):
    wall = str(tmp_path / 'wall.png')
    Image.new('RGB', (8, 8), (180, 120, 90)).save(wall)
    out = str(tmp_path / 'down.glb')
    rooms.stairs_down_piece(out, 1.0, 2.0, picture=wall)
    assert {m for _, m, _ in world_fit.glb_triangles(out, materials=True)} == {'treads', 'sides', 'end'}
    assert b'baseColorTexture' in open(out, 'rb').read()
    entry = dict(wall=dict(texture='wall.png'))
    copies = [(wall, str(tmp_path / 'dest' / 'wall.png'))]
    assert rooms.flight_picture('stairs_down', entry, copies, str(tmp_path / 'dest')) == wall
