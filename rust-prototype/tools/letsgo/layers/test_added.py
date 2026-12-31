"""The maker of added zones, first piece: a place Let's Go lacks, made of FireRed's own cells in the form of any zone."""
import glob
import wall_kinds
import json
import os
import sys

import pytest

import anchors
import zone_form
from added import make
import walks
from test_walks import build

W, H = 6, 5
CELLS = [0x3400 if y == 0 or x == 0 else 0x3000 for y in range(H) for x in range(W)]
BEHAVIORS = [0] * (W * H)
BEHAVIORS[4 * W + 2] = 0x65  # the mat: an arrow warp, south
BEHAVIORS[2 * W + 4] = 0x3B  # a ledge jumped south
TERRAINS = [0] * (W * H)
TERRAINS[2 * W + 1] = 2  # water
PLACE = {"id": "made_house", "indoor": True, "map_type": "MAP_TYPE_INDOOR", "tiles": ["a" * W] * H, "cells": CELLS, "behaviors": BEHAVIORS,
         "terrains": TERRAINS, "encounter_types": [0] * (W * H), "connections": [],
         "npcs": [{"local_id": 1, "at": [2, 1], "graphics": "OBJ_EVENT_GFX_BOY", "movement": "MOVEMENT_TYPE_FACE_LEFT"}],
         "signs": [{"at": [3, 0]}], "hidden_items": [], "coords": [{"at": [3, 3], "type": "trigger"}], "warps": [{"at": [2, 4], "map": "made_town", "to": [7, 8]}]}


def test_the_zone_holds_firereds_grid_cell_for_cell():
    z = make.zone(PLACE, {"floor": "woodenfloor", "light": "room"})
    assert (z["zone"], z["kind"], z["width"], z["height"], z["origin"]) == ("made_house", "room", W, H, [0, 0])
    assert z["cells"] == ["######", "#.....", "#~..v.", "#.....", "#....."]
    assert z["floor"][1] == " fffff" and z["floor_kinds"] == {"f": "woodenfloor"} and z["heights"] == [[0] * W] * H and z["grass"] == []


def test_its_doors_and_spots_are_firereds_on_their_own_cells():
    z = make.zone(PLACE, {"floor": "woodenfloor", "light": "room"})
    assert z["doors"] == [{"id": "made_house:door:0", "cells": [[2, 4]], "dir": "south", "to": "made_town", "arrive": [7, 8], "face": "south"}]
    got = {(s["id"], s["kind"], tuple(s["cell"])) for s in z["spots"]}
    assert got == {("made_house:person:0", "person", (2, 1)), ("made_house:a:0", "a", (3, 0)), ("made_house:step:0", "step", (3, 3))}
    assert z["spots"][0]["facing"] == "west" and z["spots"][0]["at"] == [2.5, 0.0, 1.5]


def test_the_layer_puts_every_event_on_the_cell_it_has_in_firered():
    layer = make.layer(PLACE, make.zone(PLACE, {"floor": "woodenfloor", "light": "room"}))
    assert layer["cells"] == {"npc:1": [2, 1], "sign:3,0": [3, 0], "trigger:3,3": [3, 3], "warp:2,4": [2, 4]}
    assert layer["spots"]["npc:1"] == "made_house:person:0" and layer["unplaced"] == [] and layer["firered"] == "made_house"
    assert zone_form.zone(make.zone(PLACE, {"floor": "f", "light": "l"}))["walked"] <= zone_form.fr_grid(PLACE)[0]


def test_a_connection_is_a_join_at_firereds_offset():
    """The other's origin less this one's: below is this height down, above the other's height up, and so for the sides."""
    sizes = {"low": (6, 7), "high": (9, 3), "east": (4, 4), "west": (10, 2)}
    place = dict(PLACE, connections=[{"direction": "down", "offset": 1, "map": "low"}, {"direction": "up", "offset": -2, "map": "high"},
                                     {"direction": "right", "offset": -3, "map": "east"}, {"direction": "left", "offset": 2, "map": "west"}])
    joins = make.zone(place, {"floor": "f", "light": "l"}, sizes)["joins"]
    assert joins == [{"to": "low", "side": "south", "offset": [1, H]}, {"to": "high", "side": "north", "offset": [-2, -3]},
                     {"to": "east", "side": "east", "offset": [W, -3]}, {"to": "west", "side": "west", "offset": [-10, 2]}]


def test_arrows_currents_and_tall_grass_are_the_zones_movers_and_grass():
    behaviors = list(BEHAVIORS)
    behaviors[1 * W + 1], behaviors[1 * W + 2], behaviors[1 * W + 3], behaviors[1 * W + 4] = 0x54, 0x58, 0x53, 0x02
    encounters = [1] * (W * H)
    z = make.zone(dict(PLACE, behaviors=behaviors, encounter_types=encounters), {"floor": "f", "light": "l"})
    assert [(s["cell"], s["way"], s["type"]) for s in z["spots"] if s["kind"] == "mover"] == [([1, 1], 3, 0), ([2, 1], 4, 0), ([3, 1], 1, 1)]
    assert z["grass"] == [[4, 1]], "tall grass only: a cave's floor rolls encounters and is no grass"
    assert zone_form.zone(z)["ledges"].movers == {(1, 1): ((1, 0), "arrow"), (2, 1): (None, "arrow"), (3, 1): ((0, 1), "current")}


def test_a_scripted_walk_is_laid_on_firereds_own_cells():
    from test_walks import FIELD, made_place
    place = dict(made_place(), map_type="MAP_TYPE_TOWN", terrains=[0] * 64, encounter_types=[0] * 64, connections=[], hidden_items=[])
    layer = make.layer(place, make.zone(place, {"floor": "f", "light": "l"}), FIELD)
    ends = {(w["actor"], w["kind"]): w["ends"] for w in layer["walks"]}
    assert ends[(0xFF, "turn")] == [{"from": [4, 5], "to": [3, 2]}] and [5, 0, 5, 0] in layer["named"]


def test_writing_a_place_adds_it_to_the_index_once(tmp_path):
    import json
    (tmp_path / "zones").mkdir()
    (tmp_path / "index.json").write_text(json.dumps({"format": 1, "zones": ["town001"], "areas": {"town": ["town001"]}, "start": {"zone": "town001", "cell": [1, 1]}}))
    for _ in range(2):
        faults = make.write(str(tmp_path), [PLACE], {"floor": "f", "light": "l"}, FIELD_OF_NOTHING)
    index = json.loads((tmp_path / "index.json").read_text())
    assert index["zones"] == ["town001", "made_house"] and index["areas"] == {"town": ["town001"], "made_house": ["made_house"]}
    assert index["start"] == {"zone": "town001", "cell": [1, 1]} and faults == {}
    assert json.loads((tmp_path / "zones" / "made_house.json").read_text())["zone"] == "made_house"
    assert json.loads((tmp_path / "layers" / "made_house.json").read_text())["firered"] == "made_house"


def test_the_layer_an_earlier_build_left_for_an_added_place_goes(tmp_path):
    """Route 16's gate house was laid on a Let's Go room until it was made of FireRed's cells: the old layer stayed in a world made
    again, both claimed the place, and the old one's old man stood on the guard's line."""
    (tmp_path / "index.json").write_text(json.dumps({"zones": [], "areas": {}}))
    (tmp_path / "layers").mkdir()
    for zone, fr in (("r016g0101", "made_house"), ("town001", "town")):
        (tmp_path / "layers" / (zone + ".json")).write_text(json.dumps({"zone": zone, "firered": fr}))
    make.write(str(tmp_path), [PLACE], {"floor": "f", "light": "l"}, FIELD_OF_NOTHING)
    assert sorted(p.name for p in (tmp_path / "layers").iterdir()) == ["made_house.json", "town001.json"]


FIELD_OF_NOTHING = {"bytes": [], "labels": {}, "handlers": []}


def test_what_firereds_own_grid_cannot_reach_either_is_no_fault_of_the_makers():
    """Dunsparce's tunnel: a part FireRed opens by the story. An elevator: no warp of its own, its way in is the game's."""
    cells = list(CELLS)
    for y in range(H):
        cells[y * W + 3] = 0x3400
    shut = dict(PLACE, cells=cells, npcs=[{"local_id": 1, "at": [5, 3]}], signs=[], coords=[])
    assert make.faults(shut, make.zone(shut, {"floor": "f", "light": "l"})) == []
    lift = dict(PLACE, warps=[])
    assert make.faults(lift, make.zone(lift, {"floor": "f", "light": "l"})) == []


def test_a_door_into_a_copied_room_arrives_where_the_room_says():
    z = make.zone(PLACE, {"floor": "f", "light": "l"}, inside={"made_town": ([4, 4], "east")})
    assert (z["doors"][0]["arrive"], z["doors"][0]["face"]) == ([4, 4], "east")


def test_ice_is_a_mover_of_its_own_type():
    behaviors = list(BEHAVIORS)
    behaviors[1 * W + 1] = 0x23
    z = make.zone(dict(PLACE, behaviors=behaviors), {"floor": "f", "light": "l"})
    assert [(s["cell"], s["way"], s["type"]) for s in z["spots"] if s["kind"] == "mover"] == [([1, 1], 0, 2)]
    assert zone_form.zone(z)["ledges"].movers == {(1, 1): (None, "ice")}


def test_a_walk_no_path_leads_along_plays_as_the_script_has_it():
    """The Game Corner's way behind its counter, DEOXYS coming down: the grid is FireRed's, so the steps are right as they stand."""
    from test_walks import build, move, RIGHT
    field = build({"Made_EventScript_Trigger": [move(1, "Made_Movement_Through"), ("end",)], "Made_Movement_Through": [RIGHT, RIGHT, 0xFE]})
    cells = list(CELLS)
    cells[1 * W + 3] = 0x3400
    cells[2 * W + 3] = cells[3 * W + 3] = cells[4 * W + 3] = 0x3400
    place = dict(PLACE, source="Made", cells=cells, npcs=[{"local_id": 1, "at": [2, 1], "script": "0x0"}], signs=[], coords=[{"at": [1, 2], "type": "trigger", "script": "Made_EventScript_Trigger"}])
    layer = make.layer(place, make.zone(place, {"floor": "f", "light": "l"}), field)
    assert [(w["kind"], w["ends"]) for w in layer["walks"]] == [("still", [{"from": [2, 1], "to": [4, 1]}])]


def test_what_a_later_layout_opens_counts_as_ground_for_the_checks():
    """Dunsparce's tunnel: the story swaps the place's layout and the far part is walked to."""
    cells = list(CELLS)
    for y in range(H):
        cells[y * W + 3] = 0x3400
    shut = dict(PLACE, cells=cells, npcs=[{"local_id": 1, "at": [4, 3], "script": "S"}], signs=[], coords=[])
    assert make.walked_ever(shut) == zone_form.fr_grid(shut)[0]
    opened = dict(shut, alt_layouts=[{"tiles": PLACE["tiles"], "cells": CELLS, "behaviors": BEHAVIORS}])
    assert (3, 3) in make.walked_ever(opened)


def test_a_floor_fallen_to_is_come_into_where_the_ice_above_breaks():
    above = dict(PLACE, behaviors=[0x26 if i == 3 * W + 4 else 0 for i in range(W * H)])
    cells = list(CELLS)
    for y in range(H):
        cells[y * W + 3] = 0x3400
    below = dict(PLACE, id="made_b1f", cells=cells, npcs=[{"local_id": 1, "at": [5, 3], "script": "S"}], signs=[], coords=[])
    made = make.zone(below, {"floor": "f", "light": "l"})
    assert make.landings(above) == [(4, 3)]
    assert make.faults(below, made) == [] and make.faults(below, made, above=above) == []


def test_a_place_the_story_gives_other_layouts_carries_each_form_s_cells():
    """A tower floor made by rule for another kind of challenge: the same size, other walls."""
    walls = list(CELLS)
    walls[1 * W + 3] = 0x3400
    z = make.zone(dict(PLACE, alt_layouts=[{"name": "knockout", "cells": walls, "behaviors": BEHAVIORS, "terrains": TERRAINS}]), {"floor": "f", "light": "l"})
    assert z["forms"] == {"knockout": {"cells": ["######", "#..#..", "#~..v.", "#.....", "#....."]}}
    assert "forms" not in make.zone(PLACE, {"floor": "f", "light": "l"})


def test_what_a_script_opens_in_a_made_place_is_a_gate_with_a_thing_to_see():
    from test_walks import build
    field = build({"Made_OnLoad": [("setmetatile", (2, 3), (2, 2), (2, 9), (2, 1)), ("end",)]})
    fr = dict(PLACE, source="Made", tilesets=["primary/building", "secondary/cave"])
    layer = make.layer(fr, make.zone(fr, {"floor": "f", "light": "l"}), field)
    # "shut" since the gate rule of 12-23: a gate says whether it stands at a new game, an added place's too
    assert layer["gates"] == [{"cells": [[3, 2]], "model": None, "make": "rock_barrier", "shut": False}]
    assert "gates" not in make.layer(PLACE, make.zone(PLACE, {"floor": "f", "light": "l"}))


def test_a_way_a_script_opens_later_has_its_door_shut_by_a_gate():
    """The Dotted Hole, Mt. Ember's Ruby Path: the cell is rock until a script sets the door's tile."""
    from test_walks import build
    field = build({"Made_OnLoad": [("setmetatile", (2, 3), (2, 2), (2, 9), (2, 0)), ("end",)]})
    cells = list(CELLS)
    cells[2 * W + 3] = 0x3400
    fr = dict(PLACE, source="Made", cells=cells, warps=PLACE["warps"] + [{"at": [3, 2], "map": "made_hole", "to": [1, 1]}])
    z = make.zone(fr, {"floor": "f", "light": "l"}, opened=make.opened(fr, field))
    assert z["cells"][2][3] == "." and [d["to"] for d in z["doors"]] == ["made_town", "made_hole"]
    assert [g["cells"] for g in make.layer(fr, z, field)["gates"]] == [[[3, 2]]]


def test_a_door_a_script_sets_on_a_way_is_there_and_shut_until_the_flag():
    """Five Isle's Rocket Warehouse: a wall until the passwords, then a door; the made place had neither."""
    from test_walks import build
    field = build({"Made_OnLoad": [("checkflag", (2, 77)), ("call_if", (1, 1), (4, "open")), ("end",)],
                   "open": [("setmetatile", (2, 3), (2, 2), (2, 9), (2, 1)), ("return",)]})
    cells = list(CELLS)
    cells[2 * W + 3] = 0x3400
    fr = dict(PLACE, source="Made", cells=cells, warps=PLACE["warps"] + [{"at": [3, 2], "map": "made_store", "to": [1, 1]}])
    z = make.zone(fr, {"floor": "f", "light": "l"}, opened=make.opened(fr, field))
    assert [d["to"] for d in z["doors"]] == ["made_town", "made_store"]
    [gate] = make.layer(fr, z, field)["gates"]
    assert gate["cells"] == [[3, 2]] and gate["shut"] and gate["opens"] == [{"flag": 77, "set": True}]


def test_a_made_place_s_furniture_answers_on_its_own_cells():
    behaviors = list(BEHAVIORS)
    behaviors[3] = 0x81
    fr = dict(PLACE, behaviors=behaviors)
    assert make.layer(fr, make.zone(fr, {"floor": "f", "light": "l"}))["acts"] == [{"cell": [3, 0], "behavior": 0x81}]


def test_a_place_one_wakes_in_has_a_heal_spot_where_firered_wakes(tmp_path):
    (tmp_path / "index.json").write_text('{"format": 1, "zones": [], "areas": {}}', encoding="utf-8")
    make.write(str(tmp_path), [PLACE], {"floor": "f", "light": "l"}, heals={"made_house": (2, 3)})
    zone = json.loads((tmp_path / "zones" / "made_house.json").read_text(encoding="utf-8"))
    (spot,) = [s for s in zone["spots"] if s["kind"] == "heal"]
    assert spot == {"id": "made_house:heal:0", "kind": "heal", "cell": [2, 3], "at": [2.5, 0.0, 3.5], "facing": "north"}
    assert not [s for s in make.zone(PLACE, {"floor": "f", "light": "l"})["spots"] if s["kind"] == "heal"]


def test_a_made_place_s_trainer_who_looks_at_a_wall_is_turned():
    fr = dict(PLACE, npcs=[{"local_id": 1, "at": [1, 1], "graphics": "OBJ_EVENT_GFX_BOY", "movement": "MOVEMENT_TYPE_FACE_LEFT", "trainer_sight": "3"}])
    assert make.layer(fr, make.zone(fr, {"floor": "f", "light": "l"}))["faces"]["npc:1"] in ("east", "south")


def test_a_made_place_s_gate_stands_on_firereds_own_cell_wall_or_not():
    """Two Island's game corner: the counter a script opens was moved to the floor beside it and the Daddy shut in for good."""
    field = build({"Made_OnLoad": [("setmetatile", (2, 0), (2, 2), (2, 0), (2, 0)), ("end",)]})
    place = dict(PLACE, source="Made")
    assert make.layer(place, make.zone(place, {"floor": "f", "light": "room"}), field)["gates"][0]["cells"] == [[0, 2]]


def test_an_added_zone_says_fire_red_s_second_tileset_for_the_maker_s_wall():
    place = dict(PLACE, source="Made", tilesets=["primary/building", "secondary/pokemon_center"])
    assert make.zone(place, {"floor": "ground", "light": "room"})["tileset"] == "pokemon_center"
    assert "tileset" not in make.zone(dict(place, tilesets=[]), {"floor": "ground", "light": "room"})


def test_a_town_s_and_a_route_s_path_tiles_are_path_floor():
    """FireRed's sand and dirt path tiles (looked at, by tileset and number) on walked ground of an open-air place."""
    cells = list(CELLS)
    cells[1 * W + 1] = 0x3000 | 0x0DC      # sand path, the general tileset
    cells[1 * W + 2] = 0x3000 | 0x0D9      # dirt path
    cells[1 * W + 3] = 0x3000 | (640 + 0x11A)      # the Sevii tileset's own
    cells[1 * W + 4] = 0x3000 | 0x008      # grass
    cells[0] = 0x3400 | 0x0DC      # blocked: no floor at all
    place = dict(PLACE, map_type="MAP_TYPE_ROUTE", cells=cells, tilesets=["primary/general", "secondary/sevii_islands_123"])
    z = make.zone(place, {"floor": "a_grass", "light": "day"})
    assert z["floor"][1] == " pppff" and z["floor"][0] == " " * W and z["floor_kinds"] == {"f": "a_grass", "p": "path"}
    # indoors the same numbers are a room's tiles
    room = make.zone(dict(PLACE, cells=cells, tilesets=["primary/general", "secondary/sevii_islands_123"]), {"floor": "woodenfloor", "light": "room"})
    assert room["floor_kinds"] == {"f": "woodenfloor"} and "p" not in "".join(room["floor"])


def test_a_made_place_keeps_fire_red_s_boulder_switches_and_holes():
    """Tanoby Key: seven switches and not one on the made floor's layer, so no boulder ever stayed."""
    behaviors = list(BEHAVIORS)
    behaviors[3], behaviors[4] = 0x20, 0x66
    fr = dict(PLACE, behaviors=behaviors)
    got = make.layer(fr, make.zone(fr, {"floor": "f", "light": "l"}))["acts"]
    assert [a["behavior"] for a in got] == [0x20, 0x66], got


def test_a_door_s_cell_is_walked_though_fire_red_s_door_metatile_is_blocked():
    """The game refuses a zone with a door on a blocked cell: seventeen places stood as their old maps and no one walked between the two."""
    cells = list(PLACE["cells"])
    width = len(PLACE["tiles"][0])
    fr = dict(PLACE, cells=cells)
    for warp in fr["warps"]:
        cells[warp["at"][1] * width + warp["at"][0]] |= 0x400
    got = make.zone(fr, {"floor": "f", "light": "l"})
    assert got["doors"] and all(got["cells"][y][x] == "." and got["floor"][y][x] != " " for d in got["doors"] for x, y in d["cells"])


def test_every_warp_s_cell_is_walked_one_only_arrived_on_too():
    """Three doors of the made world landed one in a wall."""
    width = len(PLACE["tiles"][0])
    fr = dict(PLACE, cells=[c | 0x400 for c in PLACE["cells"]])
    got = make.zone(fr, {"floor": "f", "light": "l"})
    assert all(got["cells"][w["at"][1]][w["at"][0]] in ".~" for w in fr["warps"]), width


def test_a_door_to_a_place_let_s_go_has_leads_to_its_zone(tmp_path):
    """Celadon's prize room: its door named FireRed's `celadon`, no zone, and the game dropped it: who walked in stayed."""
    (tmp_path / "zones").mkdir()
    (tmp_path / "layers").mkdir()
    door = {"id": "r:door:0", "cells": [[4, 8]], "dir": "south", "to": "celadon", "arrive": [39, 20], "face": "south"}
    files = {"zones/town007": {"zone": "town007", "cells": ["...", ".#.", "..."], "doors": []},
             "zones/r": {"zone": "r", "cells": ["..."], "doors": [door]},
             "layers/town007": {"zone": "town007", "firered": "celadon", "cells": {"warp:39,20": [1, 0]}}}
    for name, data in files.items():
        (tmp_path / (name + ".json")).write_text(json.dumps(data))
    make.retarget(str(tmp_path), ["r"])
    got = json.loads((tmp_path / "zones" / "r.json").read_text())["doors"][0]
    assert (got["to"], got["arrive"]) == ("town007", [1, 0])


def test_thin_ice_on_an_added_place_is_named_to_the_game():
    """Icefall Cave 1F: a made cell has no behaviour, so its thin ice never gave way and no fall led to the pocket with HM07."""
    behaviors = list(BEHAVIORS)
    behaviors[2 * W + 3], behaviors[3 * W + 3] = 0x26, 0x27  # thin ice, cracked ice
    place = dict(PLACE, behaviors=behaviors)
    layer = make.layer(place, make.zone(place, {"floor": "woodenfloor", "light": "room"}))
    assert layer["acts"] == [{"cell": [3, 2], "behavior": 0x26}, {"cell": [3, 3], "behavior": 0x27}]


def test_lets_gos_own_door_on_a_way_into_an_added_place_leads_there(tmp_path):
    """Route 16's gate made from FireRed's cells: the road's doors still led into Let's Go's own gate room, which holds nothing of FireRed's."""
    for sub in ("zones", "layers"):
        (tmp_path / sub).mkdir()
    door = lambda cells, to, arrive: {"cells": cells, "to": to, "arrive": arrive}
    zones = {"road": {"doors": [door([[20, 12], [20, 13]], "lg_room", [2, 7]), door([[5, 5]], "other", [1, 1])]},
             "made": {"doors": [door([[1, 12]], "road", [20, 12]), door([[9, 16]], "road", [5, 5])]}, "lg_room": {"doors": []}, "other": {"doors": []}}
    for name, data in zones.items():
        (tmp_path / "zones" / (name + ".json")).write_text(json.dumps(data))
    for zone, place in (("road", "route"), ("made", "gate"), ("other", "house")):
        (tmp_path / "layers" / (zone + ".json")).write_text(json.dumps({"zone": zone, "firered": place, "cells": {}}))
    make.lead_in(str(tmp_path), ["made"])
    ways = json.loads((tmp_path / "zones" / "road.json").read_text())["doors"]
    assert (ways[0]["to"], ways[0]["arrive"]) == ("made", [1, 12]), "the door on the way in"
    assert ways[1]["to"] == "other", "a door to a room that holds a place of FireRed's stays"


def test_a_hot_spring_s_cells_are_named_so_water_is_laid_over_them():
    # BUG-18d92d0a: Ember Spa had no water. FireRed walks in a hot spring (behaviour 0x28): the cell stays walked, and is named.
    spa = dict(PLACE, behaviors=[0x28 if i == 2 * W + 2 else b for i, b in enumerate(BEHAVIORS)])
    z = make.zone(spa, {"floor": "woodenfloor", "light": "room"})
    assert z["hot"] == [[2, 2]] and z["cells"][2][2] == "."
    assert "hot" not in make.zone(PLACE, {"floor": "woodenfloor", "light": "room"})


def test_firereds_small_pond_is_a_shallow_sheet_of_water():
    """Four Island's two ponds were plain lawn: MB_PUDDLE, walked through."""
    behaviors = list(PLACE["behaviors"])
    ground = make.zone(PLACE, {"floor": "f", "light": "l"})["cells"]
    y, x = next((y, x) for y, row in enumerate(ground) for x, c in enumerate(row) if c == ".")
    behaviors[y * len(ground[0]) + x] = 0x16
    assert make.zone(dict(PLACE, behaviors=behaviors), {"floor": "f", "light": "l"})["hot"] == [[x, y]]


def test_a_made_wall_or_cliff_never_shuts_a_cell_pair_fire_red_joins():
    """A way through a cave: every cell FireRed walks, and every ledge it hops, is walked or hopped in the zone made of it."""
    cells = [0x3400 if (x + 2 * y) % 5 == 0 else 0x3000 for y in range(H) for x in range(W)]
    behaviors = list(BEHAVIORS)
    for at, ledge in ((7, 0x38), (13, 0x39), (19, 0x3A), (22, 0x3B)):
        behaviors[at] = ledge
    for kind in ("MAP_TYPE_UNDERGROUND", "MAP_TYPE_ROUTE"):
        place = dict(PLACE, id="made_way", map_type=kind, cells=cells, behaviors=behaviors, npcs=[], signs=[], coords=[], warps=[])
        walked, ledges = zone_form.fr_grid(place)
        rows = make.zone(place, {"floor": "ground", "light": "room"})["cells"]
        shut = [(x, y) for x, y in walked if rows[y][x] not in ".~"] + [(x, y) for x, y in ledges if rows[y][x] != make.LEDGES[ledges[(x, y)]]]
        assert len(ledges) == 5 and shut == [], kind


def test_a_made_place_s_fall_is_named_as_a_current_so_nobody_walks_up_it():
    """FireRed's waterfall is open floor to its collision (Cape Brink, Icefall Cave's entrance): the layer says it, as a matched zone's."""
    behaviors, terrains = list(BEHAVIORS), list(TERRAINS)
    behaviors[1 * W + 2], behaviors[1 * W + 3] = 0x13, 0x51
    terrains[1 * W + 2] = terrains[1 * W + 3] = 2
    place = dict(PLACE, behaviors=behaviors, terrains=terrains, npcs=[])
    layer = make.layer(place, make.zone(place, {"floor": "f", "light": "l"}))
    assert layer["currents"] == [[2, 1, "waterfall"], [3, 1, "west"]]


def test_a_counter_of_firered_s_is_said_in_the_made_room():
    # the made grid only says blocked: without the behaviour nobody behind the counter answers across it
    behaviors = list(BEHAVIORS)
    behaviors[3] = anchors.COUNTER
    place = dict(PLACE, behaviors=behaviors)
    layer = make.layer(place, make.zone(place, {"floor": "f", "light": "l"}))
    assert layer["acts"] == [{"cell": [3, 0], "behavior": 128}]


def test_a_wall_on_a_cell_s_edge_is_said_in_the_made_room():
    # both cells stay open floor: only the mark says the step between them is refused
    behaviors = list(BEHAVIORS)
    behaviors[2 * W + 2] = 0x32      # MB_IMPASSABLE_NORTH
    place = dict(PLACE, behaviors=behaviors)
    made = make.zone(place, {"floor": "f", "light": "l"})
    assert made["cells"][2][2] == "." and made["cells"][1][2] == "."
    assert make.layer(place, made)["acts"] == [{"cell": [2, 2], "behavior": 50}]


def test_a_stair_warp_is_said_in_the_made_room():
    behaviors = list(BEHAVIORS)
    behaviors[4 * W + 2] = 0x6C      # MB_UP_RIGHT_STAIR_WARP on the warp's own cell
    place = dict(PLACE, behaviors=behaviors)
    assert make.layer(place, make.zone(place, {"floor": "f", "light": "l"}))["acts"] == [{"cell": [2, 4], "behavior": 108}]


def test_the_ground_a_step_sounds_on_is_said_in_the_made_place():
    behaviors = list(BEHAVIORS)
    behaviors[2 * W + 2], behaviors[2 * W + 3] = 0x21, 0x17
    place = dict(PLACE, behaviors=behaviors)
    acts = make.layer(place, make.zone(place, {"floor": "f", "light": "l"}))["acts"]
    assert [(a["cell"], a["behavior"]) for a in acts] == [([2, 2], 33), ([3, 2], 23)]


def test_a_place_with_no_way_in_of_its_own_keeps_all_its_cells(tmp_path):
    """FireRed enters a lift by a script's warp: no door, no join. Its 15 cells were shut as water behind rocks, so no lift worked."""
    (tmp_path / "zones").mkdir()
    (tmp_path / "layers").mkdir()

    def write(name, rows, cells):
        (tmp_path / "zones" / (name + ".json")).write_text(json.dumps({"zone": name, "cells": rows, "joins": []}))
        (tmp_path / "layers" / (name + ".json")).write_text(json.dumps({"cells": cells}))

    write("lift", ["#####", ".....", ".....", ".....", "#####"], {})
    write("pond", ["..#~~", "..#~~", "..###"], {"warp:0": [0, 0]})
    make.behind(str(tmp_path), ["lift", "pond"])
    shut = lambda name: json.loads((tmp_path / "layers" / (name + ".json")).read_text()).get("blocked", [])
    assert shut("lift") == []
    assert sorted(tuple(b["cell"]) for b in shut("pond")) == [(3, 0), (3, 1), (4, 0), (4, 1)], "water behind rocks in a place with a door stays shut"


def test_floor_a_fire_red_walk_crosses_is_never_shut_as_water_behind_the_rocks(tmp_path):
    """Two Island's Daddy paces behind his counter, where no door's ground reaches: shut, the walk stood him in a wall."""
    (tmp_path / "zones").mkdir()
    (tmp_path / "layers").mkdir()
    walk = {"actor": 1, "kind": "turn", "steps": ["left", "right", "right"], "ends": [{"from": [4, 0], "to": [5, 0]}]}
    (tmp_path / "zones" / "room.json").write_text(json.dumps({"zone": "room", "cells": ["..#...", "..####"], "joins": []}))
    (tmp_path / "layers" / "room.json").write_text(json.dumps({"cells": {"warp:0": [0, 0]}, "walks": [walk, {"actor": walks.CAMERA, "kind": "straight", "steps": ["right"], "ends": [{"from": [3, 1], "to": [4, 1]}]}]}))
    make.behind(str(tmp_path), ["room"])
    shut = json.loads((tmp_path / "layers" / "room.json").read_text()).get("blocked", [])
    assert shut == [], "every cell of the row is the walk's"


@pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
def test_in_no_made_place_does_a_walk_cross_a_cell_shut_as_water_behind_the_rocks():
    world = os.environ["FIRERED_MADE_WORLD"]
    lost = []
    for path in glob.glob(os.path.join(world, "layers", "*.json")):
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
        shut = {tuple(b["cell"]) for b in data.get("blocked", []) if b["what"] == make.BEHIND}
        for walk in data.get("walks", []) if shut else []:
            for end in walk["ends"] if walk["actor"] != walks.CAMERA else []:
                path_cells = [tuple(end["from"])] + [walks._after(end["from"], walk["steps"][:i + 1]) for i in range(len(walk["steps"]))]
                lost += [(data["zone"], walk.get("label"), c) for c in path_cells if c in shut]
    assert not lost, "%d: %s" % (len(lost), lost)


def test_a_hot_spring_s_shut_cells_are_a_pool_and_not_rock():
    """Ember Spa's two pools, where its falls land, were rock: the walked spring cells alone were named. The shut ones are FireRed's water too."""
    ground = make.zone(PLACE, {"floor": "f", "light": "l"})["cells"]
    y, x = next((y, x) for y, row in enumerate(ground) for x, c in enumerate(row) if c == "#")
    behaviors = list(PLACE["behaviors"])
    behaviors[y * len(ground[0]) + x] = 0x28
    z = make.zone(dict(PLACE, behaviors=behaviors), {"floor": "f", "light": "l"})
    assert z["pools"] == [[x, y]] and z["cells"][y][x] == "#", "shut to the walker as before"
    assert "pools" not in make.zone(PLACE, {"floor": "f", "light": "l"})


def test_the_safari_s_secret_house_gets_no_healing_machine():
    """BUG-5e1a7bf3: tile 0x2C5 is the west cell of the Trainer Tower's healing machine; in the Safari Zone's buildings it is a corner of a
    desk, and the secret house stood a Center's machine and its great screen there."""
    tiles = [[0, 0x2C5]]
    place = lambda second: {"tilesets": ["primary/building", "secondary/" + second], "npcs": []}
    assert make.healer_cell(tiles, place("safari_zone_building"), [], {}, set()) is None
    assert make.healer_cell(tiles, place("trainer_tower"), [], {}, set()) == [1, 0]


def test_a_gem_that_lies_on_a_flat_stone_has_that_stand_in_an_added_place(tmp_path):
    """The Ruby and the Sapphire lie on a flat square stone FireRed draws under them: the cell takes that stand and no wall of rock
    (BUG-5e1a7c10: an added place's layer never asked for one, and the cave's own rock stood there)."""
    rows = ["XXXXXX", "X.....", "X..X..", "X.....", "X....."]
    cells = [0x0400 if c == "X" else 0x3000 for row in rows for c in row]
    cells[2 * W + 3] |= 852
    place = dict(PLACE, id="made_cave", map_type="MAP_TYPE_UNDERGROUND", tiles=rows, cells=cells, terrains=[0] * (W * H), behaviors=[0] * (W * H),
                 tilesets=["primary/general", "secondary/mt_ember"], npcs=[{"local_id": 1, "at": [3, 2], "graphics": "OBJ_EVENT_GFX_RUBY"}],
                 signs=[], coords=[], warps=[{"at": [2, 4], "map": "made_town", "to": [7, 8]}])
    (tmp_path / "index.json").write_text('{"format": 1, "zones": [], "areas": {}}', encoding="utf-8")
    make.write(str(tmp_path), [place], {"floor": "f", "light": "l"}, FIELD_OF_NOTHING)
    zone = json.loads((tmp_path / "zones" / "made_cave.json").read_text(encoding="utf-8"))
    layer = json.loads((tmp_path / "layers" / "made_cave.json").read_text(encoding="utf-8"))
    assert {"cell": [3, 2], "what": "what the thing lies on", "piece": "stone_stand"} in layer.get("blocked", [])
    assert zone["cells"][2][3] == "."      # floor under the stone; the layer's row shuts it
    assert layer["shown"]["npc:1"] == [3.5, 0.26, 2.5]      # the gem lies on the stone's top, not inside its block


def test_a_silph_co_room_s_tile_numbers_are_written_for_the_maker():
    tiles, forms = make.tiles_of(dict(PLACE, tilesets=["primary/building", "secondary/silph_co"]))
    assert len(tiles) == H and tiles[0][0] == CELLS[0] & 0x3FF


def test_a_lab_room_s_tile_numbers_are_written_for_the_maker():
    """BUG-5e1a7c2e: what lies on Three Island's display case is a picture alone (metatile 806 on 814), so the maker reads the tiles."""
    tiles, _ = make.tiles_of(dict(PLACE, tilesets=["primary/building", "secondary/lab"]))
    assert len(tiles) == H and tiles[0][0] == CELLS[0] & 0x3FF


def real(name):
    """FireRed's own place `name` as data/world.json holds it; the test is skipped where a tree holds none."""
    path = os.path.join(os.path.dirname(__file__), "..", "..", "..", "data", "world.json")
    if not os.path.isfile(path):
        pytest.skip("no data/world.json in this tree")
    with open(path, encoding="utf-8") as f:
        return next(m for m in json.load(f)["maps"] if m["id"] == name)


def test_fire_red_s_own_tiles_hold_the_case_s_pair_at_three_island_s_cell_alone():
    """BUG-5e1a7c2e: made_tiled lays the rock where 806 lies on 814; Three Island's case is at (2,1)."""
    tiles, _ = make.tiles_of(real("three_island_house1"))
    assert [(x, z) for z, row in enumerate(tiles[:-1]) for x, tile in enumerate(row) if tile == 806 and tiles[z + 1][x] == 814] == [(2, 1)]


@pytest.mark.parametrize("name,kind,cells", [
    ("icefall_cave_1f", "snow_lumps", 1), ("mt_ember_ruby_path_b3f", "floor_crack", 10), ("mt_ember_ruby_path_b3f", "sand_dimples", 1),
    ("three_island_house1", "door_mat", 2), ("celadon_prize_room", "door_mat", 3),
    ("route16_gate_1f", "door_mat", 12), ("route16_gate_1f", "blue_carpet", 33)])
def test_a_mark_firered_draws_on_a_floor_or_a_rock_s_top_is_named_in_the_layer(name, kind, cells):
    """FireRed's snow lumps, cracks, dimples, gravel, exit mats and the gate's carpet had nothing of ours on their cells (R15)."""
    marks = [m for m in make.marks_of(real(name)) if m[2] == kind]
    assert len(marks) >= cells and len({(x, z) for x, z, _ in marks}) == len(marks), (name, kind, marks)


def test_a_mark_s_tile_number_is_its_own_tileset_s():
    assert make.marks_of(dict(PLACE, tilesets=["primary/building", "secondary/trainer_tower"])) == []


def test_a_tile_laid_as_ground_takes_no_mark():
    """BUG-5e1a7c48: two tiles of Birth Island's grey ground were answered twice, as floor and as a mark lying on it."""
    place = dict(PLACE, tilesets=["primary/general", "secondary/sevii_islands_67"], tiles=["...."], cells=[0x359, 0x35A, 0x332, 0x008])
    assert make.marks_of(place) == []
    assert make.marks_of(real("birth_island_exterior")) == []


def test_no_mark_names_a_tile_a_ground_table_names():
    from world import added_cells
    bad = [(name, hex(m)) for name, marks in make.MARKS.items() for m in marks
           if added_cells.ground_tile(["primary/" + name, "secondary/" + name], m)]
    assert bad == []


def test_lone_trees_and_who_stands_or_walks_on_their_cells():
    """Told, not judged yet: a person or an event of the place on a lone tree's cells, beside the stem (Birth Island: DEOXYS)."""
    sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "world"))
    import make_zone
    for name in ("birth_island_exterior", "green_path", "safari_zone_center", "safari_zone_east", "safari_zone_north", "safari_zone_west", "water_path"):
        place = real(name)
        letters = make.wall_kinds.of(place, make.zone(place, {"floor": "lawn", "light": "day"})["cells"])
        timber = {(x, z) for z, row in enumerate(letters) for x, c in enumerate(row) if c == "t"}
        people = {tuple(e["at"]) for key in ("npcs", "coords", "signs") for e in place.get(key, []) or []}
        with open(os.path.join(os.path.dirname(__file__), "..", "..", "..", "data", "field.json"), encoding="utf-8") as f:
            field = json.load(f)
        for walk in make.layer(place, make.zone(place, {"floor": "lawn", "light": "day"}), field)["walks"]:      # the cells a scene's walk crosses
            for end in walk.get("ends", []):
                (x0, z0), (x1, z1) = end["from"], end["to"]
                people |= {(x, z0) for x in range(min(x0, x1), max(x0, x1) + 1)} | {(x1, z) for z in range(min(z0, z1), max(z0, z1) + 1)}
        for cells, x, z in make_zone.lone_trees(timber):
            print(name, "stem", (x, z), "tree cells", sorted(cells), "people and events on them", sorted(people & cells))
        if name == "birth_island_exterior":      # D-2172: DEOXYS is walked down over the tip's tree, and stands behind it at its spot
            made = make.zone(place, {"floor": "lawn", "light": "day"})
            made = dict(made, cells=["".join("#" if c == "t" else d for c, d in zip(a, b)) for a, b in zip(letters, made["cells"])])
            firs = [dict(at=[x, 0, z], scale=[0.6] * 3) for _, x, z in make_zone.lone_trees(timber)]
            cone = [(0.0, 1.25), (4.15, 0.0)]      # (the fir the maker stands there: 0.75 wide to each side)
            over = {(x, z) for x, z, _ in make_zone.walked_over(made, make.layer(place, made, field)["walks"], firs, cone)}
            assert {(15, 4), (15, 5)} <= over and (15, 3) not in over, over


def test_the_sides_of_birth_island_s_great_tree_are_tree():
    """BUG-5e1a7c48: metatiles 0x360 and 0x362 are the crown's two sides; unread they took no tree and the great tree was not whole."""
    assert [make.wall_kinds.LOOKED_AT.get(('secondary/sevii_islands_67', m)) for m in (0x360, 0x361, 0x362)] == ['t', 't', 't']


SPECKS = {"mt_ember_ruby_path_1f": [(25, 8), (17, 10), (23, 15), (21, 17)], "mt_ember_ruby_path_b1f": [(1, 7), (3, 11), (6, 20)],
          "mt_ember_ruby_path_b2f": [(13, 1), (7, 3)], "mt_ember_ruby_path_b3f": [(5, 5), (13, 5), (3, 14), (7, 14), (3, 18), (21, 18), (6, 19)],
          "mt_ember_summit_path_1f": [(10, 2), (12, 3)], "mt_ember_summit_path_2f": [(40, 8), (28, 9), (25, 11), (13, 20), (16, 21), (15, 27), (11, 32), (7, 36), (9, 39)],
          "mt_ember_summit_path_3f": [(12, 6), (10, 8)]}


@pytest.mark.parametrize("name", sorted(SPECKS))
def test_mt_ember_s_pale_speck_patches_have_a_mark(name):
    """Metatiles 0x321 and 0x323, pale specks on the floor, had nothing of ours (R15)."""
    assert sorted((x, z) for x, z, kind in make.marks_of(real(name)) if kind == "pale_specks") == sorted(SPECKS[name])


def test_a_pale_speck_tile_is_marked_on_a_made_up_floor_of_mt_ember_alone():
    made = dict(tilesets=["primary/general", "secondary/mt_ember"], tiles=["..."], cells=[0x321, 0x1, 0x323])
    assert make.marks_of(made) == [[0, 0, "pale_specks"], [2, 0, "pale_specks"]]
    assert make.marks_of(dict(made, tilesets=["primary/general", "secondary/cinnabar_island"])) == []


def test_the_round_grey_marks_of_navel_rock_s_floor_are_named_wherever_firered_lays_their_four_tiles():
    cells = {(x, z) for x, z, mark in make.marks_of(real("dotted_hole_b1f")) if mark == "floor_blot"}
    assert cells == {(3, 2), (4, 2), (3, 3), (4, 3), (9, 7), (10, 7), (9, 8), (10, 8)}
    place = dict(PLACE, tilesets=["primary/general", "secondary/navel_rock"], tiles=["..."], cells=[0x2D5, 0x2DE, 0x281])
    assert make.marks_of(place) == [[0, 0, "floor_blot"], [1, 0, "floor_blot"]]


def test_the_round_marks_of_altering_cave_s_floor_are_named_as_navel_rock_s():
    """BUG-5e1a7c4c: FireRed lays the same four tile numbers there, of the Rock Tunnel's own tileset: three blocks of two by two."""
    cells = {(x, z) for x, z, mark in make.marks_of(real("altering_cave")) if mark == "floor_blot"}
    assert cells == {(x + i, z + k) for x, z in ((17, 13), (20, 15), (18, 17)) for i in (0, 1) for k in (0, 1)}


def test_the_shut_cells_firered_draws_slate_are_told():
    """BUG-5e1a7c4c: Navel Rock's base is slate, palette 12; its boulders are dark there."""
    cells = ['##.', '##.']
    place = dict(tilesets=['primary/general', 'secondary/navel_rock'], cells=[0x317, 0x32d, 0x32c, 0x282, 0x291, 0x32c])
    assert wall_kinds.slate(place, cells) == [[0, 0], [1, 0]]
    assert wall_kinds.slate(dict(place, tilesets=['primary/general', 'secondary/cave']), cells) == []


def test_firered_s_snow_lumps_on_an_ice_cave_s_floor_are_told_from_his_capped_rocks():
    """BUG-5e1a7c4b: a capped rock and a white lump with a blue foot are two things FireRed draws."""
    cells = ['####']
    place = dict(tilesets=['primary/general', 'secondary/seafoam_islands'], cells=[0x282, 0x283, 0x33F, 0x35F])
    found = [[x, 0, 1, 1] for x in range(4)]
    assert wall_kinds.snow_lumps(place, cells, found) == [[1, 0], [2, 0]]
    assert wall_kinds.snow_lumps(dict(place, tilesets=['primary/general', 'secondary/navel_rock']), cells, found) == []


def test_firered_s_rubble_is_told_by_its_tileset_and_not_by_a_number():
    """BUG-5e1a7c4c, rule R1: Seafoam's 0x283 is one lump of snow, and Navel Rock's 0x317 is a heap of pebbles."""
    cells = ['####']
    place = lambda t, tiles: dict(tilesets=['primary/general', 'secondary/' + t], cells=tiles)
    found = [[x, 0, 1, 1] for x in range(4)]
    assert wall_kinds.rubble(place('navel_rock', [0x282, 0x283, 0x317, 0x291]), cells, found) == [[1, 0], [2, 0]]
    assert wall_kinds.rubble(place('seafoam_islands', [0x282, 0x283, 0x33F, 0x291]), cells, found) == []
    for t in ('rock_tunnel', 'cave', 'mt_ember'):
        assert wall_kinds.rubble(place(t, [0x282, 0x283, 0x291, 0x291]), cells, found) == [[1, 0]], t


def test_firered_s_small_rubble_is_told_apart_from_its_boulder():
    place = real("dotted_hole_b2f")
    cells = ["#" * len(place["tiles"][0])] * len(place["tiles"])
    found = wall_kinds.bouldered(place, cells, cells)[1]
    assert wall_kinds.rubble(place, cells, found) == [[8, 3], [2, 7], [9, 8]]


def test_the_small_ice_pebbles_of_icefall_cave_s_floor_are_named_on_every_cell_that_wears_them():
    """BUG-5e1a7c34: a 2x2 block of small pebble heaps (tiles 0x2D5, 0x2D6 over 0x2DD, 0x2DE of the Seafoam set) had nothing of ours."""
    tiles, seen = {0x2D5, 0x2D6, 0x2DD, 0x2DE}, []
    for name in ("icefall_cave_entrance", "icefall_cave_1f", "icefall_cave_b1f", "icefall_cave_back", "seafoam_islands_1f", "seafoam_islands_b1f", "seafoam_islands_b2f", "seafoam_islands_b3f", "seafoam_islands_b4f"):
        place = real(name)
        assert place["tilesets"][1].endswith("/seafoam_islands"), name
        w = len(place["tiles"][0])
        worn = {(i % w, i // w) for i, c in enumerate(place["cells"]) if c & 0x3FF in tiles}
        assert worn == {(x, z) for x, z, mark in make.marks_of(place) if mark == "pebble_heap"}, name
        seen += [(name, c) for c in worn]
    assert ("icefall_cave_entrance", (10, 22)) in seen and ("icefall_cave_b1f", (8, 9)) in seen

def _fire_red_wall_over_floor(tileset, secondary):
    """FireRed's cave wall faces over its floor, by the cells of every layout of the tileset, drawn from the tileset's own files."""
    import numpy as np
    import struct
    from PIL import Image
    root = os.environ.get('FIRERED_POKEFIRERED') or os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'reference', 'pokefirered')
    if not os.path.isdir(os.path.join(root, 'data/tilesets/secondary', secondary)):
        pytest.skip("FireRed's tiles are not linked here")

    def palette(path):
        with open(path) as f:
            lines = f.read().split('\n')
        return [tuple(int(v) for v in lines[3 + i].split()) for i in range(int(lines[2]))]
    primary, own = (os.path.join(root, 'data/tilesets', where) for where in ('primary/general', 'secondary/' + secondary))
    palettes = [palette(os.path.join(primary, 'palettes/%02d.pal' % i)) for i in range(7)] + [palette(os.path.join(own, 'palettes/%02d.pal' % i)) for i in range(7, 13)]
    sheets = []
    for folder in (primary, own):
        a = np.asarray(Image.open(os.path.join(folder, 'tiles.png')))
        sheets.append([a[y:y + 8, x:x + 8] for y in range(0, a.shape[0], 8) for x in range(0, a.shape[1], 8)])
    with open(os.path.join(primary, 'metatiles.bin'), 'rb') as f:
        first = f.read()
    with open(os.path.join(own, 'metatiles.bin'), 'rb') as f:
        second = f.read()

    def light(metatile):
        data, at = (first, metatile) if metatile < 640 else (second, metatile - 640)
        out = np.zeros((16, 16, 3))
        for k, entry in enumerate(struct.unpack_from('<8H', data, at * 16)):
            tile, p = entry & 0x3ff, entry >> 12
            sheet, tile = (sheets[0], tile) if tile < 640 else (sheets[1], tile - 640)
            if tile >= len(sheet) or p >= len(palettes):
                continue
            a = sheet[tile][::-1 if entry >> 11 & 1 else 1, ::-1 if entry >> 10 & 1 else 1]
            y0, x0 = k % 4 // 2 * 8, k % 2 * 8
            colours = np.array(palettes[p], float)[a]
            out[y0:y0 + 8, x0:x0 + 8] = np.where(((k >= 4) & (a == 0))[..., None], out[y0:y0 + 8, x0:x0 + 8], colours)
        return float((out * (0.2126, 0.7152, 0.0722)).sum(axis=2).mean())
    with open(os.path.join(root, 'data/layouts/layouts.json')) as f:
        layouts = [l for l in json.load(f)['layouts'] if l.get('secondary_tileset') == tileset]
    walls, floors = {}, {}
    for layout in layouts:
        with open(os.path.join(root, layout['blockdata_filepath']), 'rb') as f:
            raw = f.read()
        for word in struct.unpack('<%dH' % (len(raw) // 2), raw):
            tile, shut = word & 0x3ff, word >> 10 & 3
            if shut and tile in (0x290, 0x292, 0x299, 0x29b, 0x29c, 0x2c4, 0x2c6, 0x2c7):
                walls[tile] = walls.get(tile, 0) + 1
            elif not shut and tile == 0x281:
                floors[tile] = floors.get(tile, 0) + 1
    mean = lambda cells: sum(light(t) * n for t, n in cells.items()) / sum(cells.values())
    return mean(walls) / mean(floors)


@pytest.mark.parametrize('tileset, secondary, said', [('gTileset_NavelRock', 'navel_rock', 'navel_rock'), ('gTileset_SeafoamIslands', 'seafoam_islands', 'seafoam_islands'),
                                                      ('gTileset_DiglettsCave', 'digletts_cave', 'digletts_cave')])
def test_the_dress_s_wall_over_floor_is_fire_red_s_own(tileset, secondary, said):
    """BUG-5e1a7c6d: the figure the walls are held to is read from FireRed's own tiles."""
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'world', 'dress.json'), encoding='utf-8') as f:
        assert json.load(f)['wall_over_floor'][said] == pytest.approx(_fire_red_wall_over_floor(tileset, secondary), abs=0.02)


def test_the_cells_fire_red_draws_white_on_icefall_s_walls_are_read_from_its_own_tiles():
    """BUG-5e1a7c4b: snow covers every shut cell FireRed draws white, the rounded foot of a wall included."""
    import wall_kinds
    white = _fire_red_white('gTileset_SeafoamIslands', 'seafoam_islands')
    assert {0x291, 0x355, 0x356} <= white and 0x2C6 not in white and 0x299 not in white
    assert wall_kinds.SNOW_WHITE == white | {0x2D7}, 'and 0x2D7, a lump of snow on white'
    place = real('icefall_cave_1f')
    w = len(place['tiles'][0])
    cells = ['#' * w] * (len(place['cells']) // w)
    assert [17, 19] in wall_kinds.snow_white(place, cells), "the outer wall's rounded foot"


def _fire_red_white(tileset, secondary):
    """The metatiles FireRed's Icefall shuts a cell with that are white over seven tenths, drawn from the tileset's own files."""
    import numpy as np
    import struct
    from PIL import Image
    root = os.environ.get('FIRERED_POKEFIRERED') or os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'reference', 'pokefirered')
    if not os.path.isdir(os.path.join(root, 'data/tilesets/secondary', secondary)):
        pytest.skip("FireRed's tiles are not linked here")

    def palette(path):
        with open(path) as f:
            lines = f.read().split('\n')
        return [tuple(int(v) for v in lines[3 + i].split()) for i in range(int(lines[2]))]
    primary, own = (os.path.join(root, 'data/tilesets', where) for where in ('primary/general', 'secondary/' + secondary))
    palettes = [palette(os.path.join(primary, 'palettes/%02d.pal' % i)) for i in range(7)] + [palette(os.path.join(own, 'palettes/%02d.pal' % i)) for i in range(7, 13)]
    sheets = []
    for folder in (primary, own):
        a = np.asarray(Image.open(os.path.join(folder, 'tiles.png')))
        sheets.append([a[y:y + 8, x:x + 8] for y in range(0, a.shape[0], 8) for x in range(0, a.shape[1], 8)])
    data = []
    for folder in (primary, own):
        with open(os.path.join(folder, 'metatiles.bin'), 'rb') as f:
            data.append(f.read())

    def white(metatile):
        of, at = (data[0], metatile) if metatile < 640 else (data[1], metatile - 640)
        out = np.zeros((16, 16, 3))
        for k, entry in enumerate(struct.unpack_from('<8H', of, at * 16)):
            tile, p = entry & 0x3ff, entry >> 12
            sheet, tile = (sheets[0], tile) if tile < 640 else (sheets[1], tile - 640)
            if tile >= len(sheet) or p >= len(palettes):
                continue
            a = sheet[tile][::-1 if entry >> 11 & 1 else 1, ::-1 if entry >> 10 & 1 else 1]
            y0, x0 = k % 4 // 2 * 8, k % 2 * 8
            colours = np.array(palettes[p], float)[a]
            out[y0:y0 + 8, x0:x0 + 8] = np.where(((k >= 4) & (a == 0))[..., None], out[y0:y0 + 8, x0:x0 + 8], colours)
        return float(((out * (0.2126, 0.7152, 0.0722)).sum(axis=2) > 215).mean()) >= 0.7
    with open(os.path.join(root, 'data/layouts/layouts.json')) as f:
        layouts = [l for l in json.load(f)['layouts'] if 'IcefallCave' in l.get('name', '')]
    shut = set()
    for layout in layouts:
        with open(os.path.join(root, layout['blockdata_filepath']), 'rb') as f:
            raw = f.read()
        shut |= {word & 0x3ff for word in struct.unpack('<%dH' % (len(raw) // 2), raw) if word >> 10 & 3}
    return {m for m in shut if white(m)}


def test_the_band_of_a_pale_floor_is_fire_red_s_own_ratio_of_the_pale():
    """BUG-5e1a7c22: Ruby Path B4F's band (tile 0x281) over its pale floor (0x2FC), a channel each, is made_ice.BAND."""
    import made_ice
    band, pale = _fire_red_mean('mt_ember', 0x281), _fire_red_mean('mt_ember', 0x2FC)
    assert made_ice.BAND == pytest.approx([a / b for a, b in zip(band, pale)], abs=0.01)
    place = real('mt_ember_ruby_path_b4f')
    assert {c & 0x3FF for c in place['cells']} >= {0x281, 0x2FC}


def _fire_red_mean(secondary, metatile):
    """The mean colour of FireRed's metatile `metatile` of the tileset `secondary`, drawn from the tileset's own files."""
    import numpy as np
    import struct
    from PIL import Image
    root = os.environ.get('FIRERED_POKEFIRERED') or os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'reference', 'pokefirered')
    if not os.path.isdir(os.path.join(root, 'data/tilesets/secondary', secondary)):
        pytest.skip("FireRed's tiles are not linked here")

    def palette(path):
        with open(path) as f:
            lines = f.read().split('\n')
        return [tuple(int(v) for v in lines[3 + i].split()) for i in range(int(lines[2]))]
    primary, own = (os.path.join(root, 'data/tilesets', where) for where in ('primary/general', 'secondary/' + secondary))
    palettes = [palette(os.path.join(primary, 'palettes/%02d.pal' % i)) for i in range(7)] + [palette(os.path.join(own, 'palettes/%02d.pal' % i)) for i in range(7, 13)]
    sheets = []
    for folder_ in (primary, own):
        a = np.asarray(Image.open(os.path.join(folder_, 'tiles.png')))
        sheets.append([a[y:y + 8, x:x + 8] for y in range(0, a.shape[0], 8) for x in range(0, a.shape[1], 8)])
    folder_, at = (primary, metatile) if metatile < 640 else (own, metatile - 640)
    with open(os.path.join(folder_, 'metatiles.bin'), 'rb') as f:
        data = f.read()
    out = np.zeros((16, 16, 3))
    for k, entry in enumerate(struct.unpack_from('<8H', data, at * 16)):
        tile, p = entry & 0x3ff, entry >> 12
        sheet, tile = (sheets[0], tile) if tile < 640 else (sheets[1], tile - 640)
        if tile >= len(sheet) or p >= len(palettes):
            continue
        a = sheet[tile][::-1 if entry >> 11 & 1 else 1, ::-1 if entry >> 10 & 1 else 1]
        y0, x0 = k % 4 // 2 * 8, k % 2 * 8
        colours = np.array(palettes[p], float)[a]
        out[y0:y0 + 8, x0:x0 + 8] = np.where(((k >= 4) & (a == 0))[..., None], out[y0:y0 + 8, x0:x0 + 8], colours)
    return [float(v) for v in out.reshape(-1, 3).mean(axis=0)]


def test_tanoby_key_s_wall_over_its_sand_floor_is_fire_red_s_own():
    """BUG-5e1a7c6d: its walls over its sand (tile 0x2FC), the figure dress.json holds (wall_over_sand)."""
    place = real('tanoby_key')
    width = len(place['tiles'][0])
    walls = [c & 0x3FF for c in place['cells'] if c >> 10 & 3 and (c & 0x3FF) >= 640]
    often = [m for m in walls if walls.count(m) >= 5]
    assert width and often
    light = lambda m: sum(a * b for a, b in zip(_fire_red_mean('digletts_cave', m), (0.2126, 0.7152, 0.0722)))
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'world', 'dress.json'), encoding='utf-8') as f:
        assert json.load(f)['wall_over_sand']['digletts_cave'] == pytest.approx(sum(map(light, often)) / len(often) / light(0x2FC), abs=0.015)
