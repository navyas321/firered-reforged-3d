"""A gate Let's Go's ground is walked round is widened to the gap, and things stand on their own side (close.py); made up."""
import json
from types import SimpleNamespace

import boulders
import close
import held


def floor(*rows):
    return {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c == "."}


def test_the_fewest_cells_that_part_the_way_from_what_lies_behind():
    """A tree in a gap three wide: Let's Go's path goes round it."""
    room = floor(".......",
                 ".......",
                 "...#...",
                 "...#...")
    got = close.cut(room, {(0, 0)}, {(6, 0)}, {(3, y) for y in range(4)})
    assert got == {(3, 0), (3, 1)}


def test_no_cells_where_they_are_already_parted_and_none_where_it_cannot_be_done():
    assert close.cut(floor(".#."), {(0, 0)}, {(2, 0)}, {(1, 0)}) == set()
    assert close.cut(floor("..."), {(0, 0)}, {(2, 0)}, set()) is None


def case(kind, room, layer, ways, things, connected=None, **more):
    ways = {k: {v} for k, v in ways.items()}
    return dict({"place": "town", "kind": kind, "layer": dict({"firered": "town", "zone": "z"}, **layer), "floor": room, "walls": set(), "ways": ways,
                 "connected": connected or {k: {k} for k in ways}, "things": {k: set(v) for k, v in things.items()}, "lines": set(), "people": [], "gate": None}, **more)


ROOM = floor(".......",
             ".......",
             ".......")


def test_a_tree_gate_gets_trees_across_the_gap_and_the_person_behind_it_stays_behind():
    room = floor(".......",
                 ".......",
                 "...#...",
                 "...#...")
    one = case("cut", room, {"trees": [[3, 0]], "cells": {"npc:2": [5, 1]}}, {"warp:0,0": (0, 0)}, {"npc:2": []})
    assert close.widen([one]) == []
    assert sorted(map(tuple, one["layer"]["trees"])) == [(3, 0), (3, 1)] and one["layer"]["cells"]["npc:2"] == [5, 1]


def test_a_card_key_door_parts_two_ways_and_the_item_stands_behind_it():
    one = case("cardkey", ROOM, {"gates": [{"cells": [[3, 0]], "model": None, "make": "barrier"}], "cells": {"npc:1": [1, 1]}},
               {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {"npc:1": ["warp:6,0"]}, gate="cardkey")
    assert close.widen([one]) == []
    shut = {tuple(c) for g in one["layer"]["gates"] for c in g["cells"]}
    assert not close._flood(ROOM - shut, {(0, 0)}) & {(6, 0)}
    assert close._touches(tuple(one["layer"]["cells"]["npc:1"]), close._flood(ROOM - shut, {(6, 0)}))


def test_a_way_firered_only_drops_down_is_gated_until_the_holder_s_flag():
    import held
    """A town and a south-east corridor: FireRed drops from the corridor into the town and never climbs back; no ledge is laid there."""
    floor_ = floor(".....",
                   ".....",
                   ".....")
    one = case("ticket", floor_, {}, {"warp:0,1": (0, 1), "the west join": (0, 2), "the south join": (4, 2), "the east join": (4, 0)}, {},
               connected={"warp:0,1": {"warp:0,1", "the west join"}, "the south join": {"the south join", "the east join", "the west join"},
                          "the east join": {"the east join", "the south join", "the west join"}, "the west join": {"the west join", "warp:0,1"}}, until=0x234)
    one["layer"]["cells"] = {}
    close._drop_gate(one)
    gate, = one["layer"]["gates"]
    shut = {tuple(c) for c in gate["cells"]}
    assert gate["opens"] == [{"flag": 0x234, "set": True}] and gate["shut"]
    assert not close._walk(floor_ - shut, {(0, 1)}, {(4, 0), (4, 2)}, ()), "the town walks neither way out before the flag"
    assert close._walk(floor_ - shut, {(4, 2)}, {(4, 0)}, ()), "what FireRed walks both ways stays walked"
    assert held.flag_shut([gate], set()) == shut and held.flag_shut([gate], {"ticket"}) == set()
    bare = case("ticket", floor_, {}, {}, {})
    close._drop_gate(bare)
    assert "gates" not in bare["layer"], "nobody posted until a flag: no gate"


def test_no_door_of_the_town_is_boxed_by_the_barrier():
    """Cerulean's Mart: parting the far way at a one-wide neck and boxing the door was the fewer cells, and nobody got in or out of it."""
    floor_ = floor("##.######",
                   "##.######",
                   "##.######",
                   ".........",
                   ".........",
                   ".........",
                   ".........")
    one = case("ticket", floor_, {}, {"warp:0,0": (4, 4), "the west join": (2, 0), "the south join": (0, 6)}, {},
               # as the plan has it: a door walks out to the town's way, and no way ever "reaches" a door's shut cell
               connected={"warp:0,0": {"warp:0,0", "the west join"}, "the west join": {"the west join", "a house"}, "the south join": {"the south join", "the west join"}},
               until=0x234)
    one["layer"]["cells"] = {}
    one["ways"]["the south join"] = {(x, 6) for x in range(9)}
    close._drop_gate(one)
    shut = {tuple(c) for g in one["layer"]["gates"] for c in g["cells"]}
    assert close._walk(floor_ - shut, {(2, 0)}, {(4, 4)}, ()), "the door is walked to from the town's way"
    assert not close._walk(floor_ - shut, {(2, 0), (4, 4)}, {(x, 6) for x in range(9)}, ()), "and the far way is still shut"


def test_the_whole_far_side_is_gated_the_join_the_town_never_reaches_too():
    """FireRed numbers one open south side as two joins and walks nowhere from the second; on the zone it is the same way out."""
    floor_ = floor(".......",
                   ".......",
                   ".......",
                   ".......",
                   ".......")
    one = case("ticket", floor_, {}, {"warp:0,0": (0, 0), "the west join": (0, 1), "the south join 1": (6, 4), "the south join 2": (6, 2), "the east join": (6, 0)}, {},
               connected={"warp:0,0": {"warp:0,0", "the west join"}, "the west join": {"the west join", "warp:0,0"}, "the south join 2": {"the south join 2"},
                          "the south join 1": {"the south join 1", "the east join", "the west join"}, "the east join": {"the east join", "the south join 1", "the west join"}}, until=0x234)
    one["layer"]["cells"] = {}
    close._drop_gate(one)
    shut = {tuple(c) for c in one["layer"]["gates"][0]["cells"]}
    assert not close._walk(floor_ - shut, {(0, 1)}, {(6, 4), (6, 2), (6, 0)}, ())


def test_a_guard_s_line_is_widened_and_the_house_behind_him_stays_behind():
    lines = [{"events": ["trigger:3,0"], "cells": [[3, 0]]}]
    one = case("badge1", ROOM, {"triggers": lines, "cells": {"trigger:3,0": [3, 0], "sign:9,9": [5, 1]}},
               {"the west join": (0, 0), "warp:6,2": (6, 2)}, {"sign:9,9": ["warp:6,2"]}, lines={"trigger:3,0"})
    assert close.widen([one]) == []
    shut = {tuple(c) for c in one["layer"]["triggers"][0]["cells"]}
    assert len(shut) == 3 and not close._flood(ROOM - shut, {(0, 0)}) & {(6, 2)} and one["layer"]["cells"]["sign:9,9"] == [5, 1]


def test_a_thing_no_side_answers_to_is_named_not_put_across():
    one = case("cut", floor("......."), {"trees": [[3, 0]], "cells": {"npc:2": [1, 0]}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {"npc:2": []})
    assert close.widen([one]) == [("town", "cut", "npc:2 has no cell on its own side")]


def test_a_gate_the_ways_touch_takes_the_touching_cell():
    one = case("cut", floor("..."), {"trees": [], "cells": {"npc:9": [1, 0]}}, {"warp:0,0": (0, 0), "warp:2,0": (2, 0)}, {}, people=["npc:9"])
    assert close.widen([one]) == [] and one["layer"]["trees"] == []


def test_a_person_who_holds_a_way_stands_in_its_narrowest_cell():
    """Snorlax on a road Let's Go made a cell wider: no wall is made on FireRed's open road, he is moved into the gap."""
    room = floor("....#..",
                 ".......",
                 "....#..")
    one = case("flute", room, {"cells": {"npc:1": [2, 1]}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, people=["npc:1"])
    assert close.widen([one]) == [] and one["layer"]["cells"]["npc:1"] in ([3, 1], [4, 1])
    wide = case("flute", ROOM, {"cells": {"npc:1": [2, 1]}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, people=["npc:1"])
    assert close.widen([wide]) == []  # Route 12: he holds one cell, FireRed's way being one wide; a wall stands on the others
    stood = [tuple(wide["layer"]["cells"]["npc:1"])]
    shut = [tuple(b["cell"]) for b in wide["layer"]["blocked"]]
    assert len(shut) == 1 and not close._flood(ROOM - set(shut) - set(stood), {(0, 0)}) & {(6, 0)}
    assert close._flood(ROOM - set(shut), {(0, 0)}) & {(6, 0)}, "with him gone the way is open"


def test_what_firered_has_on_a_cell_stands_there_for_good_and_open_ground_widens_the_gate():
    one = case("cut", ROOM, {"trees": [[3, 1]], "cells": {}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, fr_shut=lambda c: "fence" if c == (3, 0) else None)
    assert close.widen([one]) == []
    assert one["layer"]["blocked"] == [{"cell": [3, 0], "what": "fence"}] and sorted(map(tuple, one["layer"]["trees"])) == [(3, 1), (3, 2)]


def test_a_plan_cell_stands_for_the_firered_cell_as_far_from_its_nearest_anchor():
    place = {"tiles": ["a" * 8] * 8, "cells": [0x3000 | 1] * 64, "behaviors": [0] * 64, "fence_metatiles": [7], "npcs": [], "signs": [], "coords": [], "warps": []}
    place["cells"][2 * 8 + 5] = 0x0400 | 7
    place["cells"][2 * 8 + 6] = 0x0400 | 9
    shut = close.stands_on(place, {"named": [[1, 2, 11, 12]], "cells": {}})
    assert shut((15, 12)) == "fence" and shut((16, 12)) == "wall" and shut((12, 12)) is None


def test_the_written_layers_are_widened_in_their_files(tmp_path, monkeypatch):
    import held
    (tmp_path / "zones").mkdir()
    (tmp_path / "layers").mkdir()
    (tmp_path / "zones" / "z.json").write_text('{"zone": "z", "cells": ["..#"]}')
    (tmp_path / "layers" / "z.json").write_text('{"zone": "z", "firered": "town", "trees": [[3, 0]], "cells": {}, "ledges": [{"cell": [1, 0], "way": "south"}, {"cell": [2, 0], "way": "south"}]}')

    def leaks(maps, zones, layers, gates, cases=None, later=False):
        if later:
            return {}  # the finished layers, asked again for what they leave open
        assert zones["z"]["cells"] == [".v#"], "a ledge the layer asks is one for the check too, on flat ground only"
        cases.append(dict(place="town", kind="cut", layer=layers[0], floor=floor(".......") | {(x, 1) for x in range(7)}, walls=set(), things={}, people=[], lines=set(), gate=None,
                          ways={"warp:0,0": {(0, 0)}, "warp:6,0": {(6, 0)}}, connected={"warp:0,0": {"warp:0,0"}, "warp:6,0": {"warp:6,0"}}))

    monkeypatch.setattr(held, "leaks", leaks)
    place = {"tiles": ["a"], "cells": [0], "npcs": [], "signs": [], "coords": [], "warps": []}
    assert close.lay(str(tmp_path), {"town": place}) == []
    assert '[3,1]' in (tmp_path / "layers" / "z.json").read_text()




def test_a_close_of_some_zones_writes_those_and_leaves_the_others_as_they_stand(tmp_path, monkeypatch):
    """A few places laid again over a closed world: closing a closed layer a second time moves its people."""
    import held
    (tmp_path / "zones").mkdir()
    (tmp_path / "layers").mkdir()
    for name in ("y", "z"):
        (tmp_path / "zones" / (name + ".json")).write_text('{"zone": "%s", "cells": ["..."]}' % name)
        (tmp_path / "layers" / (name + ".json")).write_text('{"zone": "%s", "firered": "town", "cells": {}, "mark": 1}' % name)

    def leaks(maps, zones, layers, gates, cases=None, later=False):
        assert not later, "no report of the whole world"
        cases.extend({"layer": x, "place": "town", "kind": "cut", "floor": floor("..."), "people": []} for x in layers if x["zone"] == "y")

    monkeypatch.setattr(held, "leaks", leaks)
    monkeypatch.setattr(held, "story_leaks", lambda *a: [])
    before = (tmp_path / "layers" / "y.json").read_bytes()
    place = {"tiles": ["a"], "cells": [0], "npcs": [], "signs": [], "coords": [], "warps": []}
    assert close.lay(str(tmp_path), {"town": place}, only={"z"}) == []
    assert (tmp_path / "layers" / "y.json").read_bytes() == before


def test_the_cells_beside_a_trigger_line_are_named_on_the_line_s_own_side():
    """A scene starts a cell past FireRed's line: moved by the event's offset that cell is a table, and the nearest walked one is across the line."""
    place = {"tiles": ["..."] * 3, "cells": [0] * 9, "coords": [{"at": [1, 1]}]}
    layer = {"cells": {"trigger:1,1": [3, 3]}, "triggers": [{"events": ["trigger:1,1"], "cells": [[3, 3], [4, 3]]}], "named": []}
    walked = floor(".......", ".......", ".......", ".......", "...##..", ".......")
    close.approach(layer, place, walked)
    near = {(n[0], n[1]): (n[2], n[3]) for n in layer["named"]}
    assert near[(1, 2)][1] > 3 and near[(1, 2)] in walked, "below the line stays below it"
    assert near[(1, 0)] == (3, 2) and near[(0, 1)] == (2, 3)
    was = [list(n) for n in layer["named"]]
    close.approach(layer, place, walked)
    assert layer["named"] == was, "named once"


def test_ways_that_cannot_be_parted_are_one_side_and_no_thing_is_named_for_it():
    one = case("cut", floor("....."), {"trees": [[4, 0]], "cells": {"npc:2": [3, 0]}}, {"warp:0,0": (0, 0), "warp:1,0": (1, 0)}, {"npc:2": ["warp:0,0"]})
    left = close.widen([one])
    assert [why for _, _, why in left if "npc:2" in why] == [] and left and one["layer"]["cells"]["npc:2"] == [3, 0]


def test_where_nothing_of_the_layer_holds_it_what_firered_has_for_good_parts_the_ways():
    """Route 16's upper lane: FireRed keeps it off the lower one by a fence, which Let's Go's ground does not have."""
    one = case("cut", ROOM, {"cells": {}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, fr_shut=lambda c: "fence" if c[0] == 4 else None)
    assert close.widen([one]) == []
    assert sorted(tuple(b["cell"]) for b in one["layer"]["blocked"]) == [(4, 0), (4, 1), (4, 2)]
    open_ground = case("cut", ROOM, {"cells": {}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, fr_shut=lambda c: None)
    assert close.widen([open_ground]) == [("town", "cut", "nothing of the layer holds it")] and "blocked" not in open_ground["layer"]


def test_a_way_reached_one_way_only_does_not_stop_the_others_being_parted():
    """Below a ledge: FireRed gets from the second way to the first and not back. The third way alone is shut off."""
    one = case("cut", floor("....."), {"trees": [[2, 0]], "cells": {}}, {"warp:0,0": (0, 0), "warp:1,0": (1, 0), "warp:4,0": (4, 0)}, {},
               connected={"warp:0,0": {"warp:0,0"}, "warp:1,0": {"warp:1,0", "warp:0,0"}, "warp:4,0": {"warp:4,0"}})
    assert close.widen([one]) == []


def test_the_cut_leaves_on_each_side_what_firered_reaches_from_it():
    """A narrow spot by the entrance is the fewest cells; the people FireRed reaches from that entrance would be shut in behind it."""
    room = floor("#......",
                 ".......",
                 "#......")
    one = case("cut", room, {"trees": [[5, 1]], "cells": {"npc:2": [3, 0]}}, {"warp:0,1": (0, 1), "warp:6,1": (6, 1)}, {"npc:2": ["warp:0,1"]})
    assert close.widen([one]) == []
    assert sorted(map(tuple, one["layer"]["trees"])) == [(5, 0), (5, 1), (5, 2)] and one["layer"]["cells"]["npc:2"] == [3, 0]


def test_two_doors_the_street_reaches_are_one_side_though_neither_is_walked_from():
    """A door cell is no ground to start from: FireRed reaches both doors from the street, so nothing parts them."""
    one = case("badge1", floor(".....", "....."), {"triggers": [{"events": ["trigger:2,0"], "cells": [[2, 0]]}], "cells": {"trigger:2,0": [2, 0]}},
               {"the south join": (0, 0), "warp:1,0": (1, 0), "warp:4,1": (4, 1)}, {}, lines={"trigger:2,0"},
               connected={"the south join": {"the south join", "warp:1,0", "warp:4,1"}, "warp:1,0": {"warp:1,0"}, "warp:4,1": {"warp:4,1"}})
    assert close.widen([one]) == [] and one["layer"]["triggers"][0]["cells"] == [[2, 0]] and "blocked" not in one["layer"]


def test_an_actor_whose_scripts_only_keep_him_still_moves_like_anyone():
    one = case("cardkey", ROOM, {"gates": [{"cells": [[3, 0]], "model": None, "make": "barrier"}], "cells": {"npc:1": [1, 1]}, "walks": [{"actor": 1, "kind": "still"}]},
               {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {"npc:1": ["warp:6,0"]}, gate="cardkey")
    assert close.widen([one]) == [] and one["layer"]["cells"]["npc:1"] != [1, 1]


def test_a_door_cell_no_one_stands_on_is_parted_by_the_cells_before_it():
    room = floor("#.....#",
                 "......."[:7])
    one = case("cardkey", room, {"gates": [{"cells": [[3, 1]], "model": None, "make": "barrier"}], "cells": {}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, gate="cardkey")
    assert close.widen([one]) == []
    shut = {tuple(c) for g in one["layer"]["gates"] for c in g["cells"]}
    assert not close._flood(room - shut, {(0, 1)}) & {(6, 1)}


def test_where_no_cells_near_the_gate_part_the_ways_they_are_parted_farther_off():
    """Route 12: a second way round runs farther from FireRed's tree than a widened gate may reach."""
    road = {(x, y) for x in range(80) for y in (0, 30)} | {(x, y) for x in (0, 79) for y in range(31)}
    one = case("cut", road, {"trees": [[40, 0]], "cells": {}}, {"warp:0,0": (0, 0), "warp:79,0": (79, 0)}, {})
    assert close.widen([one]) == []
    assert not close._flood(road - {tuple(c) for c in one["layer"]["trees"]}, {(0, 0)}) & {(79, 0)}


def test_a_pad_inside_the_zone_is_a_way_the_gate_has_to_shut_too():
    """Silph Co: two rooms no floor joins, and a pad from one into the other."""
    floor_ = {(x, 0) for x in range(10) if x not in (4, 5)}
    one = case("cardkey", floor_, {"gates": [{"cells": [[2, 0]], "model": None, "make": "barrier"}], "cells": {}}, {"warp:0,0": (0, 0), "warp:9,0": (9, 0)}, {},
               gate="cardkey", pads=[((3, 0), (6, 0))])
    assert close.widen([one]) == []
    shut = {tuple(c) for g in one["layer"]["gates"] for c in g["cells"]}
    assert not close._flood(floor_ - shut, {(0, 0)}, [((3, 0), (6, 0))]) & {(9, 0)}


def test_where_only_a_thing_s_own_cell_parts_the_ways_the_gate_takes_it_and_the_thing_moves_aside():
    """Route 16's gate: the one cell between the lanes has a person on it."""
    room = floor(".....")
    one = case("cardkey", room, {"gates": [{"cells": [[0, 9]], "model": None, "make": "barrier"}], "cells": {"npc:1": [2, 0]}},
               {"warp:0,0": (0, 0), "warp:4,0": (4, 0)}, {"npc:1": ["warp:4,0"]}, gate="cardkey")
    one["ways"] = {"warp:0,0": {(0, 0), (1, 0)}, "warp:4,0": {(3, 0), (4, 0)}}
    assert close.widen([one]) == []
    assert [c for g in one["layer"]["gates"][1:] for c in g["cells"]] == [[2, 0]] and one["layer"]["cells"]["npc:1"] == [3, 0]


def test_no_wall_is_built_that_shuts_something_for_good():
    """Cerulean Cave: two passages to two places; a wall on the one its holder does not stand in would keep that place shut for ever."""
    room = floor(".......",
                 ".######",
                 ".......")
    one = case("flute", room, {"cells": {"npc:1": [3, 0]}}, {"warp:0,1": (0, 1), "warp:6,0": (6, 0), "warp:6,2": (6, 2)}, {}, people=["npc:1"])
    left = close.widen([one])
    assert "blocked" not in one["layer"] and left and "a gap of" in left[0][2] and one["layer"]["cells"]["npc:1"] == [3, 0]


def test_bare_ground_a_wall_shuts_in_is_no_loss_but_a_thing_on_it_is():
    """Route 12: the wall on the rest of the gap leaves a corner nobody can walk to. The holder takes the cell the corner hangs on
    where something stands there."""
    room = floor("...",
                 "...",
                 "...") | {(1, 3)}
    ways = {"warp:0,1": (0, 1), "warp:2,1": (2, 1)}
    bare = case("flute", room, {"cells": {"npc:1": [1, 0]}}, ways, {}, people=["npc:1"])
    bare["ways"] = {"warp:0,1": {(0, 0), (0, 1), (0, 2)}, "warp:2,1": {(2, 0), (2, 1), (2, 2)}}
    assert close.widen([bare]) == [] and bare["layer"]["cells"]["npc:1"] == [1, 0] and [1, 2] in [b["cell"] for b in bare["layer"]["blocked"]]
    held = case("flute", room, {"cells": {"npc:1": [1, 0], "hidden:1,3": [1, 3]}}, ways, {}, people=["npc:1"])
    held["ways"] = bare["ways"]
    assert close.widen([held]) == [] and held["layer"]["cells"]["npc:1"] == [1, 2], "he stands where the item behind stays reached"


def test_ways_firered_never_joins_in_the_place_are_walled_apart_where_nothing_holds_them():
    """Route 16's west half: the upper lane and the lower one meet only through other places; Let's Go's ground joins them."""
    apart = case("cut", ROOM, {"cells": {}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, never={("warp:0,0", "warp:6,0")})
    assert close.widen([apart]) == []
    shut = {tuple(b["cell"]) for b in apart["layer"]["blocked"]}
    assert len(shut) == 2 or len(shut) == 3
    assert not close._flood(ROOM - shut, {(0, 0)}) & {(6, 0)} and {b["what"] for b in apart["layer"]["blocked"]} == {"wall"}
    joined = case("cut", ROOM, {"cells": {}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, never=set())
    assert close.widen([joined]) == [("town", "cut", "nothing of the layer holds it")]


def test_a_later_guard_s_line_lies_behind_the_earlier_one():
    """Route 23: with a badge missing the player walked on to the next guards' lines, which FireRed has beyond this one."""
    one = case("badge2", floor("......."), {"triggers": [{"events": ["trigger:5,0"], "cells": [[5, 0]]}], "cells": {"trigger:5,0": [5, 0], "trigger:2,0": [3, 0]}},
               {"the south join": (0, 0), "warp:6,0": (6, 0)}, {"trigger:2,0": ["warp:6,0"]}, lines={"trigger:5,0"})
    assert close.widen([one]) == []
    shut = {tuple(c) for line in one["layer"]["triggers"] for c in line["cells"]}
    assert not close._flood(floor(".......") - shut, {(0, 0)}) & {(3, 0)}


def test_a_cell_read_as_firered_s_wall_that_is_the_only_way_is_the_gate_s_not_a_wall():
    """Seafoam B3F: the plan's cell stands for one FireRed has shut, and it is the way on once the gate is open."""
    one = case("cardkey", floor("......."), {"gates": [{"cells": [[0, 9]], "model": None, "make": "barrier"}], "cells": {}},
               {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, gate="cardkey", fr_shut=lambda c: "wall")
    assert close.widen([one]) == [] and "blocked" not in one["layer"] and len(one["layer"]["gates"]) == 2


def test_a_widening_that_would_shut_what_firered_reaches_is_not_made():
    """Route 16 and Pewter: the wall went in and a thing FireRed reaches with the gate shut could be reached no more."""
    one = case("cut", floor(".......", "#####.#"), {"trees": [[5, 1]], "cells": {"npc:2": [5, 0]}, "walks": [{"actor": 2, "kind": "straight"}]},
               {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {"npc:2": ["warp:0,0"]})
    left = close.widen([one])
    assert one["layer"]["trees"] == [[5, 1]] and "blocked" not in one["layer"]
    assert any("FireRed reaches" in why for _, _, why in left)


def test_a_wall_keeps_together_what_firered_joins():
    """Route 12: the fewest cells would part the gate house's door from the north end too, which FireRed walks between."""
    open_ = floor(".#####.", ".#####.", ".......", ".......", ".......", ".......")
    south = {"s%d" % x: (x, 5) for x in range(7)}
    one = case("cut", open_, {"cells": {}}, dict(south, north=(0, 0), door=(6, 0)), {})
    top = {"north", "door"}
    one["connected"] = {w: (top if w in top else set(south)) for w in one["ways"]}
    one["never"] = {p for a in top for b in south for p in ((a, b), (b, a))}
    close.widen([one])
    shut = {tuple(b["cell"]) for b in one["layer"].get("blocked", [])}
    far = close._flood(open_ - shut, {(0, 0)}, ())
    assert (6, 0) in far and (3, 5) not in far


def test_a_walking_person_is_moved_with_his_walks():
    """Pewter's guide: he stands on the wrong side of the line and walks from where he stands."""
    walk = {"actor": 7, "kind": "turn", "ends": [{"from": [5, 0], "to": [0, 0]}]}
    short = {"actor": 7, "kind": "short", "ends": [{"from": [5, 0], "to": [5, 1]}]}
    one = case("cut", floor(".......", "....#.."), {"trees": [[3, 0]], "cells": {"npc:7": [5, 0]}, "walks": [walk, short]},
               {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {"npc:7": ["warp:0,0"]})
    assert close.widen([one]) == []
    cell = one["layer"]["cells"]["npc:7"]
    assert cell[0] <= 3 and cell != [5, 0]
    assert walk["ends"] == [{"from": cell, "to": [0, 0]}] and short["ends"] == [{"from": cell, "to": [cell[0], cell[1] + 1]}]


def test_another_guard_s_line_stays_on_the_side_firered_reaches_it_from():
    """Route 23: the badge walls put the lower guard's line behind them, and FireRed walks to it."""
    open_ = floor(".......", ".......")
    one = case("cut", open_, {"trees": [[2, 0]], "cells": {"trigger:9,9": [3, 0]}},
               {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {"trigger:9,9": ["warp:0,0"]})
    assert close.widen([one]) == []
    shut = {tuple(c) for c in one["layer"]["trees"]} | {tuple(b["cell"]) for b in one["layer"].get("blocked", [])}
    far = close._flood(open_ - shut, {(0, 0)}, ())
    assert (6, 0) not in far and (3, 0) in far


def test_a_guard_s_own_line_is_not_a_thing_the_widening_shuts():
    """Pewter, Saffron: the guard's line is where one is stopped, so every widening read as shutting it and none was made."""
    one = case("badge", floor("..."), {"cells": {"trigger:1,0": [1, 0]}, "triggers": [{"events": ["trigger:1,0"], "cells": [[1, 0]]}]},
               {"warp:0,0": (0, 0)}, {"trigger:1,0": ["warp:0,0"]})
    one["lines"] = {"trigger:1,0"}
    assert close._lost(one, one["layer"]) == set()


def test_a_kept_walk_goes_through_the_zone_s_own_doors():
    """Cerulean Cave: two ways joined only by the cave's own stairs."""
    open_ = floor("..#..")
    assert close._walk(open_, {(0, 0)}, {(4, 0)}, ()) == set()
    assert close._walk(open_, {(0, 0)}, {(4, 0)}, (), [((1, 0), (3, 0))]) == {(0, 0), (1, 0), (3, 0), (4, 0)}


def test_a_wall_out_of_doors_is_the_place_s_tree_on_land_and_rock_in_water():
    """Route 12: the second passage gets a standing wall of the place's own tree or rock."""
    layer = {"blocked": [{"cell": [0, 0], "what": "wall"}, {"cell": [1, 0], "what": "wall"}, {"cell": [2, 0], "what": "fence"}]}
    close.own_walls(layer, {"kind": "route", "cells": [".~."]})
    assert [b["what"] for b in layer["blocked"]] == ["tree", "rock", "fence"]
    inside = {"blocked": [{"cell": [0, 0], "what": "wall"}]}
    close.own_walls(inside, {"kind": "room", "cells": ["..."]})
    assert inside["blocked"][0]["what"] == "wall"


def test_one_pair_firered_never_joins_does_not_wall_two_sides():
    """Pewter: a door cell read as never joined made walls of the guide's line, and Route 3 was shut for good."""
    one = case("cut", floor("......."), {"trees": [[5, 0]], "cells": {}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0), "the east join": (4, 0)}, {})
    one["connected"] = {"warp:0,0": {"warp:0,0"}, "warp:6,0": {"warp:6,0", "the east join"}, "the east join": {"warp:6,0", "the east join"}}
    one["never"] = {("warp:0,0", "the east join"), ("the east join", "warp:0,0")}
    close.widen([one])
    assert not one["layer"].get("blocked")


def test_the_cell_a_moved_holder_stood_on_is_floor_again():
    """Route 16: the Snorlax moved aside, his old cell read as still shut, and the wall that closes his second passage was undone."""
    one = case("flute", floor("..#."), {"cells": {"npc:1": [0, 1], "hidden:3,0": [3, 0]}}, {"warp:0,0": (0, 0)}, {"hidden:3,0": ["warp:0,0"]})
    one["people"] = ["npc:1"]
    assert close._lost(one, one["layer"], {(2, 0)}) == set()


def test_what_is_hidden_under_a_holder_goes_where_he_goes():
    """Route 16: the LEFTOVERS lie under the Snorlax; left where he stood, the wall beside him was undone."""
    one = case("flute", floor(".......", "#####.#"), {"cells": {"npc:1": [5, 1], "hidden:5,1": [5, 1]}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)},
               {"hidden:5,1": ["warp:0,0"]})
    one["people"], one["under"] = ["npc:1"], {"hidden:5,1": "npc:1"}
    assert close.widen([one]) == []
    cells = one["layer"]["cells"]
    assert cells["hidden:5,1"] == cells["npc:1"] != [5, 1]


def test_the_case_names_what_is_hidden_under_a_holder():
    place = {"npcs": [{"local_id": 1, "at": [31, 13]}], "hidden_items": [{"at": [31, 13]}, {"at": [2, 2]}]}
    layer = {"cells": {"npc:1": [1, 1], "hidden:31,13": [2, 2], "hidden:2,2": [3, 3]}}
    assert close.underfoot(place, layer, ["npc:1"]) == {"hidden:31,13": "npc:1"}


def test_no_wall_is_laid_that_shuts_something_behind_it_for_good():
    """The rule for every wall: what is reached from a way of the place with all open is still reached once the wall stands."""
    one = case("cut", floor("...", "#.#"), {"cells": {"npc:9": [1, 1]}}, {"warp:0,0": (0, 0), "warp:2,0": (2, 0)}, {"npc:9": []})
    one["never"] = {("warp:0,0", "warp:2,0"), ("warp:2,0", "warp:0,0")}
    left = close.widen([one])
    assert not one["layer"].get("blocked")
    assert any("for good" in why for _, _, why in left)


def test_a_gate_widened_to_the_gap_stands_at_a_new_game_as_the_gate_does():
    """The widened cells stood open where FireRed's door is shut."""
    one = case("cardkey", ROOM, {"gates": [{"cells": [[3, 0]], "model": None, "make": "barrier", "shut": True}], "cells": {"npc:1": [1, 1]}},
               {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, gate="cardkey")
    close._holders(one)[1]([(3, 1)])
    assert [g["shut"] for g in one["layer"]["gates"]] == [True, True]


def test_a_gate_cell_that_shuts_nothing_is_no_door():
    """Silph Co: single CARD KEY cells laid in open floor stood as door leaves with no wall beside them; only a cell that parts something stays."""
    room = floor("...#...",
                 ".......",
                 "...#...")
    one = case("cardkey", room, {"cells": {}, "gates": [{"cells": [[3, 1], [5, 1]], "make": "shutter"}]}, {"warp:0,1": (0, 1), "warp:6,1": (6, 1)}, {}, gate="cardkey")
    close.prune(one, {(3, 1), (5, 1)})
    assert one["layer"]["gates"] == [{"cells": [[3, 1]], "make": "shutter"}]
    one = case("cardkey", room, {"cells": {}, "gates": [{"cells": [[5, 1]], "make": "shutter"}]}, {"warp:0,1": (0, 1), "warp:6,1": (6, 1)}, {}, gate="cardkey")
    close.prune(one, {(5, 1)})
    assert one["layer"]["gates"] == []


def test_a_door_takes_a_narrow_place_over_a_wide_one_of_fewer_cells():
    """Silph Co: a CARD KEY leaf in open floor beside a stood wall. A door is laid where the plan has walls beside it."""
    assert close.in_a_gap((2, 1), floor("#.#", "#.#", "#.#")) and close.in_a_gap((1, 1), floor("....", "#..#", "...."))
    assert not close.in_a_gap((3, 2), floor(*["........"] * 5))


def test_ways_firered_joins_through_a_gate_house_are_one_side():
    """Route 12: north and south meet only through the gate house, so Snorlax parts the west way alone; parting all three asked 11 cells of him."""
    road = floor("####...",
                 ".......",
                 ".......",
                 ".......",
                 "####...")
    ways = {"warp:5,0": (5, 0), "warp:5,4": (5, 4), "the west join": (0, 2)}
    one = case("flute", road, {"cells": {"npc:1": [1, 2]}}, ways, {}, people=["npc:1"],
               round={"warp:5,0": {"warp:5,4"}, "warp:5,4": {"warp:5,0"}})
    assert close.widen([one]) == []
    shut = {tuple(b["cell"]) for b in one["layer"]["blocked"]} | {tuple(one["layer"]["cells"]["npc:1"])}
    assert len(shut) == 3 and not close._flood(road - shut, {(0, 2)}) & {(5, 0), (5, 4)}
    assert close._flood(road - shut, {(5, 0)}) & {(5, 4)}


def test_a_gate_house_joins_the_two_doors_of_the_road():
    road = {"warps": [{"at": [1, 1], "map": "made_gate_1f", "to": [0, 0]}, {"at": [2, 9], "map": "made_gate_1f", "to": [2, 0]},
                      {"at": [8, 8], "map": "made_gate_1f", "to": [0, 2]}, {"at": [3, 3], "map": "made_house", "to": [0, 0]}]}
    # the house's top corridor joins the first two doors; a wall row parts it from the third (Route 16's house: two corridors)
    house = {"tiles": [[0] * 3] * 3, "cells": [0, 0, 0, 0x400, 0x400, 0x400, 0, 0, 0]}
    assert held.round_ways(road, {"made_gate_1f": house, "made_house": house}) == {"warp:1,1": {"warp:2,9"}, "warp:2,9": {"warp:1,1"}}


def test_no_wall_of_a_widened_gate_stands_where_a_door_is_walked_into_from():
    """Route 16: a widened gate's trees stood on the cell before a house door."""
    one = case("cut", ROOM, {"trees": [[3, 1]], "cells": {}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, steps={(3, 0)})
    assert close.widen([one]) == []
    assert (3, 0) not in {tuple(c) for c in one["layer"]["trees"]} | {tuple(b["cell"]) for b in one["layer"].get("blocked", [])}


def test_a_door_gate_widened_onto_open_floor_is_a_barrier_there_not_a_door_leaf():
    """Silph Co. 5F (31,7): a card door's leaf stood with floor on every side."""
    layer = {"gates": [{"cells": [[3, 0]], "model": None, "make": "shutter"}], "cells": {}}
    one = case("cardkey", ROOM, layer, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, gate="cardkey")
    room = floor(".......", ".......", ".......", ".......", ".......")
    one["floor"] = room
    one["ways"] = {"warp:0,2": {(0, 2)}, "warp:6,2": {(6, 2)}}
    one["connected"] = {w: {w} for w in one["ways"]}
    assert close.widen([one]) == []
    made = {tuple(c): g["make"] for g in layer["gates"][1:] for c in g["cells"]}
    assert made and all(make == "barrier" or close.in_a_gap(c, room) for c, make in made.items()), made


def test_a_thing_on_land_a_gate_moves_to_its_side_stays_on_land():
    """Route 12: a widened gate put a cut tree on the water, and it needed SURF."""
    one = case("cut", ROOM, {"trees": [[3, 1]], "cells": {"npc:2": [0, 1]}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)},
               {"npc:2": ["warp:6,0"]}, water={(4, 0), (4, 1), (4, 2)})
    assert close.widen([one]) == []
    at = tuple(one["layer"]["cells"]["npc:2"])
    assert at not in one["water"] and at[0] > 3, at


def test_a_thing_a_gate_moves_is_never_put_on_floor_ringed_by_ledges():
    """Celadon Gym: a widened cut gate moved a trainer onto a cell with a ledge on every side."""
    one = case("cut", ROOM, {"trees": [[3, 1]], "cells": {"npc:2": [0, 1]}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)},
               {"npc:2": ["warp:6,0"]}, ledges={(5, 1), (4, 0), (4, 2)}, water=set())
    assert close.widen([one]) == []
    at = tuple(one["layer"]["cells"]["npc:2"])
    beside = {(at[0] + dx, at[1] + dy) for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))} & ROOM
    shut = {tuple(c) for c in one["layer"]["trees"]}
    assert at not in one["ledges"] and beside - one["ledges"] - shut, at


def test_a_sign_no_floor_cell_of_its_side_can_take_hangs_on_the_wall_there():
    """Silph 11F: the card door's side is a small room, every cell of it taken: FireRed's sign beside it goes on a wall of that room."""
    layer = {"cells": {"warp:0,0": [0, 0], "npc:5": [1, 0], "sign:9,9": [3, 0], "warp:4,0": [4, 0]}, "gates": [{"cells": [[2, 0]]}]}
    one = case("cardkey", floor("....."), layer, {"warp:0,0": (0, 0), "warp:4,0": (4, 0)}, {"sign:9,9": ["warp:0,0"]}, gate="cardkey")
    one["walls"] = {(0, 1), (1, 1), (2, 1), (3, 1), (4, 1)}
    assert close.widen([one]) == [], "the sign has a wall beside its own side"
    x, y = one["layer"]["cells"]["sign:9,9"]
    assert y == 1 and x <= 1, "on the door's near side"


def test_what_firered_keeps_behind_smash_rocks_gets_a_spare_rock_before_it_and_rock_round_it():
    """Cerulean Cave 2F: the item no wall parts; a rock that holds no gap stands on one side of it, rock that stays on the others."""
    one = case("smash", floor(".......", ".......", "......."), {"cells": {"npc:1": [6, 2], "npc:2": [3, 1]}}, {"warp:0,0": (0, 0)}, {"npc:2": []}, people=["npc:1"])
    assert close.widen([one]) == []
    rock = tuple(one["layer"]["cells"]["npc:1"])
    shut = {tuple(b["cell"]) for b in one["layer"]["blocked"]}
    ring = {(2, 1), (4, 1), (3, 0), (3, 2)}
    assert rock in ring and ring - {rock} == shut and one["layer"]["cells"]["npc:2"] == [3, 1]
    assert not close._flood(floor(".......", ".......", ".......") - shut - {rock}, {(0, 0)}) & {(3, 1)}


def test_a_sign_firered_reads_from_both_sides_of_a_gate_hangs_where_both_sides_read_it():
    """Route 12: the sign beside the Snorlax is read from north and south; the walls round him must not leave it to one side."""
    ways = {"warp:0,1": (0, 1), "warp:6,1": (6, 1)}
    one = case("flute", ROOM, {"cells": {"npc:1": [3, 1], "sign:1,0": [1, 0]}}, ways, {"sign:1,0": list(ways)}, people=["npc:1"])
    assert close.widen([one]) == []
    shut = close._shut(one, one["layer"]) | {tuple(one["layer"]["cells"]["npc:1"])}
    sides = [close._flood(ROOM - shut, {at}) for at in ways.values()]
    assert not sides[0] & sides[1]
    assert all(close._touches(tuple(one["layer"]["cells"]["sign:1,0"]), side) for side in sides)


def test_a_sign_one_side_cannot_read_while_the_gate_stands_is_no_reason_to_leave_it_open():
    """Route 12's way is one Snorlax wide: the sign beside him is read from one side until he is woken."""
    ways = {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}
    one = case("flute", floor("......."), {"cells": {"npc:1": [3, 0], "sign:1,0": [1, 0]}}, ways, {"sign:1,0": list(ways)}, people=["npc:1"])
    assert close.widen([one]) == []
    shut = {tuple(one["layer"]["cells"]["npc:1"])}
    sides = [close._flood(floor(".......") - shut, {at}) for at in ways.values()]
    assert not sides[0] & sides[1] and any(close._touches(tuple(one["layer"]["cells"]["sign:1,0"]), side) for side in sides)


def test_a_gate_house_s_two_corridors_stay_two_though_the_way_through_one_is_checked():
    """Route 16: FireRed walls the upper corridor from the lower; Let's Go's one hall joins them, round the Snorlax on the road."""
    room = floor("......", "......", "......")
    ways = {"warp:0,0": (0, 0), "warp:5,0": (5, 0), "warp:0,2": (0, 2), "warp:5,2": (5, 2)}
    connected = {"warp:0,0": {"warp:0,0", "warp:5,0"}, "warp:5,0": {"warp:0,0", "warp:5,0"}, "warp:0,2": {"warp:0,2"}, "warp:5,2": {"warp:5,2"}}
    upper, lower = ["warp:0,0", "warp:5,0"], ["warp:0,2", "warp:5,2"]
    never = {(a, b) for a in upper for b in lower} | {(b, a) for a in upper for b in lower}
    one = case("bike", room, {"cells": {}, "triggers": [{"events": ["trigger:3,2"], "cells": [[3, 2]]}]}, ways, {}, connected, never=never, lines={"trigger:3,2"}, place="route16_gate_1f")
    one["layer"]["cells"]["trigger:3,2"] = [3, 2]
    close.widen([one])
    shut = {tuple(b["cell"]) for b in one["layer"]["blocked"]}
    walked = close._flood(room - shut, {(0, 0)})
    assert (5, 0) in walked and (0, 2) not in walked and (5, 2) not in walked


def test_a_ledge_hopped_one_way_does_not_open_the_way_back():
    """Cerulean: FireRed walks from the south to the north by the house and never back; the plan hopped down a ledge."""
    room = {(x, z) for x in (0, 1, 2) for z in (0, 2)}
    pads = [((0, 0), (0, 2)), ((1, 2), (1, 0))]  # the ledge down, the house's way up
    one = case("cut", room, {"trees": [[9, 9]], "cells": {}}, {"warp:2,0": (2, 0), "warp:2,2": (2, 2)}, {},
               connected={"warp:2,0": {"warp:2,0"}, "warp:2,2": {"warp:2,2", "warp:2,0"}}, pads=pads, ledges={(0, 1)})
    assert close.widen([one]) == []
    left = room - {tuple(b["cell"]) for b in one["layer"].get("blocked", [])}
    assert not close._walk(left, {(2, 0)}, {(2, 2)}, (), pads), "down the ledge is shut"
    assert close._walk(left, {(2, 2)}, {(2, 0)}, (), pads), "the way FireRed has stays"


def test_the_gate_leaves_the_walk_to_the_switch_that_opens_it():
    """A boulder switch is a step line FireRed reaches from one side. It lies down a passage off the way: the one cell that parts the two
    sides at the passage's mouth would shut the switch off too."""
    room = floor(".......",
                 "###.###",
                 "###.#.#")
    one = case("strength", room, {"gates": [{"cells": [[5, 2]], "model": None, "make": "rock_barrier"}], "cells": {"trigger:9,9": [3, 2]}},
               {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {"trigger:9,9": ["warp:6,0"]}, gate="strength")
    assert close.widen([one]) == []
    shut = {tuple(c) for g in one["layer"]["gates"] for c in g["cells"]}
    far = close._flood(room - shut, {(6, 0)})
    assert (3, 2) in far and (0, 0) not in far


def boulder_case(room, gate_at, ways, box, goal, landing, cells=None, connected=None):
    """A case as `close.keep_push` leaves it: one boulder on `box`, its switch on `goal`, pressed by one who comes down on `landing`."""
    gate = {"cells": [list(c) for c in gate_at], "model": None, "make": "rock_barrier", "opens": [{"var": 1, "op": "==", "value": 100}], "shut": True}
    walked, lain = boulders.trail(room - {tuple(c) for c in gate_at}, box, goal, landing)
    return case("strength", room, {"gates": [gate], "cells": dict(cells or {})}, ways, {}, connected, gate="strength",
                rocks={box}, doors=set(), switch=(goal, [landing]), keep=walked | lain | {landing, goal})


def pushed(one, room, box, goal, landing):
    shut = {tuple(c) for g in one["layer"]["gates"] for c in g["cells"]}
    assert goal in boulders.pushes(room - shut, box, [landing]), "the boulder is pushed onto its switch"
    return shut, close._flood(room - shut, {landing})


def test_a_push_is_kept_with_every_cell_walked_and_lain_on():
    room = floor(".......",
                 ".......",
                 ".......")
    walked, lain = boulders.trail(room, (2, 1), (5, 1), (0, 1))
    assert lain == {(2, 1), (3, 1), (4, 1), (5, 1)} and (1, 1) in walked
    assert boulders.trail(floor("#.#####"), (1, 0), (5, 0), (0, 0)) is None


def test_a_widened_gate_never_shuts_a_landing_in_away_from_its_switch():
    """Victory Road 2F: one comes down off the ladder onto a cell with one way on. The cell nearest the gate parts the two ways and leaves
    him there, the switch that opens it beyond it: the gate is set where the boulder is still pushed onto the switch."""
    room = floor(".......",
                 "#.#####")
    one = boulder_case(room, [(1, 1)], {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, (1, 0), (2, 0), (0, 0))
    assert close.widen([one]) == []
    _, far = pushed(one, room, (1, 0), (2, 0), (0, 0))
    assert (6, 0) not in far


def test_a_widened_gate_leaves_the_whole_push_in_a_passage_two_wide():
    """Victory Road 2F: the passage is two cells wide where the gate would grow, and neither cell alone shuts anything: the two together
    sealed the boulder and its switch away from the ladder one comes down."""
    room = floor(".......",
                 ".......",
                 "#.#####")
    one = boulder_case(room, [(1, 2)], {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, (1, 0), (2, 0), (0, 0))
    assert close.widen([one]) == []
    _, far = pushed(one, room, (1, 0), (2, 0), (0, 0))
    assert (6, 0) not in far


JOINED = {"near": {"near"}, "a": {"a", "b"}, "b": {"a", "b"}}


def test_the_near_side_between_two_far_parts_is_shut_from_both():
    """The only walk between the two far doors crosses the push's ground: it waits until the gate opens, and no walk is kept through."""
    room = floor("...........")
    one = boulder_case(room, [(2, 1), (8, 1)], {"near": (4, 0), "a": (0, 0), "b": (10, 0)}, (5, 0), (6, 0), (4, 0), connected=JOINED)
    assert close.widen_one(one) == []  # (`widen` tries today's parting first; this is the one with the push kept)
    shut, _ = pushed(one, room, (5, 0), (6, 0), (4, 0))
    assert shut - {(2, 1), (8, 1)} == {(2, 0), (8, 0)}


def test_a_cut_that_falls_back_takes_none_of_the_push_s_ground():
    room = floor("...........")
    one = boulder_case(room, [(2, 1), (8, 1)], {"near": (4, 0), "a": (0, 0), "b": (10, 0)}, (5, 0), (6, 0), (4, 0), cells={"sign:9,9": [2, 0]},
                       connected=JOINED)
    keep = set(one["keep"])
    close.widen_one(one)
    shut = {tuple(c) for g in one["layer"]["gates"] for c in g["cells"]} - {(2, 1), (8, 1)}
    assert shut and not shut & keep


def test_what_a_current_keeps_apart_is_shut_until_the_current_stops():
    """Seafoam's lower floor: Let's Go's water is still there, FireRed's current keeps the item from the far stairs until the boulders fall."""
    one = case("strength", ROOM, {"cells": {"hidden:9,9": [1, 1]}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {"hidden:9,9": ["warp:0,0"]},
               never={("warp:0,0", "warp:6,0"), ("warp:6,0", "warp:0,0")}, stops=0x2D2, gate="strength")
    assert close.widen([one]) == []
    (gate,) = one["layer"]["gates"]
    assert gate["opens"] == [{"flag": 0x2D2, "set": True}] and gate["shut"] and not one["layer"].get("blocked")
    shut = {tuple(c) for c in gate["cells"]}
    assert (1, 1) not in close._flood(ROOM - shut, {(6, 0)})


def test_a_ball_on_a_rock_out_at_sea_is_left_on_it():
    """Route 12's TM ball: no floor beside its rock, so it was carried off to a shut cell on land, the far side of the Snorlax."""
    room = floor(".......",
                 ".......",
                 "...#...",
                 "...#...")
    water = {(8, y) for y in range(4)} | {(9, 0), (9, 2), (9, 3), (10, 1), (10, 0)}
    one = case("cut", room, {"trees": [[3, 0]], "cells": {"npc:2": [9, 1]}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {"npc:2": []},
               water=water, walls={(7, 1), (3, 2), (3, 3)})
    assert close.widen([one]) == []
    assert one["layer"]["cells"]["npc:2"] == [9, 1]


def town():
    """Cerulean's shape: the town's ground (west, north, a door) over the outside (east, south) with a ledge down and open ground past its end."""
    room = floor(*["." * 9] * 7) - {(x, 3) for x in range(3)}
    ledge = {(x, 3) for x in range(3)}
    hops = [((x, 2), (x, 4)) for x in range(3)]
    town_, out = ["the west join", "the north join", "warp:4,1"], ["the east join", "the south join"]
    ways = {"the west join": (0, 1), "the north join": (4, 0), "warp:4,1": (4, 1), "the east join": (8, 5), "the south join": (4, 6)}
    connected = {w: set(town_) | set(out) for w in town_}
    connected.update({w: set(out) for w in out})
    own = {c: set(town_) if c[1] < 3 else set(out) for c in room}
    one = case("cut", room, {"trees": [], "cells": {}}, ways, {}, connected, pads=hops, ledges=ledge, own=own,
               fr_shut=lambda c: "tree" if c[1] == 3 else None, never={(a, b) for a in out for b in town_})
    return one, room, town_, out, ways, hops


def test_two_sides_whose_walks_cross_open_ground_are_still_parted():
    one, room, town_, out, ways, hops = town()
    assert close.widen([one]) == []
    shut = {tuple(c) for c in one["layer"]["trees"]} | {tuple(b["cell"]) for b in one["layer"].get("blocked", [])}
    open_ = room - shut
    for a in out:
        for b in town_:
            assert ways[b] not in close._flood(open_, {ways[a]}, hops), (a, b)
    for side in (town_, out):
        for a in side:
            assert all(ways[b] in close._flood(open_, {ways[a]}) for b in side), a
    assert ways["the east join"] in close._flood(open_, {ways["the west join"]}, hops), "by the hop"
    assert len(shut) <= 9, shut


def test_a_hop_firered_has_keeps_its_landing():
    """The only ground walk down is the hop: a door FireRed never walks from must not shut the landings of the hop FireRed has."""
    room = {(x, y) for x in range(4) for y in (0, 2, 3)}
    hops = [((x, 0), (x, 2)) for x in (1, 2, 3)]
    ways = {"the north join": (0, 0), "warp:3,0": (3, 0), "the south join": (0, 2)}
    one = case("cut", room, {"trees": [], "cells": {}}, ways, {}, pads=hops, ledges={(x, 1) for x in (1, 2, 3)},
               connected={"the north join": {"the north join", "the south join"}, "warp:3,0": {"warp:3,0"}, "the south join": {"the south join"}},
               own={c: {"the north join", "warp:3,0"} if c[1] == 0 else {"the south join"} for c in room})
    assert close._one_way(one)["floor"] == room


def test_a_door_no_join_lists_shuts_no_landing_of_the_zones_own_ledge():
    """Viridian: a door is in no join's list, so seven landings of the plan's ledge on the way to one were shut."""
    room = {(x, y) for x in range(4) for y in (0, 2, 3)}
    drops = [((x, 0), (x, 2)) for x in range(4)]
    one = case("cut", room, {"trees": [], "cells": {}}, {"the north join": (0, 0), "warp:3,3": (3, 3)}, {}, pads=drops, ledges={(x, 1) for x in range(4)},
               connected={"the north join": {"the north join"}, "warp:3,3": {"warp:3,3", "the north join"}})
    assert close._one_way(one)["floor"] == room
    assert not one["layer"].get("blocked")
    doors = dict(one, layer={"trees": [], "cells": {}}, ways={"warp:0,0": {(0, 0)}, "warp:3,3": {(3, 3)}},      # two doors that walk to the same town
                 connected={"warp:0,0": {"warp:0,0", "the north join"}, "warp:3,3": {"warp:3,3", "the north join"}})
    assert close._one_way(doors)["floor"] == room


def test_nobody_stands_in_a_rooms_only_way_to_a_thing_the_player_uses():
    """Cinnabar Gym: a scientist was laid in the one-wide way to his own quiz machine: three machines could never be used."""
    ground = {(x, 1) for x in range(7)} | {(2, 0), (2, 2)}
    place = {"tiles": [[0] * 7 for _ in range(3)], "cells": [0] * 21, "npcs": [{"local_id": 1, "at": [3, 2], "graphics": "OBJ_EVENT_GFX_SCIENTIST"}]}
    layer = {"cells": {"warp:0,1": [0, 1], "sign:6,1": [6, 1], "npc:1": [3, 1]}}
    close.clear_used(layer, place, ground)
    moved = tuple(layer["cells"]["npc:1"])
    assert moved in ground and moved != (3, 1)
    assert (5, 1) in close._flood(ground - {moved}, {(0, 1)}), "the player walks to it"


def test_in_a_corridor_one_wide_the_one_who_shuts_the_machine_stands_in_a_niche():
    """Cinnabar Gym's fourth machine: no floor cell beside the corridor, so the scientist stands in the wall beside it."""
    ground = {(x, 1) for x in range(7)}
    place = {"tiles": [[0] * 7 for _ in range(3)], "cells": [0] * 21, "npcs": [{"local_id": 1, "at": [3, 2], "graphics": "OBJ_EVENT_GFX_SCIENTIST"}]}
    layer = {"cells": {"warp:0,1": [0, 1], "sign:6,1": [6, 1], "npc:1": [3, 1]}}
    close.clear_used(layer, place, ground, walls={(3, 0), (3, 2)})
    assert tuple(layer["cells"]["npc:1"]) in {(3, 0), (3, 2)} and layer["open"] == [layer["cells"]["npc:1"]]


def test_a_side_is_only_what_firered_joins_both_ways():
    room = floor(".......", ".......", ".......") - {(3, 0)}
    one = case("cut", room, {"trees": [], "cells": {}}, {"the west join": (0, 0), "the east join": (6, 0)}, {},
               connected={"the west join": {"the west join", "the east join"}, "the east join": {"the east join"}},
               pads=[((2, 0), (4, 0))], ledges={(3, 0)}, never={("the east join", "the west join")},
               own={c: {"the west join"} if c[0] < 4 else {"the east join"} for c in room})
    assert close.widen([one]) == []
    shut = {tuple(c) for c in one["layer"]["trees"]} | {tuple(b["cell"]) for b in one["layer"].get("blocked", [])}
    assert (6, 0) not in close._flood(room - shut, {(0, 0)}), "not by the ground"
    assert (6, 0) in close._flood(room - shut, {(0, 0)}, [((2, 0), (4, 0))]), "by the hop"


def test_where_a_made_ledge_gives_the_one_way_hop_the_ground_beside_it_is_parted():
    """Cerulean: FireRed gets from the east to the town by a ledge and never back; the made ledge is there, the ground beside it is not shut."""
    room = floor(".......",
                 ".......",
                 ".......") - {(3, 0)}
    one = case("cut", room, {"trees": [], "cells": {}}, {"the west join": (0, 0), "the east join": (6, 0)}, {},
               connected={"the west join": {"the west join", "the east join"}, "the east join": {"the east join"}}, hops=[((2, 0), (4, 0))],
               never={("the east join", "the west join")})
    assert close.widen([one]) == []
    shut = {tuple(c) for c in one["layer"]["trees"]} | {tuple(b["cell"]) for b in one["layer"].get("blocked", [])}
    assert (6, 0) not in close._flood(room - shut, {(0, 0)}), "not by the ground"
    assert (6, 0) in close._flood(room - shut, {(0, 0)}, [((2, 0), (4, 0))]), "by the hop"
    assert (0, 0) not in close._flood(room - shut, {(6, 0)}, [((2, 0), (4, 0))])


def test_the_side_that_may_hop_is_cut_on_the_ground_only():
    """Cerulean: the cut of the side FireRed hops from was asked to stop that very hop, an edge no wall takes, so it found no cells."""
    room = floor(".......",
                 ".......",
                 ".......") - {(3, 0)}
    one = case("cut", room, {"trees": [], "cells": {}}, {"the west join": (0, 0), "the east join": (6, 0)}, {},
               connected={"the west join": {"the west join", "the east join"}, "the east join": {"the east join"}}, hops=[((2, 0), (4, 0))],
               pads=[((2, 0), (4, 0))], never={("the east join", "the west join")})
    assert close.widen_one(one) == []


def test_the_ring_round_a_person_leaves_out_the_cell_another_stands_on():
    """Route 12: the camper is shut behind the gate; the one standing beside him needs no tree and no cell of his is a way to the camper."""
    room = floor(".......", ".......", ".......")
    one = case("cut", room, {"trees": [[1, 0]], "cells": {"npc:1": [3, 1], "npc:2": [3, 0]}}, {"warp:3,2": (3, 2)}, {"npc:2": []}, fixed={(3, 1)})
    assert close.widen([one]) == []
    shut = {tuple(c) for c in one["layer"]["trees"]} | {tuple(b["cell"]) for b in one["layer"].get("blocked", [])}
    assert not close._touches((3, 0), close._flood(room - shut - {(3, 1)}, {(3, 2)}))


def test_two_things_behind_smash_rocks_do_not_share_one_spare_rock():
    """Cerulean Cave 2F: three items ringed, each taking the same spare rock: only the last kept it, the others' rings stood open there."""
    room = floor(*["..........."] * 5)
    for spares in (["npc:1", "npc:3"],):
        cells = {r: [10, i] for i, r in enumerate(spares)}
        cells.update({"npc:2": [3, 2], "npc:4": [7, 2]})
        one = case("smash", room, {"cells": cells}, {"warp:0,0": (0, 0)}, {"npc:2": [], "npc:4": []}, people=spares)
        assert close.widen([one]) == []
        shut = {tuple(b["cell"]) for b in one["layer"]["blocked"]} | {tuple(one["layer"]["cells"][r]) for r in spares}
        assert not close._flood(room - shut, {(0, 0)}) & {(3, 2), (7, 2)}, spares


def test_a_barrier_narrower_than_the_made_floor_keeps_the_cell_beside_who_stands_in_the_gap():
    """Victory Road's shape: two trainers who never leave stand in the made floor, wider than FireRed's barrier. The cell beside one of
    them that takes the rest of the gap is a door only if he counts as the wall he is."""
    room = floor("....",
                 "....",
                 "#..#",
                 "#...",
                 "...#")
    gate = {"cells": [[3, 3]], "model": None, "make": "rock_barrier", "opens": [{"var": 1, "op": "==", "value": 100}], "shut": True}
    one = case("strength", room, {"gates": [gate], "cells": {"npc:1": [0, 1], "npc:2": [1, 3], "hidden:2,2": [2, 2]}},
               {"warp:0,0": (0, 0), "warp:2,4": (2, 4)}, {"npc:1": ["warp:0,0"], "npc:2": ["warp:2,4"], "hidden:2,2": ["warp:0,0"]},
               gate="strength", fixed={(0, 1), (1, 3)})
    assert close.widen([one]) == []
    gates = one["layer"]["gates"]
    shut = {tuple(c) for g in gates for c in g["cells"]}
    assert all(g["opens"] == gate["opens"] for g in gates)
    assert (2, 4) not in close._flood(room - shut - {(0, 1), (1, 3)}, {(0, 0)})


def test_a_guard_who_goes_with_the_beat_stands_on_the_doorstep_he_shuts():
    """Saffron's grunts: each stands before a door. Kept off the doorsteps, the three doors wanted fifteen cells for three people."""
    street = floor(*["." * 17] * 4)
    doors = [(2, 0), (8, 0), (14, 0)]
    ways = {"warp:%d,0" % x: (x, y) for x, y in doors}
    ways["the south join"] = (8, 3)
    one = case("silph", street, {"cells": {"npc:%d" % (i + 1): [5 + i, 0] for i in range(3)}}, ways, {}, people=["npc:1", "npc:2", "npc:3"],
               steps={(x, 1) for x, _ in doors})
    one["ways"]["the south join"] = {(x, 3) for x in range(17)}  # the street's whole edge
    assert close.widen([one]) == []
    stood = sorted(tuple(one["layer"]["cells"]["npc:%d" % n]) for n in (1, 2, 3))
    assert stood == [(2, 1), (8, 1), (14, 1)] and not {tuple(b["cell"]) for b in one["layer"]["blocked"]} & set(stood)


def test_the_one_cell_between_a_trainer_who_never_leaves_and_a_switch_is_the_door():
    """Victory Road: a trainer stands right behind the boulder's switch, each walked to from its own end, one cell between them. A switch
    is no person to ring round, the trainer is still a thing to reach, and the door beside him shuts something."""
    lane = floor(".......", "######.")
    gate = {"cells": [[6, 1]], "model": None, "make": "rock_barrier"}
    one = case("strength", lane, {"gates": [gate], "cells": {"npc:2": [2, 0], "trigger:4,0": [4, 0]}},
               {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {"npc:2": ["warp:0,0"], "trigger:4,0": ["warp:6,0"]},
               gate="strength", fixed={(2, 0)})
    assert close.widen([one]) == []
    shut = {tuple(c) for g in one["layer"]["gates"] for c in g["cells"]}
    assert (3, 0) in shut and not close._touches((2, 0), close._flood(lane - shut - {(2, 0)}, {(6, 0)}))


def test_two_joins_that_touch_on_the_plan_are_parted_on_their_seam():
    """Cerulean: two of FireRed's north joins lie side by side on the made edge, a wall of FireRed's between them. A guard elsewhere
    holds the same gate: the seam is walled, not given to him to stand in."""
    edge = floor("......", ".#..##")
    one = case("flute", edge, {"cells": {"npc:1": [0, 1]}}, {"the north join 1": (0, 0), "the north join 4": (5, 0)}, {}, people=["npc:1"])
    one["ways"] = {"the north join 1": {(0, 0), (1, 0), (2, 0)}, "the north join 4": {(3, 0), (4, 0), (5, 0)}}
    assert close.widen([one]) == []
    shut = {tuple(b["cell"]) for b in one["layer"]["blocked"]} | {tuple(one["layer"]["cells"]["npc:1"])}
    assert not close._flood(edge - shut, {(0, 0)}) & {(5, 0)} and one["layer"]["cells"]["npc:1"] == [0, 1]


def test_one_a_row_says_stays_is_back_on_his_cell():
    """Cerulean: the widening took the grunt out of his back yard and stood the policeman before the door for good."""
    layers = [{"zone": "z", "cells": {"npc:1": [3, 3], "npc:2": [3, 4], "npc:3": [1, 1]}}]
    table = SimpleNamespace(files={"z": {"rows": [{"event": "npc:1", "cell": [4, 3], "stays": True}, {"event": "npc:2", "cell": [8, 1], "stays": True},
                                                  {"event": "npc:3", "cell": [9, 9]}, {"event": "npc:4", "cell": [0, 0], "stays": True}]}})
    close.keep_rowed(layers, table)
    assert layers[0]["cells"] == {"npc:1": [4, 3], "npc:2": [8, 1], "npc:3": [1, 1]}


def test_a_person_moved_to_his_side_never_takes_the_cell_that_shuts_the_road():
    """Route 12's bridge is two wide: a fisher and a man laid on it by their gates' widening shut the road south once the SNORLAX was gone."""
    bridge = floor("..",
                   "..",
                   "..")
    ways = {"the north join": {(0, 0), (1, 0)}, "the south join": {(0, 2), (1, 2)}}
    assert not close.shuts_a_way(bridge, ways, (0, 1)), "one of the two cells stays free"
    assert close.shuts_a_way(bridge - {(0, 1)}, ways, (1, 1)), "the second one stood shuts the road"


def test_a_sleeper_lies_where_let_s_go_has_him_and_what_shut_round_him_opens_with_him():
    """Route 12: FireRed's trees stood north and south of the Snorlax's cell and pushed him a cell east, half over the water. He takes Let's Go's
    cell, he shuts the bridge's end himself till the flute: the trees, and his old cell, are a gate with no piece until his flag."""
    layer = {"cells": {"npc:5": [15, 71], "hidden:14,70": [15, 71]}, "blocked": [{"cell": [14, 70], "what": "tree"}, {"cell": [14, 72], "what": "tree"}, {"cell": [3, 3], "what": "tree"}]}
    place = {"npcs": [{"local_id": 5, "graphics": "OBJ_EVENT_GFX_SNORLAX", "flag": "FLAG_HIDE_ROUTE_12_SNORLAX"}]}
    zone = {"spots": [{"kind": "person", "cell": [14, 71], "pose": "sleep01"}]}
    close.sleeper(layer, place, zone)
    assert layer["cells"] == {"npc:5": [14, 71], "hidden:14,70": [14, 71]}
    assert layer["blocked"] == [{"cell": [3, 3], "what": "tree"}]
    assert layer["gates"] == [{"cells": [[14, 70], [14, 72], [15, 71]], "model": None, "make": "none", "opens": [{"flag": 0x54, "set": True}], "shut": True}]


def test_a_sleeper_with_no_spot_of_let_s_go_s_stands_as_he_did():
    layer = {"cells": {"npc:1": [10, 13]}, "blocked": [{"cell": [10, 12], "what": "tree"}]}
    close.sleeper(layer, {"npcs": [{"local_id": 1, "graphics": "OBJ_EVENT_GFX_SNORLAX", "flag": "FLAG_HIDE_ROUTE_16_SNORLAX"}]}, {"spots": []})
    assert layer == {"cells": {"npc:1": [10, 13]}, "blocked": [{"cell": [10, 12], "what": "tree"}]}


def test_two_who_hold_a_way_one_cell_wide_never_stand_on_one_cell():
    """Saffron City: eight Rockets hold a way narrower than they are; one was given the cell another already stood on."""
    room = floor("....#..",
                 ".......",
                 "....#..")
    one = case("flute", room, {"cells": {"npc:1": [2, 1], "npc:2": [4, 1]}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, people=["npc:1", "npc:2"])
    assert close.widen([one]) == []
    cells = one["layer"]["cells"]
    assert cells["npc:1"] != cells["npc:2"] and [4, 1] in cells.values()


def test_a_door_is_not_parted_on_a_cell_a_trainer_watches():
    """Silph 5F, 6F and 9F: a cell that stopped the way lay right before a standing trainer, who then saw nobody until the door opened."""
    one = case("cardkey", ROOM, {"gates": [{"cells": [[3, 0]], "model": None, "make": "barrier"}], "cells": {}},
               {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, gate="cardkey", watched={(3, 1), (3, 2)})
    assert close.widen([one]) == []
    shut = {tuple(c) for g in one["layer"]["gates"] for c in g["cells"]}
    assert not close._flood(ROOM - shut, {(0, 0)}) & {(6, 0)} and not shut & {(3, 1), (3, 2)}, shut


def test_the_cells_a_trainer_watches_run_as_far_as_firered_s_floor_lets_him_see():
    import checks
    place = {"tiles": [[0] * 5], "cells": [0, 0, 0, 1 << 10, 0],
             "npcs": [{"local_id": 1, "at": [0, 0], "movement": "MOVEMENT_TYPE_FACE_RIGHT", "trainer_sight": 4}]}
    assert checks.watched(place, {"npc:1": [7, 5]}) == {(8, 5), (9, 5)}


def test_a_trainer_a_late_wall_blinds_goes_to_floor_he_sees_and_a_holder_stays():
    fr = {"id": "made", "tiles": [[0] * 5] * 4, "cells": [0] * 20,
          "npcs": [{"local_id": 1, "at": [2, 0], "movement": "MOVEMENT_TYPE_FACE_DOWN", "trainer_sight": "2", "graphics": "OBJ_EVENT_GFX_BOY"}]}
    zone = {"cells": ["....."] * 4}
    layer = {"cells": {"npc:1": [2, 0]}, "blocked": [{"cell": [2, 1], "what": "wall"}]}
    close.seen_again(layer, fr, zone, {"npc:1"})
    assert layer["cells"]["npc:1"] == [2, 0]
    close.seen_again(layer, fr, zone)
    x, y = layer["cells"]["npc:1"]
    assert (x, y) != (2, 0) and (x, y + 1) != (2, 1)


def test_a_trainer_turned_into_a_late_wall_is_turned_to_floor_firered_has():
    """Silph 9F Grunt2, 11F Grunt1 (Fixer 4, 12-25): the layer's face said west, into a wall, where FireRed's way is open."""
    fr = {"id": "made", "tiles": [[0] * 5] * 4, "cells": [0] * 20,
          "npcs": [{"local_id": 1, "at": [2, 0], "movement": "MOVEMENT_TYPE_FACE_DOWN", "trainer_sight": "2", "graphics": "OBJ_EVENT_GFX_BOY"}]}
    zone = {"cells": ["....."] * 4, "spots": [{"id": "s", "cell": [2, 0], "facing": "west"}]}
    for layer in ({"cells": {"npc:1": [2, 0]}, "faces": {"npc:1": "west"}, "blocked": [{"cell": [1, 0], "what": "wall"}]},
                  {"cells": {"npc:1": [2, 0]}, "spots": {"npc:1": "s"}, "blocked": [{"cell": [1, 0], "what": "wall"}]}):
        close.seen_again(layer, fr, zone)
        assert layer["cells"]["npc:1"] == [2, 0] and layer["faces"] == {"npc:1": "south"}
    open_ = {"cells": {"npc:1": [2, 0]}, "faces": {"npc:1": "west"}}
    close.seen_again(open_, fr, zone)
    assert open_["faces"] == {"npc:1": "west"}, "a turn that sees floor stands"


def test_a_trainer_turned_onto_somebody_is_turned_to_floor():
    """S.S. Anne's Lamar (12-25): turned south, onto the trainer below, with floor to the side FireRed's way has."""
    fr = {"id": "made", "tiles": [[0] * 5] * 4, "cells": [0] * 20,
          "npcs": [{"local_id": 1, "at": [2, 1], "movement": "MOVEMENT_TYPE_FACE_RIGHT", "trainer_sight": "2", "graphics": "OBJ_EVENT_GFX_BOY"}]}
    zone = {"cells": ["....."] * 4, "spots": []}
    layer = {"cells": {"npc:1": [2, 1], "npc:2": [2, 2]}, "faces": {"npc:1": "south"}}
    close.seen_again(layer, fr, zone)
    assert layer["faces"] == {"npc:1": "east"} and layer["cells"]["npc:1"] == [2, 1]


def test_an_item_ball_on_the_only_floor_before_a_trainer_rolls_aside():
    """Route 12's Justin (12-25): water and walls round him, and a ball on the one cell he looks at."""
    fr = {"id": "made", "tiles": [[0] * 5] * 5, "cells": [0] * 25,
          "npcs": [{"local_id": 1, "at": [2, 0], "movement": "MOVEMENT_TYPE_FACE_DOWN", "trainer_sight": "2", "graphics": "OBJ_EVENT_GFX_BOY"},
                   {"local_id": 2, "at": [0, 4], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"}]}
    zone = {"cells": ["##.##", "##.##", ".....", ".....", "....."], "spots": []}
    layer = {"cells": {"npc:1": [2, 0], "npc:2": [2, 1]}}
    close.seen_again(layer, fr, zone)
    ball = tuple(layer["cells"]["npc:2"])
    assert ball != (2, 1) and layer["cells"]["npc:1"] == [2, 0]


def test_a_swimmer_put_on_land_goes_to_water_with_water_before_him():
    """Cerulean Gym's Luis (12-25): Let's Go's pool is a channel, and FireRed's facing looks at its side."""
    tiles = [[0] * 5] * 4
    fr = {"id": "made", "tiles": tiles, "cells": [0] * 20, "terrains": [2] * 20,
          "npcs": [{"local_id": 1, "at": [1, 1], "movement": "MOVEMENT_TYPE_FACE_LEFT", "trainer_sight": "1", "graphics": "OBJ_EVENT_GFX_SWIMMER_M_WATER"}]}
    zone = {"cells": [".....", "..~..", "..~..", "....."], "spots": []}
    layer = {"cells": {"npc:1": [4, 3]}}
    close.seen_again(layer, fr, zone)
    assert layer["cells"]["npc:1"] in ([2, 1], [2, 2]) and layer["faces"]["npc:1"] == ("south" if layer["cells"]["npc:1"] == [2, 1] else "north")


def test_nobody_stands_in_a_shut_door_s_own_cells():
    """The hideout's lift key Rocket (12-25): laid on a door's spot, the shutter over him."""
    fr = {"id": "made", "tiles": [[0] * 5] * 5, "cells": [0] * 25,
          "npcs": [{"local_id": 3, "at": [4, 0], "movement": "MOVEMENT_TYPE_FACE_DOWN", "trainer_sight": "1", "graphics": "OBJ_EVENT_GFX_ROCKET_M"}]}
    zone = {"cells": ["#...#", "#...#", ".....", ".....", "....."], "spots": []}
    layer = {"cells": {"npc:3": [2, 1], "warp:2,4": [2, 4]}, "gates": [{"cells": [[1, 1], [2, 1], [3, 1]], "make": "shutter", "shut": True, "opens": []}]}
    close.seen_again(layer, fr, zone)
    assert layer["cells"]["npc:3"] == [2, 2]


def test_one_moved_out_of_a_way_is_never_put_into_furniture():
    """The Game Corner's players and Silph Co.'s workers (12-25): the nearest cell that shut nothing was a machine's or a shelf's."""
    ground = {(x, 1) for x in range(7)} | {(2, 0), (2, 2)}
    place = {"tiles": [[0] * 7 for _ in range(3)], "cells": [0] * 21, "npcs": [{"local_id": 1, "at": [3, 2], "graphics": "OBJ_EVENT_GFX_SCIENTIST"}]}
    layer = {"cells": {"warp:0,1": [0, 1], "sign:6,1": [6, 1], "npc:1": [3, 1]}}
    free = {k: list(v) for k, v in layer["cells"].items()}
    close.clear_used({"cells": free}, place, ground)
    shelf = tuple(free["npc:1"])
    close.clear_used(layer, place, ground, under={shelf})
    moved = tuple(layer["cells"]["npc:1"])
    assert moved != shelf and moved != (3, 1) and moved in ground


def test_a_line_walked_round_by_water_is_sealed_on_the_water_not_on_land_far_off():
    """Vermilion (12-25): the one land cell far west where one starts to surf took the ticket check, with no sailor in sight."""
    # one way round the line: a land cell far from it, one wide, then water three wide
    water = {(x, 3) for x in range(3)}
    floor = {(1, 0), (1, 1), (1, 4)} | {(x, 2) for x in range(3)} | water
    leak = {"floor": floor | {(20, 0)}, "shut": {(20, 0)}, "line": "trigger:9,9", "sources": {(1, 0)}, "sinks": {(1, 4)}}
    layer = lambda: {"cells": {"trigger:9,9": [20, 0]}, "triggers": []}
    assert set(close.seal(dict(leak, layer=layer()), water)) <= water
    assert close.seal(dict(leak, layer=layer())) == [(1, 1)], "with no water known, the first narrow place"


def test_one_the_gate_puts_across_is_never_put_into_furniture():
    """Silph Co. 5F and 7F (12-25): the worker was carried onto a shelf, the Rocket onto a chair."""
    cells = lambda **more: case("cut", floor("......."), {"trees": [[3, 0]], "cells": {"npc:2": [5, 0]}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)},
                                {"npc:2": ["warp:0,0"]}, **more)
    one = cells()
    close.widen([one])
    shelf = tuple(one["layer"]["cells"]["npc:2"])
    two = cells(furnished={shelf})
    close.widen([two])
    assert tuple(two["layer"]["cells"]["npc:2"]) not in (shelf, (5, 0)) and two["layer"]["cells"]["npc:2"][0] < 3


def test_a_story_line_takes_no_cell_where_a_cut_tree_already_parts_the_ways():
    """Vermilion (12-25): the yard behind the Gym's tree got a second ticket check of its own."""
    room = floor(".......",
                 "###.###",
                 ".......")
    ticket = lambda **more: case("ticket", room, {"cells": {"trigger:1,0": [6, 0]}, "triggers": []}, {"warp:0,0": (0, 0), "warp:0,2": (0, 2)}, {},
                                 lines={"trigger:1,0"}, **more)
    assert (3, 1) not in close._trees_stand(ticket(cut_trees={(3, 1)}))["floor"]
    one = ticket(cut_trees={(3, 1)})
    close.widen([one])
    assert one["layer"]["triggers"] == []
    two = ticket()
    close.widen([two])
    assert two["layer"]["triggers"], "with no tree the line has to part them"


def test_a_story_line_rings_no_hidden_item_with_cells_of_its_own():
    """Route 23 (12-25): three of the Soul Badge guard's cells shut a hidden item into a pocket with no guard by it."""
    room = floor(".........",
                 ".........",
                 ".........")
    one = case("badge5", room, {"cells": {"trigger:4,0": [4, 0], "hidden:1,2": [7, 2]}, "triggers": []}, {"warp:0,0": (0, 0), "warp:8,0": (8, 0)},
               {"hidden:1,2": ["warp:0,0"]}, lines={"trigger:4,0"})
    close.widen([one])
    cells = {tuple(c) for t in one["layer"]["triggers"] for c in t["cells"]}
    at = tuple(one["layer"]["cells"]["hidden:1,2"])
    assert at[0] < min(x for x, _ in cells) and not all((at[0] + dx, at[1] + dy) in cells or (at[0] + dx, at[1] + dy) not in room for dx, dy in close.STEPS)


def test_a_story_line_takes_the_made_way_s_whole_width_and_nothing_more():
    """FireRed's way is one cell, the made way two: the line covers both, each needed, and no cell beside them."""
    room = floor("...###...",
                 ".........",
                 ".........",
                 "...###...")
    room = {c for c in room if not (3 <= c[0] <= 5 and c[1] in (0, 3))}
    one = case("badge5", room, {"cells": {"trigger:4,1": [4, 1]}, "triggers": []}, {"warp:0,1": (0, 1), "warp:8,1": (8, 1)}, {}, lines={"trigger:4,1"})
    close.widen([one])
    cells = {tuple(c) for t in one["layer"]["triggers"] for c in t["cells"]} | {(4, 1)}
    assert len(cells) == 2 and len({x for x, _ in cells}) == 1 and {z for _, z in cells} == {1, 2}


def test_a_bridge_s_line_and_a_diagonal_barrier_lose_no_cell_to_a_later_step():
    """Route 24 and Cerulean (12-25), in made-up shape: each cell of them is needed on foot, and both stay as they are."""
    # a barrier stepping down corner to corner, wall to wall: no four-way step passes it, and every cell of it opens a way
    room = floor("......", "......", "......", "......", "......", "......", "......")
    stair = [(i, i + 1) for i in range(6)]
    one = case("ticket", room, {"cells": {}, "gates": [{"cells": [list(c) for c in stair], "shut": True}]}, {"warp:5,0": (5, 0), "warp:0,6": (0, 6)}, {})
    assert not close._walk(room - set(stair), {(5, 0)}, {(0, 6)}, ())
    close.prune(one, set(stair))
    assert [tuple(c) for c in one["layer"]["gates"][0]["cells"]] == stair
    # a line across a bridge that FireRed parts nothing with (the scene stops whoever crosses): every cell stays
    scene = {"at": [1, 1], "script": "X_EventScript_RocketTrigger"}
    maps = {"a": {"id": "a", "tiles": [[0] * 4] * 3, "cells": [0x400, 0, 0, 0x400] * 3, "behaviors": [0] * 12, "terrains": [0] * 12,
                  "npcs": [], "warps": [{"at": [1, 2], "map": "b"}], "coords": [scene], "signs": []}}
    zones = {"z": {"zone": "z", "width": 6, "cells": ["#....~", "#....~", "#....~"], "spots": [], "doors": [], "joins": []}}
    bridge = [[1, 1], [2, 1], [3, 1], [4, 1]]
    layer = {"zone": "z", "firered": "a", "cells": {"warp:1,2": [1, 2], "trigger:1,1": [1, 1]}, "triggers": [{"events": ["trigger:1,1"], "cells": [list(c) for c in bridge]}]}
    close.trim_lines(maps, zones, layer)
    assert layer["triggers"][0]["cells"] == bridge


def test_a_trainer_a_pass_after_the_turning_walls_off_is_turned_at_the_end(tmp_path, monkeypatch):
    """Route 17's and Rocket Hideout B4F's trainer (Fixer 3, 12-25): rocks and room walls are laid after the trainers were turned."""
    import json

    import held
    import parted

    (tmp_path / "zones").mkdir()
    (tmp_path / "layers").mkdir()
    (tmp_path / "zones" / "z.json").write_text('{"zone": "z", "cells": [".....", ".....", "....."]}')
    (tmp_path / "layers" / "z.json").write_text('{"zone": "z", "firered": "made", "cells": {"npc:1": [2, 1]}, "faces": {"npc:1": "north"}}')
    monkeypatch.setattr(held, "leaks", lambda *a, **k: {})
    monkeypatch.setattr(held, "story_leaks", lambda *a: [])
    monkeypatch.setattr(parted, "keep", lambda maps, zones, layers: layers[0].setdefault("blocked", []).append({"cell": [2, 0], "what": "rock"}))
    place = {"id": "made", "tiles": [[0] * 5] * 3, "cells": [0] * 15, "behaviors": [0] * 15, "signs": [], "coords": [], "warps": [],
             "npcs": [{"local_id": 1, "at": [2, 1], "movement": "MOVEMENT_TYPE_FACE_LEFT", "trainer_sight": "2", "graphics": "OBJ_EVENT_GFX_BOY"}]}
    close.lay(str(tmp_path), {"made": place})
    layer = json.loads((tmp_path / "layers" / "z.json").read_text())
    assert layer["cells"]["npc:1"] == [2, 1] and layer["faces"] == {"npc:1": "west"}


def test_in_rooms_a_walled_gap_beside_a_key_door_shuts_on_that_door_s_flag_and_nothing_is_walled_for_good():
    room = floor("...#...",
                 ".......",
                 ".......")
    gate = {"cells": [[3, 1]], "model": None, "make": "barrier", "opens": [{"flag": 641, "set": True}], "shut": True}
    one = case("cardkey", room, {"gates": [gate], "cells": {}}, {"warp:0,0": (0, 0), "warp:6,0": (6, 0)}, {}, gate="cardkey", rooms=True,
               fr_shut=lambda c: "wall")
    assert close.widen([one]) == []
    assert sorted(tuple(c) for g in one["layer"]["gates"] for c in g["cells"]) == [(3, 1), (3, 2)]
    assert all(g["opens"] == [{"flag": 641, "set": True}] for g in one["layer"]["gates"]) and not one["layer"].get("blocked")


def test_in_rooms_a_cut_that_no_two_walls_hold_is_left_and_said():
    room = floor(".......", ".......", ".......", ".......", ".......")
    gate = {"cells": [[0, 4]], "model": None, "make": "barrier", "opens": [{"flag": 641, "set": True}], "shut": True}
    one = case("cardkey", room, {"gates": [gate], "cells": {}}, {"warp:0,0": (0, 0), "warp:3,2": (3, 2)}, {}, gate="cardkey", rooms=True)
    before = json.loads(json.dumps(one["layer"]))
    left = close.widen([one])
    assert left and "not walled" in left[0][2] and one["layer"] == before


def test_a_tree_a_row_clears_is_taken_back_and_no_other():
    """Vermilion (checker, 12-25 18:08): the small cut tree grew into a tree of ours that holds no way."""
    from types import SimpleNamespace

    layer = {"zone": "z", "cells": {}, "trees": [[3, 3], [4, 4]], "blocked": [{"cell": [3, 3], "what": "tree"}, {"cell": [4, 4], "what": "tree"}]}
    close.keep_rowed([layer], SimpleNamespace(files={"z": {"rows": [{"clear": [[3, 3]], "why": "holds nothing"}]}}))
    assert layer["trees"] == [[4, 4]] and layer["blocked"] == [{"cell": [4, 4], "what": "tree"}]


def test_a_line_a_row_lays_loses_no_cell_to_the_trim(monkeypatch):
    """Pewter's Museum (12-26): the ticket line's row reached the counter and the trim took the cells by it off again."""
    import held
    monkeypatch.setattr(held, "story_leaks", lambda maps, zones, layers: [] if [2, 1] in layers[0]["triggers"][0]["cells"] else [{"line": "trigger:1,1"}])
    made = lambda: {"zone": "z", "cells": {"trigger:1,1": [1, 1]}, "triggers": [{"events": ["trigger:1,1"], "cells": [[1, 1], [2, 1], [3, 1]]}]}
    zones = {"z": {"cells": [".....", ".....", "....."]}}
    layer = made()
    close.trim_lines({}, zones, layer)
    assert layer["triggers"][0]["cells"] == [[1, 1], [2, 1]]
    layer = made()
    close.trim_lines({}, zones, layer, {("trigger:1,1",)})
    assert layer["triggers"][0]["cells"] == [[1, 1], [2, 1], [3, 1]]
