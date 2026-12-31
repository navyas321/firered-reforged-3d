"""The six-places step run to its end on a made-up world and two made-up FireRed places."""
import json

import pytest

import anchors
import plan


def put(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data), encoding="utf-8")


def made_zone(name, door_to, arrive, spots=()):
    return {"format": 1, "zone": name, "cells": ["#####", "#...#", "#...#", "##.##"], "width": 5, "height": 4, "joins": [], "spots": list(spots),
            "doors": [{"id": name + ":door:0", "cells": [[2, 3]], "dir": "south", "to": door_to, "arrive": arrive}]}


def firered(name, door_to, npcs=()):
    return {"id": name, "tiles": ["aaaaa"] * 4, "cells": [0x3000] * 20, "behaviors": [0x69 if i == 17 else 0 for i in range(20)], "npcs": list(npcs), "warps": [{"at": [2, 3], "map": door_to}]}


def world(tmp_path, arrive=(2, 2), field=None, coords=(), rows=(), extra=(), town_doors=(), house=None, furniture=(), seats=()):
    put(tmp_path / "rows" / "made001.json", {"zone": "made001", "firered": "made_town", "from": "made_house", "rows": []})
    put(tmp_path / "rows" / "made002.json", {"zone": "made002", "firered": "made_house", "from": "made_town", "rows": list(rows)})
    put(tmp_path / "lg" / "zones" / "made001.json", made_zone("made001", "made002", list(arrive), [{"id": "made001:a:0", "kind": "a", "cell": [1, 1]}]))
    if town_doors:
        town = json.loads((tmp_path / "lg" / "zones" / "made001.json").read_text(encoding="utf-8"))
        put(tmp_path / "lg" / "zones" / "made001.json", dict(town, doors=town["doors"] + list(town_doors)))
    put(tmp_path / "lg" / "zones" / "made002.json", dict(made_zone("made002", "made001", [2, 2], list(seats)), furniture=list(furniture)))
    fr = [firered("made_town", "made_house"), firered("made_house", "made_town", house if isinstance(house, list) else [house or {"local_id": 1, "at": [1, 1], "graphics": "OBJ_EVENT_GFX_BOY"}])]
    fr[0]["coords"] = list(coords)
    fr += list(extra)
    return plan.run(str(tmp_path / "lg"), {m["id"]: m for m in fr}, str(tmp_path / "rows"), field)


def test_the_places_are_laid_and_counted(tmp_path):
    got = world(tmp_path)
    assert got.hand_rows == 0
    assert got.places["made_town"].anchored.cells == {"warp:2,3": (2, 3)}
    assert got.places["made_town"].faults == []
    # The person has no spot and, the door being its only landmark, stands as it stood by the door.
    assert got.places["made_house"].anchored.cells["npc:1"] == (1, 1)
    assert got.doors == []
    assert "made_house (made002): 2 events, 1 on a spot, 1 by rule, 0 unplaced, 0 faults" in plan.report(got)


def test_a_door_that_arrives_on_a_blocked_cell_is_told(tmp_path):
    assert world(tmp_path, arrive=(0, 0)).doors == ["made001:door:0 arrives on a cell of made002 that is not walked"]


def test_the_anchored_cells_are_written_a_file_a_zone(tmp_path):
    got = world(tmp_path)
    plan.write(got, str(tmp_path / "lg"))
    made = json.loads((tmp_path / "lg" / "layers" / "made002.json").read_text(encoding="utf-8"))
    assert made == {"format": 1, "zone": "made002", "firered": "made_house", "cells": {"npc:1": [1, 1], "warp:2,3": [2, 3]}, "spots": {"warp:2,3": "made002:door:0"}, "unplaced": [],
                    "triggers": [], "walks": [], "named": [], "stands": [], "trees": [], "faces": {}, "doors_made": [], "pc": None}


def test_the_walks_and_the_lines_are_laid_with_the_places(tmp_path):
    from test_walks import FIELD
    got = world(tmp_path, field=FIELD, coords=[{"at": [1, 2], "type": "trigger", "script": "Made_EventScript_Trigger"}])
    town = got.places["made_town"]
    assert [t["events"] for t in town.triggers] == [["trigger:1,2"]]
    assert "walk Made_Movement_Turn (255) has no start: a hand row" in town.faults, "three north from (1, 2) is off a place four cells deep"
    plan.write(got, str(tmp_path / "lg"))
    made = json.loads((tmp_path / "lg" / "layers" / "made001.json").read_text(encoding="utf-8"))
    assert made["triggers"] == [{"events": ["trigger:1,2"], "cells": [[1, 2]]}] and [w["kind"] for w in made["walks"]] == ["still", "short", "turn"]
    assert "named" in made


def test_a_rows_file_without_from_takes_the_places_first_way_into_the_table(tmp_path):
    fr = {"id": "made_town", "warps": [{"at": [1, 1], "map": "made_cave"}, {"at": [2, 3], "map": "made_house"}], "connections": [{"direction": "up", "map": "made_road"}]}
    assert plan.come_from(fr, {"made_house": "made002", "made_road": "made003"}) == "made_house"
    assert plan.come_from(fr, {"made_road": "made003"}) == "made_road"
    assert plan.come_from(fr, {}) is None


def test_a_made_stand_is_a_blocked_cell_the_maker_is_told_of(tmp_path):
    got = world(tmp_path, rows=[{"event": "npc:1", "cell": [3, 1], "stand": "small stand, made"}])
    house = got.places["made_house"]
    assert house.anchored.cells["npc:1"] == (3, 1) and house.stands == [(3, 1)]
    assert house.faults == []
    plan.write(got, str(tmp_path / "lg"))
    assert json.loads((tmp_path / "lg" / "layers" / "made002.json").read_text(encoding="utf-8"))["stands"] == [[3, 1]]


def test_a_place_with_no_way_in_to_lay_from_is_named_and_the_rest_are_laid(tmp_path):
    """Wave 2's real zones: a Cerulean house is entered from the town, whose zone holds two places and has no rows file."""
    put(tmp_path / "rows" / "made003.json", {"zone": "made003", "firered": "made_lost", "rows": []})
    put(tmp_path / "lg" / "zones" / "made003.json", made_zone("made003", "made009", [2, 2]))
    got = world(tmp_path, extra=[firered("made_lost", "made_elsewhere")])
    assert sorted(got.places) == ["made_house", "made_town"]
    assert got.no_way == ["made_lost (made003): no way in from a place of the table"]
    assert "made_lost (made003): no way in" in plan.report(got)


def test_a_place_is_come_from_a_neighbour_whose_zone_is_made():
    """Wave 2's real Pewter: its first door leads to the museum, whose zone the reader refused."""
    town = {"warps": [{"map": "made_museum"}, {"map": "made_house"}], "connections": []}
    table = {"made_museum": "made008", "made_house": "made002"}
    assert plan.come_from(town, table, {"made002"}) == "made_house"
    assert plan.come_from(town, table, set()) == "made_museum", "none made: named, and the place is listed as not made"


def test_a_place_on_two_zones_is_laid_part_by_part(tmp_path):
    for zone, to in (("made005", "made001"), ("made006", None)):
        put(tmp_path / "rows" / (zone + ".json"), {"zone": zone, "firered": "made_long", "cut": True, "rows": []})
        data = made_zone(zone, "made001", [2, 2])
        data["joins"] = [{"to": to, "side": "south"}] if to else []
        put(tmp_path / "lg" / "zones" / (zone + ".json"), data)
    long = firered("made_long", "made_town")
    long["connections"] = [{"map": "made_town", "direction": "down"}]
    long["warps"], long["tiles"] = [], ["aaaa"] * 5  # longer than wide
    got = world(tmp_path, extra=[long])
    assert {k.split("@")[0] for k in got.places} >= {"made_long"}
    plan.write(got, str(tmp_path / "lg"))
    low = json.loads((tmp_path / "lg" / "layers" / "made005.json").read_text(encoding="utf-8"))
    assert low["firered"] == "made_long"


def test_a_door_may_arrive_on_water():
    """Seafoam: one is put down in the current."""
    zones = {z: dict(made_zone(z, to, [1, 1]), cells=["#####", "#~..#", "#...#", "##.##"]) for z, to in (("made001", "made002"), ("made002", "made001"))}
    assert plan._door_faults(zones) == []


def test_a_room_with_no_door_back_is_come_into_where_the_other_sides_door_puts_one_down(tmp_path):
    """Let's Go's League and Hall of Fame: the way in is one way."""
    put(tmp_path / "rows" / "made005.json", {"zone": "made005", "firered": "made_hall", "from": "made_town", "rows": []})
    hall = made_zone("made005", "made001", [2, 2])
    hall["doors"] = []
    put(tmp_path / "lg" / "zones" / "made005.json", hall)
    fr = firered("made_hall", "made_town")
    got = world(tmp_path, extra=[fr], town_doors=[{"id": "made001:door:1", "cells": [[1, 2]], "dir": None, "to": "made005", "arrive": [2, 2]}])
    assert "made_hall" in got.places and got.no_way == []


def test_two_places_on_one_zone_are_each_laid_on_their_part(tmp_path):
    put(tmp_path / "rows" / "made007.json", {"zone": "made007", "firered": "made_north", "also": ["made_south"], "rows": []})
    data = made_zone("made007", "made001", [2, 2])
    data.update(height=8, cells=["#####", "#...#", "#...#", "#...#", "#...#", "#...#", "#...#", "##.##"])
    data["joins"] = [{"to": "made001", "side": "north"}]
    put(tmp_path / "lg" / "zones" / "made007.json", data)
    north = dict(firered("made_north", "made_town"), warps=[], connections=[{"map": "made_town", "direction": "up"}, {"map": "made_south", "direction": "down"}])
    south = dict(firered("made_south", "made_town", [{"local_id": 1, "at": [2, 1], "graphics": "OBJ_EVENT_GFX_BOY"}]), warps=[], connections=[{"map": "made_north", "direction": "up"}])
    got = world(tmp_path, extra=[north, south])
    assert {"made_north", "made_south"} <= set(got.places), got.no_way
    assert got.places["made_south"].anchored.unplaced or got.places["made_south"].anchored.cells
    plan.write(got, str(tmp_path / "lg"))
    out = json.loads((tmp_path / "lg" / "layers" / "made007.json").read_text(encoding="utf-8"))
    assert out["firered"] == "made_north" and [a["firered"] for a in out["also"]] == ["made_south"]


def shared_zone(tmp_path, rows):
    put(tmp_path / "rows" / "made007.json", {"zone": "made007", "firered": "made_north", "also": ["made_south"], "rows": rows})
    data = made_zone("made007", "made001", [2, 2])
    data.update(height=8, cells=["#####", "#...#", "#...#", "#...#", "#...#", "#...#", "#...#", "##.##"])
    data["joins"] = [{"to": "made001", "side": "north"}]
    put(tmp_path / "lg" / "zones" / "made007.json", data)
    who = [{"local_id": 1, "at": [2, 1], "graphics": "OBJ_EVENT_GFX_BOY"}]
    north = dict(firered("made_north", "made_town", who), warps=[], connections=[{"map": "made_town", "direction": "up"}, {"map": "made_south", "direction": "down"}])
    south = dict(firered("made_south", "made_town", who), warps=[], connections=[{"map": "made_north", "direction": "up"}])
    return world(tmp_path, extra=[north, south])


def test_each_place_of_a_shared_zone_is_told_which_cells_are_its_own(tmp_path):
    got = shared_zone(tmp_path, [{"event": "npc:1", "cell": [2, 5], "place": "made_south"}])
    plan.write(got, str(tmp_path / "lg"))
    out = json.loads((tmp_path / "lg" / "layers" / "made007.json").read_text(encoding="utf-8"))
    assert out["part"] == [0, 0, 5, 4] and out["also"][0]["part"] == [0, 4, 5, 8]
    assert out["also"][0]["cells"]["npc:1"] == [2, 5], "the row is the south place's"
    assert out["cells"].get("npc:1", [0, 0])[1] < 4, "the south row does not move the north place's npc:1 (nothing anchors it here: unplaced)"


def test_a_shared_zones_row_names_its_place_and_stays_in_its_part(tmp_path):
    import pytest
    with pytest.raises(ValueError, match="names no place"):
        shared_zone(tmp_path, [{"event": "npc:1", "cell": [2, 5]}])
    with pytest.raises(ValueError, match="outside made_north"):
        shared_zone(tmp_path, [{"event": "npc:1", "cell": [2, 5], "place": "made_north"}])


def test_a_block_row_shuts_cells_and_names_what_stands_there(tmp_path):
    """One tree or boulder cannot shut a way Let's Go left wide: a row says which cells more are shut, and by what (nothing shuts unseen)."""
    got = world(tmp_path, rows=[{"block": [[1, 1], [2, 1]], "what": "made_rock", "why": "made"}])
    assert got.hand_rows == 1
    plan.write(got, str(tmp_path / "lg"))
    out = json.loads((tmp_path / "lg" / "layers" / "made002.json").read_text(encoding="utf-8"))
    assert out["blocked"] == [{"cell": [1, 1], "what": "made_rock"}, {"cell": [2, 1], "what": "made_rock"}]
    assert out["cells"]["npc:1"] not in ([1, 1], [2, 1])


def test_a_block_row_that_goes_with_a_cut_tree_is_more_trees(tmp_path):
    put_rows = [{"block": [[1, 1]], "what": "iaigiri_tree", "with": "npc:1", "why": "made"}]
    tree = {"local_id": 1, "at": [1, 1], "graphics": "OBJ_EVENT_GFX_CUT_TREE"}
    got = world(tmp_path, rows=put_rows, house=tree)
    plan.write(got, str(tmp_path / "lg"))
    out = json.loads((tmp_path / "lg" / "layers" / "made002.json").read_text(encoding="utf-8"))
    assert out["trees"] == [[1, 1]] and "blocked" not in out, "CUT on the tree beside takes these too (the trees' own key)"


def test_a_block_row_names_what_stands_there(tmp_path):
    import pytest
    with pytest.raises(ValueError, match="what stands"):
        world(tmp_path, rows=[{"block": [[1, 1]]}])


def test_the_entrance_in_firered_is_the_door_lets_gos_one_door_stands_for(tmp_path):
    """Route 16's gate: two passages in FireRed, one door in Let's Go. The walk starts at that door in both games, not at one door here and the other there."""
    put(tmp_path / "rows" / "made009.json", {"zone": "made009", "firered": "made_gate_side", "from": "made_town", "rows": []})
    data = made_zone("made009", "made001", [2, 2])
    data.update(width=5, height=8, cells=["#####", "#...#", "#...#", "#...#", "#...#", "#...#", "#...#", "##.##"])
    data["doors"][0]["cells"] = [[2, 7]]
    put(tmp_path / "lg" / "zones" / "made009.json", data)
    fr = dict(firered("made_gate_side", "made_town"), tiles=["a" * 5] * 8, cells=[0x3000] * 40, behaviors=[0x69 if i in (2, 37) else 0 for i in range(40)],
              warps=[{"at": [2, 0], "map": "made_town"}, {"at": [2, 7], "map": "made_town"}])
    got = world(tmp_path, extra=[fr])
    assert got.places["made_gate_side"].entrance == (2, 7), "FireRed's door that Let's Go's door is: the near one"


def test_a_warp_a_row_puts_where_lets_go_has_no_door_is_a_made_door(tmp_path):
    fr = dict(firered("made_two", "made_town"), warps=[{"at": [2, 3], "map": "made_town"}, {"at": [2, 0], "map": "made_attic"}])
    put(tmp_path / "rows" / "made009.json", {"zone": "made009", "firered": "made_two", "from": "made_town", "rows": [{"event": "warp:2,0", "cell": [2, 1], "why": "made"}]})
    put(tmp_path / "lg" / "zones" / "made009.json", made_zone("made009", "made001", [2, 2]))
    got = world(tmp_path, extra=[fr])
    assert got.places["made_two"].doors_made == [{"cell": (2, 1), "to": "made_attic", "event": "warp:2,0"}]


def test_the_cells_lets_gos_story_opens_are_ground_in_the_layer(tmp_path):
    """Cinnabar's quiz: cells free in the collision behind walls the story opens; the reader lists them as `shut`, the layer says they are ground."""
    put(tmp_path / "rows" / "made009.json", {"zone": "made009", "firered": "made_gym", "from": "made_town", "rows": []})
    data = dict(made_zone("made009", "made001", [2, 2]), cells=["#####", "#####", "#...#", "##.##"], shut=[[1, 1], [2, 1], [3, 1]])
    put(tmp_path / "lg" / "zones" / "made009.json", data)
    fr = firered("made_gym", "made_town", [{"local_id": 1, "at": [1, 1], "graphics": "OBJ_EVENT_GFX_BOY"}])
    got = world(tmp_path, extra=[fr])
    plan.write(got, str(tmp_path / "lg"))
    out = json.loads((tmp_path / "lg" / "layers" / "made009.json").read_text(encoding="utf-8"))
    assert out["open"] == [[1, 1]] and out["cells"]["npc:1"] == [1, 1], "only the cell its person stands on, never the room"
    assert got.places["made_gym"].faults == []


def test_a_room_whose_zone_has_no_door_and_whose_way_in_is_no_place_of_the_table_is_still_laid(tmp_path):
    """The Condominiums' roof room: Let's Go's room has no door read, and the roof that leads to it is not in the table."""
    attic = {"id": "made_attic", "tiles": ["aaaaa"] * 4, "cells": [0x3000] * 20, "behaviors": [0x69 if i == 17 else 0 for i in range(20)],
             "npcs": [{"local_id": 1, "at": [1, 1], "graphics": "OBJ_EVENT_GFX_BOY"}], "warps": [{"at": [2, 3], "map": "made_roof"}]}
    put(tmp_path / "rows" / "made003.json", {"zone": "made003", "firered": "made_attic", "rows": []})
    put(tmp_path / "lg" / "zones" / "made003.json", dict(made_zone("made003", "x", [1, 1], [{"id": "made003:person:0", "kind": "person", "cell": [1, 1]}]), doors=[]))
    got = world(tmp_path, extra=(attic,))
    attic = got.places["made_attic"]
    assert got.no_way == [] and attic.faults == []
    assert [(d["event"], d["to"]) for d in attic.doors_made] == [("warp:2,3", "made_roof")]


def test_a_thing_drawn_on_the_furniture_s_point_shuts_its_floor_cell(tmp_path):
    """The lab's third ball: drawn on the table's third pedestal, its own cell is shut like the table it was on."""
    ball = "OBJ_EVENT_GFX_ITEM_BALL"
    got = world(tmp_path, rows=[{"event": "npc:1", "cell": [2, 1]}, {"event": "npc:2", "cell": [3, 1]}],
                house=[{"local_id": i, "at": [i, 1], "graphics": ball} for i in (1, 2)],
                furniture=[{"name": "made/ball_DUP", "cells": [[2, 1]], "at": [2.6, 0.5, 1.5]}, {"name": "made/ball_DUP1", "cells": [[3, 1]], "at": [3.2, 0.5, 1.5]}])
    house = got.places["made_house"]
    plan.write(got, str(tmp_path / "lg"))
    made = json.loads((tmp_path / "lg" / "layers" / "made002.json").read_text(encoding="utf-8"))
    assert made["shown"] == {"npc:1": [2.6, 0.5, 1.5], "npc:2": [3.2, 0.5, 1.5]}
    assert {tuple(b["cell"]) for b in house.blocked} == {(2, 1), (3, 1)}


def test_a_thing_drawn_off_its_cell_leaves_that_cell_s_floor_open(tmp_path):
    """The lab's third ball lies on the pedestal of the cell before: the table ends a hair into its own cell, which is bare floor."""
    ball = "OBJ_EVENT_GFX_ITEM_BALL"
    got = world(tmp_path, rows=[{"event": "npc:%d" % i, "cell": [i, 1]} for i in (1, 2, 3)],
                house=[{"local_id": i, "at": [i, 1], "graphics": ball} for i in (1, 2, 3)],
                furniture=[{"name": "made/ball_DUP%d" % i, "cells": [[i, 1]], "at": [x, 0.5, 1.5]} for i, x in enumerate((1.6, 2.2, 2.8), 1)])
    assert {tuple(b["cell"]) for b in got.places["made_house"].blocked} == {(1, 1), (2, 1)}


def test_a_guard_in_a_booth_nobody_can_enter_stands_behind_lets_gos_counter(tmp_path):
    """Route 6's gate: his booth is floor, walled off behind a counter; he was laid in the aisle, off his check line."""
    fr = firered("made_house", "made_town", [{"local_id": 1, "at": [3, 1], "graphics": "OBJ_EVENT_GFX_POLICEMAN"}])
    for i in (2, 7, 12, 18, 19):  # the booth east of column 2, shut from the floor
        fr["cells"][i] = 0x3400
    fr["behaviors"][7] = 0x80
    world(tmp_path, furniture=())
    zone = made_zone("made002", "made_town", [2, 2], [{"id": "made002:person:0", "kind": "person", "cell": [1, 2], "facing": "south"}])
    zone.update(cells=["#####", "#.#.#", "#...#", "##.##"], furniture=[{"name": "made/counter_set/counter_01", "cells": [[2, 1]]}])
    put(tmp_path / "lg" / "zones" / "made002.json", zone)
    town = firered("made_town", "made_house")
    got = plan.run(str(tmp_path / "lg"), {m["id"]: m for m in (town, fr)}, str(tmp_path / "rows"), None)
    at = got.places["made_house"].anchored.cells["npc:1"]
    assert at in ((1, 1), (3, 1)), "behind the counter, not %s" % (at,)


def test_no_furniture_of_fire_red_s_answers_on_the_counter_one_stands_behind(tmp_path):
    """Four Island's Day Care: the PC's answer lay on the woman's counter and nobody could talk to her."""
    fr = firered("made_house", "made_town", [{"local_id": 1, "at": [3, 1], "graphics": "OBJ_EVENT_GFX_POLICEMAN"}])
    for i in (2, 7, 12, 18, 19):
        fr["cells"][i] = 0x3400
    fr["behaviors"][7], fr["behaviors"][12] = 0x80, 0x83
    world(tmp_path, furniture=())
    zone = made_zone("made002", "made_town", [2, 2], [{"id": "made002:person:0", "kind": "person", "cell": [1, 2], "facing": "south"}])
    zone.update(cells=["#####", "#.#.#", "#...#", "##.##"], furniture=[{"name": "made/counter_set/counter_01", "cells": [[2, 1]]}])
    put(tmp_path / "lg" / "zones" / "made002.json", zone)
    got = plan.run(str(tmp_path / "lg"), {m["id"]: m for m in (firered("made_town", "made_house"), fr)}, str(tmp_path / "rows"), None)
    acts_ = got.places["made_house"].acts
    assert [a["behavior"] for a in acts_ if a["cell"] == (2, 1) or a["cell"] == [2, 1]] == [128], acts_


def test_a_trainer_s_row_is_walked_as_far_as_fire_red_s_trainer_sees():
    """Mt. Moon B2F: the Rocket stood with a wall of Let's Go's room right before him and never saw anyone."""
    import anchors
    import checks
    place = {"npcs": [{"local_id": 7, "at": [0, 0], "movement": "MOVEMENT_TYPE_FACE_DOWN", "trainer_sight": "3"}]}
    zone = {"walked": {(5, 2)}, "water": set(), "spots": []}
    fr_walked = {(0, y) for y in range(1, 3)}
    got = checks.sight(place, zone, anchors.Anchored({"npc:7": (5, 0)}, {}, []), {}, fr_walked, {(5, 1), (5, 3)})
    assert got == [(5, 1)], "two cells, FireRed's reach; the cell walked already is left"


def test_a_gym_s_shut_cells_are_opened_only_as_far_as_a_thing_needs():
    """Every gym's free cells were walked (the player went through its walls). A person behind them: the fewest cells to him; none needed: none."""
    import anchors
    import plan
    cells = ["#####", "#####", "#####", "#...#", "##.##"]
    shut = [[x, z] for x in (1, 2, 3) for z in (1, 2)]
    data = {"g": {"zone": "g", "cells": cells, "shut": shut, "doors": [{"cells": [[2, 4]]}]}}

    def lay(at):
        def one(key, place, table, zone_id, data, firered, field):
            empty = {name: [] for name in plan.Place._fields if name not in plan.Place._field_defaults}
            made = anchors.Anchored({"npc:1": at}, {}, [])
            return plan.Place(**dict(empty, anchored=made, opened=data["g"].get("shut", [])))
        return one

    assert plan.opened_where_needed("p", {}, None, "g", data, {}, None, lay((2, 1))).opened == [[2, 1], [2, 2]]
    assert plan.opened_where_needed("p", {}, None, "g", data, {}, None, lay((1, 3))).opened == []


def test_a_gym_s_lay_that_reaches_everything_is_taken_though_a_place_is_a_tuple():
    """A laid Place is a NamedTuple: read as a refusal, every gym kept its shut cells and the player walked through its walls."""
    import plan
    data = {"g": {"zone": "g", "shut": [[1, 1]]}}
    laid = plan.Place(**{field: [] for field in plan.Place._fields if field not in plan.Place._field_defaults})

    def lay(key, place, table, zone_id, data, firered, field):
        return laid._replace(opened=data["g"].get("shut", []))

    assert plan.opened_where_needed("p", {}, None, "g", data, {}, None, lay).opened == []


def test_a_gym_s_shut_cells_follow_the_person_as_the_lay_without_them_stands_him():
    """Celadon Gym: the cells opened were for where he stood with the whole room open; laid again he stood elsewhere and was never reached."""
    import anchors
    import plan
    zone = {"zone": "g", "cells": ["#####", "#.#.#", "#####", "#...#", "##.##"], "shut": [[1, 2], [3, 2]], "doors": [{"cells": [[2, 4]]}]}

    def lay(spots):
        def one(key, place, table, zone_id, data, firered, field):
            empty = {name: [] for name in plan.Place._fields if name not in plan.Place._field_defaults}
            made = anchors.Anchored({"npc:1": spots.pop(0) if len(spots) > 1 else spots[0]}, {}, [])
            return plan.Place(**dict(empty, anchored=made, opened=data["g"].get("shut", [])))
        return one

    assert plan.opened_where_needed("p", {}, None, "g", {"g": zone}, {}, None, lay([(1, 1), (3, 1)])).opened == [[1, 2], [3, 2]]


def test_a_ledge_of_a_gym_s_own_is_walked_its_one_way_only():
    import anchors
    import plan
    made = plan.Place(**dict({name: [] for name in plan.Place._fields if name not in plan.Place._field_defaults}, anchored=anchors.Anchored({"npc:1": (1, 1)}, {}, [])))
    zone = {"cells": ["#####", "#...#", "#^###", "#...#", "##.##"], "shut": [[3, 2]], "doors": [{"cells": [[2, 4]]}]}
    assert plan.needed(made, zone) == [], "up the ledge he is reached"
    assert plan.needed(made, dict(zone, cells=[row.replace("^", "v") for row in zone["cells"]])) == [(3, 2)], "a ledge jumped down is no way up"


def test_nobody_of_a_gym_s_stands_on_floor_no_one_can_come_to():
    """Celadon Gym: a trainer stood on a cell ringed by ledges leading away: never met, never beaten."""
    import anchors
    import plan
    zone = {"zone": "g", "cells": ["#####", "#.###", "#####", "#...#", "##.##"], "shut": [[3, 2]], "doors": [{"cells": [[2, 4]]}], "joins": []}
    seen = []

    def lay(key, place, table, zone_id, data, firered, field):
        seen.append(data["g"]["cells"][1])
        empty = {name: [] for name in plan.Place._fields if name not in plan.Place._field_defaults}
        return plan.Place(**dict(empty, anchored=anchors.Anchored({}, {}, []), opened=data["g"].get("shut", [])))

    plan.opened_where_needed("p", {}, None, "g", {"g": zone}, {}, None, lay)
    assert set(seen) == {"#####"}


def test_a_wall_between_two_floor_levels_is_never_opened():
    """Seafoam and Victory Road: a cell opened for a boulder's way joined the floor at 100 to the floor at 0: a step and a push went through."""
    import plan
    zone = {"cells": [".#.", "###", ".#."], "heights": [[0, 0, 100], [100, 0, 100], [0, 0, 75]]}
    assert plan.level_walls(zone) == {(1, 0)}, "0 beside 100; a slope's 75 to 0 is no level apart"
    two = {"cells": [".# .", "####"], "heights": [[0, 0, 0, 100], [0, 0, 0, 0]]}
    assert plan.joins_levels(two, {(1, 0), (2, 0)}) and not plan.joins_levels(two, {(1, 0)}), "two opened cells side by side join them too"


def test_no_boulder_way_is_opened_from_one_floor_level_to_another():
    import boulders
    ground, opened = {(0, 0), (1, 0), (3, 0)}, []
    boulders.place_goals(ground, [(1, 0)], {"hole:3,0": (3, 0)}, {"hole:3,0"}, {"hole:3,0": (3, 0)}, [(0, 0)], shut={(2, 0)}, opened=opened,
                         joins=lambda cells: (2, 0) in cells)
    assert opened == [] and (2, 0) not in ground


def test_a_ledge_row_is_asked_of_the_maker_and_one_way_for_the_plan(tmp_path):
    """Cerulean: Let's Go's ledge ends a cell short of the wall, and the way FireRed hops down is walked back up beside it."""
    got = world(tmp_path, rows=[{"ledge": [2, 1], "way": "south", "why": "made"}])
    plan.write(got, str(tmp_path / "lg"))
    out = json.loads((tmp_path / "lg" / "layers" / "made002.json").read_text(encoding="utf-8"))
    assert out["ledges"] == [{"cell": [2, 1], "way": "south"}] and out["cells"]["npc:1"] != [2, 1]


def test_whoever_stands_on_water_in_firered_stands_on_a_made_water_cell(tmp_path, monkeypatch):
    """Cerulean Gym's swimmer stood on a wall cell the layer opened, the pool being elsewhere (BUG-ed2623fb)."""
    here = globals()
    made = here["made_zone"]
    monkeypatch.setitem(here, "made_zone", lambda name, *a: dict(made(name, *a), cells=["#####", "#~..#", "#...#", "##.##"]) if name == "made002" else made(name, *a))
    fr = here["firered"]
    wet = [2 if i == 8 else 0 for i in range(20)]
    monkeypatch.setitem(here, "firered", lambda name, *a: dict(fr(name, *a), terrains=wet) if name == "made_house" else fr(name, *a))
    got = world(tmp_path, house={"local_id": 1, "at": [3, 1], "graphics": "OBJ_EVENT_GFX_SWIMMER_M_WATER"})
    assert got.places["made_house"].anchored.cells["npc:1"] == (1, 1)


def test_a_gate_row_stands_a_barrier_until_its_flag(tmp_path):
    """Let's Go has a way round what FireRed shuts that no event names (its own gate house): a row stands a barrier in it until FireRed's flag."""
    got = world(tmp_path, rows=[{"gate": [[1, 1]], "opens": [{"flag": 128, "set": True}], "why": "made"}])
    plan.write(got, str(tmp_path / "lg"))
    out = json.loads((tmp_path / "lg" / "layers" / "made002.json").read_text(encoding="utf-8"))
    assert out["gates"] == [{"cells": [[1, 1]], "model": None, "make": "barrier", "opens": [{"flag": 128, "set": True}], "shut": True}]


def test_the_walks_are_laid_where_each_person_ends_up(tmp_path, monkeypatch):
    """Cinnabar Gym: Zac was moved after his walk was laid, and walked from the cell he had left."""
    import anchors
    import walks
    from test_walks import FIELD

    def moved(place, cells, *a):
        if "npc:1" in cells:
            cells["npc:1"] = (2, 1)
        return []

    monkeypatch.setattr(anchors, "workable", moved)
    monkeypatch.setattr(walks, "lay", lambda found, place, zone, made, rows=(): walks.Laid([{"actor": 1, "seen": made.cells.get("npc:1")}], [], []))
    got = world(tmp_path, field=FIELD)
    assert got.places["made_house"].walks == [{"actor": 1, "seen": (2, 1)}]


def test_a_plan_of_named_zones_lays_them_and_the_other_ends_of_their_ways_as_the_whole_plan_does_and_no_other_place(tmp_path):
    """Every run of a few places laid every place of the world again."""
    other = firered("made_far", "made_far")
    put(tmp_path / "rows" / "made003.json", {"zone": "made003", "firered": "made_far", "from": "made_far", "rows": []})
    put(tmp_path / "lg" / "zones" / "made003.json", made_zone("made003", "made003", [2, 2]))
    whole = world(tmp_path, extra=(other,))
    fr = {m["id"]: m for m in (firered("made_town", "made_house"), firered("made_house", "made_town", [{"local_id": 1, "at": [1, 1], "graphics": "OBJ_EVENT_GFX_BOY"}]), other)}
    fr["made_town"]["coords"] = []
    some = plan.run(str(tmp_path / "lg"), fr, str(tmp_path / "rows"), None, only={"made001"})
    assert set(whole.places) == {"made_town", "made_house", "made_far"}
    assert set(some.places) == {"made_town", "made_house"}
    assert some.places["made_town"] == whole.places["made_town"] and some.places["made_house"] == whole.places["made_house"]


@pytest.mark.parametrize("sits", (True, False))
def test_one_a_row_seats_on_let_s_go_s_chair_stays_on_it_only_with_its_switch(tmp_path, sits):
    """LORELEI: her row puts her on Let's Go's seat. With its "sits" switch she keeps it; without, the game has no sitting pose and she
    stands free beside it (D-2128)."""
    got = world(tmp_path, house={"local_id": 1, "at": [1, 1], "graphics": "OBJ_EVENT_GFX_LORELEI"},
                furniture=[{"name": "bm_chair01", "cells": [[2, 1]]}], rows=[{"event": "npc:1", "spot": "made002:person:0", "why": "made", "sits": sits}],
                seats=[{"id": "made002:person:0", "kind": "person", "cell": [2, 1], "facing": "south", "pose": "chairwait01"}])
    assert (got.places["made_house"].anchored.cells["npc:1"] == (2, 1)) == sits


def test_a_named_added_room_has_the_place_its_way_out_leads_to_laid():
    """A run of one added room by name laid no layer of the town it opens into: its door was left naming FireRed's place, which is no zone,
    and the game drops such a door: a room with no way out."""
    maps = {"made_room": {"warps": [{"map": "made_town"}]}, "made_town": {"warps": [{"map": "made_room"}]}, "far": {"warps": []}}
    zones_of = {"made_town": ["made001"], "far": ["made009"]}
    assert plan.wanted({"made_room"}, {}, zones_of, maps) >= {"made_town"}
    assert "far" not in plan.wanted({"made_room"}, {}, zones_of, maps)


def test_the_plan_keeps_two_rooms_things_apart_on_one_made_floor(tmp_path, monkeypatch):
    """Cerulean Cave 2F: people of five FireRed rooms lay side by side on one made floor."""
    def moved(place, cells, walked, held=()):
        if place["id"] != "made_house":
            return []
        cells["npc:1"] = (2, 1)
        return ["npc:1"]
    monkeypatch.setattr(plan.rooms, "keep_apart", moved)
    assert world(tmp_path).places["made_house"].anchored.cells["npc:1"] == (2, 1)


def test_a_lone_thing_fire_red_has_on_a_table_is_drawn_at_the_table_s_height():
    place = {"tiles": [[0] * 3], "cells": [0x400, 0, 0x400], "npcs": [{"local_id": 1, "at": [0, 0], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"},
                                                                     {"local_id": 2, "at": [1, 0], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"},
                                                                     {"local_id": 3, "at": [2, 0], "graphics": "OBJ_EVENT_GFX_ITEM_BALL"}]}
    furniture = [{"name": "a/desk01", "cells": [[5, 5], [6, 5]], "at": [6.0, 0.65, 5.5]}, {"name": "a/bm_book01", "cells": [[7, 5]], "at": [7.5, 1.5, 5.5]},
                 {"name": "a/carpet01", "cells": [[5, 5], [7, 5]], "at": [6.0, 0.01, 5.5]}]
    cells = {"npc:1": (5, 5), "npc:2": (6, 5), "npc:3": (7, 5)}
    # the one on FireRed's open floor stays there, and so does the one whose cell has no table
    assert anchors.on_tables(place, cells, furniture, {}) == {"npc:1": [5.5, 0.65, 5.5]}
    assert anchors.on_tables(place, cells, furniture, {"npc:1": [1, 2, 3]}) == {}
