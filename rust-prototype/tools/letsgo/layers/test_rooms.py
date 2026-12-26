import json
import os
import random

import pytest

import gates
import plan
import rooms
import things
import walks
import zone_form

WORLD = os.environ.get("FIRERED_MADE_WORLD")


def place(rows, warps, npcs):
    width = len(rows[0])
    return {"tiles": [[0] * width] * len(rows), "cells": [0x400 if c == "#" else 0 for r in rows for c in r],
            "warps": [{"at": list(a), "map": "m"} for a in warps], "npcs": [{"local_id": i, "at": list(a)} for i, a in npcs]}


def test_who_stands_in_another_room_goes_to_the_room_his_own_way_leads_to():
    """Silph 11F: the pad's room empty, GIOVANNI in the stairs' room."""
    fr = place(["..#..", "..#..", "..#.."], [(0, 0), (4, 0)], [(3, (1, 2)), (4, (3, 2))])
    walked = {(x, y) for x in (0, 1, 2, 5, 6, 7) for y in range(3)}
    cells = {"warp:0,0": (0, 0), "warp:4,0": (7, 0), "npc:3": (6, 1), "npc:4": (5, 2)}
    assert rooms.own(fr, cells, walked) == ["npc:3"]
    assert cells["npc:3"] == (1, 2) and cells["npc:4"] == (5, 2)
    assert rooms.own(fr, cells, walked) == []


def test_two_rooms_of_firered_s_run_together_are_named():
    fr = place(["..#..", "..#.."], [(0, 0), (4, 0)], [])
    cells = {"warp:0,0": (0, 0), "warp:4,0": (4, 0)}
    assert rooms.run_together(fr, cells, {(x, 0) for x in range(5)}) == [[[(0, 0)], [(4, 0)]]]
    assert rooms.run_together(fr, cells, {(0, 0), (1, 0), (3, 0), (4, 0)}) == []


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_on_every_pad_and_arrow_floor_each_one_lies_in_the_room_firered_s_way_leads_to():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    out = []
    for layer in layers:
        place = maps[layer["firered"]]
        if not layer["firered"].startswith(("silph_co_", "rocket_hideout_", "saffron_gym")):
            continue
        z = zone_form.zone(zones[layer["zone"]])
        ground = z["walked"] | z["water"] | {tuple(c) for g in layer.get("gates", []) for c in g["cells"]}
        ground -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        moved = rooms.own(place, {k: tuple(c) for k, c in layer["cells"].items()}, ground, [dict(t) for t in layer.get("triggers", [])])
        if moved:
            out.append((layer["firered"], moved))
    assert not out, out


def test_a_gap_where_firered_has_a_wall_is_walled_and_a_broad_way_is_left():
    fr = place(["..#..", "..#..", "..#.."], [(0, 0), (4, 0)], [(3, (1, 2)), (4, (3, 2))])
    walked = {(x, y) for x in (0, 1, 2, 5, 6, 7) for y in range(3)} | {(3, 1), (4, 1)}
    cells = {"warp:0,0": (0, 0), "warp:4,0": (7, 0), "npc:3": (1, 2), "npc:4": (6, 2)}
    got = rooms.walls(fr, cells, walked)
    assert len(got) == 1 and rooms.run_together(fr, cells, walked - got) == []
    wide = {(x, y) for x in range(8) for y in range(6)}
    assert rooms.walls(fr, cells, wide) == set()


def test_the_written_layer_gets_the_wall_where_two_rooms_ran_together():
    fr = dict(place(["..#..", "..#..", "..#.."], [(0, 0), (4, 0)], [(3, (1, 2)), (4, (3, 2))]), map_type="MAP_TYPE_INDOOR")
    rows = ["...##...", "........", "...##..."]
    layer = {"firered": "a", "zone": "z", "cells": {"warp:0,0": [0, 0], "warp:4,0": [7, 0], "npc:3": [1, 2], "npc:4": [6, 2]}}
    rooms.part({"a": fr}, {"z": {"source": "w18", "cells": rows}}, [layer])
    assert [b["what"] for b in layer["blocked"]] == ["wall"]


def test_a_tree_that_shuts_firered_s_way_shuts_the_made_one():
    fr = place(["..#..", ".....", "..#.."], [(0, 0), (4, 0)], [])
    fr["npcs"] = [{"local_id": 1, "at": [2, 1], "graphics": "OBJ_EVENT_GFX_CUT_TREE"}]
    cells = {"warp:0,0": (0, 0), "warp:4,0": (4, 0), "npc:1": (2, 1)}
    wide = {(x, y) for x in range(5) for y in range(3)}
    assert rooms.walked_round(fr, cells, wide, "CUT_TREE") == [("warp:0,0", "warp:4,0")]
    assert rooms.walked_round(fr, cells, wide - {(2, 0), (2, 2)}, "CUT_TREE") == []


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_made_way_leads_round_a_tree_a_rock_or_a_sleeper():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    out = []
    for layer in layers:
        place, z = maps[layer["firered"]], zones[layer["zone"]]
        ground = {(x, y) for y, row in enumerate(z["cells"]) for x, c in enumerate(row) if c == "."}
        ground |= {tuple(c) for key in ("open", "land") for c in layer.get(key, [])}
        ground -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        ground -= {tuple(c) for g in layer.get("gates", []) if g.get("shut") for c in g["cells"]}
        for kind in rooms.SHUTTERS:
            got = rooms.walked_round(place, {k: tuple(c) for k, c in layer["cells"].items()}, ground, kind, layer.get("trees", []))
            if got:
                out.append((layer["firered"], kind, got[:3]))
    assert not out, out


# Cerulean Cave 2F is one open cavern in Let's Go and stays one; the S.S. Anne's dock has one door on two diagonal cells
APART_BY_DESIGN = ("cerulean_cave_2f", "ssanne_exterior")


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_rooms_firered_parts_are_parted_on_the_made_floor():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    out = []
    for layer in layers:
        place, z = maps[layer["firered"]], zones[layer["zone"]]
        if not z.get("source") or place.get("map_type") in rooms.OUTDOORS or layer["firered"] in APART_BY_DESIGN:
            continue
        ground = {(x, y) for y, row in enumerate(z["cells"]) for x, c in enumerate(row) if c in ".~"}
        ground |= {tuple(c) for key in ("open", "land") for c in layer.get(key, [])}
        ground -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        states = None
        if layer["firered"] in gates.MANSION:      # the statues' gates: FireRed's rooms and ours in each state of the switch
            with open(os.path.join(WORLD, "..", "..", "..", "data", "field.json"), encoding="utf-8") as f:
                cut = gates.mansion_shut(maps, json.load(f))
            layout = rooms.their_floor(place)
            states = [((layout | {c for p in (False, True) for c in cut[p, layer["firered"]]}) - cut[on, layer["firered"]],
                       ground - {tuple(c) for g in layer.get("gates", []) if any(o.get("set", on) != on for o in g.get("opens", ())) for c in g["cells"]})
                      for on in (False, True)]
        ground -= {tuple(c) for g in layer.get("gates", []) if g.get("shut") for c in g["cells"]}
        got = rooms.run_together(place, {k: tuple(c) for k, c in layer["cells"].items()}, ground, states)
        if got:
            out.append((layer["firered"], got))
    assert not out, out


def test_a_step_line_firered_forces_spans_the_made_way():
    fr = place([".....", ".....", "....."], [(0, 1), (4, 1)], [])
    fr["tiles"], fr["cells"] = ["....."] * 3, [0x400, 0x400, 0, 0x400, 0x400, 0, 0, 0, 0, 0, 0x400, 0x400, 0x400, 0x400, 0x400]
    fr["coords"] = [{"at": [2, 1]}]
    cells = {"warp:0,1": (0, 1), "warp:4,1": (4, 1)}
    wide = {(x, y) for x in range(5) for y in range(3)}
    assert rooms.lines_round(fr, cells, wide, [{"cells": [[2, 1]]}])
    assert not rooms.lines_round(fr, cells, wide, [{"cells": [[2, 0], [2, 1], [2, 2]]}])


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_made_way_leads_round_a_step_line():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    out = []
    for layer in layers:
        z = zones[layer["zone"]]
        ground = {(x, y) for y, row in enumerate(z["cells"]) for x, c in enumerate(row) if c == "."}
        ground |= {tuple(c) for key in ("open", "land") for c in layer.get(key, [])}
        ground -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        ground -= {tuple(c) for g in layer.get("gates", []) if g.get("shut") for c in g["cells"]}
        got = rooms.lines_round(maps[layer["firered"]], {k: tuple(c) for k, c in layer["cells"].items()}, ground, layer.get("triggers", []))
        if got:
            out.append((layer["firered"], got[:3]))
    assert not out, out


def test_a_wall_across_a_gap_stands_in_a_straight_line():
    rows = ["..####..", "..#...##", "...B..##", "....BB..", "........"]
    floor = {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c != "#"}
    corner = {(3, 2), (4, 3), (5, 3)}
    got = rooms.squared(floor, {(0, 0)}, {(7, 3)}, floor, corner)
    assert len(got) <= 3 and rooms.corner_touches(got, floor) == 0 and rooms.one_piece_straight(got)
    assert not any((0, 0) in p and (7, 3) in p for p in rooms.parts(floor - got))
    assert rooms.squared(floor, {(0, 0)}, {(7, 3)}, floor - {(x, y) for x in range(8) for y in range(5)} | corner, corner) == corner


def test_a_straight_wall_closes_no_way_the_cornerwise_one_leaves_open():
    """Pokemon Mansion 2F: the straight run parted the two rooms and shut a third room's way with it, B1F and the SECRET KEY behind it."""
    floor = {(x, y) for y, row in enumerate([".....", ".....", "....#", "....."]) for x, c in enumerate(row) if c == "."}
    one, two, third, corner = (0, 0), (4, 0), (2, 0), {(1, 0), (0, 1)}
    free = floor - {one, two, third}
    assert rooms.squared(floor, {one}, {two}, free, corner) != corner, "a straight run parts the two"
    got = rooms.squared(floor, {one}, {two}, free, corner, {one, two, third})
    assert rooms.joined(floor, got, {one, two, third}) == rooms.joined(floor, corner, {one, two, third}), got


def test_no_straight_wall_on_any_floor_shuts_what_the_cornerwise_one_leaves_open():
    """The rule, on three thousand floors written by chance: whatever the run, the same things and ways stay walked between."""
    rng, judged = random.Random(7), 0
    while judged < 3000:
        width, height = rng.randint(4, 7), rng.randint(3, 6)
        floor = {(x, y) for y in range(height) for x in range(width) if rng.random() < 0.75}
        marks = set(rng.sample(sorted(floor), min(len(floor), rng.randint(3, 6))))
        if len(marks) < 3:
            continue
        one, two = sorted(marks)[:2]
        got = rooms.close.cut(floor, {one}, {two}, floor - marks)
        if not got or len(got) > rooms.GAP:
            continue
        judged += 1
        run = rooms.squared(floor, {one}, {two}, floor - marks, got, marks)
        assert rooms.joined(floor, run, marks) == rooms.joined(floor, got, marks), (sorted(floor), sorted(marks), sorted(got), sorted(run))


def test_a_wall_that_parts_two_ways_of_one_room_is_named():
    fr = place(["...", "..."], [(0, 0), (2, 0)], [])
    layer = {"firered": "a", "cells": {"warp:0,0": [0, 0], "warp:2,0": [2, 0]}, "blocked": [{"cell": [1, 0], "what": "wall"}]}
    zone = {"cells": ["...", "..."]}
    assert rooms.shut_ways(fr, zone, layer) == []
    layer["blocked"].append({"cell": [1, 1], "what": "wall"})
    assert rooms.shut_ways(fr, zone, layer) == [("warp:0,0", "warp:2,0")]
    layer["gates"] = [{"cells": [[1, 1]], "shut": True}]
    assert rooms.shut_ways(fr, zone, layer) == [], "a gate that opens frees its cell, whatever a row walls there"


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_made_wall_of_any_place_parts_two_ways_firered_walks_between():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    with open(os.path.join(WORLD, "..", "..", "..", "data", "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    found = [(x["firered"], pair) for x in layers
             for pair in rooms.shut_ways(maps[x["firered"]], zones[x["zone"]], x, walks.read(maps[x["firered"]], field).tiles)]
    assert not found, found


def test_two_rooms_on_one_made_floor_keep_their_things_apart():
    """Cerulean Cave 2F: people of five FireRed rooms lay side by side on one floor, so no wall could go between them."""
    fr = place(["....#....", "....#....", "....#...."], [(0, 1), (8, 1)], [(1, (2, 1)), (2, (6, 1))])
    walked = {(x, y) for x in range(12) for y in range(3)}
    cells = {"warp:0,1": (0, 1), "warp:8,1": (11, 1), "npc:1": (6, 1), "npc:2": (5, 1)}
    assert rooms.walls(fr, cells, walked) == set()
    assert rooms.keep_apart(fr, cells, walked) == ["npc:1", "npc:2"]
    assert cells["npc:1"][0] <= 4 and cells["npc:2"][0] >= 7
    assert rooms.walls(fr, cells, walked) and rooms.keep_apart(fr, cells, walked) == []


def floor_of(rows):
    return {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c != "#"}


def test_no_wall_cell_touches_a_shut_cell_by_a_corner_alone():
    """Hideout B4F and Mansion 2F: blocks set corner to corner read as steps (BUG-20759543)."""
    floor = floor_of([".....", ".....", ".....", "....."])
    assert rooms.corner_touches({(1, 1), (2, 2)}, floor) == 2
    assert rooms.corner_touches({(1, 1), (2, 1), (3, 1)}, floor) == 0
    assert rooms.corner_touches({(1, 1), (2, 1), (2, 2)}, floor) == 0
    assert rooms.corner_touches({(2, 1)}, floor - {(1, 0)}) == 1


def test_a_cut_across_a_corner_becomes_one_straight_run():
    floor = floor_of(["#....#", "#....#", "#....#", "#....#", "#....#"])
    got = rooms.squared(floor, {(1, 0), (4, 0)}, {(1, 4), (4, 4)}, floor, {(1, 2), (2, 3), (3, 2), (4, 1)})
    assert rooms.corner_touches(got, floor) == 0 and len({y for _, y in got}) == 1 and len(got) == 4


def test_a_wall_turns_one_square_corner_where_the_straight_run_shuts_a_third_way():
    """Mansion 2F: the one straight run of two shut the way to B1F."""
    floor = floor_of(["....", "....", "....", "#..#"])
    marks = {(0, 0), (3, 0), (1, 3)}
    got = rooms.squared(floor, {(0, 0)}, {(3, 0)}, floor - marks, {(1, 0), (2, 1), (2, 2), (2, 3)}, marks)
    assert rooms.corner_touches(got, floor) == 0
    assert rooms.joined(floor, got, marks) == rooms.joined(floor, {(1, 0), (2, 1), (2, 2), (2, 3)}, marks)


def test_a_wall_stands_on_one_floor_height():
    floor = floor_of(["#....#", "#....#", "#....#", "#....#", "#....#"])
    heights = [[0.0] * 6 for _ in range(5)]
    heights[2][3] = 0.44
    got = rooms.squared(floor, {(1, 0), (4, 0)}, {(1, 4), (4, 4)}, floor, {(1, 2), (2, 3), (3, 2), (4, 1)}, heights=heights)
    assert got and max(heights[y][x] for x, y in got) == min(heights[y][x] for x, y in got) and len({y for _, y in got}) == 1


def test_a_thing_behind_a_shut_gate_is_not_lost():
    """Hideout B4F: GIOVANNI's room is behind a shutter, so the start floor lost him and every wall was refused."""
    fr = place(["..#..", "..#..", "..#.."], [(0, 0), (4, 0)], [(3, (1, 2)), (4, (3, 2))])
    floor = {(x, y) for x in range(7) for y in range(3)}
    gate = {(0, 1), (1, 2)}
    cells = {"warp:0,0": (0, 0), "warp:4,0": (6, 0), "npc:3": (0, 2), "npc:4": (5, 2)}
    assert rooms.walls(fr, cells, floor - gate, gate) == set()
    assert rooms.walls(fr, cells, floor - gate, gate, opened=floor)


def test_a_wall_another_pass_wrote_corner_to_corner_is_squared():
    """Silph 3F: a wall cell touched the gate and Let's Go's wall by corners."""
    fr = place(["....", "....", "....", "...."], [(0, 0)], [])
    zone = {"source": "w", "cells": ["....#", ".....", ".....", "....."]}
    layer = {"firered": "a", "zone": "z", "cells": {"warp:0,0": [0, 3]}, "blocked": [{"cell": [3, 1], "what": "wall"}]}
    assert rooms.corner_touches({(3, 1)}, rooms.ground(zone, {})) == 1
    assert rooms.square_standing({"a": fr}, {"z": zone}, [layer]) == []
    got = {tuple(b["cell"]) for b in layer["blocked"]}
    assert rooms.corner_touches(got, rooms.ground(zone, {})) == 0 and rooms.one_piece_straight(got)


@pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
def test_no_made_wall_indoors_touches_by_a_corner():
    """BUG-20759543, on the made world: no wall of ours stands corner to corner with a shut cell."""
    world = os.environ["FIRERED_MADE_WORLD"]
    _, maps, zones, layers = things.read(world, os.path.join(world, "..", "..", "..", "data"))
    bad = []
    for layer in layers:
        zone = zones[layer["zone"]]
        walls_ = {tuple(b["cell"]) for b in layer.get("blocked", []) if b.get("what") == "wall"}
        if not walls_ or not zone.get("source") or maps[layer["firered"]].get("map_type") in rooms.OUTDOORS:
            continue
        rest = [b for b in layer["blocked"] if b.get("what") != "wall"]
        shut = {tuple(c) for g in layer.get("gates", []) if g.get("shut") for c in g["cells"]}
        if rooms.corner_touches(walls_, rooms.ground(zone, dict(layer, blocked=rest)) - shut):
            bad.append((layer["firered"], sorted(walls_)))
    assert not bad, "%d places: %s" % (len(bad), bad[:8])


def test_the_hideout_s_lift_hall_wall_is_the_rule_s_not_a_hand_row_s():
    """Hideout B4F: a hand row wrote three cells set corner to corner, so no mend of the rule changed them (BUG-20759543)."""
    with open(os.path.join(os.path.dirname(rooms.__file__), "rows", "t007r0804.json"), encoding="utf-8") as f:
        assert not any("block" in row for row in json.load(f)["rows"])


def test_an_item_ball_laid_in_the_other_room_does_not_cost_the_wall():
    """Hideout B4F: one ball of the lift's side lay by the stairs, the cut went round it, six cells, and no wall stood at all."""
    fr = place(["..#..", "..#..", "..#.."], [(0, 0), (4, 0)], [])
    fr["npcs"] = [{"local_id": 9, "at": [3, 2], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"}]
    floor = {(x, y) for x in range(7) for y in range(3)} - {(3, 0)}
    cells = {"warp:0,0": (0, 0), "warp:4,0": (6, 0), "npc:9": (0, 2)}
    assert rooms.walls(fr, cells, floor) and len(rooms.walls(fr, cells, floor)) <= 3


def test_behind_a_key_door_the_room_s_own_things_go_in_and_the_hall_s_come_out():
    """A hall with the way out and a room behind a key door that has no way of its own."""
    fr = place(["...#...", ".......", "...#..."], [(0, 0)], [(1, (5, 1)), (2, (1, 2))])
    walked = {(x, y) for x in range(7) for y in range(3)} - {(3, 0), (3, 2)}
    cells = {"warp:0,0": (0, 0), "npc:1": (1, 1), "npc:2": (5, 1)}
    doors = {(3, 1): {"cells": [[3, 1]]}}
    assert rooms.own(fr, cells, walked, doors=doors) == ["npc:1", "npc:2"]
    assert cells["npc:1"][0] > 3 and cells["npc:2"][0] < 3 and {cells["npc:1"], cells["npc:2"]} <= walked - {(3, 1)}
    assert rooms.own(fr, cells, walked, doors=doors) == []


def test_a_door_two_cells_deep_still_opens_on_the_room_behind_it():
    """Silph 11F (12-26): FireRed's key door is two rows deep and each of its cells touches one side alone, so the room behind it was
    paired with none and GIOVANNI stayed past its wall."""
    fr = dict(place(["...##..", ".......", "...##.."], [(0, 0)], [(1, (5, 1))]), signs=[{"at": [4, 1]}])
    walked = {(x, y) for x in range(7) for y in range(3)} - {(3, 0), (3, 2)}
    cells = {"warp:0,0": (0, 0), "npc:1": (1, 1), "sign:4,1": (0, 1)}
    doors = {(3, 1): {"cells": [[3, 1]]}, (4, 1): {"cells": [[3, 1]]}}
    assert rooms.own(fr, cells, walked, doors=doors) == ["npc:1", "sign:4,1"]
    assert cells["npc:1"][0] > 3 and cells["sign:4,1"] == (3, 1), "its card reader stays on the doorway"


@pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
def test_silph_11f_s_giovanni_is_laid_where_his_walks_reach_the_player():
    world = os.environ["FIRERED_MADE_WORLD"]
    data = os.path.join(world, "..", "..", "..", "data")
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    got = plan.run(world, maps, field=field, only={"t011r0411"})
    assert [f for f in got.places["silph_co_11f"].faults if "cannot be reached" in f] == []


@pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
def test_every_scripted_walk_of_every_made_place_reaches_where_it_ends():
    """Silph 11F was caught by nothing: the maker says a walk that cannot be walked, and no test asked any place."""
    world = os.environ["FIRERED_MADE_WORLD"]
    data = os.path.join(world, "..", "..", "..", "data")
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    got = plan.run(world, maps, field=field)
    assert sorted("%s: %s" % (k, f) for k, p in got.places.items() for f in p.faults if "cannot be reached" in f) == []


def test_a_wall_s_sign_is_read_from_the_side_fire_red_reads_it():
    """Pewter's Museum: the journal of the back room lay on the wall before the front room, and was read there without CUT."""
    fr = dict(place(["###.###", "...#...", "...#..."], [(0, 2), (6, 2)], []), map_type="MAP_TYPE_INDOOR")
    fr["signs"] = [{"at": [5, 0], "facing": "north", "script": "x"}]
    walked = {(x, y) for x in (0, 1, 2) for y in (1, 3)} | {(x, y) for x in (0, 1, 2) for y in (2,)} | {(x, y) for x in (5, 6, 7) for y in (1, 2, 3)}
    cells = {"warp:0,2": (0, 3), "warp:6,2": (7, 3), "sign:5,0": (1, 0)}
    assert rooms.own(fr, cells, walked) == ["sign:5,0"]
    x, y = cells["sign:5,0"]
    assert x >= 5 and y == 0 and (x, y + 1) in walked, "on a wall before its own room's floor"


def test_firered_s_rooms_are_read_in_each_switch_state():
    """A gate FireRed opens when the switch is pressed (the Mansion 3F's) is no wall of its rooms then."""
    fr = place(["..#.."], [(0, 0), (4, 0)], [])
    cells = {"warp:0,0": (0, 0), "warp:4,0": (4, 0)}
    rest = {(x, 0) for x in (0, 1, 3, 4)}
    pressed, joined = rest | {(2, 0)}, {(x, 0) for x in range(5)}
    apart = [[[(0, 0)], [(4, 0)]]]
    assert rooms.run_together(fr, cells, None, [(rest, joined), (pressed, joined)]) == apart
    assert rooms.run_together(fr, cells, None, [(rest, rest), (pressed, joined)]) == []
