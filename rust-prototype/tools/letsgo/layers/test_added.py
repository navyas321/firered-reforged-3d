"""The maker of added zones, first piece: a place Let's Go lacks, made of FireRed's own cells in the form of any zone."""
import anchors
import zone_form
from added import make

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
