"""A made zone's file (world/FORM.md) read as the layers see it, and both games' entrances."""
import anchors
import zone_form


def made(**more):
    base = {"format": 1, "zone": "made_town", "width": 5, "height": 4, "cells": ["##.##", "#...#", "#v.~#", "#...#"], "doors": [], "joins": [], "spots": []}
    base.update(more)
    return base


def test_the_walked_cells_and_the_ledges():
    z = zone_form.zone(made())
    assert (2, 0) in z["walked"] and (1, 2) not in z["walked"] and (3, 2) not in z["walked"]
    assert z["ledges"] == {(1, 2): (0, 1)}


def test_spots_and_doors_by_the_layers_kinds():
    z = zone_form.zone(made(
        doors=[{"id": "made_town:door:0", "cells": [[1, 1], [2, 1]], "dir": "north", "to": "made_room", "arrive": [0, 0]}],
        spots=[{"id": "made_town:a:0", "kind": "a", "cell": [0, 1]},
               {"id": "made_town:step:0", "kind": "step", "cell": [2, 0], "cells": [[2, 0], [3, 0]]},
               {"id": "made_town:trainer:0", "kind": "trainer", "cell": [2, 3], "facing": "west"},
               {"id": "made_town:object:0", "kind": "object", "cell": [3, 3], "model": "iaigiri_tree"},
               {"id": "made_town:object:1", "kind": "object", "cell": [3, 1], "model": "kairiki_rock"},
               {"id": "made_town:plant:0", "kind": "plant", "cell": [1, 3], "model": "flower"}]))
    by = {s["id"]: s for s in z["spots"]}
    assert [s["kind"] for s in by.values()] == ["sign", "trigger", "trainer", "cut_tree", "boulder", "warp"]
    assert by["made_town:step:0"]["cells"] == [(2, 0), (3, 0)]
    assert by["made_town:trainer:0"]["facing"] == (-1, 0)
    assert by["made_town:door:0"]["to"] == "made_room" and by["made_town:door:0"]["cell"] == (1, 1)


def test_the_entrance_is_the_way_from_the_place_named_by_a_door_or_by_an_edge():
    z = zone_form.zone(made(doors=[{"id": "d", "cells": [[2, 0]], "dir": None, "to": "made_room", "arrive": [0, 0]}], joins=[{"to": "made_route", "side": "south", "offset": [0, 4]}]))
    assert zone_form.entrance(z, "made_room") == (2, 0)
    assert zone_form.entrance(z, "made_route") == (2, 3), "the middle of the walked cells on that side"
    place = {"id": "p", "warps": [{"at": [4, 2], "map": "house"}], "connections": [{"direction": "up", "map": "road"}]}
    walked = {(x, y) for x in range(5) for y in range(4)}
    assert zone_form.fr_entrance(place, "house", walked) == (4, 2)
    assert zone_form.fr_entrance(place, "road", walked) == (2, 0)


def test_firereds_grid_from_its_cells_and_behaviors():
    # two cells a row: collision in bits 10-11 of a cell; a ledge is blocked and jumps the way its behaviour says
    place = {"tiles": ["ab", "cd"], "cells": [0x3000, 0x3400, 0x3400, 0x3000], "behaviors": [0, 0x3B, 0, 0]}
    walked, ledges = zone_form.fr_grid(place)
    assert walked == {(0, 0), (1, 1)}
    assert ledges == {(1, 0): (0, 1)}


def test_a_firered_door_lets_go_joins_by_an_edge_takes_that_edge():
    """Wave 2's real Vermilion: the dock's warp to the ship is an edge of the zone in Let's Go."""
    z = {"walked": {(x, y) for x in range(5) for y in range(5)}, "joins": [{"to": "ship", "side": "south"}]}
    plan = anchors.Anchored({"npc:1": (0, 0)}, {}, ["warp:2,9", "warp:3,9"])
    place = {"warps": [{"at": [2, 9], "map": "made_ship"}, {"at": [3, 9], "map": "made_ship"}]}
    zone_form.join_warps(place, z, plan, {"made_ship": ["ship"]})
    assert plan.cells["warp:2,9"] == plan.cells["warp:3,9"] == (2, 4) and plan.unplaced == []


def test_a_sea_zone_is_come_into_over_its_water():
    """Route 21: the north end is water only; walked cells alone gave no edge there."""
    z = {"walked": {(2, 9)}, "water": {(1, 0), (2, 0), (3, 0)}, "spots": [], "joins": [{"to": "made_town", "side": "north"}]}
    assert zone_form.entrance(z, "made_town") == (2, 0)


def test_a_movers_five_numbers_north_south_west_east_and_stop():
    """Seen in Let's Go's own picture of Viridian's gym (D-1536): 0 north, 1 south, 2 west, 3 east, 4 stop."""
    spots = [{"kind": "mover", "cell": [n, 0], "way": n, "type": 0} for n in range(5)]
    assert {cell[0]: way for cell, (way, _) in zone_form.movers(spots).movers.items()} == {0: (0, -1), 1: (0, 1), 2: (-1, 0), 3: (1, 0), 4: None}
