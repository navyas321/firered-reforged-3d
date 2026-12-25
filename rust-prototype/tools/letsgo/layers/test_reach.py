import json
import os

import pytest

import reach
import things
from test_things import place

WORLD = os.environ.get("FIRERED_MADE_WORLD")
SCRIPTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "reference", "pokefirered", "data", "event_scripts.s")


def test_a_leader_past_an_arrow_and_one_past_a_person_who_stays():
    door = [{"at": [0, 0], "map": "town", "to": [0, 0]}]
    boss = {"local_id": 1, "at": [3, 0], "script": "A_Gym_EventScript_Brock", "flag": "0"}
    guard = {"local_id": 2, "at": [1, 0], "script": "s", "flag": "0"}
    gym = place("gym", ["...."], npcs=[boss], warps=door, map_type="MAP_TYPE_INDOOR")
    town = place("town", ["."], warps=[{"at": [0, 0], "map": "gym", "to": [0, 0]}], map_type="MAP_TYPE_TOWN")
    maps = {"gym": gym, "town": town}
    floors = reach.their_world(maps, None, {("gym", 1)})
    assert ("gym", (2, 0)) in reach.flood(*floors)
    gym["npcs"].append(guard)
    assert ("gym", (2, 0)) not in reach.flood(*reach.their_world(maps, None, {("gym", 1)}))
    guard["flag"] = "FLAG_HIDE_HIM"
    assert ("gym", (2, 0)) not in reach.flood(*reach.their_world(maps, None, {("gym", 1)})), "his flag is not set yet"
    assert ("gym", (2, 0)) in reach.flood(*reach.their_world(maps, None, {("gym", 1)}, {"FLAG_HIDE_HIM"}))


def test_the_new_game_s_hidden_people_are_read_from_its_script():
    assert "FLAG_HIDE_OAK_IN_PALLET_TOWN" in reach.new_game_flags(SCRIPTS)


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_leader_and_story_person_is_walked_to():
    rows = reach.all_of(WORLD, os.path.join(WORLD, "..", "..", "..", "data"), reach.new_game_flags(SCRIPTS))
    assert not [r for r in rows if r[2] and r[3] is False], rows


def test_our_people_stand_as_walls_in_their_own_state():
    maps = {"a": {"npcs": [{"local_id": 1}]}}
    layer = {"firered": "a", "cells": {"npc:1": [1, 0], "npc:303": [2, 0]}, "blocked": [{"cell": [9, 9]}]}
    assert [b["cell"] for b in reach.with_ours(maps, [layer])[0]["blocked"]] == [[9, 9], [2, 0]] and layer["blocked"] == [{"cell": [9, 9]}]


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_in_every_story_state_each_story_person_and_center_is_reached():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    rows = reach.states(maps, zones, layers)
    assert not [r for r in rows if r[3] is None], rows


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_giver_is_reached_as_early_as_firered_reaches_him_and_no_posted_person_keeps_his_post():
    data = os.path.join(WORLD, "..", "..", "..", "data")
    _, maps, zones, layers = things.read(WORLD, data)
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    assert not [p for p in reach.GIVERS if p not in maps]
    assert not reach.posted_faults(maps, layers, field)
    assert not reach.giver_faults(maps, zones, layers, field)


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_after_the_last_step_no_boulder_tree_or_guard_closes_a_way_firered_leaves_open():
    """Asked of the written layers, so whatever placed a thing last is judged."""
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    assert not reach.ways_closed(maps, zones, layers)
