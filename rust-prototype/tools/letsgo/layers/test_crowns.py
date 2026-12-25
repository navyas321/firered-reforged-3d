import crowns

WALKED = [(x, z) for x in range(5) for z in range(3)]
CROWN = [(2, 1), (2, 0)]


def test_one_under_a_crown_steps_along_the_way_he_faces_and_what_lies_stays():
    layers = [{"cells": {"npc:1": [2, 1], "npc:2": [2, 0]}, "things": ["npc:2"], "faces": {"npc:1": "east"}}]
    assert crowns.clear(layers, WALKED, CROWN) == [("npc:1", (2, 1), (3, 1))]
    assert layers[0]["cells"] == {"npc:1": [3, 1], "npc:2": [2, 0]}


def test_he_takes_no_other_s_cell_and_no_door_and_stays_where_nothing_is_clear():
    layers = [{"cells": {"npc:1": [2, 1]}}, {"cells": {"npc:3": [3, 1]}}]
    assert crowns.clear(layers, WALKED, CROWN, doors=[(1, 1)]) == [("npc:1", (2, 1), (2, 2))]
    assert crowns.clear([{"cells": {"npc:1": [2, 1]}}], CROWN, CROWN) == []
