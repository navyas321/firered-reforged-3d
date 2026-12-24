"""With a made world the game builds old rooms only for the Pokemon Centers' upper floors, so no other room is made."""
import json
import os

# (world.json is made data: read through game_data, which test_game_data.py holds every tool and test to)
import game_data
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
    with open(game_data.data_file("world.json", PROTO), encoding="utf-8") as f:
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


def test_an_update_that_names_only_a_room_no_longer_built_runs_to_its_end(tmp_path, monkeypatch):
    """The whole stage: no room is made, and the game's rooms and their files are as they were."""
    import types
    import material_anim
    dest = tmp_path / "rooms"
    dest.mkdir()
    old = {"rooms": {"TrainerTower_Lobby": {"pieces": {}, "floor": "lobby.png"}, "ViridianCity_PokemonCenter_2F": {"pieces": {}}}}
    (dest / "rooms.json").write_text(json.dumps(old), encoding="utf-8")
    (dest / "lobby.png").write_bytes(b"x")
    monkeypatch.setattr(material_anim, "survey", lambda *a: None)
    monkeypatch.setattr(material_anim, "pack_files", lambda *a: None)
    monkeypatch.setattr(rooms, "kit_model_names", lambda romfs: [])
    monkeypatch.setattr(rooms, "RoomRun", lambda romfs, out, proto, work: types.SimpleNamespace(
        romfs=romfs, proto=proto, rooms_data={}, plans={}, pinned={}, table={}, world={}, work=work, dest=str(dest), folders={}, cache={}))
    monkeypatch.setenv("FR3D_LETSGO_ROOMS", "TrainerTower_Lobby")
    monkeypatch.setenv("FR3D_LETSGO_UPPER_ROOMS", "1")
    rooms.import_rooms("no romfs", str(tmp_path), PROTO, log=lambda line: None)
    kept = json.loads((dest / "rooms.json").read_text(encoding="utf-8"))["rooms"]
    assert kept == old["rooms"] and (dest / "lobby.png").is_file()


def test_the_one_outdoor_place_with_no_zone_cannot_be_walked_onto():
    """With a made world no field map is made, so saffron_connection (the strip under Saffron, which no zone draws) would be plain blocks.
    No walk reaches it: the gates warp straight into Saffron, and the route cells that meet it lie in closed pockets. Every cell but a
    wall is taken as walkable here (water, trees and ledges too), so a way that opens later in play is counted."""
    with open(game_data.data_file("world.json", PROTO), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}

    def open_cell(name, x, y):
        tiles = maps[name]["tiles"]
        return 0 <= y < len(tiles) and 0 <= x < len(tiles[0]) and tiles[y][x] != "X"

    def beside(name, x, y):
        here = maps[name]
        for dx, dy, way in ((1, 0, "right"), (-1, 0, "left"), (0, 1, "down"), (0, -1, "up")):
            a, b = x + dx, y + dy
            for warp in here["warps"]:
                if warp["at"] == [a, b] and warp["map"] in maps:
                    yield (warp["map"], *warp["to"])
            if open_cell(name, a, b):
                yield name, a, b
            elif not (0 <= a < len(here["tiles"][0]) and 0 <= b < len(here["tiles"])):
                for join in here["connections"]:
                    if join["direction"] == way and join["map"] in maps:
                        there, off = maps[join["map"]]["tiles"], join["offset"]
                        to = {"down": (a - off, 0), "up": (a - off, len(there) - 1), "right": (0, b - off), "left": (len(there[0]) - 1, b - off)}[way]
                        if open_cell(join["map"], *to):
                            yield (join["map"], *to)

    seen = {("pallet", 12, 8)}
    todo = list(seen)
    while todo:
        for place in beside(*todo.pop()):
            if place not in seen:
                seen.add(place)
                todo.append(place)
    reached = {name for name, _, _ in seen}
    assert "saffron" in reached and "saffron_connection" not in reached
