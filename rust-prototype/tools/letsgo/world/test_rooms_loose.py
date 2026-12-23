"""The maker's rules of the card rooms-wave1-loose (kept apart from test_make_zone.py, which every seat appends to)."""
import json

import make_zone


def test_a_thing_whose_kind_the_room_holds_is_not_made_again(tmp_path):
    """Marts: FireRed's tools stood as toolboxes beside Let's Go's own shelves of goods."""
    from world import made_furniture
    room = {"furniture": [{"name": "made/shelf01", "cells": [[5, 0]]}]}
    assert made_furniture.lacking([{"cell": [1, 0], "behavior": 0x81}, {"cell": [2, 0], "behavior": 0x9F}, {"cell": [3, 0], "behavior": 0x82}], room) == []
    (tmp_path / "layers").mkdir()
    (tmp_path / "layers" / "z.json").write_text(json.dumps({"doors_made": [{"cell": [1, 1]}, {"cell": [2, 1], "mark": False}]}))
    assert make_zone.asked_of(str(tmp_path), "z") == [("door", [1, 1])]


def test_a_hung_thing_over_furniture_hangs_on_the_wall_behind_it():
    """Cerulean's houses: the wall map stood in front of the television; Saffron's in the sofa."""
    from world import made_furniture
    zone = {"cells": ["####", "####", "####", "...."], "furniture": [{"name": "made/tv01", "cells": [[1, 2]]}]}
    assert made_furniture.face(0x85, (1, 2), zone) == ((0, -1), 0, 1), "behind the television, on the face below the wall's own row"
    assert made_furniture.face(0x85, (2, 2), zone)[2] == 2 and made_furniture.face(0x9A, (1, 2), zone) == (*made_furniture.open_side(zone["cells"], 1, 2), 2)


def test_a_walked_cell_with_nothing_drawn_under_it_is_shut():
    """Cinnabar's lab: Let's Go's collision is free over black ground beside the room, and the player walked there."""
    zone = {"cells": ["....", ".~..", "...."], "doors": [{"cells": [[0, 2]]}], "spots": [{"cell": [1, 2]}]}
    drawn = {(0, 0), (1, 0), (0, 1), (2, 1)}
    assert make_zone.undrawn(zone, drawn, [{"cells": {"npc:1": [2, 2]}, "open": [[3, 0]]}]) == [".. .", ".~. ", "... "]
