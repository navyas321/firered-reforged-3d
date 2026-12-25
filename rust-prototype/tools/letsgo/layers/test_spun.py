import spun

FLOOR = {(x, y) for x in range(5) for y in range(5)}
PLACE = {"npcs": [{"local_id": 1, "trainer_sight": "2", "graphics": "g", "movement": "MOVEMENT_TYPE_FACE_UP"}]}
ARROWS = {(0, 1): ((1, 0), "arrow")}


def test_a_trainer_no_way_over_the_arrows_meets_moves_where_one_does():
    floor = {(0, y) for y in range(5)} | {(4, 4)}
    cells = {"npc:1": (4, 4)}
    assert spun.met(floor, ARROWS, [("npc:1", (4, 4), (0, -1), 2)], (0, 0)) == set()
    assert spun.seen_all(PLACE, cells, floor, ARROWS, [(0, 0)], {}) == ["npc:1"]
    assert spun.met(floor, ARROWS, [("npc:1", cells["npc:1"], (0, -1), 2)], (0, 0)) == {"npc:1"}


def test_one_who_is_met_and_a_floor_with_no_arrows_stay():
    cells = {"npc:1": (2, 2)}
    assert spun.seen_all(PLACE, cells, FLOOR, ARROWS, [(0, 0)], {}) == [] and cells == {"npc:1": (2, 2)}
    assert spun.seen_all(PLACE, cells, FLOOR, {}, [(0, 0)], {}) == []
