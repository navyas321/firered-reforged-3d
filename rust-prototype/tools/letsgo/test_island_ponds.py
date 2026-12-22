"""An island's inland pond is a pond: it stands just under its shore, never at the sea's level in a pit (Berry Forest, BUG-5b7982dc)."""
import import_letsgo_field as field
import stand_in


def island():
    """12 x 8 cells: sea along the north edge, one pond of pond water (behaviour 0x10) inland, its shore at 1.5."""
    rows = ["WWWWWWWWWWWW", "............", "...WW.......", "...WW.......", "............", "............", "............", "............"]
    w = len(rows[0])
    behaviors = [0x15 if z == 0 else 0x10 if ch == "W" else 0 for z, row in enumerate(rows) for ch in row]
    return {"tiles": rows, "behaviors": behaviors, "cells": [0] * (w * len(rows))}


def test_the_pond_stands_under_its_shore_and_only_the_sea_lies_at_the_sea():
    fm, res = island(), 2
    ground = lambda x, z: 0.0 if z == 0 else 1.5
    ponds, beds = stand_in.island_water("made_up", fm, ground, [-0.5])
    pond = {(3, 2), (4, 2), (3, 3), (4, 3)}
    assert [(p["set"], p["level"]) for p in ponds] == [(pond, 1.38)]
    grid = [[0.0 if j < res else 1.5 for _ in range(12 * res)] for j in range(8 * res)]
    field.lower_pond_beds(grid, res, beds)
    assert grid[2 * res][3 * res] == 0.88, "the pond's bed is half a unit under its own water, not under the sea"
    assert grid[0][0] <= -1.0, "the sea's cells still go down under the sea"
    assert grid[5 * res][3 * res] == 1.5


def test_water_that_is_not_pond_water_or_reaches_the_edge_is_the_sea():
    fm = island()
    fm["behaviors"] = [0x15 if ch == "W" else 0 for row in fm["tiles"] for ch in row]
    ponds, beds = stand_in.island_water("made_up", fm, lambda x, z: 1.5, [-0.5])
    assert ponds == [] and len(beds) == 2


def test_an_island_ponds_foam_and_bank_stand_at_the_ponds_own_level():
    import wet_rules
    fm = island()
    ponds, _ = stand_in.island_water("made_up", fm, lambda x, z: 0.0 if z == 0 else 1.5, [-0.5])
    heights = dict(water=-0.5, ponds=[dict(level=p["level"], cells=[list(c) for c in p["set"]]) for p in ponds])
    levels = wet_rules.island_pond_levels(heights)
    assert set(levels.values()) == {1.38} and len(levels) == 4
    assert wet_rules.island_pond_levels(dict(heights, water=None)) == {}
    donor = (0, 0, -0.5, -0.47, 0.3, "wave", "sea.glb", (0.0, 0.0, 0.0, 0.0))
    strips = wet_rules.shore_strips(fm["tiles"], [], [], frozenset(levels), donor, levels)
    assert strips and all("-0.5" not in str(s) and "1.4" in str(s) for s in strips), strips[:2]
