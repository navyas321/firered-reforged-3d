"""An island's inland pond is a pond: it stands just under its shore, never at the sea's level in a pit (Berry Forest, BUG-5b7982dc)."""
import terrain
import import_letsgo_field as field
import stand_in


def fire_reds_ground(fm):
    """An island's outdoor ground, FireRed's own with the rules of every map on it (import_letsgo_field.firered_levels)."""
    res, grid = terrain.firered_ground(fm['tiles'], 0.0, 4)
    field.firered_levels(fm, grid, res, lambda *_: None)
    return res, grid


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
    sea = [s for s in strips if s[1] == s[3] == 0.5]      # the shore of the north sea: it takes a strip of its own (design-banks rule g), at the sea
    pond = [s for s in strips if s not in sea]
    assert len(sea) == 12 and all(s[5] == s[6] == -0.5 for s in sea), sea[:2]
    assert len(pond) == 8 and all(s[5] == s[6] == 1.4 for s in pond), pond[:2]


def test_the_wet_step_to_its_end_on_an_island_with_a_pond(tmp_path):
    """The made-up island through the wet step: the pond stays a pond at its own level, its foam and its bank stand there."""
    import json
    import wet_rules
    import test_sevii_foam_stray as made
    fm = island()
    w, h = len(fm["tiles"][0]), len(fm["tiles"])
    ground = lambda x, z: 0.0 if z == 0 else 1.5
    ponds, beds = stand_in.island_water("made_up", fm, ground, [-0.5])
    grid = [[ground(i, j) for i in range(w + 1)] for j in range(h + 1)]
    field.lower_pond_beds(grid, 1, beds)
    folder = str(tmp_path)
    made.wave_file(folder, "pallet_1.glb")
    assert wet_rules.freeze_sevii_donor(folder, log=lambda s: None)
    made.foam_quad(folder, "sea.glb", 0.0, 11.0, -0.4, 0.4)
    cells = [list(c) for c in sorted(ponds[0]["set"])]
    json.dump(dict(res=1, width=w, height=h, grid=grid, water=-0.5, ponds=[dict(level=ponds[0]["level"], cells=cells)], buildings=[]),
              open(tmp_path / "t_height.json", "w"))
    json.dump({"t": dict(sevii=True, scenes=[dict(path="letsgo/sea.glb", sha256="old")])}, open(tmp_path / "scenery.json", "w"))
    said = []
    wet_rules.apply(folder, "t", fm, log=said.append)
    after = json.load(open(tmp_path / "t_height.json"))
    assert [(p["level"], sorted(p["cells"])) for p in after["ponds"]] == [(1.38, cells)], said
    strips = wet_rules.foam_triangles([str(tmp_path / "t_foam.glb")])
    at_pond = [t for t in strips if 2.4 <= t[0] <= 4.6 and 1.4 <= t[1] <= 3.6]
    assert at_pond and all(abs(t[2] - 1.4) < 0.01 for t in at_pond), (at_pond[:3], said)


def test_the_four_islands_own_maps_keep_their_ponds_under_their_shores():
    """As the importer calls it: each map as the importer reads it, on FireRed's own levelled ground, under a sea at -0.5."""
    import terrain
    found = {}
    for mid in ("berry_forest", "cape_brink", "four_island", "ruin_valley"):
        fm = field.world()[mid]
        res, grid = fire_reds_ground(fm)
        sample = lambda x, z: terrain.sample(res, grid, x, z)
        ponds, beds = stand_in.island_water(mid, fm, sample, [-0.5])
        found[mid] = sorted(len(p["set"]) for p in ponds)
        for p in ponds:
            w, h = len(fm["tiles"][0]), len(fm["tiles"])
            shore = [sample(x + a, z + b) for x, z in p["set"] for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))
                     if (x + a, z + b) not in p["set"] and fm["tiles"][z + b][x + a] != "W"]
            assert abs(p["level"] - (min(shore) - 0.12)) < 0.002 and p["level"] > -0.5, (mid, p["level"], min(shore))
        assert all(p in beds for p in ponds) and all(b["level"] <= -0.62 for b in beds if b not in ponds), mid
    assert found == {"berry_forest": [27, 30, 36], "cape_brink": [18, 62], "four_island": [20, 56], "ruin_valley": [43]}


def test_the_wet_step_to_its_end_on_berry_forest_s_own_map(tmp_path):
    """The map as the wet pass reads it (wet_map), its own ground and ponds written as the importer writes them; only the donor's sea is a made sheet."""
    import json
    import terrain
    import wet_rules
    import test_sevii_foam_stray as made
    fm = field.wet_map("berry_forest", field.world()["berry_forest"])
    w, h = len(fm["tiles"][0]), len(fm["tiles"])
    res, grid = fire_reds_ground(fm)
    ponds, beds = stand_in.island_water("berry_forest", fm, lambda x, z: terrain.sample(res, grid, x, z), [-0.5])
    field.lower_pond_beds(grid, res, beds)
    folder = str(tmp_path)
    made.wave_file(folder, "pallet_1.glb")
    assert wet_rules.freeze_sevii_donor(folder, log=lambda s: None)
    made.foam_quad(folder, "sea.glb", -0.5, 0.2, -0.5, 0.2)
    written = [dict(level=p["level"], cells=[list(c) for c in sorted(p["set"])]) for p in ponds]
    json.dump(dict(res=res, width=w, height=h, grid=grid, water=-0.5, ponds=written, buildings=[]), open(tmp_path / "t_height.json", "w"))
    json.dump({"t": dict(sevii=dict(donor="forest/forest001_00", sea="area02/sea_00"), scenes=[dict(path="letsgo/sea.glb", sha256="old")])}, open(tmp_path / "scenery.json", "w"))
    said = []
    wet_rules.apply(folder, "t", fm, log=said.append)
    after = json.load(open(tmp_path / "t_height.json"))
    assert [(p["level"], p["cells"]) for p in after["ponds"]] == [(p["level"], p["cells"]) for p in written], said
    strips = wet_rules.foam_triangles([str(tmp_path / "t_foam.glb")])
    for p in written:
        cells = {tuple(c) for c in p["cells"]}
        mine = [t for t in strips if any(abs(t[0] - x) <= 0.5 and abs(t[1] - z) <= 0.5 for x, z in cells)]
        assert mine and all(abs(t[2] - (p["level"] + 0.02)) < 0.01 for t in mine), (p["level"], mine[:3])

