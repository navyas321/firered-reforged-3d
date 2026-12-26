"""The rocks that keep a cave the only way leave each thing on the side FireRed comes to it from (Route 20: the Camper and the sign of
Seafoam's east island lay where only the other side's water reaches them)."""
import parted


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
