"""Gates on made-up scripts and a made-up zone: FireRed's set-tile commands give the cells, the zone's object spots the piece."""
import glob
import json
import os
import pytest
import anchors
import alias
import boulders
import close
import gates
import things
import walks
from test_walks import build, place

WORLD = os.environ.get("FIRERED_MADE_WORLD")


def tile(x, y, shut):
    return ("setmetatile", (2, x), (2, y), (2, 9), (2, shut))


def test_every_cell_a_map_script_sets_is_named_the_load_script_too():
    field = build({"Made_OnLoad": [tile(3, 2, 0), tile(4, 2, 0), ("end",)]})
    found = walks.read(place(), field)
    assert found.tiles == {(3, 2): {0}, (4, 2): {0}} and {(3, 2), (4, 2)} <= set(found.named)


def test_the_cells_that_open_or_shut_are_one_gate_tied_to_the_door_beside_it():
    walked = {(x, y) for x in range(8) for y in range(8)} - {(3, 2), (4, 2)}
    tiles = {(3, 2): {0}, (4, 2): {0}, (6, 6): {0}}  # (6, 6) stays walked: paint, no gate
    named = [[3, 2, 13, 12], [4, 2, 14, 12], [6, 6, 16, 16]]
    door = {"id": "z:object:0", "kind": "object", "model": "made_door01.gfbmdl", "cell": [13, 11], "at": [13.5, 0.0, 11.5], "turn": 90}
    tree = {"id": "z:object:1", "kind": "object", "model": "iaigiri_tree01.gfbmdl", "cell": [13, 12], "at": [13.5, 0.0, 12.5]}
    assert gates.lay(tiles, named, {"spots": [tree, door]}, walked) == [{"cells": [[13, 12], [14, 12]], "model": "made_door01.gfbmdl", "spot": "z:object:0", "at": [13.5, 0.0, 11.5], "turn": 90}]


def test_a_gate_with_no_piece_is_named_not_skipped():
    walked = {(x, y) for x in range(8) for y in range(8)}
    assert gates.lay({(1, 1): {1}}, [[1, 1, 5, 5]], {"spots": []}, walked) == [{"cells": [[5, 5]], "model": None, "make": "barrier"}]


def test_a_gate_the_zone_has_no_piece_for_says_what_is_made_there():
    """FireRed's beams, barriers and card doors where Let's Go has none: a thing to see, named by the place's own tiles."""
    walked = {(x, y) for x in range(8) for y in range(8)}
    got = gates.lay({(1, 1): {1}, (3, 3): {1}}, [[1, 1, 5, 5], [3, 3, 7, 7]], {"spots": []}, walked, ["primary/building", "secondary/vermilion_gym"])
    assert [g["make"] for g in got] == ["electric_beam", "electric_beam"]
    assert gates.lay({(1, 1): {1}}, [[1, 1, 5, 5]], {"spots": []}, walked)[0]["make"] == "barrier", "a tileset with no name of its own still shuts with something"


def test_what_shuts_outdoors_in_the_islands_is_rock():
    assert [gates.made(["secondary/sevii_islands_%s" % n]) for n in ("123", "67")] == ["rock_barrier"] * 2


def test_a_gate_of_several_cells_stays_together_in_its_own_shape():
    """Surge's one beam, three cells wide, was laid in six places over the gym: each cell had been matched alone."""
    walked = {(x, y) for x in range(10) for y in range(10)} - {(2, 3), (3, 3), (4, 3)}
    rows = ["##########"] * 3 + ["#####...##"] + [".........."] * 6
    named = [[2, 3, 6, 3], [3, 3, 2, 8], [4, 3, 8, 7]]
    got = gates.lay({c: {1, 0} for c in [(2, 3), (3, 3), (4, 3)]}, named, {"spots": [], "cells": rows}, walked)
    assert [g["cells"] for g in got] == [[[5, 3], [6, 3], [7, 3]]]
    assert named == [[2, 3, 5, 3], [3, 3, 6, 3], [4, 3, 7, 3]], "the script's set-tile commands reach the same cells"


def test_a_gate_of_two_rows_keeps_them():
    walked = set()
    named = [[1, 1, 4, 4], [2, 1, 9, 9], [1, 2, 0, 0], [2, 2, 5, 5]]
    got = gates.lay({(1, 1): {0}, (2, 1): {0}, (1, 2): {0}, (2, 2): {0}}, named, {"spots": []}, walked)
    cells = got[0]["cells"]
    assert [[x - cells[0][0], y - cells[0][1]] for x, y in cells] == [[0, 0], [1, 0], [0, 1], [1, 1]]


def test_a_gate_is_not_set_on_cells_another_script_cell_has():
    """The Mansion's gates toggle: one laid over another's cells would open and shut it too."""
    walked = {(x, y) for x in range(10) for y in range(10)}
    rows = [".........."] * 6
    named = [[1, 1, 2, 2], [2, 1, 3, 2], [8, 8, 2, 2]]
    got = gates.lay({(1, 1): {0}, (2, 1): {0}}, named, {"spots": [], "cells": rows}, set())
    assert [2, 2] not in got[0]["cells"]


def test_a_stair_the_load_script_hides_stands_shut_over_its_doorway_until_the_script_shows_it():
    """CELADON GAME CORNER (BUG-5e1a7c49): the on-load hides the stair (its warp's cell) until a flag, the poster's script shows it. FireRed's
    walking says "shut" of the shown state (the stair's sides are solid), so the gate stood the wrong way round."""
    field = build({
        "Made_OnLoad": [("checkflag", (2, 0x26D)), ("call_if", (1, 0), (4, "Made_Hide")), ("end",)],
        "Made_Hide": [tile(2, 2, 0), tile(3, 2, 0), tile(4, 2, 0), tile(3, 3, 1), ("return",)],
        "Made_EventScript_Poster": [("call_if", (1, 0), (4, "Made_Show")), ("end",)],
        "Made_Show": [tile(2, 2, 0), tile(3, 2, 1), tile(4, 2, 1), tile(3, 3, 1), ("return",)],
    })
    spot_of_the_warp = (2, 2)
    walked = {(x, y) for x in range(8) for y in range(8)} - {(3, 2), (4, 2), (3, 3)}
    stair = walks.hidden_ways(field, "Made_OnLoad", {spot_of_the_warp})
    assert stair[(3, 2)] == stair[(4, 2)] == {"flag": 0x26D, "set": True}
    found = walks.read(place(warps=[{"at": list(spot_of_the_warp), "map": "made_hideout"}]), field)
    rows = ["########", "########", "#....###", "#...####", "#.....##", "########"]
    named = [[2, 2, 2, 2], [3, 2, 1, 3], [4, 2, 2, 3], [3, 3, 1, 4]]
    when = walks.opened(field, "Made_OnLoad", walked)
    wall = {"id": "z:object:0", "kind": "object", "model": "made_wall01.gfbmdl", "cell": [2, 3], "at": [2.5, 0.0, 3.5]}
    got = gates.started(gates.lay(found.tiles, named, {"spots": [wall], "cells": rows}, walked, when=when, hidden=stair), named, walked)
    assert [(g["cells"], g["model"], g["opens"], g["shut"]) for g in got] == [([[1, 3], [2, 3], [3, 3]], "made_wall01.gfbmdl", [{"flag": 0x26D, "set": True}], True)]
    # the game gives a gate to the save's flags only where no cell of it is a script's to set: named, the load script opened the doorway and the
    # poster's script shut it behind the switch (the way to the hideout, BUG-5e1a7c49)
    assert not [n for n in named if [n[2], n[3]] in got[0]["cells"]], named
    assert [2, 2, 2, 2] in named, "the stair's own cell stays the script's"
    assert got[0]["veils"] is True


def test_a_tile_the_load_script_sets_away_from_any_warp_or_once_a_flag_is_set_hides_no_stair():
    field = build({
        "Made_OnLoad": [("checkflag", (2, 5)), ("call_if", (1, 0), (4, "Made_Away")), ("checkflag", (2, 6)), ("call_if", (1, 1), (4, "Made_Open")), ("end",)],
        "Made_Away": [tile(5, 5, 0), ("return",)],
        "Made_Open": [tile(2, 2, 0), ("return",)],
    })
    assert walks.hidden_ways(field, "Made_OnLoad", {(2, 2)}) == {}


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_gate_before_a_warp_a_script_shows_opens_with_that_warp():
    data = os.path.join(WORLD, "..", "..", "..", "data")
    _, maps, zones, layers = things.read(WORLD, data)
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    bad = []
    for layer in layers:
        place = maps.get(layer["firered"])
        label = "%s_OnLoad" % place.get("source") if place else None
        if label not in field["labels"]:
            continue
        stair = walks.hidden_ways(field, label, {tuple(w["at"]) for w in place.get("warps", [])})
        named = {(n[2], n[3]) for n in layer.get("named", [])}
        for flag in {o["flag"] for o in stair.values()}:
            veils = [g for g in layer.get("gates", []) if {"flag": flag, "set": True} in g.get("opens", [])]
            if not veils or any(not g.get("shut") or named & {tuple(c) for c in g["cells"]} for g in veils):
                bad.append((layer["firered"], flag, veils))
    assert not bad, bad


def test_a_gate_says_what_is_true_when_it_is_open():
    walked = {(x, y) for x in range(8) for y in range(8)}
    when = {(1, 1): {"flag": 7, "set": True}, (2, 1): {"flag": 7, "set": True}, (5, 5): {"trainers": [3, 4]}}
    got = gates.lay({(1, 1): {1}, (2, 1): {1}, (3, 6): {1}}, [[1, 1, 1, 1], [2, 1, 2, 1], [3, 6, 3, 6]], {"spots": []}, walked, when=when)
    assert [g.get("opens") for g in got] == [[{"flag": 7, "set": True}], None]


def test_a_gate_starts_shut_or_open_as_a_new_game_s_flags_have_it():
    """Fixer 4: 33 gates could be walked through where FireRed starts them shut."""
    assert gates.starts_shut([{"flag": 612, "set": True}], False), "open once the flag is set"
    assert not gates.starts_shut([{"flag": 620, "set": False}], False)
    assert gates.starts_shut([{"var": 16484, "op": "==", "value": 100}], True) and not gates.starts_shut([{"var": 16488, "op": "!=", "value": 4}], True)
    assert gates.starts_shut([{"trainers": [362]}], True)
    assert gates.starts_shut([], True) and not gates.starts_shut([], False), "no on-load script says: FireRed's own cells"


def test_a_door_in_a_passage_wider_than_it_reaches_the_walls_on_both_sides():
    """Rocket Hideout B4F and Silph Co: FireRed's door two wide in Let's Go's passage four wide stood as free leaves."""
    walked = {(x, y) for x in range(8) for y in range(8)}
    rows = ["########"] * 2 + ["##....##"] * 3 + ["########"]
    named = [[1, 1, 3, 3], [2, 1, 4, 3]]
    got = gates.lay({(1, 1): {1}, (2, 1): {1}}, named, {"spots": [], "cells": rows}, walked, ["primary/building", "secondary/silph_co"])
    assert [g["cells"] for g in got] == [[[2, 3], [3, 3], [4, 3], [5, 3]]] and got[0]["make"] == "shutter", got


def test_a_door_s_sign_lies_on_the_door_s_own_cell():
    """Silph Co.'s card key doors: FireRed reads the door by a sign on each cell of it, and the signs were laid where the nearest events
    pointed, up to 12 cells off, so pressing A at a door found nothing."""
    layer = {"named": [[10, 12, 33, 13], [9, 12, 32, 13], [29, 1, 30, 3]],
             "gates": [{"cells": [[32, 13], [33, 13]], "make": "shutter"}],
             "cells": {"sign:10,12": [17, 11], "sign:9,12": [11, 14], "sign:29,1": [30, 4], "npc:1": [1, 1]}}
    assert gates.signs_on_doors(layer) == 2
    assert layer["cells"] == {"sign:10,12": [33, 13], "sign:9,12": [32, 13], "sign:29,1": [30, 4], "npc:1": [1, 1]}, "a sign on no door stays"


def test_the_signs_are_moved_in_every_written_layer_of_the_world(tmp_path):
    folder = tmp_path / "layers"
    folder.mkdir()
    door = {"named": [[1, 1, 5, 5]], "gates": [{"cells": [[5, 5]]}], "cells": {"sign:1,1": [9, 9]}}
    (folder / "z.json").write_text(json.dumps({"cells": {}, "also": [door]}))
    assert gates.signs_on_doors_of(str(tmp_path)) == 1
    assert json.loads((folder / "z.json").read_text())["also"][0]["cells"] == {"sign:1,1": [5, 5]}


def test_a_door_whose_nearest_setting_is_the_cell_before_a_trainer_is_set_one_over():
    """Silph 4F, 7F and Victory Road 1F: the door or barrier stood right before a standing trainer, who saw nobody until it opened."""
    piece = [(3, 2), (4, 2)]
    to = {(3, 2): (13, 12), (4, 2): (14, 12)}
    ground = {(x, y) for x in range(20) for y in range(20)}
    assert sorted(gates.together(piece, to, ground, [(13, 11)], set()).values()) == [(13, 12), (14, 12)]
    got = sorted(gates.together(piece, to, ground, [(13, 11)], set(), {(13, 12)}).values())
    assert (13, 12) not in got and got[1][0] - got[0][0] == 1 and got[0][1] == got[1][1], got


def test_a_beam_shuts_the_whole_way_it_stands_in():
    rows = ["#######", "#.....#", "#######"]
    got = gates.lay({(3, 1): {1}}, [[3, 1, 3, 1]], {"spots": [], "cells": rows}, {(3, 1)}, ["secondary/vermilion_gym"])
    assert got[0]["cells"] == [[1, 1], [2, 1], [3, 1], [4, 1], [5, 1]]


# each boulder switch and the landings FireRed presses it from (Victory Road)
# 3F: the two ladders from 2F that FireRed can solve from; its ladders (39,17) and (37,10) lie in a pocket its own boulder (35,13) shuts
# from inside too, and ours keeps that shape
SWITCHES = {"r023d0101": ((23, 21), [(14, 24)]), "r023d0102": ((5, 31), [(4, 20)]), "r023d0103": ((10, 15), [(36, 18), (8, 10)])}


def floor_of(layers, zones, layer, open_vars=()):
    zone = zones[layer["zone"]]
    ground = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c in ".~"} | {tuple(c) for c in layer.get("open", [])}
    shut = {tuple(c) for g in layer["gates"] if g.get("shut") and not {o.get("var") for o in g.get("opens", [])} & set(open_vars) for c in g["cells"]}
    return ground - shut - {tuple(b["cell"]) for b in layer.get("blocked", [])} - {tuple(c) for d in zone["doors"] for c in d["cells"]}


def rocks_of(layer, place):
    return {tuple(layer["cells"]["npc:%d" % n["local_id"]]) for n in place["npcs"] if n["graphics"].endswith("PUSHABLE_BOULDER")}


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_on_every_floor_with_a_boulder_switch_a_boulder_is_pushed_onto_it_with_every_gate_shut():
    """Victory Road 2F (D-1825): the ladder from 1F came down beside a barrier cell whose switch lay beyond it."""
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    for layer in layers:
        if layer["zone"] not in SWITCHES:
            continue
        goal, landings = SWITCHES[layer["zone"]]
        landings = landings or [tuple(d["arrive"]) for z in zones.values() for d in z.get("doors", []) if d["to"] == layer["zone"]]
        rocks, ground = rocks_of(layer, maps[layer["firered"]]), floor_of(layers, zones, layer)
        for at in landings:
            assert any(goal in boulders.pushes((ground - rocks) | {box}, box, [at]) for box in rocks), (layer["firered"], at)


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_victory_road_2f_is_walked_from_the_1f_ladder_to_the_3f_ladder():
    """From the ladder from 1F, the first barrier shut: a boulder is pushed onto its switch and no ladder to 3F is reached. That barrier
    open: three are, and the stairs FireRed's second barrier shuts are not (BUG-5e1a7c32). Both open: four are. FireRed's own two
    barriers stand where FireRed has them."""
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    close.keep_rowed(layers, alias.read())
    layer = next((x for x in layers if x["firered"] == "victory_road_2f"), None)
    if layer is None:
        pytest.skip("this world holds no Victory Road 2F")
    place = maps["victory_road_2f"]
    shut = {tuple(c) for g in layer["gates"] for c in g["cells"]}
    own = {(19, 16), (19, 17), (24, 23), (24, 24)}
    # (38, 30) and (38, 31): barrier 2's two cells more since row barrier-two-gate, which closes the way round it by row 25
    assert {o.get("var") for g in layer["gates"] if (38, 30) in [tuple(c) for c in g["cells"]] for o in g["opens"]} == {16486}
    assert own <= shut and shut - own == {(11, 18), (16, 24), (17, 23), (38, 30), (38, 31)}
    assert {o.get("var") for g in layer["gates"] if (11, 18) in [tuple(c) for c in g["cells"]] for o in g["opens"]} == {16485}
    up = [tuple(layer["cells"]["warp:%d,%d" % tuple(w["at"])]) for w in place["warps"] if w["map"] == "victory_road_3f"]

    def walked(open_vars):
        ground = floor_of(layers, zones, layer, open_vars)
        got = set(anchors.distances(ground, (4, 20)))
        return got | {(x + dx, z + dz) for x, z in got for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))}

    assert not [c for c in up if c in walked(())], "the boulder is still needed: no ladder to 3F round the barrier"
    assert {c for c in up if c in walked({16485})} == {(6, 15), (37, 21), (37, 31)}, "FireRed's stairs at (36,17) wait for switch 2"
    assert {c for c in up if c in walked({16485, 16486})} == {(6, 15), (37, 21), (39, 30), (37, 31)}
    goal, rocks = tuple(layer["cells"]["trigger:14,19"]), rocks_of(layer, place)
    ground = floor_of(layers, zones, layer, {16485}) - rocks
    for at in ((4, 20), (39, 33)):      # the ladder from 1F, and where the boulder's hole puts one down
        assert any(goal in boulders.pushes(ground | {box}, box, [at]) for box in rocks), ("switch 2", at)


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_from_every_landing_of_a_floor_with_a_boulder_switch_some_door_is_reached():
    """The landing's own door counts: a room with one door and a gate beside it (Victory Road 2F's upper left) is left by it."""
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    for layer in layers:
        if layer["zone"] not in SWITCHES:
            continue
        ground = floor_of(layers, zones, layer)
        doors = {tuple(c) for d in zones[layer["zone"]]["doors"] for c in d["cells"]}
        for at in (tuple(d["arrive"]) for z in zones.values() for d in z.get("doors", []) if d["to"] == layer["zone"]):
            got = set(anchors.distances(ground, at)) if at in ground else set()
            assert any((x + dx, z + dz) in doors for x, z in got for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1), (0, 0))), (layer["firered"], at)


def test_a_row_keys_a_gate_s_cells_as_another_gate_of_the_floor():
    """Victory Road 2F: the cells that close the way round barrier 2 were grown with barrier 1's switch (the widening copies the floor's
    first gate), so the first boulder opened the stairs the second one should."""
    one, two = [{"var": 1}], [{"var": 2}]
    layer = {"zone": "z", "cells": {}, "gates": [{"cells": [[1, 1]], "opens": one}, {"cells": [[5, 5]], "opens": two}, {"cells": [[8, 8], [8, 9]], "opens": one}]}
    table = alias.Table({}, {"z": {"rows": [{"keyed": [[8, 8], [8, 9]], "as": [5, 5]}]}}, {})
    close.keep_rowed([layer], table)
    assert [g["opens"] for g in layer["gates"]] == [one, two, two]


def test_a_row_keys_its_own_cells_alone_and_the_rest_of_their_gate_keeps_its_switch():
    """BUG-5e1a7c5f, Victory Road 2F: the widening lays all the cells it grows as one gate, so the row for (38,30..31) turned (11,18),
    (17,23) and (16,24) with them: they waited for switch 2, which lies behind them. Nobody got past."""
    one, two = [{"var": 1}], [{"var": 2}]
    grown = {"cells": [[1, 1], [2, 2], [3, 3], [8, 8], [8, 9]], "model": None, "make": "barrier", "opens": one, "shut": True}
    layer = {"zone": "z", "cells": {}, "gates": [{"cells": [[5, 5]], "opens": two}, grown]}
    table = alias.Table({}, {"z": {"rows": [{"keyed": [[8, 8], [8, 9]], "as": [5, 5]}]}}, {})
    close.keep_rowed([layer], table)
    assert [(g["cells"], g["opens"]) for g in layer["gates"]] == [([[5, 5]], two), ([[1, 1], [2, 2], [3, 3]], one), ([[8, 8], [8, 9]], two)]
    assert all((g["make"], g["shut"]) == ("barrier", True) for g in layer["gates"][1:])


def test_a_slab_of_let_s_go_s_no_gate_wears_is_not_stood_across_a_walked_way():
    """Victory Road 2F (35,31) and (15,24): Let's Go's walls stood for good over cells that are walked, so one went through stone."""
    slab = lambda n, x, z: {"id": "z:object:%d" % n, "kind": "object", "cell": [x, z], "model": "kairiki_wall.gfbmdl", "turn": 90.0}
    zone = {"kind": "cave", "cells": ["....", "....", "##..", "##.."], "spots": [slab(1, 2, 1), slab(2, 3, 1), slab(3, 0, 3)]}
    assert gates.lifted(zone, [{"spot": "z:object:2"}]) == ["z:object:1"], "a worn one stays, one over rock stays"


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_the_hideout_s_last_item_is_taken_from_the_elevator_before_the_grunts_as_in_firered():
    """Rocket Hideout B4F: FireRed's ball at (6,23) is reached from the elevator with the two grunts' barrier shut; ours lay behind it."""
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    layer = next((x for x in layers if x["firered"] == "rocket_hideout_b4f"), None)
    if layer is None:
        pytest.skip("this world holds no Rocket Hideout B4F")
    for row in alias.read().files.get(layer["zone"], {}).get("rows", ()):
        if "event" in row and "cell" in row:
            layer["cells"][row["event"]] = row["cell"]
    ground = floor_of(layers, zones, layer) - {tuple(layer["cells"]["npc:9"])}
    got = set(anchors.distances(ground, (14, 16)))      # out of the elevator
    x, z = layer["cells"]["npc:9"]
    assert got & {(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)}, "the ball waits for the grunts"


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_gate_of_ours_on_any_place_stands_over_a_shutting_piece_of_let_s_go_s():
    """BUG-5e1a7c30, over every layer of the world, the added places' too: a gate that opens cells names the piece drawn over them."""
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    bad = []
    for layer in layers:
        worn = {g.get("spot") for g in layer.get("gates", [])}
        for g in layer.get("gates", []):
            on = {tuple(c) for c in g["cells"]}
            bad += [(layer["zone"], s["model"], s["cell"]) for s in zones[layer["zone"]].get("spots", []) if not g.get("model") and s["kind"] == "object"
                    and any(w in str(s.get("model")) for w in gates.PIECES) and s["id"] not in worn and tuple(s["cell"]) in on]
    assert bad == []


def test_nothing_is_laid_on_a_gate_s_own_cell_but_what_firered_has_there():
    zone = {"cells": ["......", "......"]}
    layer = {"cells": {"npc:1": [3, 0], "npc:2": [2, 0], "hidden:9,9": [3, 1], "warp:0,0": [0, 0]},
             "named": [[5, 5, 2, 0]], "gates": [{"cells": [[2, 0], [3, 0], [2, 1], [3, 1]]}]}
    place_ = {"npcs": [{"local_id": 1, "at": [20, 20]}, {"local_id": 2, "at": [5, 5]}], "hidden_items": [{"at": [9, 9]}]}
    moved = gates.off_gates(layer, place_, zone)
    assert [i for i, _, _ in moved] == ["hidden:9,9", "npc:1"] and layer["cells"]["npc:2"] == [2, 0]      # FireRed's own stays
    assert all(layer["cells"][i][0] < 2 for i in ("hidden:9,9", "npc:1"))      # the side the ways are on
    layer["gates"][0]["make"] = "counter"
    layer["cells"]["npc:1"] = [3, 0]
    assert gates.off_gates(layer, place_, zone) == []


def test_three_cells_along_one_diagonal_stay_one_slanted_barrier():
    layer = {"gates": [{"model": None, "make": "barrier", "cells": [[29, 33], [30, 34], [31, 35], [32, 34], [33, 35], [34, 36], [10, 34], [11, 35], [10, 36]]}]}
    gates.apart(layer)
    assert [g["cells"] for g in layer["gates"]] == [[[29, 33], [30, 34], [31, 35]], [[10, 34]], [[32, 34], [33, 35], [34, 36]], [[11, 35]], [[10, 36]]]


def test_a_gate_s_cells_that_touch_only_at_a_corner_are_two_gates():
    opens = [{"flag": 645, "set": True}]
    layer = {"gates": [{"model": None, "make": "barrier", "opens": opens, "shut": True, "cells": [[27, 16], [28, 15], [19, 11], [20, 11]]},
                       {"model": "door.gfbmdl", "cells": [[1, 1], [3, 3]]}], "also": []}
    assert gates.apart(layer) == 2
    assert [g["cells"] for g in layer["gates"]] == [[[19, 11], [20, 11]], [[28, 15]], [[27, 16]], [[1, 1], [3, 3]]]
    assert all(g["opens"] == opens and g["make"] == "barrier" and g["shut"] for g in layer["gates"][:3])


def test_every_piece_the_layers_place_says_it_is_ours(tmp_path):
    (tmp_path / "layers").mkdir()
    made = {"cells": [[1, 1]], "model": None, "make": "barrier", "shut": True}
    theirs = {"cells": [[2, 2]], "model": "kairiki_wall.gfbmdl", "spot": "z:object:1", "shut": True}
    layer = {"gates": [made, theirs], "blocked": [{"cell": [0, 0], "what": "tree"}], "pc": None,
             "also": [{"doors_made": [{"cell": [3, 3], "to": "there", "event": "warp:1,1"}], "pc": {"cell": [4, 4], "from": [4, 5]}}]}
    path = tmp_path / "layers" / "z.json"
    path.write_text(json.dumps(layer), encoding="utf-8")
    gates.mark_ours(str(tmp_path))
    got = json.loads(path.read_text(encoding="utf-8"))
    assert [g.get("ours") for g in got["gates"]] == [True, None]
    assert got["blocked"][0]["ours"] and got["also"][0]["doors_made"][0]["ours"] and got["also"][0]["pc"]["ours"]


def _floor():
    """A hall (rows 3 and 4) under two rooms, x 0..2 and x 6..8, each behind a door cell at (1, 2) and (7, 2)."""
    hall = {(x, y) for x in range(9) for y in (3, 4)}
    rooms = {(x, y) for x in (0, 1, 2, 6, 7, 8) for y in (0, 1)}
    return hall | rooms | {(1, 2), (7, 2)}


def test_a_key_door_takes_the_doorway_of_the_room_it_opens_in_fire_red():
    ground = _floor()
    # FireRed: the left room has the way on. Let's Go: the right one has it, so the left door goes to the right doorway though it is far.
    said = gates.pair_doors({(1, 2): 601, (7, 2): 602}, ground, [((0, 0), "up")], [{(1, 2)}, {(7, 2)}], ground, [((8, 0), "up")])
    assert said == {(1, 2): {"cells": [[7, 2]]}, (7, 2): {"cells": [[1, 2]]}}


def test_rooms_that_read_the_same_are_told_by_place():
    ground = _floor()
    said = gates.pair_doors({(1, 2): 601, (7, 2): 602}, ground, [], [{(7, 2)}, {(1, 2)}], ground, [])
    assert said == {(1, 2): {"cells": [[1, 2]]}, (7, 2): {"cells": [[7, 2]]}}


def test_doors_are_paired_only_where_let_s_go_has_one_for_each():
    ground = _floor()
    assert gates.pair_doors({(1, 2): 601, (7, 2): 602}, ground, [], [{(1, 2)}], ground, []) == {}


def test_a_doorway_is_the_door_s_cell_and_the_one_its_turn_reaches():
    ground = {(x, y) for x in range(12) for y in range(12)} - {(11, 10)}
    spots = [{"kind": "object", "model": "t_door01.gfbmdl", "cell": [9, 10], "turn": 0.0, "conditioned": True},
             {"kind": "object", "model": "t_door01.gfbmdl", "cell": [11, 9], "turn": 90.0, "conditioned": True},
             {"kind": "object", "model": "t_door02.gfbmdl", "cell": [3, 4], "turn": 0.0},
             {"kind": "object", "model": "t_wall01.gfbmdl", "cell": [5, 5], "turn": 0.0, "conditioned": True}]
    assert gates.doorways(spots, ground) == [{(8, 10), (9, 10)}, {(11, 8), (11, 9)}]


def test_the_doorways_are_said_from_the_place_and_its_zone():
    cells = ["".join("." if (x, y) in _floor() else "#" for x in range(9)) for y in range(5)]
    door = lambda x: {"kind": "object", "model": "t_door01.gfbmdl", "cell": [x, 2], "turn": 0.0, "conditioned": True}
    zone = {"cells": cells, "spots": [door(2), door(8)], "doors": [{"cells": [[8, 0]], "to": "z_up"}]}
    place = {"warps": [{"at": [0, 0], "map": "up"}]}
    opened = {(1, 2): {"flag": 601, "set": True}, (7, 2): {"flag": 602, "set": True}}
    zone["cells"][2] = "#..####.."
    said = gates.by_rooms(place, zone, opened, _floor(), {"up": ["z_up"]})
    assert said == {(1, 2): {"cells": [[7, 2], [8, 2]]}, (7, 2): {"cells": [[1, 2], [2, 2]]}}


def test_a_statue_s_switch_doors_are_no_key_doors():
    # The Mansion (12-26): one flag opens some barriers when set and others when clear. Laid as key doors, each took one doorway with the
    # other side's state and the SECRET KEY could not be reached. A key door is opened by its key alone.
    zone = {"cells": ["".join("." if (x, y) in _floor() else "#" for x in range(9)) for y in range(5)],
            "spots": [{"kind": "object", "model": "t_door01.gfbmdl", "cell": [x, 2], "turn": 0.0, "conditioned": True} for x in (2, 8)],
            "doors": []}
    opened = {(1, 2): {"flag": 620, "set": True}, (7, 2): {"flag": 620, "set": False}}
    assert gates.by_rooms({"warps": []}, zone, opened, _floor(), {}) == {}
    assert gates.by_rooms({"warps": []}, zone, {c: dict(o, flag=o["flag"] + i) for i, (c, o) in enumerate(opened.items())}, _floor(), {}), "two keys' doors are paired"


def shutter(ident, cell, turn=90.0):
    return {"id": ident, "kind": "object", "model": "t009r02_door01.gfbmdl", "conditioned": True, "cell": list(cell), "at": [cell[0] + 0.5, 0.0, cell[1] + 0.5], "turn": turn}


def test_a_gate_that_wears_let_s_go_s_shutter_shuts_exactly_its_doorway():
    """Mansion 2F (D-1937): FireRed's row, carried two cells east of the shutter, was shut there and the shutter's own cell walked."""
    rows = ["." * 20 if z != 7 else "." * 15 + "#" + "." * 4 for z in range(12)]      # (15, 7) wall: the doorway is (15, 8) alone
    walked = {(x, y) for x in range(20) for y in range(12)}
    tiles = {(1, y): {1, 0} for y in range(4, 9)}
    named = [[1, y, 17, y] for y in range(4, 9)]
    got = gates.lay(tiles, named, {"spots": [shutter("z:object:3", (15, 8))], "cells": rows}, walked)
    assert [(g["cells"], g.get("spot")) for g in got] == [([[15, 8]], "z:object:3")]
    assert {(n[2], n[3]) for n in named} == {(15, 8)}, "the script's set-tile commands reach the doorway"


def test_what_is_seen_shut_is_shut_in_both_states_of_the_switch():
    """gates.seen_and_shut: a shut cell lies under a drawn piece, a drawn shutter stands on shut cells, and no wall of ours stands
    beside a gate's doorway."""
    zone = {"cells": ["." * 30] * 20, "spots": [shutter("z:object:3", (15, 8)), shutter("z:object:4", (28, 15))]}
    gate = {"cells": [[17, 8]], "model": "t009r02_door01.gfbmdl", "spot": "z:object:3", "shut": False, "opens": [{"flag": 620, "set": False}]}
    layer = {"gates": [gate], "blocked": [{"cell": [15, 9], "what": "wall", "ours": True}]}
    got = gates.seen_and_shut(layer, zone)
    assert ("unseen", (17, 8)) in got, "shut with nothing drawn on it"
    assert ("walked through", "z:object:3", (15, 8)) in got and ("walked through", "z:object:4", (28, 15)) in got
    assert ("wall", (15, 9)) in got
    good = {"gates": [dict(gate, cells=[[15, 8], [15, 7]])], "lifted": ["z:object:4"]}
    assert gates.seen_and_shut(good, zone) == []


def test_a_gate_s_cells_matched_onto_a_stair_fire_red_leaves_open_are_set_off_it():
    """Matched cell by cell, the Mansion's 1F barrier landed on the west stairs: pressing a statue shut the way up."""
    rows = ["#" * 9] + ["#.......#" for _ in range(6)] + ["#" * 9]
    piece = [(20, 20), (21, 20), (20, 21), (21, 21)]
    named = [[x, y, x - 16, y - 18] for x, y in piece]                # matched onto (4,2)..(5,3)
    zone = {"spots": [], "cells": rows}
    stair = [((10, 10), (5, 2))]
    got = gates.lay({c: {1} for c in piece}, [list(n) for n in named], zone, set(piece), kept=stair)
    assert [5, 2] not in got[0]["cells"] and len(got[0]["cells"]) == 4
    own = gates.lay({c: {1} for c in piece}, [list(n) for n in named], zone, set(piece), kept=[((21, 20), (5, 2))])
    assert own == gates.lay({c: {1} for c in piece}, [list(n) for n in named], zone, set(piece)), "a door among FireRed's own cells moves no gate"


def test_only_a_room_s_shutter_no_gate_wears_is_lifted():
    door = shutter("z:object:4", (28, 15))
    town = dict(shutter("z:object:5", (3, 3)), model="town002_gym_door01.gfbmdl")
    zone = {"kind": "room", "spots": [shutter("z:object:3", (15, 8)), door, town]}
    assert gates.lifted(zone, [{"spot": "z:object:3"}]) == ["z:object:4"]
    assert gates.lifted(dict(zone, kind="town"), []) == []


@pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
def test_in_every_made_place_a_gate_that_wears_a_shutter_has_its_doorway():
    world = os.environ["FIRERED_MADE_WORLD"]
    bad = []
    for path in glob.glob(os.path.join(world, "layers", "*.json")):
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
        with open(os.path.join(world, "zones", "%s.json" % data.get("zone")), encoding="utf-8") as f:
            zone = json.load(f)
        ground = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c in ".~"}
        spots = {s["id"]: s for s in zone.get("spots", []) if s["kind"] == "object" and "door01" in str(s.get("model")) and s.get("conditioned")}
        for g in data.get("gates", []):
            door = {c for way in gates.doorways([spots[g["spot"]]], ground) for c in way} if g.get("spot") in spots else set()
            if door and {tuple(c) for c in g["cells"]} != door:
                bad.append((data.get("firered"), g["spot"], g["cells"]))
    assert not bad, "%d: %s" % (len(bad), bad)


def _puzzle_floor():
    spot = lambda i, x, y: {"id": "z:object:%d" % i, "kind": "object", "model": "t_door01.gfbmdl", "conditioned": True, "cell": [x, y], "at": [x, 0, y]}
    return {"cells": ["......", "......"], "spots": [spot(1, 2, 0), spot(2, 5, 1), {"id": "z:a:1", "kind": "a", "cell": [0, 0]}]}


def test_a_let_s_go_puzzle_lays_one_gate_for_each_shutter_and_names_no_cell():
    named = [[9, 9, 0, 0], [8, 8, 1, 1]]
    laid, left = gates.lets_go(_puzzle_floor(), {"of": "letsgo", "flag": 620, "open_at_rest": ["z:object:2"]}, {(9, 9): {1}}, named)
    assert [(g["spot"], g["cells"]) for g in laid] == [("z:object:1", [[1, 0], [2, 0]]), ("z:object:2", [[4, 1], [5, 1]])]
    assert left == [[8, 8, 1, 1]] and not any(g.get("make") for g in laid)


def test_a_shutter_open_at_rest_opens_with_the_flag_clear_and_the_others_with_it_set():
    laid, _ = gates.lets_go(_puzzle_floor(), {"of": "letsgo", "flag": 620, "open_at_rest": ["z:object:2"]}, {}, [])
    assert [(g["shut"], g["opens"]) for g in laid] == [(True, [{"flag": 620, "set": True}]), (False, [{"flag": 620, "set": False}])]


def test_no_wall_and_no_mover_of_firered_s_rooms_touches_a_let_s_go_puzzle(monkeypatch):
    import rooms
    monkeypatch.setattr(rooms, "walls", lambda *a, **k: {(2, 0)})
    monkeypatch.setattr(rooms, "own", lambda *a, **k: [])
    layer = {"zone": "z", "firered": "f", "cells": {}, "gates": [{"cells": [[1, 0]], "letsgo": True, "shut": True}]}
    was = json.loads(json.dumps(layer))
    rooms.part({"f": {"map_type": "MAP_TYPE_INDOOR"}}, {"z": {"source": {"of": "letsgo"}, "cells": ["..."]}}, [layer])
    assert layer == was


def test_one_of_ours_stands_where_the_zone_s_rows_say():
    import own_people
    zone = {"zone": "z", "cells": ["......"] * 3}
    layer = {"zone": "z", "cells": {"npc:1": [0, 0]}}
    ours = [{"id": "X", "local_id": 237, "at": [0, 0], "script": "s", "kind": "k"}]
    own_people.lay_place(ours, {"npcs": [{"local_id": 1, "at": [0, 0]}]}, layer, zone, {}, {237: [4, 2]})
    assert layer["cells"]["npc:237"] == [4, 2]


def test_a_way_into_a_cave_that_a_story_flag_lays_open_is_walked_once_it_is_set():
    """The Dotted Hole's and the Ruby Path's ways: a gate on the door cell shuts it at a new game and names what opens it,
    by a flag or by a variable."""
    walked = {(x, y) for x in range(8) for y in range(8)} - {(1, 1)}      # FireRed's own walk: the way is shut there
    for opens in ({"flag": 739, "set": True}, {"var": 16502, "op": ">=", "value": 4}):
        [gate] = gates.lay({(1, 1): {0}}, [[1, 1, 4, 4]], {"spots": []}, walked, ["secondary/sevii_islands_123"], when={(1, 1): opens})
        assert gate["cells"] == [[4, 4]] and gate["opens"] == [opens] and gates.starts_shut(gate["opens"], True)


def test_a_gate_under_a_slab_shuts_the_slabs_own_cells():
    """BUG-5e1a7c49: Let's Go's floor has a bed for its slab (Victory Road 1F a column east of FireRed's cells, 3F a column west), so
    the gate takes the slab's two cells and the script writes there; the slab does not leave its bed."""
    walked = {(x, y) for x in range(20) for y in range(20)}
    for cell, shut in (([16, 18], [[16, 17], [16, 18]]), ([14, 18], [[14, 17], [14, 18]])):
        slab = {"id": "z:object:1", "kind": "object", "model": "kairiki_wall.gfbmdl", "cell": cell, "at": [cell[0] + 0.5, 1.0, 18.0], "turn": 90.0}
        zone = {"spots": [slab], "cells": ["." * 20] * 20}
        named = [[12, 14, 15, 17], [12, 15, 15, 18]]
        got = gates.lay({(12, 14): {1}, (12, 15): {1}}, named, zone, walked)
        assert [g["cells"] for g in got] == [shut] and got[0]["spot"] == "z:object:1"
        assert [n[2:] for n in named] == shut, "setmetatile writes where the slab stands"
