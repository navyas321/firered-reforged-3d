"""Nobody stands on the one cell before a door in a story state in which FireRed leaves that door open (Silph Co's front)."""
import json
import os

import pytest

import anchors
import held
import walks

FLAG = "FLAG_HIDE_SAFFRON_ROCKETS"


def beats(upto):
    return {a for _, adds in held.STAGES[:upto] for a in adds}


def test_one_posted_until_a_flag_stands_on_his_own_cell_once_it_is_set():
    guard = {"at": [34, 31], "posted": [33, 31], "until": 0x23C, "flag": FLAG}
    assert held.stands(guard, set()) == (33, 31)
    assert held.stands(guard, {"flute"}) == (34, 31), "Mr. Fuji is rescued before the Poke Flute is held"
    assert held.stands(dict(guard, until=None), {"flute"}) == (33, 31)


MADE = os.environ.get("FIRERED_MADE_WORLD")


@pytest.mark.skipif(not MADE, reason="FIRERED_MADE_WORLD names no made world")
def test_no_one_takes_the_step_of_a_door_firered_leaves_open():
    data = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "data")
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    bad = []
    for name in sorted(os.listdir(os.path.join(MADE, "layers"))):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(MADE, "layers", name), encoding="utf-8") as f:
            top = json.load(f)
        zone = os.path.join(MADE, "zones", name)
        if not os.path.exists(zone):
            continue
        with open(zone, encoding="utf-8") as f:
            rows = json.load(f)["cells"]
        for layer in [top] + top.get("also", []):
            bad += shut_steps(maps.get(layer["firered"]), layer, rows, field)
    assert not bad, "\n".join(sorted(set(bad)))


def shut_steps(place, layer, rows, field):
    if not place:
        return []
    label = "%s_OnTransition" % place.get("source")
    posts, until = walks.posted(field, label), walks.posted_until(field, label)
    made_of = {(n[0], n[1]): (n[2], n[3]) for n in layer.get("named", [])}
    cells = {k: tuple(c) for k, c in layer["cells"].items()}
    ground = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
    ground -= {tuple(b["cell"]) for b in layer.get("blocked", [])} | {tuple(c) for c in layer.get("trees", [])}
    people = []
    for n in place.get("npcs", []):
        # a tree, rock, boulder or SNORLAX is taken away by the player where it stands: no person
        if n.get("graphics") not in held.THINGS and "npc:%d" % n["local_id"] in cells and not any(w in str(n.get("movement", "")) for w in ("WANDER", "WALK", "PACE")):
            people.append(dict(n, posted=list(posts.get(n["local_id"], n["at"])), until=until.get(n["local_id"])))
    width, height = len(place["tiles"][0]), len(place["tiles"])
    free = lambda x, y: 0 <= x < width and 0 <= y < height and not (place["cells"][y * width + x] >> 10) & 3
    out = []
    for w in place.get("warps", []):
        x, y = w["at"]
        door = cells.get("warp:%d,%d" % (x, y))
        if door is None:
            continue
        steps = [(door[0] + dx, door[1] + dy) for dx, dy in held.STEPS]
        steps = [c for c in steps if c in ground]
        if len(steps) != 1:
            continue
        for upto in range(1, len(held.STAGES) + 1):
            have = beats(upto)
            there = [n for n in people if not (held.needs(n) and held.needs(n) in have)]
            theirs = {held.stands(n, have) for n in there}
            if not any(free(x + dx, y + dy) and (x + dx, y + dy) not in theirs for dx, dy in held.STEPS):
                continue
            for n in there:
                at = held.stands(n, have)
                here = made_of.get(at) if at != tuple(n["at"]) else cells["npc:%d" % n["local_id"]]
                if here == steps[0]:
                    out.append("%s: npc:%d stands before the door %d,%d at %s" % (place["id"], n["local_id"], x, y, held.STAGES[upto - 1][0]))
                    break
    return out


def test_one_posted_in_a_doors_only_step_shuts_the_whole_doorway():
    place = {"tiles": ["...", "...", "..."], "cells": [0x400, 0, 0x400, 0x400, 0, 0x400, 0x400, 0x400, 0x400],
             "warps": [{"at": [1, 0]}], "npcs": [{"local_id": 6, "at": [2, 1]}]}
    cells, ground = {"warp:1,0": (5, 5)}, {(5, 6), (4, 5), (6, 5), (9, 9)}
    assert anchors.doorway(place, cells, {6: (1, 1)}, [[1, 1, 5, 6]], ground) == {(4, 5), (6, 5)}
    assert anchors.doorway(place, cells, {}, [[1, 1, 5, 6]], ground) == set(), "no one is posted"
    wide = dict(place, cells=[0, 0, 0x400] + place["cells"][3:])
    assert anchors.doorway(wide, cells, {6: (1, 1)}, [[1, 1, 5, 6]], ground) == set(), "FireRed's door has a side of its own"


def largest(floor):
    left, best = set(floor), set()
    while left:
        part, edge = set(), [left.pop()]
        while edge:
            x, y = c = edge.pop()
            part.add(c)
            for n in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if n in left:
                    left.remove(n)
                    edge.append(n)
        best = max(best, part, key=len)
    return best


@pytest.mark.skipif(not MADE, reason="FIRERED_MADE_WORLD names no made world")
def test_saffrons_rockets_stand_one_to_a_cell_and_the_guard_shuts_silph_alone_till_mr_fuji():
    with open(os.path.join(MADE, "layers", "town011.json"), encoding="utf-8") as f:
        layer = json.load(f)
    cells = {k: tuple(v) for k, v in layer["cells"].items()}
    with open(os.path.join(MADE, "zones", "town011.json"), encoding="utf-8") as f:
        rows = json.load(f)["cells"]
    shut = {tuple(b["cell"]) for b in layer.get("blocked", [])}
    ground = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == "."} - shut
    post = next(tuple(n[2:]) for n in layer["named"] if n[:2] == [33, 31])
    rockets = ["npc:%d" % i for i in range(1, 9)]
    for before in (True, False):
        stand = {i: post if before and i == "npc:6" else cells[i] for i in rockets}
        assert len(set(stand.values())) == len(rockets), stand
        # A step is a cell a walker can come to: a floor cell walled in behind a standing Rocket and a door (a pocket beside
        # one of the doors below) leads nobody in, so it is not counted.
        doors = {cells[w] for w in ("warp:33,30", "warp:22,14", "warp:46,12", "warp:27,21")}
        walked = largest(ground - set(stand.values()) - doors)

        def steps_to(x, y):
            return [c for c in ground if abs(c[0] - x) + abs(c[1] - y) == 1 and (c in walked or any(abs(c[0] - a) + abs(c[1] - b) == 1 for a, b in walked))]

        door = cells["warp:33,30"]
        open_steps = steps_to(*door)
        taken = {i for i, c in stand.items() if c in open_steps}
        assert open_steps == [post] and taken == ({"npc:6"} if before else set()), (before, open_steps, taken)
        for way, grunt in (("warp:22,14", "npc:1"), ("warp:46,12", "npc:3"), ("warp:27,21", "npc:4")):  # FireRed's own at each, one, till Silph is freed
            x, y = cells[way]
            steps = steps_to(x, y)
            assert len(steps) == 1 and [i for i, c in stand.items() if c == steps[0]] == [grunt], (before, way, steps, stand)
