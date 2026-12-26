"""The rocks that keep a cave the only way leave each thing on the side FireRed comes to it from (Route 20: the Camper and the sign of
Seafoam's east island lay where only the other side's water reaches them)."""
import parted
import things


def town():
    """As test_parted's, longer: the doors at 3 and 11, FireRed's wall between them, open floor on the made one."""
    rows = ["~~~." + "#" * 7 + ".~~~"] * 3
    place = {"id": "r", "map_type": "MAP_TYPE_ROUTE", "tiles": ["a" * 15] * 3, "cells": [0x0C00 if c == "#" else 0 for r in rows for c in r],
             "behaviors": [0] * 45, "terrains": [2 if c == "~" else 0 for r in rows for c in r], "connections": [], "npcs": [], "signs": [{"at": [2, 1]}],
             "hidden_items": [], "coords": [], "warps": [{"at": [3, 1], "map": "cave_1f"}, {"at": [11, 1], "map": "cave_1f"}]}
    maps = {"r": place, "cave_1f": {"map_type": "MAP_TYPE_UNDERGROUND"}}
    zones = {"z": {"cells": ["." * 15] * 3}}
    layer = {"zone": "z", "firered": "r", "cells": {"warp:3,1": [3, 1], "warp:11,1": [11, 1], "sign:2,1": [8, 1]}}      # ours: nearer the other door
    return maps, zones, [layer]


def walked(layers, start):
    shut = {tuple(b["cell"]) for b in layers[0].get("blocked", [])}
    seen, todo = {start}, [start]
    for x, y in todo:
        for dx, dy in parted.STEPS:
            c = (x + dx, y + dy)
            if 0 <= c[0] < 15 and 0 <= c[1] < 3 and c not in seen and c not in shut:
                seen.add(c)
                todo.append(c)
    return seen


def test_a_thing_laid_nearer_the_other_side_stays_with_firered_s():
    maps, zones, layers = town()
    parted.keep(maps, zones, layers)
    west, east = walked(layers, (3, 1)), walked(layers, (11, 1))
    here = tuple(layers[0]["cells"]["sign:2,1"])
    assert here in west and here not in east, (here, sorted(layers[0]["blocked"], key=str))


def crossed():
    """Two doors whose made sides are crossed, as Seafoam's on Route 20: FireRed's west door leads to the map on the east, its east
    door to the map on the west, and Let's Go lays the doors the plain way round. One person stands on each of FireRed's two
    shores, and ours has each on the other."""
    rows = ["###........", "#" * 11, "........###"]
    place = {"id": "r", "map_type": "MAP_TYPE_ROUTE", "tiles": ["a" * 11] * 3, "cells": [0x0C00 if c == "#" else 0 for r in rows for c in r],
             "behaviors": [0] * 33, "terrains": [0] * 33, "connections": [{"direction": "left", "map": "w"}, {"direction": "right", "map": "e"}],
             "npcs": [{"local_id": 1, "at": [8, 0]}, {"local_id": 2, "at": [1, 2]}], "signs": [{"at": [3, 2]}], "hidden_items": [], "coords": [],
             "warps": [{"at": [3, 0], "map": "cave_1f"}, {"at": [7, 2], "map": "cave_1f"}]}
    maps = {"r": place, "cave_1f": {"map_type": "MAP_TYPE_UNDERGROUND"}}
    zones = {"z": {"cells": ["." * 11] * 3, "joins": [{"to": "w", "side": "west", "offset": [-3, 0]}, {"to": "e", "side": "east", "offset": [11, 0]}]},
             "w": {"cells": ["..."] * 3}, "e": {"cells": ["..."] * 3}}
    layer = {"zone": "z", "firered": "r", "cells": {"warp:3,0": [3, 1], "warp:7,2": [7, 1], "npc:1": [1, 1], "npc:2": [9, 1], "sign:3,2": [8, 0]}}
    return maps, zones, [layer]


def from_the_map(layers, start):
    """Every made cell walked from a cell of the next map, over the zone's own floor and the two neighbours', the rocks shut."""
    shut = {tuple(b["cell"]) for b in layers[0].get("blocked", [])}
    cells = {(x, y) for x in range(-3, 14) for y in range(3)} - shut
    seen, todo = {start}, [start]
    for x, y in todo:
        for dx, dy in parted.STEPS:
            c = (x + dx, y + dy)
            if c in cells and c not in seen:
                seen.add(c)
                todo.append(c)
    return seen


def test_where_the_cut_crosses_the_doors_each_person_stands_on_firered_s_side():
    maps, zones, layers = crossed()
    got = parted.keep(maps, zones, layers)
    assert [n for _, _, _, n in got if n], got
    west, east = from_the_map(layers, (-2, 1)), from_the_map(layers, (12, 1))
    # FireRed's west door leads east, and ours named for it lies on the west: the cut pairs each FireRed door with the other made one
    assert not west & east and (3, 1) in west and (7, 1) in east, sorted(layers[0]["blocked"], key=str)
    one, two = (tuple(layers[0]["cells"][k]) for k in ("npc:1", "npc:2"))
    assert one in east and two in west, (one, two, sorted(layers[0]["blocked"], key=str))
    # a sign of FireRed's west shore that ours laid on the other goes over with them
    sign = tuple(layers[0]["cells"]["sign:3,2"])
    assert sign in west and sign not in east, (sign, sorted(layers[0]["blocked"], key=str))


def test_the_census_walks_in_over_a_seam_that_is_not_the_zone_s_own_edge():
    """Route 20's two zones overlap: the east one's ground begins columns inside its array, where the west one's ends, and the player
    walks over that seam. Ground reached only so read as not reached."""
    def zone(name, rows, joins):
        return {"zone": name, "cells": rows, "width": len(rows[0]), "doors": [], "spots": [], "joins": joins}
    zones = {"a": zone("a", ["  ...#.."], [{"to": "b", "side": "west", "offset": [-2, 0]}, {"to": "c", "side": "east", "offset": [8, 0]}]),
             "b": zone("b", ["....  "], []), "c": zone("c", [".."], [])}
    assert {(2, 0), (3, 0), (4, 0), (6, 0), (7, 0)} <= things.our_ground(zones, [])["a"]
