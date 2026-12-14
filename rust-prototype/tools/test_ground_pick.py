import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ground_pick  # noqa: E402


def test_a_map_whose_floor_cells_all_carry_a_behaviour_gets_a_pictured_tile_not_the_void():
    # The Pokemon Tower: the void (641) is the most common cell and blocked, drawn nothing; the floor (642) is walkable with behaviour 8.
    cells = [641 | (1 << 10)] * 5 + [642] * 3 + [644] * 1
    behaviors = [0] * 5 + [8] * 4
    drawn = {641: False, 642: True, 644: True}
    assert ground_pick.counter(cells, behaviors, drawn, set(range(9))).most_common(1)[0][0] == 642


def test_plain_walkable_cells_still_win_where_there_are_some():
    cells = [10] * 2 + [11] * 5
    behaviors = [0, 0] + [8] * 5
    assert ground_pick.counter(cells, behaviors, {10: True, 11: True}, set(range(7))).most_common(1)[0][0] == 10


def world(rows, behaviors=None, elevs=None, mid="a", connections=(), warps=()):
    """A made world map from rows of letters: F floor (metatile 20, elevation 0), L land of height 3, W wall (collision 1), ~ water (terrain bit 2,
    elevation 1). `behaviors` is one per cell; `elevs` {cell index: elevation} overrides."""
    cells, ter = [], []
    for r in rows:
        for c in r:
            cells.append({"W": 30 | (1 << 10), "~": 40 | (1 << 12), "L": 20 | (3 << 12)}.get(c, 20))
            ter.append(2 if c == "~" else 0)
    for k, v in (elevs or {}).items():
        cells[k] = (cells[k] & 0xFFF) | (v << 12)
    return {"id": mid, "tiles": [list(r) for r in rows], "cells": cells, "behaviors": behaviors or [0] * len(cells), "terrains": ter,
            "warps": list(warps), "dynamic_warps": [], "connections": list(connections)}


def walk(maps, entries):
    return ground_pick.reachable({m["id"]: m for m in maps}, entries)[0]


def test_a_surround_that_outnumbers_the_floor_but_no_entry_reaches_is_not_the_ground():
    # The S.S. Anne corridor: a black surround with collision 0 (most of the map), walled off from the small floor the warp opens on.
    m = world(["FFFFFF", "FFFFFF", "FFFFFF", "WWWWWW", "WLLLLW", "WLLLLW"])
    reach = walk([m], [("a", 1, 4)])["a"]
    assert reach == {4 * 6 + x for x in range(1, 5)} | {5 * 6 + x for x in range(1, 5)}
    assert ground_pick.counter(m["cells"], m["behaviors"], {20: True, 30: True}, reach).most_common(1)[0][0] == 20


def test_seeds_are_the_warp_landings_and_dynamic_warps_not_the_hand_set_spawn():
    a = world(["FFF"], warps=[{"at": [0, 0], "map": "b", "to": [1, 0]}])
    a["spawn"] = [2, 0]
    b = world(["F~F"], mid="b", warps=[{"at": [0, 0], "map": "a", "to": [1, 0]}])
    b["dynamic_warps"] = [[0, 0], [1, 0]]
    assert set(ground_pick.seeds({"a": a, "b": b})) == {("a", 1, 0), ("b", 0, 0), ("b", 1, 0)}


def test_a_warp_landing_outside_its_map_stops_with_the_map_and_the_cell():
    a = world(["FFF"], warps=[{"at": [0, 0], "map": "b", "to": [5, 0]}])
    b = world(["FFF"], mid="b")
    try:
        ground_pick.seeds({"a": a, "b": b})
    except ValueError as e:
        assert "b at (5, 0)" in str(e)
    else:
        raise AssertionError("a warp landing outside its target map must stop with a named error")


def test_a_connection_is_walked_across_into_the_neighbour_at_its_offset():
    a = world(["FFF", "FFF"], connections=[{"direction": "up", "map": "b", "offset": 1}])
    b = world(["FFF", "FFF", "FFF"], mid="b")
    # a's cell (1, -1) is b's (0, 2): the neighbour's cell c lies at ours c + offset.
    assert walk([a, b], [("a", 1, 0)])["b"] == {2 * 3 + 0, 1 * 3 + 0, 0 * 3 + 0, 2 * 3 + 1, 1 * 3 + 1, 0 * 3 + 1, 2 * 3 + 2, 1 * 3 + 2, 0 * 3 + 2}


def test_the_elevation_rule_of_the_game_stops_the_walk():
    # A player on 3 cannot step to 4; a cell of elevation 0 or 15 joins any, and over one of 15 or 0 he keeps his own.
    r = ["FFFFFFF"]
    assert walk([world(r, elevs={0: 3, 1: 3, 2: 4, 3: 3, 4: 15, 5: 3, 6: 4})], [("a", 0, 0)])["a"] == {0, 1}
    assert walk([world(["FFF"], elevs={0: 3, 1: 0, 2: 4})], [("a", 0, 0)])["a"] == {0, 1, 2}  # on a cell of 0 nothing mismatches (step_elevation)
    assert walk([world(["FFFF"], elevs={0: 3, 1: 15, 2: 3, 3: 4})], [("a", 0, 0)])["a"] == {0, 1, 2}
    # An entry on a 15 (bridge) cell has elevation 3: the elevation 4 floor beside it is a mismatch, a 3 floor is not.
    assert walk([world(["FF"], elevs={0: 15, 1: 4})], [("a", 0, 0)])["a"] == {0}
    assert walk([world(["FF"], elevs={0: 15, 1: 3})], [("a", 0, 0)])["a"] == {0, 1}


def test_a_one_way_wall_shuts_its_side():
    # MB_IMPASSABLE_EAST (0x30) on cell 0 shuts the east side: from 0 he cannot reach 1.
    assert walk([world(["FFF"], behaviors=[0x30, 0, 0])], [("a", 0, 0)])["a"] == {0}


def test_a_ledge_is_jumped_whatever_the_shut_sides_said_and_only_one_way():
    # ShouldJumpLedge is asked after the collision and the walls: from a cell whose east side is shut (0x30) the ledge east of it is still jumped.
    row = ["FWFF"]  # the ledge (0x38, MB_JUMP_EAST) cell carries collision, as FireRed's do
    assert walk([world(row, behaviors=[0x30, 0x38, 0, 0])], [("a", 0, 0)])["a"] == {0, 2, 3}
    assert walk([world(row, behaviors=[0, 0x38, 0, 0])], [("a", 3, 0)])["a"] == {2, 3}


def test_surf_crosses_water_from_land_of_height_three_and_lands_on_land_of_height_three_only():
    assert walk([world(["LL~~LL"])], [("a", 0, 0)])["a"] == {0, 1, 4, 5}
    # fast water (MB_FAST_WATER 0x11) is not started on; a waterfall is not climbed.
    assert walk([world(["LL~~LL"], behaviors=[0, 0, 0x11, 0, 0, 0])], [("a", 0, 0)])["a"] == {0, 1}
    assert walk([world(["LL~~FF"])], [("a", 0, 0)])["a"] == {0, 1, 4, 5}  # onto a floor with no mismatch he simply walks
    assert walk([world(["LL~~LL"], elevs={4: 4})], [("a", 0, 0)])["a"] == {0, 1}  # a height he cannot step to is no landing
    assert walk([world(["LL~~LL"], behaviors=[0, 0, 0, 0x13, 0, 0])], [("a", 0, 0)])["a"] == {0, 1}


def test_a_ledge_with_a_blocked_landing_is_not_jumped():
    assert walk([world(["FLWF"], behaviors=[0, 0x38, 0, 0])], [("a", 0, 0)])["a"] == {0}


def test_a_landing_in_the_sea_is_surfing_and_so_is_a_walk_onto_it_but_for_seafoam_b3f_and_b4f():
    a = world(["L~~"], mid="a")
    assert walk([a], [("a", 1, 0)])["a"] == {0}
    # Walking onto water with no height mismatch (a cell of height 1 that is no water, then water) he is surfing, and lands on height 3; not on Seafoam B3F/B4F.
    c = world(["FF~L"], elevs={0: 1, 1: 1})
    assert walk([c], [("a", 0, 0)])["a"] == {0, 1, 3}
    c["id"] = "seafoam_islands_b3f"
    assert walk([c], [("seafoam_islands_b3f", 0, 0)])["seafoam_islands_b3f"] == {0, 1}


def test_a_landing_on_seafoam_b3f_water_is_on_foot_and_one_on_other_water_is_surfing():
    # src/surf.rs keep: on Seafoam B3F/B4F water he comes in on foot, so land of height 3 beside it is a mismatch from height 1; on other water he surfs and steps onto it.
    assert walk([world(["~L"], elevs={0: 1})], [("a", 0, 0)])["a"] == {1}
    b3f = world(["~L"], elevs={0: 1}, mid="seafoam_islands_b3f")
    assert walk([b3f], [("seafoam_islands_b3f", 0, 0)])["seafoam_islands_b3f"] == set()


def test_a_map_whose_only_way_in_is_by_water_is_reached_by_surf():
    a = world(["LL~"], connections=[{"direction": "right", "map": "b", "offset": 0}])
    b = world(["~~L"], mid="b")
    assert walk([a, b], [("a", 0, 0)]) == {"a": {0, 1}, "b": {2}}


def test_the_walk_starts_nowhere_a_nobody_stands_and_nothing_drawn_is_a_named_error():
    assert ground_pick.reachable({"a": world(["LL"])}, []) == ({"a": set()}, set())
    try:
        ground_pick.counter([20, 20], [0, 0], {20: False}, {0, 1})
    except ValueError as e:
        assert "nothing drawn" in str(e) or "anything drawn" in str(e), str(e)
    else:
        raise AssertionError("nothing drawn must stop with a named error")
    try:
        ground_pick.counter([20, 20], [0, 0], {20: True}, set())
    except ValueError as e:
        assert "no cell the player can reach on foot" in str(e), str(e)
        return
    raise AssertionError("no cell reached must stop with a named error")


def test_over_the_real_world_the_s_s_anne_corridor_is_its_floor_and_route_21_north_is_reached():
    import json
    import os
    import pathlib
    import sys
    root = pathlib.Path(__file__).resolve().parents[1]
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "letsgo"))
    import game_data
    data = json.loads(pathlib.Path(game_data.data_file("world.json", root)).read_text(encoding="utf-8"))
    maps = {m["id"]: m for m in data["maps"]}
    foot, reached = ground_pick.reachable(maps, ground_pick.seeds(maps))
    c = maps["ssanne_1f_corridor"]
    # What this proves is the reach (the walk's cells decide the ground, not every cell of the map): every metatile counts as drawn here, as the
    # decode of what is drawn needs the reference files (import_art.py reads them); the corridor's floor layer being undrawn is the importer's.
    every = {v & 1023: True for v in c["cells"]}
    assert ground_pick.counter(c["cells"], c["behaviors"], every, foot["ssanne_1f_corridor"]).most_common(1)[0][0] == 664
    assert foot["route21_north"]
    # The maps no walk reaches (view-only) are exactly these: a second one is noticed the day it appears.
    assert not any(ground_pick.water(maps[k], i) for k in foot for i in foot[k])
    assert sorted(set(maps) - reached) == sorted(ground_pick.VIEW_ONLY)
    assert all(foot[k] for k in reached)


def test_a_view_only_map_takes_its_ground_among_all_its_dry_collision_free_cells():
    m = world(["FFW", "F~W"], mid=ground_pick.VIEW_ONLY[0])
    assert ground_pick.stood_on(m, set(), False) == {0, 1, 3}
    try:
        ground_pick.stood_on(world(["FFW", "F~W"], mid="not_named"), set(), False)  # no walk reaches it and it is not named: a named error
    except ValueError as e:
        assert "not_named" in str(e)
    else:
        raise AssertionError("an unreached map that is not named view-only must stop with its name")
    assert ground_pick.stood_on(m, {1}, True) == {1}
    try:
        ground_pick.stood_on(m, set(), True)  # reached, but only on water: a named error, not a view-only map
    except ValueError as e:
        assert "is reached only on water" in str(e), str(e)
        return
    raise AssertionError("a map reached only on water must stop with a named error")


def main():
    failed = 0
    for name, fn in sorted(globals().items()):
        if name.startswith("test_") and callable(fn):
            try:
                fn()
            except Exception as e:  # noqa: BLE001
                failed += 1
                print(f"FAIL {name}: {e!r}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
