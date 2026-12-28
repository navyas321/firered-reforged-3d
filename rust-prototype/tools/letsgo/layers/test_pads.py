"""A maze of warp pads keeps its rooms (pads.py): what FireRed has in one room is laid in one room."""
import pads


def fr(rows, warps, **more):
    cells = [0 if c == "." else 1 << 10 for row in rows for c in row]
    return dict({"id": "gym", "tiles": [[0] * len(rows[0]) for _ in rows], "cells": cells, "behaviors": [0] * len(cells), "npcs": [],
                 "signs": [], "hidden_items": [], "warps": [{"at": a, "to": t, "map": "gym"} for a, t in warps]}, **more)


PLACE = fr(["...#...", "...#...", "...#..."], [([0, 0], [4, 0]), ([2, 2], [6, 2]), ([4, 0], [0, 0]), ([6, 2], [2, 2])],
           npcs=[{"local_id": 1, "at": [1, 1]}])
ZONE = {"zone": "z", "cells": ["....#....#....", "....#....#....", "....#....#...."], "spots": []}


def test_the_pads_and_people_of_one_room_are_laid_in_one_room():
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "warp:2,2": [12, 2], "warp:4,0": [5, 0], "warp:6,2": [8, 2], "npc:1": [1, 1]}}
    assert pads.keep_rooms(PLACE, ZONE, layer) == 1
    room = lambda k: layer["cells"][k][0] // 5
    assert room("warp:0,0") == room("warp:2,2") == room("npc:1")
    assert room("warp:4,0") == room("warp:6,2") != room("warp:0,0")
    assert len({tuple(v) for v in layer["cells"].values()}) == 5
    assert layer["cells"]["warp:0,0"][1] < layer["cells"]["warp:2,2"][1], "as FireRed has them in the room"


def test_a_place_with_no_pads_of_its_own_is_left_as_it_is():
    place = dict(PLACE, warps=[{"at": [0, 0], "to": [1, 1], "map": "town"}])
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "npc:1": [13, 1]}}
    assert pads.keep_rooms(place, ZONE, layer) == 0 and layer["cells"]["npc:1"] == [13, 1]


def test_a_door_s_sign_stays_on_its_door():
    """Silph Co. 8F (12-25): the card key door's signs were put back into the pads' room, three cells off the door they open."""
    place = dict(PLACE, signs=[{"at": [1, 0]}])
    layer = {"zone": "z", "cells": {"warp:0,0": [0, 0], "warp:2,2": [1, 2], "warp:4,0": [5, 0], "warp:6,2": [8, 2], "sign:1,0": [12, 0]},
             "gates": [{"cells": [[12, 0]]}]}
    pads.keep_rooms(place, ZONE, layer)
    assert layer["cells"]["sign:1,0"] == [12, 0]


def test_a_person_put_back_in_his_room_is_not_put_into_furniture():
    """Silph Co. 8F (12-25): the pads' rooms put the wandering worker on a chair."""
    layer = lambda: {"zone": "z", "cells": {"warp:0,0": [0, 0], "warp:2,2": [12, 2], "warp:4,0": [5, 0], "warp:6,2": [8, 2], "npc:1": [1, 1]}}
    one = layer()
    pads.keep_rooms(PLACE, ZONE, one)
    cell = one["cells"]["npc:1"]
    two = layer()
    pads.keep_rooms(PLACE, dict(ZONE, furniture=[{"name": "room/chair/c01", "cells": [cell]}]), two)
    assert two["cells"]["npc:1"] != cell and two["cells"]["npc:1"][0] // 5 == cell[0] // 5


def test_a_statue_s_sign_stays_on_its_statue_which_is_shut():
    """Saffron Gym's two statue signs were pulled back onto the floor after anchors.statues had put them on the statues."""
    place = dict(PLACE, signs=[{"at": [5, 1], "script": "EventScript_GymStatue"}])
    layer = {"cells": {"warp:0,0": [0, 0], "warp:2,2": [2, 2], "warp:4,0": [5, 0], "warp:6,2": [8, 2], "sign:5,1": [1, 1]}, "blocked": [{"cell": [1, 1]}]}
    pads.keep_rooms(place, ZONE, layer)
    assert layer["cells"]["sign:5,1"] == [1, 1]

