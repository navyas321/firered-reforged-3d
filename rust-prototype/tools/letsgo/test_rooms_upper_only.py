"""With a made world the game builds old rooms only for the Pokemon Centers' upper floors, so no other room is made."""
import json
import os

import import_letsgo_rooms as rooms

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def test_only_the_upper_floors_are_made_when_asked():
    rows = [{"map": "ViridianCity_PokemonCenter_2F"}, {"map": "ViridianCity_PokemonCenter_1F"}, {"map": "TrainerTower_Lobby"}]
    assert [r["map"] for r in rooms.rows_asked(rows, set(), True)] == ["ViridianCity_PokemonCenter_2F"]
    assert rooms.rows_asked(rows, set(), False) == rows
    assert rooms.rows_asked(rows, {"TrainerTower_Lobby"}, True) == []


def test_the_upper_floors_are_the_maps_the_world_lays_nothing_on():
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        made = [r["map"] for r in rooms.rows_asked(json.load(f)["rooms"], set(), True)]
    with open(os.path.join(PROTO, "data", "world.json"), encoding="utf-8") as f:
        upper = [m["source"] for m in json.load(f)["maps"] if m["id"].endswith("_center_2f")]
    assert sorted(made) == sorted(upper) and len(made) == 19


def test_an_update_naming_a_room_that_is_no_longer_built_leaves_its_files():
    """An update from 2.0.0 names the Trainer Tower's lobby; with a made world it is not built, so its old files are not cleared."""
    old = {"rooms": {"TrainerTower_Lobby": {}, "ViridianCity_PokemonCenter_2F": {}}}
    known = list(old["rooms"])
    assert rooms.rooms_remade(["TrainerTower_Lobby"], known, old, {}, True) == set()
    assert rooms.rooms_remade(known, known, old, {}, True) == {"ViridianCity_PokemonCenter_2F"}
    assert rooms.rooms_remade(["TrainerTower_Lobby"], known, old, {}, False) == {"TrainerTower_Lobby"}
    assert rooms.rooms_remade(["NoSuchRoom"], known, old, {}, True) is None
