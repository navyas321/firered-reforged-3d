"""D-1108: an update makes only the rooms its rows name (FR3D_LETSGO_ROOMS) over the rooms the game has, and the result is what a whole run
writes: every other room's entry and files kept, a remade room's old files that it alone named cleared, entries in rooms.json's order."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import import_letsgo_rooms as rooms  # noqa: E402
import game_data  # noqa: E402


def entry(*files, **more):
    return {"letsgo": "x", "pieces": {f: {"path": "letsgo/rooms/" + f} for f in files}, **more}


def test_files_of_finds_every_rooms_file_an_entry_names():
    e = entry("a.glb", floor={"texture": "letsgo/rooms/t.png", "cells": [[0, 0]]}, scene={"path": "letsgo/rooms/s.glb", "anim": {"path": "letsgo/rooms/s.anim"}})
    assert rooms.files_of(e) == {"a.glb", "t.png", "s.glb", "s.anim"}
    assert rooms.files_of({"source": "bin/field/model/x.gfbmdl", "found": "letsgo/rooms is a folder"}) == set()


def test_an_update_names_known_rooms_over_a_manifest_or_makes_every_room():
    old = {"rooms": {"A": entry("a.glb")}}
    known = ["A", "B", "C"]
    assert rooms.rooms_to_update(["B", "A"], known, old) == {"A", "B"}
    assert rooms.rooms_to_update([], known, old) is None, "nothing named: a whole run"
    assert rooms.rooms_to_update(["silph_co_2f"], known, old) is None, "a row written before rows named rooms by rooms.json's names: every room"
    assert rooms.rooms_to_update(["A", "nope"], known, old) is None
    assert rooms.rooms_to_update(["A"], known, None) is None, "no manifest to keep: every room"
    assert rooms.rooms_to_update(["A"], known, {"rooms": []}) is None


def test_a_remade_room_clears_the_files_it_alone_named():
    old = {"A": entry("a_door.glb", "a_old_piece.glb", floor={"texture": "letsgo/rooms/shared.png"}),
           "B": entry("b_door.glb", floor={"texture": "letsgo/rooms/shared.png"})}
    assert rooms.files_to_clear(old, {"A"}) == ["a_door.glb", "a_old_piece.glb"], "the picture B also names stays"
    assert rooms.files_to_clear(old, {"A", "B"}) == ["a_door.glb", "a_old_piece.glb", "b_door.glb", "shared.png"]
    assert rooms.files_to_clear(old, set()) == []


def test_the_merged_manifest_is_a_whole_runs():
    order = ["A", "B", "C", "D"]
    old = {"rooms": {"A": entry("a.glb"), "B": entry("b_old.glb"), "D": entry("d.glb")},
           "left": [{"map": "B", "why": "old"}, {"map": "D", "why": "kept"}],
           "unbound": [{"map": "B", "kind": "table", "scale": 0.4}, {"map": "D", "kind": "bed", "scale": 0.3}]}
    made = {"B": entry("b_new.glb"), "C": entry("c.glb")}
    merged, left, unbound = rooms.merged_update(old, made, [("C", "new")], {("C", "chair"): 0.2}, order, {"B", "C"})
    assert list(merged) == ["A", "B", "C", "D"], "rooms.json's order"
    assert merged["A"] is old["rooms"]["A"] and merged["D"] is old["rooms"]["D"], "kept rooms keep their entries"
    assert merged["B"] == made["B"] and merged["C"] == made["C"]
    assert left == [("C", "new"), ("D", "kept")], "a remade room's old line goes, the others stay, in rooms' order"
    assert unbound == {("C", "chair"): 0.2, ("D", "bed"): 0.3}
    gone, _, _ = rooms.merged_update(old, {}, [], {}, order, {"B"})
    assert list(gone) == ["A", "D"], "a remade room that is no longer built has no entry, as in a whole run"


def test_the_rooms_importer_reads_the_variable_setup_sets():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "installer", "src", "install.rs"), encoding="utf-8") as f:
        setup = f.read()
    assert setup.count('cmd.env("FR3D_LETSGO_ROOMS", rooms)') == 1
    assert setup.count('cmd.env_remove("FR3D_LETSGO_ROOMS")') == 1
    with open(rooms.__file__, encoding="utf-8") as f:
        assert 'os.environ.get("FR3D_LETSGO_ROOMS"' in f.read()


ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")


def test_a_map_id_stands_for_the_room_its_map_is_made_from():
    old = {"rooms": {}}
    known = ["SSAnne_Deck", "CeladonCity_PokemonCenter_1F", "B"]
    room_of = {"ssanne_deck": "SSAnne_Deck", "celadon_center": "CeladonCity_PokemonCenter_1F", "route18": "Route18"}
    assert rooms.rooms_to_update(["ssanne_deck", "B"], known, old, room_of) == {"SSAnne_Deck", "B"}
    assert rooms.rooms_to_update(["celadon_center"], known, old, room_of) == {"CeladonCity_PokemonCenter_1F"}
    assert rooms.rooms_to_update(["SSAnne_Deck"], known, old, room_of) == {"SSAnne_Deck"}
    assert rooms.rooms_to_update(["ssanne_deck", "route18"], known, old, room_of) is None, "a map that is no room: every room"
    assert rooms.rooms_to_update(["ssanne_deck", "all"], known, old, room_of) is None


def test_every_rooms_row_names_rooms_except_these_and_why():
    """The rows of installer/recipes/letsgo_rooms that still make every room for a player who comes from before them: the rows that name no area or
    "all" (the whole group is what they say), and one that names a map which is no room (route18: a field-empty-water scene, listed for the manifest)."""
    import glob
    import json
    known = [r["map"] for r in json.load(open(os.path.join(ROOT, "rooms.json"), encoding="utf-8"))["rooms"]]
    room_of = rooms.room_names(json.load(open(game_data.data_file("world.json", ROOT), encoding="utf-8")))
    whole, named = {}, 0
    for path in glob.glob(os.path.join(ROOT, "..", "installer", "recipes", "letsgo_rooms", "*.json")):
        if path.endswith("_group.json"):
            continue
        row = json.load(open(path, encoding="utf-8"))
        areas = row.get("areas")
        if not isinstance(areas, list) or "all" in areas:
            whole[row["id"]] = "the whole group by its own words"
        elif rooms.rooms_to_update(areas, known, {"rooms": {}}, room_of) is None:
            whole[row["id"]] = sorted(a for a in areas if a not in known and room_of.get(a) not in known)
        else:
            named += 1
    assert {k: v for k, v in whole.items() if v != "the whole group by its own words"} == {"field-empty-water-scene-not-listed": ["route18"]}
    assert named > 50, (len(whole), named)      # the rows were read (no exact count: every release adds rows)
