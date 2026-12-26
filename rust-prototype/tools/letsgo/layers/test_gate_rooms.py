"""A switch gate is the door between two rooms (D-1948, the Mansion): the Let's Go shutter between the same two rooms wears it, FireRed's
things follow their room, and a gate with no shutter fills the gap between its rooms. Every test lays a made-up floor the way plan.py does:
gates.by_rooms, then gates.lay with what it said, then rooms.own with it."""
import json
import os

import pytest

import anchors
import gates
import plan
import rooms
import things
import zone_form

FLAG = 620
STEPS = ((1, 0), (-1, 0), (0, 1), (0, -1))


def grid(*rows):
    return {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c == "."}


def place(rows, warps, npcs=()):
    width = len(rows[0])
    return {"tiles": [[0] * width for _ in rows], "cells": [0x400 if c == "#" else 0 for r in rows for c in r],
            "warps": [{"at": list(a), "map": m} for a, m in warps], "npcs": [{"local_id": i, "at": list(a)} for i, a in npcs]}


def zone(rows, shutters=(), doors=()):
    """`shutters`: (x, y) of each of Let's Go's own shutting doors, its doorway that cell and the one west of it."""
    return {"cells": list(rows), "doors": [{"cells": [list(c)], "to": to} for c, to in doors],
            "spots": [{"id": "z:object:%d" % i, "kind": "object", "model": "t_door01.gfbmdl", "cell": [x, y], "turn": 0.0, "conditioned": True}
                      for i, (x, y) in enumerate(shutters)]}


def opens(sets):
    """{FireRed cell: what is true when it is open} of the one switch flag."""
    return {c: {"flag": FLAG, "set": s} for c, s in sets.items()}


def laid(fr, z, when, named):
    walked = {(x, y) for y in range(len(fr["tiles"])) for x in range(len(fr["tiles"][0])) if not fr["cells"][y * len(fr["tiles"][0]) + x] & 0x400}
    said = gates.by_rooms(fr, z, when, walked, {"up": ["z_up"], "out": ["z_out"]})
    rows = [[x, y, *named[(x, y)]] for x, y in sorted(named)]
    out = gates.lay({c: {1} for c in when}, rows, z, walked, ["secondary/pokemon_mansion"], when, said=said)
    return out, said, walked


def shut_cells(rows, flag):
    return {tuple(c) for g in rows for c in g["cells"] if any(o["set"] != flag for o in g.get("opens", ()))}


def fire_red_shut(when, flag):
    return {c for c, o in when.items() if o["set"] != flag}


def together(floor, cells):
    """The named cells as groups walked between: {frozenset of names}."""
    return {frozenset(n for n, c in cells.items() if tuple(c) in part) for part in rooms.parts(floor)} - {frozenset()}


# Two rooms over a hall. FireRed: each behind one cell, (1, 2) and (7, 2). Let's Go: a two-cell shutter before each.
THEIRS = ("...###...", "...###...", "#.#####.#", ".........", ".........")
OURS = ("...###...", "...###...", "#..####..", ".........", ".........")
TWO = opens({(1, 2): True, (7, 2): False})      # the left room is shut at rest, the right one while pressed


def two_rooms(warps=(((0, 0), "up"),), npcs=(), doors=(((0, 0), "z_up"),)):
    return place(THEIRS, warps, npcs), zone(OURS, [(2, 2), (8, 2)], doors)


def test_a_switch_gate_takes_the_shutter_between_its_own_two_rooms():
    fr, z = two_rooms()
    rows, _, _ = laid(fr, z, TWO, {(1, 2): (6, 2), (7, 2): (2, 2)})      # each carried by shift onto the other room's shutter
    by_set = {g["opens"][0]["set"]: (g.get("spot"), sorted(map(tuple, g["cells"]))) for g in rows}
    assert by_set == {True: ("z:object:0", [(1, 2), (2, 2)]), False: ("z:object:1", [(7, 2), (8, 2)])}


def test_more_gates_than_shutters_the_one_that_reads_alike_wears_it():
    theirs = ("...######", "...######", "#.#######", "....#....", "....#....")      # a room behind (1, 2); two halls parted at column 4
    fr = place(("...######", "...######", "#.#######", ".........", "........."), [((0, 0), "up")])
    z = zone(("...######", "...######", "#..######", ".........", "........."), [(2, 2)], [((0, 0), "z_up")])
    when = opens({(1, 2): True, (4, 3): False, (4, 4): False})
    rows, said, _ = laid(fr, z, when, {(1, 2): (6, 3), (4, 3): (2, 3), (4, 4): (2, 4)})
    assert theirs and said[(1, 2)]["cells"] == [[1, 2], [2, 2]]
    worn = [g for g in rows if g.get("spot")]
    assert [g["opens"][0]["set"] for g in worn] == [True], "the room's gate wears the one shutter"
    assert [g.get("make") for g in rows if not g.get("spot")] == ["mansion_gate"], "the halls' gate is made"


def test_what_firered_has_behind_a_switch_gate_lies_behind_it():
    fr, z = two_rooms(warps=(((0, 0), "up"), ((4, 4), "out")), npcs=((1, (1, 0)), (2, (4, 3))), doors=(((0, 0), "z_up"), ((4, 4), "z_out")))
    _, said, walked = laid(fr, z, TWO, {(1, 2): (1, 2), (7, 2): (7, 2)})
    cells = {"warp:0,0": (0, 0), "warp:4,4": (4, 4), "npc:1": (5, 3), "npc:2": (1, 1)}      # the ball in the hall, the person in the room
    rooms.own(fr, cells, grid(*OURS), doors=said)
    assert cells["npc:1"][1] < 2 and cells["npc:1"][0] < 3, "the ball is in its room"
    assert cells["npc:2"][1] > 2, "the person is in the hall"


def test_a_landing_we_make_follows_its_room_and_names_none():
    fr, z = two_rooms(warps=(((0, 0), "up"), ((4, 4), "out")), doors=(((4, 4), "z_out"),))      # no door of Let's Go's in the room
    _, said, _ = laid(fr, z, TWO, {(1, 2): (1, 2), (7, 2): (7, 2)})
    cells = {"warp:0,0": (3, 4), "warp:4,4": (4, 4)}
    rooms.own(fr, cells, grid(*OURS), doors=said)
    assert cells["warp:0,0"][1] < 2 and cells["warp:0,0"][0] < 3, "the landing ends inside its room"


GATE32 = opens({(x, y): False for x in (2, 3, 4) for y in (2, 3)})      # three wide, two deep
GATE32[(6, 0)] = {"flag": FLAG, "set": True}      # the flag opens the other way too: a switch's


def test_a_made_gate_fills_the_gap_between_its_two_rooms():
    fr = place((".......", ".......", "##...##", "##...##", ".......", "......."), [((0, 0), "up")])
    ours = (".......", ".......", "##...##", ".......", ".......", ".......", ".......")
    z = zone(ours, (), [((0, 0), "z_up")])
    rows, _, _ = laid(fr, z, GATE32, {c: (c[0], c[1] + 2) for c in GATE32 if c != (6, 0)})      # the shift lands in the hall
    cells = {tuple(c) for g in rows for c in g["cells"]}
    assert cells == {(2, 2), (3, 2), (4, 2)}
    assert len(rooms.parts(grid(*ours) - cells)) == 2


def test_a_gate_let_s_go_walls_apart_stands_against_that_wall():
    fr = place((".......", ".......", "##...##", "##...##", ".......", "......."), [((0, 0), "up")])
    ours = (".......", ".......", "#######", ".......", ".......", ".......")
    z = zone(ours, (), [((0, 0), "z_up"), ((0, 5), "z_out")])
    rows, _, _ = laid(fr, z, GATE32, {c: (c[0], c[1] + 2) for c in GATE32 if c != (6, 0)})
    cells = {tuple(c) for g in rows for c in g["cells"]}
    assert cells and all(y in (1, 3) for _, y in cells), "against the wall that parts the rooms"
    things = {"a": (0, 0), "b": (6, 0), "c": (0, 5), "d": (6, 5)}
    assert not cells & set(things.values())
    assert together(grid(*ours) - cells, things) == together(grid(*ours), things)


def test_the_things_walked_between_are_firered_s_in_each_switch_state():
    at = {"warp:0,0": (0, 0), "warp:4,4": (4, 4), "npc:1": (1, 0), "npc:2": (7, 0)}
    fr, z = two_rooms(warps=(((0, 0), "up"), ((4, 4), "out")), npcs=((1, (1, 0)), (2, (7, 0))), doors=(((0, 0), "z_up"), ((4, 4), "z_out")))
    rows, said, walked = laid(fr, z, TWO, {(1, 2): (6, 2), (7, 2): (2, 2)})
    cells = {"warp:0,0": (0, 0), "warp:4,4": (4, 4), "npc:1": (5, 3), "npc:2": (7, 0)}
    rooms.own(fr, cells, grid(*OURS), doors=said)
    for flag in (False, True):
        theirs = together(walked - fire_red_shut(TWO, flag), at)
        assert together(grid(*OURS) - shut_cells(rows, flag), cells) == theirs, "flag %s" % flag


def doors_reached(floor_of, doors, statue, start, flag):
    """The doors walked to from `start` with the switch at `flag`, pressing the statue wherever one stands beside it."""
    seen, todo = set(), [(start, flag)]
    while todo:
        cell, f = todo.pop()
        if (cell, f) in seen:
            continue
        seen.add((cell, f))
        floor = floor_of(f)
        todo += [(n, f) for n in ((cell[0] + dx, cell[1] + dy) for dx, dy in STEPS) if n in floor]
        if abs(cell[0] - statue[0]) + abs(cell[1] - statue[1]) == 1:
            todo.append((cell, not f))
    return {d for d, c in doors.items() if any(cell == c for cell, _ in seen)}


def test_in_every_switch_state_every_door_is_reached_from_some_door():
    """Nobody is locked in: a landing in a room whose shutter goes, by nearness, to a gate of the other sense."""
    fr, z = two_rooms(warps=(((0, 0), "up"), ((4, 4), "out")), doors=(((0, 0), "z_up"), ((4, 4), "z_out")))
    rows, _, walked = laid(fr, z, TWO, {(1, 2): (6, 2), (7, 2): (2, 2)})
    doors = {"up": (0, 0), "out": (4, 4)}
    statue = (5, 4)
    for flag in (False, True):
        for name, at in doors.items():
            theirs = doors_reached(lambda f: walked - fire_red_shut(TWO, f), doors, statue, at, flag)
            ours = doors_reached(lambda f: grid(*OURS) - shut_cells(rows, f), doors, statue, at, flag)
            assert theirs <= ours, "from %s with the switch %s" % (name, flag)


def test_a_made_gate_takes_no_gap_that_parts_what_firered_s_does_not():
    """1F's gate over an empty hall parts nothing in FireRed, and a narrow way near it cut 77 cells off."""
    ground = grid(".....", ".....", "##.##", ".....", ".....", ".....")
    piece = [(1, 3), (2, 3)]
    fr_walked = grid(".....", ".....", ".....", ".....", ".....", ".....")      # FireRed's parts nothing: the floor is open round it
    to = {c: c for c in piece}
    marks = [((0, 0), (0, 0)), ((4, 5), (4, 5))]
    run = gates.passage(piece, to, ground, set(), (5, 6), marks, fr_walked)
    floor = ground - set(run.values())
    assert rooms.of((0, 0), rooms.parts(floor)) & rooms.of((4, 5), rooms.parts(floor)), run


def test_no_wall_parts_the_two_sides_of_a_switch_gate(monkeypatch):
    """They are one walk while it is open: a wall there stays shut for good (the Mansion's 1F was cut in two)."""
    seen = []
    monkeypatch.setattr(rooms, "walls", lambda place, *a, **k: seen.append(place["cells"]) or set())
    gate = lambda s, x: {"cells": [[x, 0]], "opens": [{"flag": FLAG, "set": s}]}
    fr = {"tiles": [[0] * 3], "cells": [0, 0x400, 0x400]}      # FireRed shuts (1, 0), the gate's, and (2, 0), its own wall
    layer = {"zone": "z", "firered": "m", "cells": {}, "gates": [gate(True, 1), gate(False, 0)], "named": [[1, 0, 1, 0]]}
    rooms.part({"m": fr}, {"z": {"cells": ["..."], "source": "x"}}, [layer])
    assert seen == [[0, 0, 0x400]]


def test_what_a_gate_shuts_off_takes_the_nearest_floor_walked_to_in_each_state_firered_reaches_it():
    """Let's Go's own shutter can shut off a ball FireRed's gate leaves free (the Mansion's 2F): the ball takes the near side."""
    zone_ = {"cells": [".......", "......."]}
    layer = {"cells": {"warp:0,0": [0, 0], "npc:2": [5, 0]}, "gates": [{"cells": [[3, 0], [3, 1]]}]}
    near = {(x, y) for x in range(3) for y in (0, 1)}
    assert gates.freed(layer, zone_, "npc:2", [near, near | {(6, 0)}]) == ("npc:2", [5, 0], [2, 0])
    assert layer["cells"]["npc:2"] == [2, 0]


def test_a_switch_shutter_the_floor_goes_round_says_nothing_of_its_rooms(monkeypatch):
    """The world's run lays gates on a floor where cells hidden by a wall are not yet shut, so a shutter can have one room on both sides.
    What that one room leads to must not choose its gate: where it lies does (the Mansion's 2F, whose two shutters swapped)."""
    one, two = frozenset("a"), frozenset("c")
    theirs = [[(one, 1), (frozenset("b"), 2)], [(frozenset("b"), 2), (two, 1)]]
    ours = [[(two, 2)], [(frozenset(), 1), (frozenset(), 1)]]
    tables = iter([theirs, ours])
    monkeypatch.setattr(gates, "_sides", lambda *a: next(tables))
    walked = {(x, 0) for x in range(11)}
    flags = {(3, 0): FLAG, (7, 0): FLAG + 1}
    got = gates.pair_doors(flags, walked, [], [{(3, 0)}, {(7, 0)}], walked, [], some=True)
    assert got[3, 0]["cells"] == [[3, 0]] and got[7, 0]["cells"] == [[7, 0]], got


@pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
def test_the_mansion_s_shutters_are_paired_alike_on_the_floor_as_the_world_s_run_lays_it():
    """The run lays the gates while the cells hidden by a wall are still walked and shuts them afterwards: a lay on the finished floor
    must pair every shutter as the run does."""
    world = os.environ["FIRERED_MADE_WORLD"]
    data = os.path.join(world, "..", "..", "..", "data")
    _, maps, zones, layers = things.read(world, data)
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    zones_of = {}
    for layer in layers:
        zones_of.setdefault(layer["firered"], []).append(layer["zone"])
    place = maps["pokemon_mansion_2f"]
    hidden = [(14, 12), (15, 9), (39, 20)]      # world: t009r0202, the cells in a wall that hides the player
    pairs = []
    for walked_ in (".", "#"):
        zone_ = dict(zones["t009r0202"], cells=list(zones["t009r0202"]["cells"]))
        for x, y in hidden:
            zone_["cells"][y] = zone_["cells"][y][:x] + walked_ + zone_["cells"][y][x + 1:]
        got = gates.by_rooms(place, zone_, plan.opened_of(place, field), zone_form.fr_grid(place)[0], zones_of)
        pairs.append({c: row["cells"] for c, row in got.items()})
    assert pairs[0] == pairs[1]
