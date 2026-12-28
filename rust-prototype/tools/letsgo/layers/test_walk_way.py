"""No wall and no furniture of a made place stands in a walk: whoever walks, to a person, a thing or a door, has a way there."""
import json
import os
from collections import deque

import pytest

import things
import walks

WORLD = os.environ.get("FIRERED_MADE_WORLD")
# FireRed has it so: DEOXYS's approach starts inside its stone, a shut cell.
FIRERED_OWN = {"birth_island_exterior: Movement_DeoxysApproach (2) (15, 3) -> (15, 10)"}


def no_way(layer, zone):
    """[(walk, from, to)] of the layer's walks that no walked cell joins: the zone's floor and water with the layer's own cuts, without
    what the layer stands on them (a boat sails; a walk that starts past the edge is the script's own)."""
    floor = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c in ".~"}
    floor |= {tuple(c) for c in layer.get("open", [])}
    floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
    out = []
    for walk in layer.get("walks", []):
        if walk.get("kind") == "still" or "BoatArrive" in walk["label"] or "Board" in walk["label"]:
            continue
        for end in walk.get("ends", []):
            a, b = tuple(end["from"]), tuple(end["to"])
            if a == b or not (0 <= a[1] < zone["height"] and 0 <= a[0] < zone["width"]):
                continue
            seen, todo = {a}, deque([a])
            while todo and b not in seen:
                x, z = todo.popleft()
                for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                    if n in floor and n not in seen:
                        seen.add(n)
                        todo.append(n)
            if b not in seen:
                out.append((walk["label"], walk["actor"], a, b))
    return out


def test_an_end_a_later_pass_shut_goes_onto_the_floor(tmp_path):
    """A scripted walk is laid before the last passes have shut their cells (Oak bringing the Pokedexes over ends where a wall came to
    stand): its made end is a walked cell again. A door's cell and a walker who stays where he is keep theirs."""
    (tmp_path / "zones").mkdir()
    (tmp_path / "layers").mkdir()
    (tmp_path / "zones" / "z.json").write_text(json.dumps({"cells": ["....", "..#.", "#..."]}))
    walk = lambda a, b, **more: dict({"label": "W", "actor": 1, "kind": "short", "steps": ["down"], "ends": [{"from": a, "to": b}]}, **more)
    layer = {"zone": "z", "cells": {"warp:9,9": [0, 2]},
             "walks": [walk([2, 0], [2, 1]), walk([0, 1], [0, 2]), walk([2, 1], [2, 1])]}
    (tmp_path / "layers" / "z.json").write_text(json.dumps(layer))
    said = walks.ground_ends(str(tmp_path))
    ends = [w["ends"][0]["to"] for w in json.loads((tmp_path / "layers" / "z.json").read_text())["walks"]]
    assert ends[0] == [2, 0] and ends[1:] == [[0, 2], [2, 1]] and len(said) == 1


def test_a_wall_in_a_walk_is_found():
    zone = {"cells": ["..#.."], "width": 5, "height": 1}
    walk = {"actor": 1, "label": "M", "kind": "short", "ends": [{"from": [0, 0], "to": [4, 0]}]}
    assert no_way({"walks": [walk]}, zone) == [("M", 1, (0, 0), (4, 0))]
    assert no_way({"walks": [walk], "open": [[2, 0]]}, zone) == []


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_walk_of_a_made_place_runs_into_a_wall_or_furniture():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    bad = ["%s: %s (%d) %s -> %s" % ((layer["firered"],) + row) for layer in layers if layer["zone"] in zones
           for row in no_way(layer, zones[layer["zone"]])]
    bad = [b for b in bad if b not in FIRERED_OWN]
    assert not bad, "%d walks with no way: %s" % (len(bad), bad)


def beside_off(layer, zone):
    """[(walk, FireRed's made end, what is shut)] of the walks the game ends beside RED (`beside`): the laid end, and the cell RED
    stands on where the end is that one (the end less the side), are both walked. It does not tell whom a walk is meant for."""
    floor = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c in ".~"}
    floor |= {tuple(c) for c in layer.get("open", [])}
    floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
    out = []
    for walk in layer.get("walks", []):
        for end in walk.get("ends", []) if walk.get("beside") else []:
            to = tuple(end["to"])
            him = (to[0] - walk["beside"][0], to[1] - walk["beside"][1])
            if him not in floor and him in {tuple(x["cell"]) for x in layer.get("blocked", [])}:
                continue  # a sign or a wall of the layer's own shuts his cell: he is never there, so this end is never played
            if to not in floor or him not in floor:
                out.append((walk["label"], walk["actor"], to, "end" if to not in floor else "RED's cell"))
    return out


def test_an_end_beside_red_whose_red_has_no_floor_is_found():
    zone = {"cells": ["..#"]}
    walk = {"actor": 1, "label": "M", "beside": [-1, 0], "ends": [{"from": [0, 0], "to": [1, 0]}]}
    assert beside_off({"walks": [walk]}, zone) == [("M", 1, (1, 0), "RED's cell")]
    assert beside_off({"walks": [dict(walk, beside=[1, 0])]}, zone) == []
    zone = {"cells": ["..."]}
    assert beside_off({"walks": [walk], "blocked": [{"cell": [2, 0]}]}, zone) == [], "he is never on a shut cell"


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_walk_that_ends_beside_red_ends_on_a_floor_with_room_for_him():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    bad = ["%s: %s (%d) %s %s" % ((layer["firered"],) + row) for layer in layers if layer["zone"] in zones
           for row in beside_off(layer, zones[layer["zone"]])]
    assert not bad, "%d: %s" % (len(bad), bad)
