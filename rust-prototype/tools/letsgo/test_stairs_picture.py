"""room-stairs-grey (BUG-1f1cbd9d): a flight made on FireRed's cells wears the room's own wall picture, not bare grey."""
import os
import struct
import json

from PIL import Image

import import_letsgo_rooms as rooms


def _materials(path):
    with open(path, "rb") as f:
        data = f.read()
    return json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])["materials"]


def test_a_made_flight_wears_the_rooms_wall_picture(tmp_path):
    wall = str(tmp_path / "wall.png")
    Image.new("RGB", (8, 8), (90, 130, 160)).save(wall)
    worn, bare = str(tmp_path / "worn.glb"), str(tmp_path / "bare.glb")
    rooms.stairs_up_piece(worn, 1.0, 2.0, picture=wall)
    rooms.stairs_up_piece(bare, 1.0, 2.0)
    assert all("baseColorTexture" in m["pbrMetallicRoughness"] for m in _materials(worn))
    assert not any("baseColorTexture" in m["pbrMetallicRoughness"] for m in _materials(bare)), "no picture, the grey flight as before"
    shades = [m["pbrMetallicRoughness"]["baseColorFactor"][0] for m in _materials(worn)]
    assert shades[0] == 1.0 and shades[0] > shades[1] > shades[2], "treads the picture itself, sides and rails darker"


def test_the_flights_picture_is_the_rooms_wall_where_it_has_one(tmp_path):
    dest = str(tmp_path / "rooms")
    entry = dict(wall=dict(texture="letsgo/rooms/town_wall.png"))
    copies = [("C:/tex/floor.png", os.path.join(dest, "town_floor.png")), ("C:/tex/wall.png", os.path.join(dest, "town_wall.png"), "wall")]
    assert rooms.flight_picture("stairs_up", entry, copies, dest) == "C:/tex/wall.png"
    assert rooms.flight_picture("escalator_up", entry, copies, dest) is None, "a Center's escalator is metal"
    assert rooms.flight_picture("stairs_up", {}, copies, dest) is None
