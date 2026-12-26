import anchors
import checks
import close
import held


def place(name, rows, npcs=(), warps=(), coords=(), terrains=None):
    """A made-up FireRed place: '.' walked, '#' shut, '~' water."""
    width = len(rows[0])
    flat = "".join(rows)
    return {"id": name, "tiles": [[0] * width for _ in rows], "cells": [0x400 if c == "#" else 0 for c in flat], "behaviors": [0] * len(flat),
            "terrains": [2 if c == "~" else 0 for c in flat], "npcs": list(npcs), "warps": list(warps), "coords": list(coords), "signs": []}


def thing(i, x, z, graphics="OBJ_EVENT_GFX_BOY"):
    return {"local_id": i, "at": [x, z], "graphics": graphics}


def zone(name, rows):
    return {"zone": name, "width": len(rows[0]), "cells": rows, "spots": [], "doors": [], "joins": []}


def run(maps, zones, layers, start):
    fr = lambda h: held.fr_world(maps, {}, h)
    plan = lambda h: held.plan_world(maps, zones, layers, h)
    return held.walk(fr, plan, lambda i, h, events: [start[i]])


def test_a_way_round_a_cut_tree_is_earlier_than_firered():
    maps = {"a": place("a", ["....."], npcs=[thing(1, 2, 0, "OBJ_EVENT_GFX_CUT_TREE"), thing(2, 4, 0)])}
    zones = {"z": zone("z", [".....", "....."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"npc:1": [2, 0], "npc:2": [4, 0]}}]
    earlier, later = run(maps, zones, layers, [("a", (0, 0)), ("z", (0, 0))])
    cut = [n for n, (_, adds) in enumerate(held.STAGES) if "cut" in adds][0]
    assert earlier[("a", "npc:2")] == (0, cut) and not later


def test_a_finished_layer_names_the_tree_walked_round_and_no_other():
    """A tree across the way of a room: alone on a plain zone it is walked round; with the rows beside it walled it is not."""
    maps = {"a": place("a", ["....."], npcs=[thing(1, 2, 0, "OBJ_EVENT_GFX_CUT_TREE"), thing(2, 4, 0)], warps=[{"at": [0, 0], "map": "b"}])}
    zones = {"z": dict(zone("z", [".....", "....."]), doors=[{"id": "d", "cells": [[0, 0]], "to": "y", "arrive": [0, 0]}])}
    layer = {"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [2, 0], "npc:2": [4, 0]}, "trees": []}
    walled = dict(layer, blocked=[{"cell": [x, 1], "what": "wall"} for x in range(5)])
    assert [(p, k) for p, k, _ in close.walked_round(maps, zones, [layer], {})] == [("a", "cut")]
    assert close.walked_round(maps, zones, [walled], {}) == []


def test_a_plan_that_needs_surf_for_a_dry_way_is_later():
    maps = {"a": place("a", ["..."], npcs=[thing(1, 2, 0)])}
    zones = {"z": zone("z", [".~#."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"npc:1": [3, 0]}}]
    earlier, later = run(maps, zones, layers, [("a", (0, 0)), ("z", (0, 0))])
    assert later == {("a", "npc:1"): (0, None)} and not earlier


def test_a_guard_line_shuts_the_way_until_the_tea_in_both():
    guard = {"at": [1, 0], "script": "X_EventScript_GuardTriggerLeft"}
    maps = {"a": place("a", ["..."], npcs=[thing(1, 2, 0)], coords=[guard])}
    zones = {"z": zone("z", ["..."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"npc:1": [2, 0], "trigger:1,0": [1, 0]}, "triggers": [{"events": ["trigger:1,0"], "cells": [[1, 0]]}]}]
    assert run(maps, zones, layers, [("a", (0, 0)), ("z", (0, 0))]) == ({}, {})


def test_doors_of_the_zone_and_joins_lead_on():
    maps = {"a": place("a", ["..."], warps=[{"at": [2, 0], "map": "b", "to": [0, 0]}]), "b": place("b", ["..."], npcs=[thing(1, 2, 0)])}
    zones = {"z": zone("z", ["..."]), "y": zone("y", ["..."])}
    zones["z"]["doors"] = [{"id": "d", "cells": [[2, 0]], "to": "y", "arrive": [0, 0]}]
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:2,0": [2, 0]}}, {"zone": "y", "firered": "b", "cells": {"npc:1": [2, 0]}}]
    assert run(maps, zones, layers, [("a", (0, 0)), ("z", (0, 0))]) == ({}, {})
    zones["z"]["doors"] = []
    zones["z"]["joins"] = [{"to": "y", "side": "east", "offset": [3, 0]}]
    zones["y"]["joins"] = [{"to": "z", "side": "west", "offset": [-3, 0]}]
    assert run(maps, zones, layers, [("a", (0, 0)), ("z", (0, 0))]) == ({}, {})


def test_a_gate_the_plan_goes_round_is_named_by_its_place():
    maps = {"a": place("a", ["....."], npcs=[thing(1, 2, 0, "OBJ_EVENT_GFX_CUT_TREE"), thing(2, 4, 0)],
                       warps=[{"at": [0, 0], "map": "b", "to": [0, 0]}])}
    zones = {"z": zone("z", [".....", "....."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [2, 0], "npc:2": [4, 0]}}]
    assert held.leaks(maps, zones, layers, {}) == {("a", "cut"): ["warp:0,0 reaches npc:2"]}
    zones["z"]["cells"] = [".....", "#####"]
    assert held.leaks(maps, zones, layers, {}) == {}


def test_who_stands_beside_a_shut_line_closes_the_way_with_it():
    guide = {"at": [1, 0], "script": "X_EventScript_GymGuideTriggerTop"}
    maps = {"a": place("a", ["...", "#.."], npcs=[thing(1, 1, 1), thing(2, 2, 0)], coords=[guide])}
    far = held.fr_world(maps, {}, set())[0]["a"][0]
    assert (1, 1) not in far and (1, 0) not in far


def test_a_warp_only_a_script_takes_leads_on_in_both():
    shut = dict(place("a", [".."], warps=[{"at": [1, 0], "map": "b", "to": [0, 0]}]), behaviors=[0, 0], tiles=[[0, 0]])
    maps = {"a": shut, "b": place("b", ["."], npcs=[thing(1, 0, 0)], warps=[{"at": [0, 0], "map": "a", "to": [1, 0]}])}
    zones = {"z": zone("z", [".."]), "y": zone("y", ["."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:1,0": [1, 0]}}, {"zone": "y", "firered": "b", "cells": {"warp:0,0": [0, 0], "npc:1": [0, 0]}}]
    assert run(maps, zones, layers, [("a", (0, 0)), ("z", (0, 0))]) == ({}, {})


def test_a_made_lift_with_no_way_out_of_its_own_is_still_ridden_into():
    """FireRed's lifts leave by a warp set as they ride: the made zone has no warp event, and the cell named is its own."""
    lift = "silph_co_elevator"
    maps = {"a": place("a", ["..."], warps=[{"at": [2, 0], "map": lift, "to": [1, 0]}]), lift: place(lift, ["..."], npcs=[thing(1, 0, 0)])}
    zones = {"z": zone("z", ["..."]), lift: zone(lift, ["..."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:2,0": [2, 0]}, "doors_made": [{"cell": [2, 0], "to": lift, "event": "warp:2,0"}]},
              {"zone": lift, "firered": lift, "cells": {"npc:1": [0, 0]}}]
    assert run(maps, zones, layers, [("a", (0, 0)), ("z", (0, 0))]) == ({}, {})


def test_a_clerk_behind_a_counter_is_reached_across_it():
    maps = {"a": place("a", ["..."], npcs=[thing(1, 2, 0, "OBJ_EVENT_GFX_CLERK")])}
    zones = {"z": zone("z", [".#."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"npc:1": [2, 0]}}]
    assert run(maps, zones, layers, [("a", (0, 0)), ("z", (0, 0))]) == ({}, {})


def test_a_rock_or_tree_reached_from_its_other_side_is_no_leak_in_itself():
    maps = {"a": place("a", ["......"], npcs=[thing(1, 2, 0, "OBJ_EVENT_GFX_CUT_TREE"), thing(2, 3, 0, "OBJ_EVENT_GFX_CUT_TREE")], warps=[{"at": [0, 0], "map": "b", "to": [0, 0]}])}
    zones = {"z": zone("z", ["......", "......"])}
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [2, 0], "npc:2": [3, 0]}}]
    assert held.leaks(maps, zones, layers, {}) == {}


def test_land_the_layer_makes_in_the_sea_is_reached_by_surf_and_walked():
    """FireRed: a man on an islet. The plan's zone is all sea and the layer names the land."""
    maps = {"a": place("a", ["~~.."], npcs=[thing(1, 2, 0)])}
    zones = {"z": zone("z", [".~~~"])}
    layers = [{"zone": "z", "firered": "a", "cells": {"npc:1": [2, 0]}, "land": [[2, 0], [3, 0]]}]
    assert (2, 0) in held.plan_world(maps, zones, layers, {"surf"})[0]["z"][0]
    assert (2, 0) in held.plan_world(maps, zones, layers, set())[0]["z"][0] and (1, 0) not in held.plan_world(maps, zones, layers, set())[0]["z"][0]


def test_firered_s_own_counter_is_talked_across_too():
    """51 places read as reached before FireRed, which talks across its counters: its nurses and clerks were never reached."""
    maps = {"a": place("a", [".#."], npcs=[thing(1, 2, 0, "OBJ_EVENT_GFX_NURSE")])}
    maps["a"]["behaviors"][1] = 0x80
    maps["a"]["npcs"][0]["at"] = [2, 0]
    maps["a"]["tiles"] = [[0] * 3]
    maps["a"]["cells"] = [0, 0x400, 0x400]
    zones = {"z": zone("z", ["..."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"npc:1": [2, 0]}}]
    assert run(maps, zones, layers, [("a", (0, 0)), ("z", (0, 0))]) == ({}, {})


def test_a_trigger_buried_in_its_guard_s_wide_line_is_met_at_the_line():
    """Route 22's gate: the plan's line is two cells deep, FireRed's own cell of it is met from beside at the start."""
    guard = {"at": [2, 0], "script": "X_EventScript_GuardTriggerLeft"}
    maps = {"a": place("a", ["..."], coords=[guard])}
    zones = {"z": zone("z", ["...."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"trigger:2,0": [3, 0]}, "triggers": [{"events": ["trigger:2,0"], "cells": [[2, 0], [3, 0]]}]}]
    assert run(maps, zones, layers, [("a", (0, 0)), ("z", (0, 0))]) == ({}, {})


def test_a_trigger_of_a_line_is_met_only_on_its_own_share_of_it():
    """The game fires cell k of a line of n cells with event k * events // n (world_layer.rs lay_actors)."""
    guards = [{"at": [x, 0], "script": "X_EventScript_GuardTriggerLeft"} for x in (1, 2)]
    maps = {"a": place("a", ["..."], coords=guards)}
    zones = {"z": zone("z", ["..#.."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"trigger:1,0": [2, 0], "trigger:2,0": [3, 0]},
               "triggers": [{"events": ["trigger:1,0", "trigger:2,0"], "cells": [[1, 0], [3, 0]]}]}]
    earlier, later = run(maps, zones, layers, [("a", (0, 0)), ("z", (0, 0))])
    assert ("a", "trigger:1,0") not in later and ("a", "trigger:2,0") in later


def test_a_counter_is_talked_across_when_the_side_cell_of_the_keeper_is_shut_in():
    """One Island's center: the nurse's side cell is walked and walled in; the game still reaches her across the counter."""
    maps = {"a": place("a", ["....."], npcs=[thing(1, 4, 0, "OBJ_EVENT_GFX_NURSE")])}
    zones = {"z": zone("z", [".#..#"])}
    layers = [{"zone": "z", "firered": "a", "cells": {"npc:1": [2, 0]}}]
    assert run(maps, zones, layers, [("a", (0, 0)), ("z", (0, 0))]) == ({}, {})


def test_a_current_the_layer_lays_carries_one_way_on_the_plan():
    """Seafoam's B4F: with no current on the plan, one surfed down to the lower ladders against FireRed's."""
    maps = {"a": place("a", ["..."], npcs=[thing(1, 2, 0)])}
    zones = {"z": zone("z", ["~~~."])}
    layer = {"zone": "z", "firered": "a", "cells": {"npc:1": [3, 0]}, "currents": [[1, 0, "west"]]}
    grids = held.plan_world(maps, zones, [layer], {"surf"})[0]["z"]
    assert (3, 0) not in held.anchors.distances(grids[0], (0, 0), grids[1])
    assert (0, 0) in held.anchors.distances(grids[0], (3, 0), grids[1])
    falls = dict(layer, currents=[[1, 0, "waterfall"]])
    for have, up in (({"surf"}, False), ({"surf", "waterfall"}, True)):
        grids = held.plan_world(maps, {"z": zone("z", [".", "~", "~"])}, [dict(falls, currents=[[0, 1, "waterfall"]])], have)[0]["z"]
        assert ((0, 0) in held.anchors.distances(grids[0], (0, 2), grids[1])) is up


def test_a_ledge_the_layer_lays_is_jumped_one_way_on_the_plan():
    maps = {"a": place("a", ["..."], npcs=[thing(1, 2, 0)])}
    zones = {"z": zone("z", [".", ".", "."])}
    layer = {"zone": "z", "firered": "a", "cells": {}, "blocked": [{"cell": [0, 1], "what": "fence"}], "acts": [{"cell": [0, 1], "behavior": 0x3B}]}
    grids = held.plan_world(maps, zones, [layer], set())[0]["z"]
    assert (0, 2) in held.anchors.distances(grids[0], (0, 0), grids[1]) and (0, 0) not in held.anchors.distances(grids[0], (0, 2), grids[1])


def test_a_gate_whose_starting_state_is_not_firered_s_is_counted():
    maps = {"a": place("a", [".#.."])}
    layer = {"zone": "z", "firered": "a", "named": [[1, 0, 1, 0], [2, 0, 2, 0]], "gates": [{"cells": [[1, 0]]}, {"cells": [[2, 0]], "shut": True}]}
    assert held.starts(maps, [layer]) == ([("a", (1, 0))], [("a", (2, 0))]), "open where FireRed's is shut; shut where it is open"
    layer["gates"] = [{"cells": [[1, 0]], "shut": True}, {"cells": [[2, 0]], "shut": False}]
    assert held.starts(maps, [layer]) == ([], [])


def test_a_story_line_one_can_walk_round_is_a_leak_by_its_own_name():
    """S.S. Anne, Silph Co., Route 22: a rival's scene a walker never starts."""
    scene = {"at": [2, 0], "script": "X_EventScript_Rival"}
    maps = {"a": place("a", ["....."], warps=[{"at": [0, 0], "map": "b"}, {"at": [4, 0], "map": "b"}], coords=[scene])}
    zones = {"z": zone("z", [".....", "....."])}
    layer = {"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "warp:4,0": [4, 0], "trigger:2,0": [2, 0]}, "triggers": [{"events": ["trigger:2,0"], "cells": [[2, 0]]}]}
    [leak] = held.story_leaks(maps, zones, [layer])
    assert (leak["place"], leak["line"]) == ("a", "trigger:2,0") and close.seal(leak) == [(2, 1)]
    assert layer["triggers"][0]["cells"] == [[2, 0], [2, 1]] and held.story_leaks(maps, zones, [layer]) == []


def test_a_story_line_walked_round_to_a_door_that_is_no_walked_cell_is_sealed_too():
    """Viridian: the way beyond the old man ends at a door's cell, shut on the zone."""
    layer = {"zone": "z", "firered": "a", "cells": {}, "triggers": [{"events": ["t"], "cells": [[2, 0]]}]}
    leak = {"line": "t", "layer": layer, "sources": [(0, 0)], "sinks": [(4, 0)], "floor": {(x, y) for x in range(5) for y in range(2)} - {(4, 0)}, "shut": {(2, 0)}}
    assert close.seal(leak) == [(2, 1)]


def test_a_story_line_walked_round_over_a_ledge_is_sealed_at_the_way_round():
    """Viridian: the old man's line was passed by hopping the ledge below it."""
    layer = {"zone": "z", "firered": "a", "cells": {}, "triggers": [{"events": ["t"], "cells": [[2, 0]]}]}
    floor = {(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (1, 2), (2, 2), (3, 2)}
    leak = {"line": "t", "layer": layer, "sources": [(0, 0)], "sinks": [(4, 0)], "floor": floor, "shut": {(2, 0)},
            "jumps": [((1, 0), (1, 2)), ((3, 2), (3, 0))]}
    assert close.seal(leak) == [(1, 0)], "the cell one hops from, beside the line"


def test_a_story_line_is_never_sealed_with_another_lines_cell():
    layer = {"zone": "z", "firered": "a", "cells": {}, "triggers": [{"events": ["t"], "cells": [[2, 0]]}, {"events": ["u"], "cells": [[2, 1]]}]}
    leak = {"line": "t", "layer": layer, "sources": [(0, 0)], "sinks": [(4, 0)], "floor": {(x, y) for x in range(5) for y in range(2)}, "shut": {(2, 0)}}
    assert (2, 1) not in close.seal(leak) and close.seal(dict(leak, sources=[(0, 0)])) is not None


def test_a_boulder_puzzle_one_cannot_solve_is_a_leak_by_its_own_name():
    """Victory Road 1F and 2F, Seafoam B3F: the path check passed all three."""
    fr = place("a", ["......", "......"], npcs=[thing(1, 2, 0, "OBJ_EVENT_GFX_PUSHABLE_BOULDER")], warps=[{"at": [0, 0], "map": "b"}])
    fr["behaviors"][5] = 0x66
    layer = {"zone": "z", "firered": "a", "cells": {"npc:1": [2, 0], "warp:0,0": [0, 0]}, "acts": [{"cell": [5, 0], "behavior": 0x66}]}
    assert held.puzzles({"a": fr}, {"z": zone("z", ["......", "######"])}, [layer]) == []
    assert held.puzzles({"a": fr}, {"z": zone("z", ["....#.", "######"])}, [layer]) == [("a", 1, 0)]


def test_a_puzzle_s_boulders_are_no_things_a_gate_moves():
    """Seafoam B3F: the current's gate, widened, carried all six boulders off their push ways."""
    stone = thing(1, 2, 0, "OBJ_EVENT_GFX_PUSHABLE_BOULDER")
    holed = place("a", ["......"], npcs=[stone])
    holed["behaviors"][5] = 0x66
    assert held.puzzle_stones(holed) == {"npc:1"}
    switched = place("a", ["......"], npcs=[stone])
    switched["coords"] = [{"at": [1, 0], "script": "X_FloorSwitch"}]
    assert held.puzzle_stones(switched) == {"npc:1"}
    assert held.puzzle_stones(place("a", ["......"], npcs=[stone])) == set(), "a boulder in the way of a road is a gate's own thing"


def test_a_zone_the_game_would_refuse_is_named():
    door = {"id": "z:door:0", "cells": [[1, 0]], "to": "y"}
    shut = dict(zone("z", [".#."]), doors=[door])
    water = dict(zone("w", ["~~"]), doors=[dict(door, cells=[[0, 0]])])
    sunk = dict(zone("s", ["##"]), doors=[])
    opened = {"zone": "o", "firered": "a", "open": [[0, 0]]}
    zones = {"z": shut, "w": water, "s": sunk, "o": dict(zone("o", ["##"]), doors=[]), "park": dict(zone("park", ["##"]), doors=[])}
    got = held.refused(zones, [{"zone": "s", "firered": "a"}, opened])
    assert got == [("s", "no cell of it is walked"), ("w", "no cell of it is walked"), ("z", "a door on a cell that is neither walked nor water")]


def test_a_door_to_no_zone_or_onto_a_wall_is_named():
    door = lambda to, at: {"id": "z:door:%s" % to, "cells": [[0, 0]], "to": to, "arrive": at}
    zones = {"z": dict(zone("z", [".."]), doors=[door("y", [0, 0]), door("celadon", [0, 0]), door("z", [1, 0])]),
             "y": dict(zone("y", ["#."]), doors=[])}
    assert held.lost_doors(zones, []) == [("z:door:celadon", "leads to no zone: celadon"), ("z:door:y", "arrives on a wall of y")]
    assert held.lost_doors(zones, [{"zone": "y", "open": [[0, 0]]}]) == [("z:door:celadon", "leads to no zone: celadon")]


def test_a_puzzle_s_boulder_holds_no_gap_either():
    """Seafoam B3F again: the boulders are "strength" things, so the gate still walked them into its gaps."""
    holed = place("a", ["......"], npcs=[thing(1, 2, 0, "OBJ_EVENT_GFX_PUSHABLE_BOULDER")])
    cells = {"npc:1": [2, 0]}
    assert held.holders(holed, "strength", cells) == ["npc:1"]
    holed["behaviors"][5] = 0x66
    assert held.holders(holed, "strength", cells) == []


def test_a_boulder_not_there_until_it_is_dropped_holds_no_way():
    """Seafoam B4F: its two boulders, taken for holders, were moved and ringed ARTICUNO in rock."""
    fallen = place("a", ["......"], npcs=[dict(thing(1, 2, 0, "OBJ_EVENT_GFX_PUSHABLE_BOULDER"), flag="FLAG_HIDE_SEAFOAM_B4F_BOULDER_1")])
    assert held.holders(fallen, "strength", {"npc:1": [2, 0]}) == []


def test_a_line_s_cell_on_firered_s_wall_is_judged_by_crossing_not_as_a_thing_reached():
    """A guard's line runs on into FireRed's walls (Route 23): those cells lie on Let's Go's floor, and the line is leaked only when crossed."""
    coords = [{"at": [2, y], "script": "X_EventScript_CascadeBadgeGuard"} for y in (0, 1)]
    maps = {"a": place("a", [".....", "##.##"], warps=[{"at": [0, 0], "map": "b"}, {"at": [4, 0], "map": "b"}], coords=coords)}
    zones = {"z": zone("z", [".....", "....."])}
    cells = {"warp:0,0": [0, 0], "warp:4,0": [4, 0], "trigger:2,0": [2, 0], "trigger:2,1": [2, 1]}
    maps["a"]["cells"][7] = 0x400  # (the row under the line: no floor on FireRed's side either)
    layer = {"zone": "z", "firered": "a", "cells": cells, "triggers": [{"events": ["trigger:2,0", "trigger:2,1"], "cells": [[2, 0], [2, 1]]}]}
    assert held.leaks(maps, zones, [layer], {}) == {} and held.story_leaks(maps, zones, [layer]) == []


def test_a_guard_s_line_met_from_its_far_side_is_no_thing_reached_ahead():
    """Pewter's guide: the line's own cells are the line; whether one gets past it is judged by crossing (story_leaks)."""
    maps = {"a": place("a", ["...#."], warps=[{"at": [0, 0], "map": "b"}, {"at": [4, 0], "map": "b"}], coords=[{"at": [2, 0], "script": "X_EventScript_GymGuideTrigger"}])}
    zones = {"z": zone("z", ["....."])}
    layer = {"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "warp:4,0": [4, 0], "trigger:2,0": [2, 0]}, "triggers": [{"events": ["trigger:2,0"], "cells": [[2, 0]]}]}
    assert held.leaks(maps, zones, [layer], {}) == {}


def test_a_guard_reached_is_no_leak_in_himself_only_what_lies_behind_him():
    """Saffron: the Rocket at Silph's door is met before Silph is done, as in FireRed from his own side."""
    guard = {"local_id": 1, "at": [2, 0], "graphics": "OBJ_EVENT_GFX_BOY", "flag": "FLAG_HIDE_SAFFRON_ROCKETS"}
    maps = {"a": place("a", ["...#."], npcs=[guard], warps=[{"at": [0, 0], "map": "b"}, {"at": [4, 0], "map": "b"}])}
    zones = {"z": zone("z", ["....."])}
    layer = {"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "warp:4,0": [4, 0], "npc:1": [2, 0]}}
    assert held.leaks(maps, zones, [layer], {}) == {}


def test_a_thing_behind_a_tree_is_parted_from_the_only_way_when_let_s_go_is_wider():
    """Celadon Gym: one door, the tree fills FireRed's aisle and not Let's Go's, so the Leader was walked to past it."""
    tree = thing(1, 2, 0, "OBJ_EVENT_GFX_CUT_TREE")
    maps = {"a": place("a", ["....."], npcs=[tree, thing(2, 4, 0)], warps=[{"at": [0, 0], "map": "b"}])}
    zones = {"z": zone("z", [".....", "....."])}
    layer = {"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [2, 0], "npc:2": [4, 0]}}
    cases = []
    assert held.leaks(maps, zones, [layer], {}, cases) == {("a", "cut"): ["warp:0,0 reaches npc:2"]}
    assert close.widen(cases) == []
    assert held.leaks(maps, zones, [layer], {}) == {}


def test_a_thing_one_hops_to_round_the_tree_is_parted_too():
    """Celadon Gym: Let's Go's ledge took one down to the Leader without the tree."""
    tree = thing(1, 1, 0, "OBJ_EVENT_GFX_CUT_TREE")
    maps = {"a": place("a", ["....."], npcs=[tree, thing(2, 4, 0)], warps=[{"at": [0, 0], "map": "b"}])}
    zones = {"z": zone("z", [".....", "v###.", "....."])}
    layer = {"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [1, 0], "npc:2": [4, 0]}}
    cases = []
    assert held.leaks(maps, zones, [layer], {}, cases) == {("a", "cut"): ["warp:0,0 reaches npc:2"]}
    close.widen(cases)
    assert held.leaks(maps, zones, [layer], {}) == {}


def test_a_road_block_whose_man_a_script_places_shuts_the_whole_way():
    """Viridian: the old man is put down by a script, so one trigger cell parted nothing and Let's Go's north road stayed open."""
    tree = thing(1, 5, 1, "OBJ_EVENT_GFX_CUT_TREE")
    block = {"at": [3, 1], "script": "X_EventScript_RoadBlocked"}
    maps = {"a": place("a", ["......", "#...#.", "......"], npcs=[tree], coords=[block])}
    [line] = [l for l in checks._lines(anchors.events(maps["a"])) if l[0]["kind"] == "trigger"]
    assert checks.closers(maps["a"], line) == {(1, 1), (2, 1), (3, 1)} and checks.felled(maps["a"], line) == {(5, 1)}
    assert not any(y == 0 for _, y in anchors.distances(held.fr_world(maps, {}, set())[0]["a"][0], (0, 2), {}))


def test_what_firered_reaches_through_a_gate_house_is_no_leak():
    """Route 12: the south part is reached from the north way through the gate house, so Let's Go's open road gives nothing early."""
    doors = [{"at": [0, 0], "map": "b_gate_1f", "to": [0, 0]}, {"at": [4, 0], "map": "b_gate_1f", "to": [1, 0]}]
    maps = {"a": place("a", ["..#.."], npcs=[thing(1, 1, 0, "OBJ_EVENT_GFX_CUT_TREE"), thing(2, 3, 0)], warps=doors), "b_gate_1f": place("b_gate_1f", [".."])}
    zones = {"z": zone("z", [".....", "....."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "warp:4,0": [4, 0], "npc:1": [1, 0], "npc:2": [3, 0]}}]
    assert held.leaks(maps, zones, layers, {}) == {}


def test_a_gate_house_door_walked_to_from_another_way_leads_through_too():
    """Route 12: the north join walks to the house's door, and on through it."""
    doors = [{"at": [0, 0], "map": "c", "to": [0, 0]}, {"at": [1, 0], "map": "b_gate_1f", "to": [0, 0]}, {"at": [4, 0], "map": "b_gate_1f", "to": [1, 0]}]
    maps = {"a": place("a", ["..#..", "..#.."], npcs=[thing(1, 0, 1, "OBJ_EVENT_GFX_CUT_TREE"), thing(2, 3, 0)], warps=doors), "b_gate_1f": place("b_gate_1f", [".."])}
    zones = {"z": zone("z", [".....", "....."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "warp:1,0": [1, 0], "warp:4,0": [4, 0], "npc:1": [0, 1], "npc:2": [3, 0]}}]
    assert held.leaks(maps, zones, layers, {}) == {}


def test_firereds_own_pad_within_a_place_leads_on_firereds_side_too():
    """Silph Co 8F: a warp pad whose way out is on the same floor joins two sections in FireRed as Let's Go's own pad does."""
    maps = {"a": place("a", [".#..", ".#.."], npcs=[thing(1, 3, 1, "OBJ_EVENT_GFX_CUT_TREE"), thing(2, 3, 0)],
                       warps=[{"at": [0, 0], "map": "a", "to": [2, 0]}])}
    zones = {"z": zone("z", [".#..", ".#.."])}
    zones["z"]["doors"] = [{"id": "d", "cells": [[0, 0]], "to": "z", "arrive": [2, 0]}]
    layer = {"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [3, 1], "npc:2": [3, 0]}}
    assert held.leaks(maps, zones, [layer], {}) == {}


def test_who_goes_only_with_a_later_beat_still_stands_when_a_gate_is_judged():
    """Route 12: the Snorlax stands beside what the cut trees keep; its cell is no floor to reach it from, for Cut comes before the flute."""
    maps = {"a": place("a", [".....", "#####", "....."], warps=[{"at": [0, 0], "map": "b", "to": [0, 0]}],
                       npcs=[thing(1, 1, 0, "OBJ_EVENT_GFX_CUT_TREE"), thing(2, 3, 0), thing(3, 0, 1, "OBJ_EVENT_GFX_SNORLAX")])}
    zones = {"z": zone("z", [".....", ".....", "....."])}
    layers = [{"zone": "z", "firered": "a", "trees": [[3, 1]], "cells": {"warp:0,0": [0, 0], "npc:1": [2, 0], "npc:2": [3, 0], "npc:3": [4, 0]}}]
    assert held.leaks(maps, zones, layers, {}).get(("a", "cut")) is None


def test_a_gate_from_before_surf_is_not_hidden_by_the_water_way_round_it():
    """Routes 12 and 16: a Snorlax in open ground is walked round though water, surfed later, also leads past it."""
    rows = [".....", "~~~~~"]
    maps = {"a": place("a", rows, npcs=[thing(1, 2, 0, "OBJ_EVENT_GFX_SNORLAX"), thing(2, 4, 0)],
                       warps=[{"at": [0, 0], "map": "b", "to": [0, 0]}])}
    zones = {"z": zone("z", [".....", ".....", "~~~~~"])}
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [2, 0], "npc:2": [4, 0]}}]
    assert held.leaks(maps, zones, layers, {}) == {("a", "flute"): ["warp:0,0 reaches npc:2"]}


def test_a_house_s_way_out_takes_no_wall():
    """Route 16's HM house lets one out a cell aside of its door: a tree stood there put the player inside it."""
    maps = {"a": place("a", ["....."], npcs=[thing(1, 2, 0, "OBJ_EVENT_GFX_CUT_TREE"), thing(2, 4, 0)], warps=[{"at": [0, 0], "map": "b", "to": [0, 0]}])}
    zones = {"z": zone("z", [".....", "....."]), "h": zone("h", ["."])}
    zones["z"]["kind"] = "route"
    zones["h"]["doors"] = [{"id": "out", "cells": [[0, 0]], "to": "z", "arrive": [3, 1]}]
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [2, 0], "npc:2": [4, 0]}}]
    cases = []
    held.leaks(maps, zones, layers, {}, cases)
    assert (3, 1) in cases[0]["steps"]


def test_a_house_with_a_door_on_each_side_joins_the_two_sides():
    maps = {"a": place("a", ["..#..", "..#.."], warps=[{"at": [1, 0], "map": "h", "to": [0, 0]}, {"at": [3, 0], "map": "h", "to": [2, 0]}]),
            "h": place("h", ["..."])}
    assert held.round_ways(maps["a"], maps, set()) == {"warp:1,0": {"warp:3,0"}, "warp:3,0": {"warp:1,0"}}


def test_who_holds_a_door_stands_on_its_step_until_his_flag():
    police = dict(thing(1, 0, 1), script="CeruleanCity_EventScript_Policeman", posted=[1, 1])
    maps = {"a": place("a", ["..#..", "..#.."], npcs=[police], warps=[{"at": [1, 0], "map": "h", "to": [0, 0]}, {"at": [3, 0], "map": "h", "to": [2, 0]}]),
            "h": place("h", ["..."])}
    assert held.round_ways(maps["a"], maps, set()) == {}
    assert held.round_ways(maps["a"], maps, {"ticket"})
    assert (1, 1) not in held.fr_world(maps, {}, set())[0]["a"][0] and (0, 1) in held.fr_world(maps, {}, set())[0]["a"][0]
    assert (1, 1) in held.fr_world(maps, {}, {"ticket"})[0]["a"][0]


def test_who_stands_for_good_is_no_floor_to_meet_the_next_one_from():
    """Route 12: the camper behind the cut trees was met from the cell of another who stands beside him on the plan."""
    other, camper = thing(1, 1, 0), thing(2, 3, 0)
    maps = {"a": place("a", ["...."], npcs=[other, camper, thing(3, 2, 0, "OBJ_EVENT_GFX_CUT_TREE")], warps=[{"at": [0, 0], "map": "b", "to": [0, 0]}])}
    zones = {"z": zone("z", ["....."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [3, 0], "npc:2": [4, 0], "npc:3": [2, 0]}}]
    zones["z"]["cells"] = [".....", "#####"]
    layers[0]["cells"]["npc:3"] = [1, 1]
    assert held.leaks(maps, zones, layers, {}) == {}
    maps["a"]["npcs"][0]["movement"] = "MOVEMENT_TYPE_WANDER_AROUND"
    assert held.leaks(maps, zones, layers, {}) == {("a", "cut"): ["warp:0,0 reaches npc:2"]}, "who wanders off leaves his cell walked"


def test_a_gate_from_before_cut_is_judged_with_the_tree_standing():
    """Cerulean: the S.S. ticket's case was judged with CUT held, so FireRed's two sides read as joined by the tree and nothing was parted."""
    police = dict(thing(1, 0, 1), script="CeruleanCity_EventScript_Policeman")
    maps = {"a": place("a", [".....", ".####"], npcs=[police, thing(2, 2, 0, "OBJ_EVENT_GFX_CUT_TREE"), thing(3, 4, 0)],
                       warps=[{"at": [0, 0], "map": "b", "to": [0, 0]}])}
    zones = {"z": zone("z", [".....", "....."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [0, 1], "npc:2": [2, 0], "npc:3": [4, 0]}, "trees": []}]
    assert ("a", "ticket") in held.leaks(maps, zones, layers, {})


def test_a_side_on_three_grounds_is_one_way_for_each_live_one():
    """Cerulean: FireRed's east side lies on the city's ground, on rows nobody reaches and on a pocket: one way of them all joined what it keeps apart."""
    a = place("a", ["....", "####", "....", "####", "...."], npcs=[thing(1, 1, 0, "OBJ_EVENT_GFX_CUT_TREE")],
              warps=[{"at": [0, 0], "map": "b", "to": [0, 0]}, {"at": [0, 2], "map": "b", "to": [0, 0]}])
    a["connections"] = [{"direction": "right", "map": "b"}]
    maps = {"a": a, "b": place("b", ["...."] * 5)}
    ground = dict(zone("z", ["....", "....", "....", "....", "...."]), joins=[{"side": "east", "to": "y", "offset": [0, 0]}])
    layers = [{"zone": "z", "firered": "a", "cells": {"npc:1": [1, 0], "warp:0,0": [0, 0], "warp:0,2": [0, 2]}}]
    out = held.leaks(maps, {"z": ground, "y": zone("y", ["."])}, layers, {})
    said = " | ".join(x for v in out.values() for x in v)
    assert "the east join 0 reaches the east join 2" in said, said
    assert "the east join 4" not in said, "a pocket nobody reaches is no way"


def test_a_house_walked_through_from_its_front_door_on_a_wall_cell_leads_to_the_yard_behind():
    """Fuchsia: the front door is a shut cell, walked into from before it; the house lets out in a yard FireRed's town never touches."""
    doors = [{"at": [1, 1], "map": "h", "to": [0, 0]}, {"at": [3, 1], "map": "h", "to": [2, 0]}, {"at": [0, 0], "map": "b", "to": [0, 0]}]
    maps = {"a": place("a", ["..#..", ".##..", "..#.."], npcs=[thing(1, 0, 2, "OBJ_EVENT_GFX_CUT_TREE"), thing(2, 4, 0)], warps=doors),
            "h": place("h", ["..."])}
    zones = {"z": zone("z", [".....", ".....", "....."])}
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "warp:1,1": [1, 1], "warp:3,1": [3, 1], "npc:1": [0, 2], "npc:2": [4, 0]}}]
    assert held.leaks(maps, zones, layers, {}) == {}


def test_a_zone_padded_past_its_east_join_still_has_its_way_out():
    """Route 9's piece ends short of the zone's rows: the east join was empty, and nothing behind it was checked."""
    maps = {"a": dict(place("a", ["....."], npcs=[thing(1, 2, 0, "OBJ_EVENT_GFX_CUT_TREE")], warps=[{"at": [0, 0], "map": "b", "to": [0, 0]}]),
                      connections=[{"direction": "right", "map": "b"}])}
    zones = {"z": dict(zone("z", [".....  ", ".....  "]), joins=[{"to": "y", "side": "east", "offset": [4, 0]}])}
    layers = [{"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [2, 0]}}]
    assert held.leaks(maps, zones, layers, {}) == {("a", "cut"): ["the east join reaches warp:0,0", "warp:0,0 reaches the east join"]}


def test_no_cut_tree_grows_on_the_sea_or_on_a_bridge():
    """Route 12: rings of trees stood in the water and across the pier."""
    tree = thing(1, 2, 0, "OBJ_EVENT_GFX_CUT_TREE")
    maps = {"a": place("a", ["....."], npcs=[tree, thing(2, 4, 0)], warps=[{"at": [0, 0], "map": "b"}])}
    zones = {"z": dict(zone("z", [".....", "....."]), floor=["gbbbg", "gbbgg"], floor_kinds={"g": "grass", "b": "bridge"})}
    layer = {"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "npc:1": [2, 0], "npc:2": [4, 0]}}
    cases = []
    held.leaks(maps, zones, [layer], {}, cases)
    close.widen(cases)
    assert not [c for c in layer.get("trees", []) if zones["z"]["floor"][c[1]][c[0]] == "b"], layer.get("trees")


def test_a_story_line_keeps_no_cell_its_ways_are_parted_without():
    """Vermilion (12-25): the ticket was asked for on town ground beside the line. Mt. Moon B2F: fifteen cells down one column."""
    scene = {"at": [2, 0], "script": "X_EventScript_Rival"}
    maps = {"a": place("a", ["....."], warps=[{"at": [0, 0], "map": "b"}, {"at": [4, 0], "map": "b"}], coords=[scene])}
    zones = {"z": zone("z", [".....", ".....", "....."])}
    layer = {"zone": "z", "firered": "a", "cells": {"warp:0,0": [0, 0], "warp:4,0": [4, 0], "trigger:2,0": [2, 0]},
             "triggers": [{"events": ["trigger:2,0"], "cells": [[2, 0], [2, 1], [2, 2], [3, 1]]}]}
    close.trim_lines(maps, zones, layer)
    assert layer["triggers"][0]["cells"] == [[2, 0], [2, 1], [2, 2]], "the cell beside the line comes off; the edge row is not judged"
    # a line FireRed parts nothing with cannot be judged: it keeps every cell
    maps["a"]["warps"] = [{"at": [0, 0], "map": "b"}]
    layer["triggers"][0]["cells"] = [[2, 0], [3, 1]]
    close.trim_lines(maps, zones, layer)
    assert layer["triggers"][0]["cells"] == [[2, 0], [3, 1]]


def test_a_boulder_standing_on_the_other_floor_parts_the_ladders_it_parts_for_the_player():
    """Victory Road 3F joined 2F's ladder behind barrier 2 to the others on bare collision, so the gate's leak was excused."""
    stone = dict(graphics="OBJ_EVENT_GFX_PUSHABLE_BOULDER", at=[1, 0], local_id=1, flag="0", script="")
    maps = {"a": place("a", ["..#..", "..#.."], warps=[{"at": [1, 0], "map": "up", "to": [0, 0]}, {"at": [3, 0], "map": "up", "to": [2, 0]}]),
            "up": place("up", ["..."], npcs=[stone])}
    assert held.round_ways(maps["a"], maps, set()) == {}
    assert held.round_ways(maps["a"], maps, {"strength"}) == {"warp:1,0": {"warp:3,0"}, "warp:3,0": {"warp:1,0"}}


def test_a_gate_with_an_open_cell_beside_it_is_a_game_fault_and_one_walled_is_not():
    """Pallet made of one row, a CUT tree in it: the plan has a second open row beside the tree, so what lies past it is reached at the
    start of the story, not at CUT."""
    maps = {"pallet": place("pallet", ["....."], npcs=[thing(1, 2, 0, "OBJ_EVENT_GFX_CUT_TREE"), thing(2, 4, 0)], warps=[{"at": [0, 0], "map": "b"}])}
    zones = {"z": zone("z", [".....", "....."])}
    layer = {"zone": "z", "firered": "pallet", "cells": {"warp:0,0": [0, 0], "npc:1": [2, 0], "npc:2": [4, 0]}}
    found = held.gate_faults(maps, zones, [layer])
    assert "GAME FAULT gate walked round: pallet npc:2 reached at 'the start' (FireRed: 'CUT and the bicycle')" in found, found
    walled = dict(layer, blocked=[{"cell": [x, 1], "what": "wall"} for x in range(5)], trees=[[2, 0]])
    assert held.gate_faults(maps, zones, [walled]) == []


def test_one_who_stands_beside_a_shut_line_closes_it_on_the_plan_as_on_firered_s_map():
    """A guard beside his step line (Route 23's badge guards): the line alone leaves his own cell to walk round by."""
    man = lambda i, x, z: dict(thing(i, x, z), script="s")
    line = {"at": [2, 0], "script": "X_EventScript_GuardTriggerLeft"}
    maps = {"pallet": place("pallet", [".....", "#...#"], npcs=[man(1, 2, 1), man(2, 4, 0)], coords=[line], warps=[{"at": [0, 0], "map": "b"}])}
    zones = {"z": zone("z", [".....", "#...#"])}
    layer = {"zone": "z", "firered": "pallet", "cells": {"warp:0,0": [0, 0], "npc:1": [2, 1], "npc:2": [4, 0], "trigger:2,0": [2, 0]},
             "triggers": [{"events": ["trigger:2,0"], "cells": [[2, 0]]}]}
    assert not [f for f in held.gate_faults(maps, zones, [layer]) if "npc:2" in f]


def test_a_switch_gate_with_a_way_round_it_parts_nothing_and_one_that_walls_the_row_does():
    """A gate opened by hand is open in both of the story's walks: each switch state is walked by itself."""
    maps = {"pallet": place("pallet", ["....."], npcs=[thing(1, 4, 0)], warps=[{"at": [0, 0], "map": "b"}])}
    layer = {"zone": "z", "firered": "pallet", "cells": {"warp:0,0": [0, 0], "npc:1": [4, 0]}, "named": [[2, 0, 2, 0]],
             "gates": [{"cells": [[2, 0]], "opens": [{"flag": 620, "set": True}]}]}
    found = held.switch_faults(maps, {"z": zone("z", [".....", "....."])}, [layer])
    assert found == ["GAME FAULT gate parts nothing: pallet from warp:0,0, no switch pressed: npc:1"], found
    assert held.switch_faults(maps, {"z": zone("z", [".....", "#####"])}, [layer]) == []

