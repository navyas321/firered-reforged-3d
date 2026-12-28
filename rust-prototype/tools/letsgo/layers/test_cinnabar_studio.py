"""Cinnabar Gym's six quizzes in Let's Go's TV studio (D-1876; reports/cinnabar-studio-design-1225.md, its ten tests): the place's rows,
judged on a drawing of the studio's walked cells. Where things stand there is rows of its own; these keep them right."""
import itertools
import json
import math
import os

import numpy as np

import gates
import plan
import sight
from world import made_gates

ROWS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "rows", "t009gym01.json")
# Let's Go's walked cells, by row: the raised stage (10, 11), the carpet, the back strip (18, 19) and the door
WALKED = {(x, z) for z, xs in {10: range(11, 22), 11: [*range(11, 16), *range(17, 22)], 13: range(15, 18), 14: range(15, 18), 15: range(15, 18),
                                16: range(15, 18), 17: range(15, 18), 18: range(11, 22), 19: range(12, 21), 20: range(15, 18)}.items() for x in xs}
STATUES = {(14, 17), (18, 17)}      # FireRed's two statue cells
ENTRY = (16, 20)
# what play's view shows (the design's probe): x 10..22 of rows 9..19 (west is Let's Go's black surround, east its side wall) and the door
SEEN = {(x, z) for x in range(10, 23) for z in range(9, 20)} - {(23, 9)} | {(15, 20), (16, 20), (17, 20)}
# quiz: the trainer's id, the machine's two FireRed tiles, FireRed's door cell, the steps of his walk for the left and the right tile
QUIZZES = {1: (1, ((22, 10), (23, 10)), (26, 9), (("left", "left"), ("left",))),
           2: (3, ((15, 2), (16, 2)), (17, 9), None),
           3: (4, ((13, 10), (14, 10)), (17, 16), (("left", "left"), ("left",))),
           4: (5, ((13, 17), (14, 17)), (11, 22), None),
           5: (6, ((1, 18), (2, 18)), (5, 17), (("left", "left"), ("left",))),
           6: (7, ((1, 10), (2, 10)), (5, 9), (("left", "left"), ("left",)))}
OTHERS = (2, 8, 9)      # ERIK, BLAINE, the gym's guide
ROWED_WALKS = {2: ("AveryApproachLeft", "AveryApproachRight"), 4: ("DerekApproachLeft", "DerekApproachRight")}


def rows():
    with open(ROWS, encoding="utf-8") as f:
        return json.load(f)["rows"]


def cell_of(event):
    found = [tuple(r["cell"]) for r in rows() if r.get("event") == event]
    assert found, "no row places %s" % event
    return found[0]


def opened():
    found = [{tuple(c) for c in r["open"]} for r in rows() if "open" in r]
    assert found, "no row says which cells of ours this place cuts"
    return found[0]


def door(k):
    found = [{tuple(c) for c in r["cells"]} for r in rows() if tuple(r.get("door", ())) == QUIZZES[k][2]]
    assert found, "no row places door %d" % k
    return found[0]


def tiles(k):
    return [cell_of("sign:%d,%d" % t) for t in QUIZZES[k][1]]


def reading(k):
    return [(x, z + 1) for x, z in tiles(k)]


def home(k):
    return cell_of("npc:%d" % QUIZZES[k][0])


def ends(k):
    """Where the trainer of quiz `k` ends for the left and the right tile."""
    who, _, _, steps = QUIZZES[k]
    if steps is None:
        out = [[tuple(r["to"]) for r in rows() if str(r.get("walk", "")).endswith(name) and r.get("actor") == who] for name in ROWED_WALKS[k]]
        assert all(out), "no row ends quiz %d's walks" % k
        return [o[0] for o in out]
    return [(home(k)[0] + sum(sight.STEP[s][0] for s in way), home(k)[1] + sum(sight.STEP[s][1] for s in way)) for way in steps]


def paths(k):
    """The cells each of the two walks of quiz `k` crosses, home and end with them."""
    out = []
    for end in ends(k):
        (x, z), way = home(k), [home(k)]
        while (x, z) != end:
            x, z = (x + (end[0] > x) - (end[0] < x), z) if x != end[0] else (x, z + (end[1] > z) - (end[1] < z))
            way.append((x, z))
        out.append(way)
    return out


def floor(shut_doors=(), people=()):
    out = (WALKED | opened()) - STATUES - {t for k in QUIZZES for t in tiles(k)} - set(people)
    return out - {c for k in shut_doors for c in door(k)}


def reached(ground):
    found, seen = [ENTRY], {ENTRY}
    for x, z in found:
        for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
            if n in ground and n not in seen:
                seen.add(n)
                found.append(n)
    return seen


def standing():
    return {home(k) for k in QUIZZES} | {cell_of("npc:%d" % i) for i in OTHERS}


def test_no_cell_of_our_cut_is_one_play_s_view_does_not_show():
    assert opened() - SEEN == set()


def test_every_reading_cell_is_shown_and_floor():
    bad = [(k, c) for k in QUIZZES for c in reading(k) if c not in SEEN or c not in floor()]
    assert bad == []


def test_a_machine_s_right_tile_is_one_cell_east_of_its_left_tile():
    bad = [(k, tiles(k)) for k in QUIZZES if tiles(k)[1] != (tiles(k)[0][0] + 1, tiles(k)[0][1])]
    assert bad == []


def test_nobody_stands_on_a_reading_cell():
    assert standing() & {c for k in QUIZZES for c in reading(k)} == set()


def test_every_quiz_walk_ends_beside_the_reader_on_shown_floor():
    bad = []
    for k in QUIZZES:
        for read, end in zip(reading(k), ends(k)):
            if abs(end[0] - read[0]) + abs(end[1] - read[1]) != 1 or end not in SEEN or end not in floor():
                bad.append((k, read, end))
    assert bad == []


def test_avery_ends_east_of_the_reader_as_in_firered():
    """His two walks end one cell east of the tile RED presses, the statue's side of her for the right tile."""
    assert ends(2) == [(x + 1, z) for x, z in reading(2)]


def test_the_two_statues_stand_on_firered_s_statue_cells():
    """The pair is one part of Let's Go's room: it moves a cell north, and FireRed's two statue signs lie on it."""
    moved = [r for r in rows() if "part" in r]
    assert moved == [dict(moved[0], part=["obje_1", "obje_2", "obje_3", "obje_4"], by=[0, -1])]
    assert {cell_of("sign:23,20"), cell_of("sign:27,20")} == STATUES
    assert STATUES & {c for r in rows() if "block" in r for c in map(tuple, r["block"])} == set()


def test_a_quiz_trainer_stands_on_firered_s_cell_beside_his_machine_where_that_is_floor():
    """As far from his machine's left tile as FireRed stands him from it: a row of ours moves him off it only where that cell is no floor,
    a door's or a reading one."""
    at = {1: (25, 11), 2: (17, 5), 3: (16, 11), 4: (16, 18), 5: (4, 19), 6: (4, 11)}      # world.json: cinnabar_gym's six
    taken = {c for k in QUIZZES for c in door(k)} | {c for k in QUIZZES for c in reading(k)}
    theirs = {k: (tiles(k)[0][0] + at[k][0] - QUIZZES[k][1][0][0], tiles(k)[0][1] + at[k][1] - QUIZZES[k][1][0][1]) for k in QUIZZES}
    assert [(k, home(k), c) for k, c in theirs.items() if c in floor() - taken and home(k) != c] == []


def test_with_doors_1_to_k_open_exactly_machines_1_to_k_plus_1_can_be_read():
    got = {}
    for k in range(6):
        here = reached(floor(shut_doors=range(k + 1, 7), people=standing()))
        got[k] = {j for j in QUIZZES if any(c in here for c in reading(j))}
    assert got == {k: set(range(1, k + 2)) for k in range(6)}


def test_no_trainer_at_home_or_at_an_end_cuts_off_a_reading_cell_a_door_or_the_way_out():
    goals = {c for k in QUIZZES for c in reading(k)} | {c for k in QUIZZES for c in door(k)} | {ENTRY}
    others = {cell_of("npc:%d" % i) for i in OTHERS}
    bad = []
    for stood in itertools.product(*[[home(k), *ends(k)] for k in QUIZZES]):
        # a trainer stopped beside the reader stands on the other tile's reading cell: taken, not cut off
        lost = goals - set(stood) - reached(floor(people=others | set(stood)))
        if lost:
            bad.append((stood, lost))
    assert bad == [], "%d of 729" % len(bad)


def _desk(x0, x1, z0, z1, top):
    """The faces of an upright block over the drawing's floor."""
    out = []
    for _, corners in made_gates.faces(x0, x1, 0.0, top, z0, z1):
        a, b, c, d = corners
        out += [(a, b, c), (a, c, d)]
    return out


def test_no_desk_we_make_hides_more_of_a_cell_beside_it():
    top = getattr(made_gates, "DESK_TOP", 1.4)      # the made quiz desk's height over its floor
    zone = {"kind": "room", "width": 34, "height": 27, "doors": [], "joins": [],
            "cells": ["".join("." if (x, z) in WALKED else "#" for x in range(34)) for z in range(27)]}
    view = (math.radians(0.42 * 180 / math.pi), 8.5)
    bare = sight.hidden_feet.Room(zone, np.empty((0, 3, 3)), 1.15)
    order = [sight.GONE, sight.CAP, sight.PART, sight.SEEN]
    bad = []
    for k in (1, 3, 5, 6):
        (x, z), _ = tiles(k)
        room = sight.hidden_feet.Room(zone, np.array(_desk(x, x + 2, z + 0.1, z + 0.9, top), float), 1.15)
        beside = {(x + i, z + j) for i in range(-1, 3) for j in (-1, 0, 1)} & (WALKED | opened())
        bad += [(k, c) for c in sorted(beside - {(x, z), (x + 1, z)}) if order.index(sight.grade(room, c, view)) < order.index(sight.grade(bare, c, view))]
    assert bad == []


def test_a_row_s_person_keeps_his_cell_through_the_machines_step():
    """ZAC's row (20,11): the step that stands a quiz trainer by his machine would move him into the curtain's cell."""
    zone = {"kind": "room", "cells": ["." * 12] * 10}
    place = {"npcs": [{"local_id": 1, "at": [5, 3]}]}
    layer = {"cells": {"npc:1": [7, 8], "sign:2,2": [5, 5]}, "hand": ["npc:1"]}
    assert sight.at_their_machines(layer, place, zone, [(1, (3, 3))]) == []
    assert layer["cells"]["npc:1"] == [7, 8]


def test_no_quiz_walk_crosses_a_statue():
    bad = [(k, way) for k in QUIZZES for way in paths(k) if STATUES & set(way)]
    assert bad == []


def test_a_row_places_firered_s_door_on_its_own_cells_and_the_script_s_cells_follow():
    walked = {(x, y) for x in range(20) for y in range(20)}
    tiles, named = {(2, 3): {1, 0}, (3, 3): {1, 0}}, [[2, 3, 6, 3], [3, 3, 2, 8]]
    got = gates.lay(tiles, named, {"spots": []}, walked, ["secondary/cinnabar_gym"], said={(2, 3): {"door": [2, 3], "cells": [[14, 19]]}})
    assert got == [{"cells": [[14, 19]], "model": None, "make": "gym_barrier"}] and [n[2:] for n in named] == [[14, 19], [14, 19]]
    bare = gates.lay({(2, 3): {1}}, [[2, 3, 6, 3]], {"spots": []}, walked, said={(2, 3): {"door": [2, 3], "cells": [[20, 10], [21, 10]]}})
    assert bare == [{"cells": [[20, 10], [21, 10]], "model": None, "make": "barrier"}]


def test_the_sixth_door_is_let_s_go_s_curtain_and_goes_with_its_cells():
    """BUG-5e1a7c30: the curtain stood on after the quiz gate opened and hid BLAINE. A gate that opens cells names the piece drawn over
    them, so the game takes it away with them; its row says nothing that leaves the piece."""
    row = next(r for r in rows() if tuple(r.get("door", ())) == QUIZZES[6][2])
    curtain = {"id": "z:object:1", "kind": "object", "cell": [21, 10], "at": [21.72, 0.0, 10.28], "model": "t009gym_curtain01.gfbmdl", "turn": -45.0}
    tiles, named = {(5, 9): {1, 0}, (6, 9): {1, 0}}, [[5, 9, 1, 1], [6, 9, 2, 1]]
    got = gates.lay(tiles, named, {"spots": [curtain]}, {(x, y) for x in range(30) for y in range(30)}, ["secondary/cinnabar_gym"], said={(5, 9): row})
    assert [(g["cells"], g["model"], g["spot"], g["at"]) for g in got] == [([[20, 10], [21, 10]], curtain["model"], curtain["id"], curtain["at"])]


def test_a_row_s_person_is_not_moved_by_the_camera_s_judge_or_off_a_gate():
    zone = {"kind": "town", "cells": ["." * 30] * 30, "width": 30, "height": 30, "doors": [], "joins": []}
    place = {"tiles": ["." * 30] * 30, "cells": [0] * 900, "behaviors": [0] * 900, "coords": [],
             "npcs": [{"local_id": 1, "at": [12, 14], "graphics": "OBJ_EVENT_GFX_SAILOR", "movement": "MOVEMENT_TYPE_FACE_DOWN", "trainer_sight": "0"}]}
    layer = {"cells": {"npc:1": [12, 14]}, "hand": ["npc:1"]}
    assert sight.found(layer, place, zone, lambda c, ball: False) == ([], []) and layer["cells"]["npc:1"] == [12, 14]
    gated = {"cells": {"npc:1": [12, 14]}, "hand": ["npc:1"], "gates": [{"cells": [[12, 14]]}]}
    assert gates.off_gates(gated, {"npcs": [{"local_id": 1, "at": [1, 1]}]}, zone) == []


def test_a_row_s_signs_are_not_paired_again():
    zone = {"cells": ["." * 12] * 10}
    place = {"signs": [{"at": [1, 1]}, {"at": [2, 1]}]}
    layer = {"cells": {"sign:1,1": [3, 3], "sign:2,1": [7, 3]}, "hand": ["sign:1,1", "sign:2,1"]}
    assert sight.pair_signs(layer, place, zone) == [] and layer["cells"]["sign:2,1"] == [7, 3]


def test_a_final_file_s_row_cells_are_the_last_word_and_the_cut_is_the_row_s():
    file = {"final": True, "rows": [{"event": "npc:1", "cell": [5, 6]}, {"open": [[1, 2], [3, 4]]}]}
    cells, spots = {"npc:1": (9, 9), "npc:2": (8, 8)}, {"npc:1": "z:person:0"}
    assert plan.final_rows(file, cells, spots) == ["npc:1"] and cells == {"npc:1": (5, 6), "npc:2": (8, 8)} and spots == {}
    assert plan.final_rows(dict(file, final=False), {"npc:1": (9, 9)}, {}) == []
    assert plan.rows_cut(file) == [(1, 2), (3, 4)] and plan.rows_cut({"rows": []}) is None
