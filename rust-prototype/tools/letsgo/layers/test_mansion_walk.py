"""The story walk's solver on made floors (D-1960, D-1962)."""
import json

import mansion_walk


def made(tmp_path, floors):
    """`floors`: {name: (rows, doors [(cell, to, arrive, dir)], cells {id: made}, warps [(FireRed cell, map, fires)], npcs)}."""
    world = tmp_path / "assets" / "letsgo" / "world"
    (world / "zones").mkdir(parents=True)
    (world / "layers").mkdir()
    (tmp_path / "data").mkdir()
    maps = []
    for name, (rows, doors, cells, warps, npcs) in floors.items():
        width = len(rows[0])
        maps.append({"id": "pokemon_mansion_" + name, "tiles": [[0] * width], "cells": [0] * width, "signs": [], "npcs": npcs,
                     "behaviors": [0x69 if any(f and tuple(at) == (x, 0) for at, _, f in warps) else 0 for x in range(width)],
                     "warps": [{"at": list(at), "map": "pokemon_mansion_" + m} for at, m, _ in warps]})
        zone = {"zone": name, "cells": rows, "doors": [{"cells": [list(c)], "to": to, "arrive": list(arrive), "dir": way} for c, to, arrive, way in doors]}
        (world / "zones" / (name + ".json")).write_text(json.dumps(zone))
        (world / "layers" / (name + ".json")).write_text(json.dumps({"zone": name, "firered": "pokemon_mansion_" + name, "cells": cells}))
    (tmp_path / "data" / "world.json").write_text(json.dumps({"maps": maps}))
    return str(world)


KEY = [{"local_id": 1, "at": [3, 0], "script": "X_ItemSecretKey"}]


def test_the_walk_leaves_by_whichever_door_out_is_reached(tmp_path):
    one = (["..#.."], [((0, 0), "out", (0, 0), "west"), ((1, 0), "b1f", (1, 0), None), ((4, 0), "out", (0, 0), "east")], {}, [((1, 0), "b1f", True)], [])
    below = (["...."], [((0, 0), "1f", (3, 0), None)], {"npc:1": [3, 0]}, [((0, 0), "1f", True)], KEY)
    got = mansion_walk.solve(made(tmp_path, {"1f": one, "b1f": below}))
    assert got and got[-5:-3] == ["walk right 1", "wait 120"], got


def test_a_zone_door_on_a_cell_firered_only_lands_on_is_not_climbed(tmp_path):
    one = (["....."], [((0, 0), "out", (0, 0), "west"), ((2, 0), "b1f", (1, 0), None)], {"warp:1,0": [3, 0]}, [((1, 0), "b1f", False)], [])
    below = (["...."], [((0, 0), "1f", (1, 0), None)], {"npc:1": [3, 0]}, [], KEY)
    assert mansion_walk.solve(made(tmp_path, {"1f": one, "b1f": below})) is None
