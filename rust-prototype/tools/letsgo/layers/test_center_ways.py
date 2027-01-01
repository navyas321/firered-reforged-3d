"""BUG-5e1a7c9d: nobody of a Center stands on or wanders onto a cell RED needs: where he uses the PC, talks to the nurse, passes a door or
the stairs, and the one-wide ways to them (TWO ISLAND's and SEVEN ISLAND's man stood in the only way to the PC)."""
import json
import os

import pytest

import asked
import centre
import sight

WORLD = os.environ.get("FIRERED_STANDING_WORLD", "")
# a room with a one-wide neck at (3, 1) between the door's half and the PC's
ROOM = ["......#", "###.###", "......."]
FLOOR = {(x, z) for z, row in enumerate(ROOM) for x, c in enumerate(row) if c == "."}
DOOR, PC = (3, 2), (1, 0)


def test_one_who_stands_in_the_only_way_to_the_pc_steps_out_of_it():
    got = centre.ways_open({"npc:2": (3, 1)}, FLOOR, {PC, DOOR}, [DOOR], {"npc:2": "MOVEMENT_TYPE_FACE_DOWN"})
    assert got and got["npc:2"] not in ((3, 1), (3, 0), DOOR, PC), got


def test_one_who_wanders_there_takes_a_home_from_which_he_does_not():
    got = centre.ways_open({"npc:2": (5, 2)}, FLOOR, {PC, DOOR}, [DOOR], {"npc:2": "MOVEMENT_TYPE_WANDER_LEFT_AND_RIGHT"})
    assert got and not centre.roams("MOVEMENT_TYPE_WANDER_LEFT_AND_RIGHT", got["npc:2"], FLOOR) & {PC, DOOR, (3, 1)}, got


def test_one_who_moves_takes_a_cell_the_camera_shows():
    got = centre.ways_open({"npc:2": (3, 1)}, FLOOR, {PC, DOOR}, [DOOR], {"npc:2": "MOVEMENT_TYPE_FACE_DOWN"}, lambda c: c == (5, 0))
    assert got == {"npc:2": (5, 0)}, got


def test_one_who_is_in_nobody_s_way_stays():
    assert centre.ways_open({"npc:2": (5, 0)}, FLOOR, {PC, DOOR}, [DOOR], {"npc:2": "MOVEMENT_TYPE_FACE_DOWN"}) == {}


@pytest.mark.skipif(not os.path.isfile(os.path.join(WORLD, "data", "world.json")), reason="no standing world")
def test_all_twenty_centers_leave_red_his_ways(tmp_path):
    folder = os.path.join(WORLD, "assets", "letsgo", "world")
    with open(os.path.join(WORLD, "data", "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    with open(os.path.join(os.path.dirname(__file__), "..", "..", "..", "..", "installer", "recipes", "letsgo_world",
                           "center-people-on-their-own-cells.json"), encoding="utf-8") as f:
        places = json.load(f)["areas"]
    assert len(places) == 20
    os.makedirs(tmp_path / "layers")
    os.makedirs(tmp_path / "zones")
    for name in places:
        for kind in ("layers", "zones"):
            with open(os.path.join(folder, kind, name + ".json"), encoding="utf-8") as f:
                (tmp_path / kind / (name + ".json")).write_text(f.read(), encoding="utf-8")
    views = sight._game(os.path.join(WORLD, "data"))[0]
    cache = {}

    def seer(layer, zone):      # the drawn faces are the standing world's; the layers written are the copies
        return sight.seer(folder, layer, zone, views, cache.setdefault(layer["zone"], {}))

    print("\n".join(centre.front_world(str(tmp_path)) + centre.ways_world(str(tmp_path), maps, seer)))
    assert centre.ways_world(str(tmp_path), maps, seer) == [], "held: a second pass finds nobody to move"
    hidden = []
    for name in places:
        layer = json.loads((tmp_path / "layers" / (name + ".json")).read_text(encoding="utf-8"))
        zone = json.loads((tmp_path / "zones" / (name + ".json")).read_text(encoding="utf-8"))
        npcs = {"npc:%d" % n["local_id"]: n for n in maps[layer["firered"]]["npcs"]}
        cells = {k: tuple(v) for k, v in layer["cells"].items()}
        floor = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} - {tuple(b["cell"]) for b in layer.get("blocked", [])}
        nurse = next(k for k, n in npcs.items() if n["graphics"].endswith("_NURSE"))
        used = {(cells[nurse][0], cells[nurse][1] + 2)} | ({tuple(layer["pc"]["from"])} if layer.get("pc") else set())
        people = {k: c for k, c in cells.items() if k in npcs and k != nurse and "INVISIBLE" not in npcs[k]["movement"] and k not in layer.get("sits", ())}
        for who, home in people.items():
            assert not centre.roams(npcs[who]["movement"], home, floor) & used, (name, who, home)
        taken = {c for who, c in people.items() if len(centre.roams(npcs[who]["movement"], c, floor)) == 1}
        # and play's camera shows each, with no raised box (BUG-5e1a7cc1): who sits, walks in a script or is no body keeps his cell
        seen = seer(layer, zone)
        walkers = {"npc:%d" % w["actor"] for w in layer.get("walks", []) if w.get("kind") != "still" and w.get("actor")}
        hidden += [(name, who, c) for who, c in people.items() if who not in walkers and asked.kind_of(npcs[who]["graphics"]) and not seen(c, False)]
        doors = [tuple(c) for d in zone["doors"] for c in d["cells"] if tuple(c) in floor]
        assert used & floor <= centre._joined(doors, floor - taken), (name, "a way of RED's is shut", used - centre._joined(doors, floor - taken))
    assert not hidden, hidden


def test_one_goes_to_the_nearest_shown_free_cell_to_firered_s_place():
    got = centre.ways_open({"npc:2": (6, 0)}, FLOOR, {PC, DOOR}, [DOOR], {"npc:2": "MOVEMENT_TYPE_FACE_DOWN"}, lambda c: c != (4, 2), {"npc:2": (4, 2)})
    assert got == {"npc:2": (5, 2)}, got
