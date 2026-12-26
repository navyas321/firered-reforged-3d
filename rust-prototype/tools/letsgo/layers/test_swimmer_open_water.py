"""A trainer FireRed has with water on every side is reached by SURF alone: the zone's beach never comes to him (Route 19's swimmers were
talked to from the shore)."""
import anchors


def test_a_swimmer_in_open_water_keeps_water_on_every_side():
    # FireRed: all water. The zone: a beach along the north, water below; he lies beside the beach.
    place = {"tiles": [[0] * 5] * 5, "terrains": [2] * 25,
             "npcs": [{"local_id": 1, "at": [2, 2], "trainer_sight": 2, "movement": "MOVEMENT_TYPE_FACE_DOWN"}]}
    grid = [".....", "~~~~~", "~~~~~", "~~~~~", "~~~~~"]
    walked = {(x, 0) for x in range(5)}
    got = anchors.swimmers(place, {"npc:1": (2, 1)}, walked, grid, {"npc:1": "south"})
    (_, cell, _), = got
    assert cell[1] >= 2, got


def test_where_the_zone_has_no_open_water_he_stays_where_he_is_talked_to():
    place = {"tiles": [[0] * 3] * 3, "terrains": [2] * 9, "npcs": [{"local_id": 1, "at": [1, 1], "trainer_sight": 2, "movement": "MOVEMENT_TYPE_FACE_DOWN"}]}
    grid = [".....", "~~~~~"]
    got = anchors.swimmers(place, {"npc:1": (1, 1)}, {(x, 0) for x in range(5)}, grid, {"npc:1": "east"})
    assert got == []
