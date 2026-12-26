"""The Pokemon Mansion by Let's Go's own puzzle (D-1971, D-1973): its ten shutters by its statues, a floor each; FireRed's trainers, items,
diaries, the SECRET KEY and our MEW on the floors. All walks by one solver (mansion_walk) with a position per flag in the layers."""
import json
import os

import pytest

import gates
import mansion_walk as walk
import walks

MADE = pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
# the shutters' cells, and which are open at a new game
SHUTTERS = {"1f": {(25, 11): False}, "2f": {(13, 32): False, (28, 15): False, (15, 8): True},
            "3f": {(23, 8): True, (20, 12): False}, "b1f": {(21, 21): True, (16, 26): False, (34, 19): False, (12, 12): True}}
MEW = "npc:237"


def mansion():
    world = os.environ["FIRERED_MADE_WORLD"]
    maps, floors, front = walk.floors_of(world)
    return maps, floors, front


def short(floors, zone):
    return floors[zone]["name"][len("pokemon_mansion_"):]


def stood(seen):
    return {(z, c) for z, c, _ in seen if z}


def beside(zone, cell):
    return {(zone, (cell[0] + dx, cell[1] + dy)) for dx, dy in [(0, 0), *walk.WAYS.values()]}


# Two made-up floors: 1f's hall is parted by a shutter open with the flag set, the statue stands before it; a stair goes up to 2f, whose
# own shutter (open at rest) is shut by the same press.
def made_up(statue_up=False, doors_down=True):
    floor = lambda name, cells, held, statues, doors, outside: {"name": name, "floor": cells, "held": held, "statues": statues,
                                                                 "doors": doors, "outside": outside, "flag": 620}
    return {"1f": floor("1f", {(x, 0) for x in range(5)} | {(1, 1)}, {(2, 0): [(620, True)]}, {(1, 0)},
                        {(5, 0): ("2f", (0, 0))}, {(-1, 0): "left"}),
            "2f": floor("2f", {(x, 0) for x in range(5)} | {(1, 1)}, {(3, 0): [(620, False)]}, {(1, 0)} if statue_up else set(),
                        {(-1, 0): ("1f", (4, 0))} if doors_down else {}, {})}


def test_a_press_opens_one_shutter_and_shuts_the_other_and_a_statue_up_there_reaches_behind_it():
    begin = ("1f", (0, 0), frozenset())
    assert ("2f", (2, 0)) in stood(walk.walked(made_up(), begin))
    assert ("2f", (4, 0)) not in stood(walk.walked(made_up(), begin)), "behind 2f's shutter: the press that opens 1f's shuts it"
    assert ("2f", (4, 0)) in stood(walk.walked(made_up(statue_up=True), begin))
    assert walk.locked_in(made_up(), begin) == []


def test_a_floor_one_drops_into_behind_a_shutter_is_found_locking_the_player_in():
    assert walk.locked_in(made_up(doors_down=False), ("1f", (0, 0), frozenset()))


@MADE
def test_the_mansion_s_gates_are_let_s_go_s_ten_shutters_and_nothing_else():
    _, floors, _ = mansion()
    got = {}
    for zone, floor in floors.items():
        rows = floor["layer"].get("gates", [])
        assert not any(g.get("make") for g in rows)
        for cell, opened in SHUTTERS[short(floors, zone)].items():
            row = [g for g in rows if list(cell) in g["cells"]]
            assert len(row) == 1 and row[0]["shut"] is not opened, (zone, cell, row)
        got[short(floors, zone)] = len(rows)
    assert got == {k: len(v) for k, v in SHUTTERS.items()}


@MADE
def test_no_cell_of_firered_s_switch_scripts_is_named_on_the_four_floors():
    world = os.environ["FIRERED_MADE_WORLD"]
    with open(os.path.join(world, "..", "..", "..", "data", "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    _, floors, _ = mansion()
    for floor in floors.values():
        place, name = floor["maps"], floor["name"].rsplit("_", 1)[1].upper()
        size = len(place["tiles"][0]), len(place["tiles"])
        tiles = {}
        for script in ("PressSwitch", "ResetSwitch"):
            label = field["labels"].get("PokemonMansion_EventScript_%s_%s" % (script, name))
            if label is not None:
                walks._explore(field, label, (0, 0), None, {}, size, {}, set(), set(), tiles=tiles)
        assert tiles, name
        said = [n for n in floor["layer"].get("named", []) if (n[0], n[1]) in tiles]
        assert said == [], name


@MADE
def test_every_firered_trainer_item_diary_and_statue_is_reached_from_the_front_door():
    _, floors, front = mansion()
    got = stood(walk.walked(floors, walk.start(front)))
    lost = [(short(floors, zone), ident, cell) for zone, floor in floors.items() for ident, cell in sorted(floor["layer"]["cells"].items())
            if ident.split(":")[0] in ("npc", "sign") and ident != MEW and not beside(zone, tuple(cell)) & got]
    assert lost == []


@MADE
def test_the_secret_key_lies_behind_b1f_s_west_shutter_and_is_reached():
    maps, floors, front = mansion()
    zone, key = walk.key_of(maps, floors)
    assert beside(zone, key) & stood(walk.walked(floors, walk.start(front)))
    door = next(g for g in floors[zone]["layer"]["gates"] if [12, 12] in g["cells"])
    assert not beside(zone, key) & stood(walk.walked(floors, walk.start(front), shut={(zone, tuple(c)) for c in door["cells"]}))


@MADE
def test_mew_stands_on_a_reached_cell_behind_a_shutter():
    _, floors, front = mansion()
    zone = next(z for z in floors if short(floors, z) == "b1f")
    mew = tuple(floors[zone]["layer"]["cells"][MEW])
    assert beside(zone, mew) & stood(walk.walked(floors, walk.start(front)))
    shut = {(zone, tuple(c)) for g in floors[zone]["layer"]["gates"] if [34, 19] in g["cells"] for c in g["cells"]}
    assert not beside(zone, mew) & stood(walk.walked(floors, walk.start(front), shut=shut))


@MADE
def test_no_press_locks_the_player_in():
    _, floors, front = mansion()
    assert walk.locked_in(floors, walk.start(front)) == []


@MADE
def test_the_story_walk_goes_in_to_the_key_and_out():
    got = walk.solve(os.environ["FIRERED_MADE_WORLD"])
    assert got and got[-1] == "end"


@MADE
def test_with_a_flag_a_floor_the_key_s_presses_are_3f_then_lewis_s_then_the_north_statue():
    _, floors, _ = mansion()
    assert {short(floors, z): f["flag"] for z, f in floors.items()} == {"1f": 0x26c, "2f": 0x0D2, "3f": 0x0D3, "b1f": 0x0D4}
    there = walk.walk(os.environ["FIRERED_MADE_WORLD"], walk.SCENE)[0]
    presses = [(short(floors, state[0]), state[1]) for what, _, state in there if what == "press"]
    assert presses == [("3f", (20, 7)), ("b1f", (24, 28)), ("b1f", (27, 7))]
