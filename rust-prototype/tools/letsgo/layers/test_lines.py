"""Step triggers on made-up places: a line across a way takes the zone's step boxes there, or is laid across it."""
import json
import os

import anchors
import lines
from test_anchors import npc, place, room, spot, zone


def wall(gap, width=8):
    return {c for c in room(width) if c[1] != 3 or c[0] in gap}


FR = place(npcs=[npc(1, (6, 1))], coords=[{"at": [x, 3], "type": "trigger"} for x in (2, 3, 4)])


def lay(z, plan):
    return lines.lay(FR, z, plan, wall({2, 3, 4}), (0, 7), (0, 7))


def test_three_firered_cells_take_the_two_step_boxes_at_the_way_out():
    z = zone([spot("s:0", "trigger", (4, 3), cells=[(4, 3)]), spot("s:1", "trigger", (5, 3), cells=[(5, 3)]), spot("s:9", "trigger", (0, 6), cells=[(0, 6)])], walked=wall({4, 5}))
    plan = anchors.Anchored({"npc:1": (6, 1), "trigger:2,3": (4, 3), "trigger:3,3": (5, 3), "trigger:4,3": (0, 6)}, {}, [])
    got = lay(z, plan)
    assert got == [{"events": ["trigger:2,3", "trigger:3,3", "trigger:4,3"], "cells": [(4, 3), (5, 3)]}]
    assert [plan.cells["trigger:%d,3" % x] for x in (2, 3, 4)] == [(4, 3), (4, 3), (5, 3)]


def test_with_no_step_box_the_shortest_run_that_parts_the_same_two_is_taken():
    z = zone([], walked=wall({5, 6}))
    plan = anchors.Anchored({"npc:1": (6, 1), "trigger:2,3": (1, 6), "trigger:3,3": (2, 6), "trigger:4,3": (3, 6)}, {}, [])
    assert lay(z, plan)[0]["cells"] == [(5, 3), (6, 3)]
    assert plan.cells["trigger:4,3"] == (6, 3)


def test_a_line_that_parts_nothing_stays_where_it_was_anchored():
    z = zone([])
    plan = anchors.Anchored({"npc:1": (6, 1), "trigger:2,3": (2, 3), "trigger:3,3": (3, 3), "trigger:4,3": (4, 3)}, {}, [])
    assert lines.lay(FR, z, plan, room(), (0, 7), (0, 7)) == [{"events": ["trigger:2,3", "trigger:3,3", "trigger:4,3"], "cells": [(2, 3), (3, 3), (4, 3)]}]


def test_a_tree_goes_to_the_narrow_place_that_parts_what_it_parted():
    """Wave 2's real routes: the tree on Let's Go's own tree spot shut nothing; FireRed's shut the way to one behind it."""
    fr = place(npcs=[npc(1, (6, 1)), npc(2, (3, 3), graphics="OBJ_EVENT_GFX_CUT_TREE")])
    z = zone([spot("t:0", "cut_tree", (1, 6))], walked=wall({5}))
    plan = anchors.Anchored({"npc:1": (6, 1), "npc:2": (1, 6)}, {"npc:2": "t:0"}, [])
    lines.lay(fr, z, plan, wall({3}), (0, 7), (0, 7))
    assert plan.cells["npc:2"] == (5, 3) and "npc:2" not in plan.spot_of
    plan = anchors.Anchored({"npc:1": (6, 1), "npc:2": (1, 6)}, {"npc:2": "t:0"}, [])
    lines.lay(fr, zone([], walked=wall({4, 5})), plan, wall({3}), (0, 7), (0, 7))
    assert len({plan.cells["npc:2"], *plan.trees}) == 2, "no one cell shuts a way two wide: two trees do"


def test_a_tree_that_shuts_the_same_way_where_it_is_stays():
    fr = place(npcs=[npc(1, (6, 1)), npc(2, (3, 3), graphics="OBJ_EVENT_GFX_CUT_TREE")])
    plan = anchors.Anchored({"npc:1": (6, 1), "npc:2": (5, 3)}, {"npc:2": "t:0"}, [])
    lines.lay(fr, zone([spot("t:0", "cut_tree", (5, 3))], walked=wall({5})), plan, wall({3}), (0, 7), (0, 7))
    assert plan.cells["npc:2"] == (5, 3) and plan.spot_of == {"npc:2": "t:0"}


def test_a_way_lets_go_leaves_wider_takes_more_trees_across_it():
    """Wave 2's real Route 2, wave 3's Route 9: one FireRed tree, a way two or more cells wide in Let's Go."""
    fr = place(npcs=[npc(1, (6, 1)), npc(2, (3, 3), graphics="OBJ_EVENT_GFX_CUT_TREE")])
    z = zone([], walked=wall({4, 5}))
    plan = anchors.Anchored({"npc:1": (6, 1), "npc:2": (4, 3)}, {}, [])
    made = lines.lay(fr, z, plan, wall({3}), (0, 7), (0, 7))
    across = {plan.cells["npc:2"]} | set(plan.trees)
    assert len(across) == 2 and lines._parted(z["walked"], None, across, (0, 7), {"npc:1": (6, 1)}) == {"npc:1"} and made == []


def test_a_line_shuts_the_water_beside_the_way_too():
    """Wave 3's real Route 23: the checks surf round a line laid on land alone."""
    fr = place(npcs=[npc(1, (6, 1))], coords=[{"at": [x, 3], "type": "trigger"} for x in (2, 3, 4)])
    z = zone([], walked=wall({4}), water={(5, 3)})
    plan = anchors.Anchored({"npc:1": (6, 1), "trigger:2,3": (4, 3), "trigger:3,3": (4, 3), "trigger:4,3": (4, 3)}, {}, [])
    assert set(lines.lay(fr, z, plan, wall({2, 3, 4}), (0, 7), (0, 7))[0]["cells"]) == {(4, 3), (5, 3)}


def test_a_line_that_shuts_a_way_to_the_next_map_shuts_the_join():
    """Pewter's guide: nothing of FireRed's stands beyond his line but the way east to Route 3."""
    fr = place(coords=[{"at": [5, y], "type": "trigger"} for y in (3, 4)], connections=[{"direction": "right", "offset": 0, "map": "made_next"}])
    fr_walked = {c for c in room() if c[0] != 5 or c[1] in (3, 4)}
    walked = {c for c in room() if c[0] != 6 or c[1] in (1, 2)}
    z = zone([spot("s:0", "trigger", (1, 6), cells=[(1, 6), (2, 6)])], walked=walked, width=8, height=8, joins=[{"to": "made002", "side": "east", "offset": [8, 0]}])
    plan = anchors.Anchored({"trigger:5,3": (1, 6), "trigger:5,4": (2, 6)}, {}, [])
    assert lines.lay(fr, z, plan, fr_walked, (0, 7), (0, 7)) == [{"events": ["trigger:5,3", "trigger:5,4"], "cells": [(6, 1), (6, 2)]}]


def test_where_no_straight_run_parts_them_from_every_way_in_the_narrowest_cut_does():
    """Two ways lead east, from different sides of the hall: no one straight run holds both, so the fewest cells that do are the line."""
    fr = place(coords=[{"at": [5, y], "type": "trigger"} for y in (3, 4)], connections=[{"direction": "right", "offset": 0, "map": "e"}])
    fr_walked = {c for c in room() if c[0] != 5 or c[1] in (3, 4)}
    hall = {(x, y) for x in range(4) for y in range(5)}
    walked = hall | {(x, 1) for x in range(4, 8)} | {(0, 5)} | {(x, 6) for x in range(8)}
    z = zone([], walked=walked, width=8, height=8, joins=[{"to": "a", "side": "east", "offset": [8, 0]}])
    plan = anchors.Anchored({"trigger:5,3": (1, 1), "trigger:5,4": (2, 1)}, {}, [])
    got = lines.lay(fr, z, plan, fr_walked, (0, 0), (2, 2))[0]["cells"]
    d = anchors.distances(walked - set(got), (2, 2))
    assert (7, 1) not in d and (7, 6) not in d and len(got) == 2, got


def test_a_river_beside_the_way_is_shut_by_water_cells_after_the_line_on_foot(monkeypatch):
    """Cerulean: the line across the bridge's way is the one on foot; the river past it takes its own cells, after those."""
    fr = place(coords=[{"at": [3, 3], "type": "trigger"}], npcs=[npc(1, (6, 1))])
    fr_walked = wall({3})
    water = {(1, y) for y in range(8)}
    walked = {c for c in room() if c[0] > 1 and (c[1] != 3 or c[0] in (5, 6))}
    z = zone([], walked=walked, water=water, width=8, height=8)
    plan = anchors.Anchored({"npc:1": (6, 1), "trigger:3,3": (3, 6)}, {}, [])
    monkeypatch.setattr(lines, "_runs", lambda walked: [{(5, 3), (6, 3)}])  # the one straight run of the case; no run holds the river too
    got = lines.lay(fr, z, plan, fr_walked, (3, 7), (3, 7))[0]["cells"]
    assert got[:2] == [(5, 3), (6, 3)] and set(got[2:]) <= water and got[2:], got
    assert plan.cells["trigger:3,3"] == (5, 3)


def test_an_actor_nobody_talks_to_is_not_what_a_line_stands_before():
    """Cerulean's rival comes on in the scene: where he waits says nothing about where the line lies."""
    fr = place(npcs=[npc(1, (6, 1)), dict(npc(2, (1, 1)), script="0x0")], coords=[{"at": [3, 3], "type": "trigger"}])
    plan = anchors.Anchored({"npc:1": (6, 1), "npc:2": (1, 6), "trigger:3,3": (1, 5)}, {}, [])
    got = lines.lay(fr, zone([], walked=wall({5})), plan, wall({3}), (0, 7), (0, 7))
    assert got[0]["cells"] == [(5, 3)]


def test_two_triggers_whose_cells_touch_but_run_on_other_things_stay_two():
    """Pallet: the sign lady's trigger lies beside Oak's line and is none of it."""
    fr = place(coords=[{"at": [2, 3], "type": "trigger", "var": "OAK", "var_value": "0"}, {"at": [3, 3], "type": "trigger", "var": "OAK", "var_value": "0"},
                       {"at": [3, 4], "type": "trigger", "var": "LADY", "var_value": "1"}])
    plan = anchors.Anchored({"trigger:2,3": (1, 1), "trigger:3,3": (2, 1), "trigger:3,4": (2, 2)}, {}, [])
    got = lines.lay(fr, zone([], walked=room()), plan, room(), (0, 7), (0, 7))
    assert sorted(g["events"] for g in got) == [["trigger:2,3", "trigger:3,3"], ["trigger:3,4"]]


def test_a_join_is_shut_by_its_own_border_cells_so_a_narrow_way_out_takes_a_narrow_line():
    """Pallet's north way: two cells wide at the border; the line is those, not a row across the town."""
    fr = place(coords=[{"at": [x, 1], "type": "trigger"} for x in (3, 4)], connections=[{"direction": "up", "offset": 0, "map": "made_next"}])
    fr_walked = {c for c in room() if c[1] > 1 or c[0] in (3, 4)}
    walked = {c for c in room() if c[1] > 0 or c[0] in (5, 6)}
    z = zone([], walked=walked, width=8, height=8, joins=[{"to": "a", "side": "north", "offset": [0, -8]}])
    plan = anchors.Anchored({"trigger:3,1": (5, 2), "trigger:4,1": (6, 2)}, {}, [])
    assert lines.lay(fr, z, plan, fr_walked, (0, 7), (0, 7))[0]["cells"] == [(5, 0), (6, 0)]
    assert plan.cells["trigger:3,1"] == (5, 0) and plan.cells["trigger:4,1"] == (6, 0)


def test_a_line_never_cuts_off_what_firered_still_walks_to():
    """Pewter's guide was laid across the town's way in: one cell parted the way beyond him, and everything else with it."""
    fr = place(npcs=[npc(1, (6, 1)), npc(2, (6, 5))], coords=[{"at": [x, 3], "type": "trigger"} for x in (2, 3, 4)])
    walked = wall({4, 5}) - {(x, 6) for x in range(1, 8)}
    plan = anchors.Anchored({"npc:1": (6, 1), "npc:2": (6, 5), "trigger:2,3": (1, 4), "trigger:3,3": (2, 4), "trigger:4,3": (3, 4)}, {}, [])
    got = lines.lay(fr, zone([], walked=walked), plan, wall({2, 3, 4}), (0, 7), (0, 7))
    assert got[0]["cells"] == [(4, 3), (5, 3)]


def test_a_person_set_on_the_near_side_does_not_drag_the_line_across_the_way_in():
    """Pewter's aide, anchored far west: the line parts the ways beyond it and is not moved to shut him off too."""
    fr = place(npcs=[npc(1, (6, 1)), npc(2, (6, 5))], coords=[{"at": [x, 3], "type": "trigger"} for x in (2, 3, 4)],
               warps=[{"at": [7, 1], "map": "made_next", "to": [0, 0]}])
    walked = wall({4, 5}) - {(x, 6) for x in range(1, 8)}
    plan = anchors.Anchored({"npc:1": (0, 4), "npc:2": (6, 5), "warp:7,1": (7, 1), "trigger:2,3": (1, 4), "trigger:3,3": (2, 4), "trigger:4,3": (3, 4)}, {}, [])
    got = lines.lay(fr, zone([], walked=walked), plan, wall({2, 3, 4}), (0, 7), (0, 7))
    assert got[0]["cells"] == [(4, 3), (5, 3)]


def test_a_line_firered_has_beyond_another_is_laid_beyond_it():
    """Route 23: the Soul badge's line was laid before the Rainbow badge's, and its guard was walked up to without the earlier badge."""
    guards = [{"at": [x, 0], "type": "trigger", "script": s} for x, s in ((3, "A"), (6, "B"))]
    fr = place(npcs=[npc(1, (9, 0))], coords=guards)
    road = {(x, 0) for x in range(12)} | {(x, 1) for x in range(4, 9)}
    z = zone([], walked=road)
    plan = anchors.Anchored({"npc:1": (11, 0), "trigger:3,0": (7, 0), "trigger:6,0": (2, 0)}, {}, [])
    got = {line["events"][0]: line["cells"] for line in lines.lay(fr, z, plan, {(x, 0) for x in range(10)}, (0, 0), (0, 0))}
    assert min(x for x, _ in got["trigger:6,0"]) > max(x for x, _ in got["trigger:3,0"])


def test_a_boulder_that_no_cell_can_place_as_firered_did_shuts_nothing_more_than_his():
    """The Warden's house: Let's Go's room has no cell that shuts the ball alone, and the boulder stayed across the way to the Warden."""
    fr = place(npcs=[npc(1, (6, 1)), npc(2, (6, 6), graphics="OBJ_EVENT_GFX_ITEM_BALL"), npc(3, (5, 6), graphics="OBJ_EVENT_GFX_PUSHABLE_BOULDER")])
    fr_walked = {c for c in room() if c != (6, 5)}
    z = zone([], walked=wall({5}))
    plan = anchors.Anchored({"npc:1": (6, 1), "npc:2": (1, 6), "npc:3": (5, 3)}, {}, [])
    lines.lay(fr, z, plan, fr_walked, (0, 7), (0, 7))
    cut = lines._parted(z["walked"], None, {plan.cells["npc:3"]}, (0, 7), {"npc:1": (6, 1), "npc:2": (1, 6)})
    assert "npc:1" not in cut and plan.cells["npc:3"] not in (plan.cells["npc:1"], plan.cells["npc:2"], (0, 7))


def test_a_boulder_that_cannot_shut_all_his_did_shuts_as_much_of_it_as_one_cell_does():
    """The Warden's house again: moved where it shut nothing, the ball came free of STRENGTH."""
    balls = [npc(i, (x, 0), graphics="OBJ_EVENT_GFX_ITEM_BALL") for i, x in ((1, 7), (2, 9))]
    balls.append(npc(4, (2, 0)))  # before FireRed's boulder, beyond Let's Go's spot for it
    fr = place(npcs=balls + [npc(3, (5, 0), graphics="OBJ_EVENT_GFX_PUSHABLE_BOULDER")])
    z = zone([], walked={(x, 0) for x in range(10)} | {(5, 1)})  # a dead end: shutting it shuts nothing
    plan = anchors.Anchored({"npc:1": (0, 0), "npc:2": (9, 0), "npc:3": (4, 0), "npc:4": (6, 0)}, {}, [])
    lines.lay(fr, z, plan, {(x, 0) for x in range(10)}, (0, 0), (3, 0))
    cut = lines._parted(z["walked"], None, {plan.cells["npc:3"]}, (3, 0), {"npc:1": (0, 0), "npc:2": (9, 0), "npc:4": (6, 0)})
    assert len(cut) == 1 and "npc:4" not in cut


def test_an_item_no_cell_can_shut_off_where_it_lies_goes_into_a_nook_the_boulder_shuts():
    """The Warden's house: the boulder moved where it shut nothing, and the ball behind it came free of STRENGTH."""
    fr = place(npcs=[npc(1, (6, 0), graphics="OBJ_EVENT_GFX_ITEM_BALL"), npc(2, (5, 0), graphics="OBJ_EVENT_GFX_PUSHABLE_BOULDER")])
    z = zone([], walked={(x, 0) for x in range(8)} | {(3, 1), (3, 2)})
    plan = anchors.Anchored({"npc:1": (1, 0), "npc:2": (7, 0)}, {}, [])
    lines.lay(fr, z, plan, {(x, 0) for x in range(7)}, (0, 0), (0, 0))
    assert "npc:1" in lines._parted(z["walked"], None, {plan.cells["npc:2"]}, (0, 0), {"npc:1": plan.cells["npc:1"]})


def test_two_lines_of_one_place_never_share_a_cell():
    """Route 23 and Route 18's gate: two rows anchored over one another, and one cell carries one scene only."""
    fr = place(npcs=[npc(1, (6, 1))], coords=[{"at": [x, y], "type": "trigger"} for y in (3, 5) for x in (2, 3, 4)])
    cells = {"npc:1": (6, 1), **{"trigger:%d,%d" % (x, y): (x, 3) for y in (3, 5) for x in (2, 3, 4)}}
    cells["trigger:4,5"] = (5, 3)
    got = lines.lay(fr, zone([]), anchors.Anchored(cells, {}, []), room(), (0, 7), (0, 7))
    first, second = [set(line["cells"]) for line in got]
    assert not first & second and first and second, got


def test_a_step_before_a_door_is_the_step_before_that_door():
    """Viridian's locked gym: the one step below its door was laid across another house's door, a street that parted the same."""
    fr = place(signs=[{"at": [3, 1]}], warps=[{"at": [3, 1], "map": "b"}], coords=[{"at": [3, 2], "type": "trigger"}])
    walked = {(3, 1), (3, 2)} | {(x, y) for x in range(8) for y in range(3, 8)}
    plan = anchors.Anchored({"warp:3,1": (6, 1), "sign:3,1": (7, 4), "trigger:3,2": (2, 3)}, {}, [])
    got = lines.lay(fr, zone([], walked=wall({2})), plan, walked, (0, 7), (0, 7))
    assert got[0]["cells"] == [(6, 0), (5, 1), (7, 1), (6, 2)], got
    assert plan.cells["sign:3,1"] == (6, 1), "the sign on the door stays on the door"


def test_a_row_names_the_run_a_line_lies_on():
    """Cerulean's rival comes down on the player: the line lies where there is a way behind each of its cells, not wherever parts most shortly."""
    z = zone([], walked=wall({5, 6}))
    plan = anchors.Anchored({"npc:1": (6, 1), "trigger:2,3": (1, 6), "trigger:3,3": (2, 6), "trigger:4,3": (3, 6)}, {}, [])
    rows = [{"line": ["trigger:2,3", "trigger:3,3", "trigger:4,3"], "cells": [[5, 4], [6, 4]], "why": "made"}]
    got = lines.lay(FR, z, plan, wall({2, 3, 4}), (0, 7), (0, 7), rows=rows)
    assert got == [{"events": ["trigger:2,3", "trigger:3,3", "trigger:4,3"], "cells": [(5, 4), (6, 4)]}]
    assert [plan.cells["trigger:%d,3" % x] for x in (2, 3, 4)] == [(5, 4), (5, 4), (6, 4)]


def test_steps_that_touch_in_firered_and_part_nothing_lie_together():
    """Silph 7F's two step triggers in front of the lift lay fifteen cells apart: the rival walked into a wall to the far one."""
    fr = place(npcs=[npc(1, (6, 1))], coords=[{"at": [2, y], "type": "trigger"} for y in (3, 4)])
    plan = anchors.Anchored({"npc:1": (1, 1), "trigger:2,3": (7, 7), "trigger:2,4": (1, 3)}, {}, [])
    got = lines.lay(fr, zone([]), plan, room(), (0, 7), (0, 7))
    assert got == [{"events": ["trigger:2,3", "trigger:2,4"], "cells": [(1, 2), (1, 3)]}], "beside the one by the man he walks to"
    assert (plan.cells["trigger:2,3"], plan.cells["trigger:2,4"]) == ((1, 2), (1, 3))


def test_a_row_s_boulder_stays_where_the_row_puts_it():
    """Victory Road 2F: the row's boulder was moved off its narrow place, and the world's log then said it shut none of the three."""
    fr = place(npcs=[npc(1, (6, 0), graphics="OBJ_EVENT_GFX_ITEM_BALL"), npc(2, (5, 0), graphics="OBJ_EVENT_GFX_PUSHABLE_BOULDER")])
    z = zone([], walked={(x, 0) for x in range(8)} | {(3, 1), (3, 2)})
    plan = anchors.Anchored({"npc:1": (1, 0), "npc:2": (7, 0)}, {}, [])
    lines.lay(fr, z, plan, {(x, 0) for x in range(7)}, (0, 0), (0, 0), rows=[{"event": "npc:2", "cell": [7, 0]}])
    assert plan.cells["npc:2"] == (7, 0)


def test_a_line_as_wide_as_its_way_spans_the_zone_s_way_though_another_leads_round():
    """Nugget Bridge: a path beside it leaves nothing apart, so the line lay where anchored, two of the bridge's four cells, and one walked past."""
    fr = place(npcs=[npc(1, (6, 1))], coords=[{"at": [x, 3], "type": "trigger"} for x in (2, 3)])
    fr_walked = {(x, y) for x, y in room() if y < 4 or x in (2, 3, 6) or y == 7 and 3 < x < 6}
    z = zone([], walked={(x, y) for x, y in room() if y < 4 or x in (2, 3, 4, 5, 7) or y == 7 and x == 6}, width=8, height=8)
    plan = anchors.Anchored({"npc:1": (6, 1), "trigger:2,3": (4, 3), "trigger:3,3": (5, 3)}, {}, [])
    got = lines.lay(fr, z, plan, fr_walked, (3, 7), (3, 7))[0]["cells"]
    assert got == [(2, 3), (3, 3), (4, 3), (5, 3)], got


def test_a_step_that_only_a_surfer_fires_lies_across_the_water_and_not_on_the_shore():
    """Seafoam B4F's current: the step (elevation 1) was laid on the land above the pool, so a surfer swam past and nothing pushed him back."""
    fr = place(coords=[{"at": [x, 5], "type": "trigger", "elevation": 1} for x in (3, 4)])
    water = {(x, y) for x, y in room() if y >= 4 and 1 <= x <= 6}
    z = zone([], walked={(x, y) for x, y in room() if y < 4}, water=water, width=8, height=8)
    plan = anchors.Anchored({"trigger:3,5": (3, 3), "trigger:4,5": (4, 3)}, {}, [])
    got = lines.lay(fr, z, plan, set(room()), (3, 0), (3, 0))[0]["cells"]
    row = min(y for _, y in water)
    assert got == sorted((c for c in water if c[1] == row), key=lambda c: c[0]), got
    assert plan.cells["trigger:3,5"] in water and plan.cells["trigger:4,5"] in water


def test_a_tree_stands_on_lets_go_s_own_cut_tree_cell_where_it_shuts_the_same_way():
    """Route 2: Let's Go's tree, turned a quarter, fills a gap two cells long; ours stood a corner away beside its fence (D-1743)."""
    fr = place(npcs=[npc(1, (6, 1)), npc(2, (3, 3), graphics="OBJ_EVENT_GFX_CUT_TREE")])
    theirs = {"id": "t:0", "cell": (5, 3), "turn": 0.0, "at": [5.5, 0.0, 3.0]}
    plan = anchors.Anchored({"npc:1": (6, 1), "npc:2": (1, 6)}, {}, [])
    lines.lay(fr, zone([], walked=wall({4, 5}), cut_trees=[theirs]), plan, wall({3}), (0, 7), (0, 7))
    assert plan.cells["npc:2"] == (5, 3) and plan.trees == [(4, 3)], "its own cell, and the other cell its crown fills"
    turned = {"id": "t:0", "cell": (3, 5), "turn": 90.0, "at": [3.0, 0.0, 5.0]}
    gap = {c for c in room() if c[0] != 3 or c[1] in (4, 5)}
    fr = place(npcs=[npc(1, (6, 1)), npc(2, (3, 3), graphics="OBJ_EVENT_GFX_CUT_TREE")])
    plan = anchors.Anchored({"npc:1": (6, 1), "npc:2": (1, 1)}, {}, [])
    lines.lay(fr, zone([], walked=gap, cut_trees=[turned]), plan, {c for c in room() if c[0] != 3 or c[1] == 3}, (0, 7), (0, 7))
    assert {plan.cells["npc:2"], *plan.trees} == {(3, 4), (3, 5)} and plan.cells["npc:2"] == (3, 5)


def test_a_tree_that_shuts_nothing_takes_lets_go_s_cell_only_from_beside_it():
    fr = place(npcs=[npc(2, (3, 3), graphics="OBJ_EVENT_GFX_CUT_TREE")])
    theirs = {"id": "t:0", "cell": (5, 5), "turn": 0.0, "at": [5.5, 0.0, 5.5]}
    for was, stands in (((4, 5), (5, 5)), ((1, 1), (1, 1))):
        plan = anchors.Anchored({"npc:2": was}, {}, [])
        lines.lay(fr, zone([], cut_trees=[theirs]), plan, room(), (0, 7), (0, 7))
        assert plan.cells["npc:2"] == stands and plan.trees == []


def test_viridian_s_catching_lesson_lies_across_the_north_road_with_the_old_man_in_its_gap():
    """The made road north is five cells wide (x 19..23): the two steps and the post the lesson's script gives him cover one row of it, so
    nobody walks north past the lesson once it is due. Row 0 is the road block's own, before the parcel."""
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "rows", "town002.json"), encoding="utf-8") as f:
        rows = json.load(f)["rows"]
    steps = [tuple(c) for r in rows if r.get("line") in (["trigger:20,8"], ["trigger:22,8"]) for c in r["cells"]]
    post = [tuple(r["to"]) for r in rows if r.get("named") == [21, 8]]
    assert len(post) == 1 and sorted(steps + post) == [(x, post[0][1]) for x in range(19, 24)] and post[0] == (21, 2)


def test_a_line_beside_somebody_keeps_firered_s_distance_from_where_he_stands():
    """Pokemon Tower 2F: the rival's step was laid five cells from him, so his walk up to the player ended short."""
    place = {"npcs": [{"local_id": 1, "at": [16, 5]}], "coords": [{"at": [17, 5], "type": "trigger"}]}
    plan = type("Plan", (), {"cells": {"npc:1": (16, 4), "trigger:17,5": (19, 8)}})()
    out = [{"events": ["trigger:17,5"], "cells": [(19, 8)]}]
    lines.near_its_person(out, place, plan, {(x, y) for x in range(24) for y in range(10)})
    assert out[0]["cells"] == [(17, 4)] and plan.cells["trigger:17,5"] == (17, 4)
    near = [{"events": ["trigger:17,5"], "cells": [(17, 4), (18, 4)]}]
    lines.near_its_person(near, place, plan, {(x, y) for x in range(24) for y in range(10)})
    assert near[0]["cells"] == [(17, 4), (18, 4)]


def test_a_line_on_a_wider_road_gives_firereds_rows_in_order():
    """FireRed's three trigger rows on a made road four wide: each event fires on its own row and the fourth is the last's, so a scene's walk,
    as long as FireRed's for that row, ends by the player (Pewter's aide)."""
    z = zone([], walked=wall({2, 3, 4, 5}))
    plan = anchors.Anchored({"npc:1": (6, 1), "trigger:2,3": (2, 3), "trigger:3,3": (3, 3), "trigger:4,3": (4, 3)}, {}, [])
    got = lines.lay(FR, z, plan, wall({2, 3, 4}), (3, 7), (3, 7))
    assert got[0]["cells"] == [(2, 3), (3, 3), (4, 3), (5, 3)]
    assert [plan.cells["trigger:%d,3" % x] for x in (2, 3, 4)] == [(2, 3), (3, 3), (4, 3)]
    assert [lines.event_of(k, 3, 4) for k in range(4)] == [0, 1, 2, 2]
