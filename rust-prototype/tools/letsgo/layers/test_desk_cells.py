"""Our own desk lies on the piece: where only the piece's front row is free side by side (Celadon Mansion 3F, once the room's sign lay
on the desk and no longer before it), its two cells run back from the one who sits there, one of them on the shut desk, not both on floor."""
import own_people


def test_our_desk_takes_the_piece_s_shut_cell_before_a_second_cell_of_floor():
    rows = ["#######", "#.....#", "#.###.#", "#.....#", "#.....#", "#######"]
    desk = {"name": "x/bm_desk02", "cells": [[x, y] for y in (2, 3) for x in (2, 3, 4)]}
    zone = {"zone": "z", "cells": rows, "doors": [], "furniture": [desk]}
    layer = {"zone": "z", "cells": {"sign:4,9": [3, 2]}, "named": [[6, 14, 2, 4]]}
    one = lambda ident, local_id, at, kind: {"id": ident, "local_id": local_id, "at": at, "map": "a", "kind": kind, "script": "x"}
    ours = [one("GF_REMAKER", 742, [6, 14], "OBJ_EVENT_GFX_WORKER_M"), one("GF_REMAKER_DESK", 743, [6, 13], own_people.DESK),
            one("GF_REMAKER_DESK_2", 744, [7, 13], own_people.DESK)]
    assert own_people.lay_place(ours, {"npcs": []}, layer, zone, {}) == {}
    at = {i: tuple(layer["cells"]["npc:%d" % i]) for i in (742, 743, 744)}
    assert at == {742: (2, 4), 743: (2, 3), 744: (2, 2)}
