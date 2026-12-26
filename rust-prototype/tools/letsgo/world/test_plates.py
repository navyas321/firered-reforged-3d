"""Let's Go's own switch plates in a zone's model: the switch is the plate, and no square of ours is made on it."""
from world import plates


def test_the_cells_the_plates_lie_in_are_read_from_the_models_triangles():
    at = lambda x, z: [(x + 0.2, 0, z + 0.2), (x + 0.8, 0, z + 0.2), (x + 0.5, 0, z + 0.8)]
    triangles = [("switch01_r023d01", at(5, 32)), ("switch01_r023d01", at(17, 33)), ("floor01", at(1, 1))]
    assert plates.cells(triangles) == [[5, 32], [17, 33]]


def test_no_switch_of_ours_is_made_on_a_plate():
    asked = [("act", {"cell": [5, 32], "behavior": 0x20}), ("act", {"cell": [21, 25], "behavior": 0x20}), ("act", {"cell": [5, 32], "behavior": 0x66})]
    assert plates.unmade(asked, {(5, 32)}) == asked[1:]


def test_a_room_with_its_collision_alone_holds_no_plate(tmp_path):
    assert plates.of_zone(str(tmp_path), {"room": "a/room_of_no_model"}, [0, 0]) == []
