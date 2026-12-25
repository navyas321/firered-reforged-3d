"""Two FireRed cells, two made cells: a seat a script sets a person on never answers to a cell another person holds."""
import json
import os

import pytest

import anchors
import walks

MADE = os.environ.get("FIRERED_MADE_WORLD")


def test_a_seat_moves_off_a_persons_own_place_and_off_another_seat():
    place = {"npcs": [{"local_id": 3, "at": [3, 13]}]}
    cells = {"npc:3": [6, 7]}
    named = [[4, 6, 6, 7], [7, 5, 9, 2], [10, 3, 9, 2], [1, 1, 2, 2]]
    ground = {(x, y) for x in range(12) for y in range(12)}
    moved = anchors.reseat(place, cells, named, {(4, 6), (7, 5), (10, 3)}, ground)
    assert moved == [(4, 6), (10, 3)]
    seats = [tuple(n[2:]) for n in named[:3]]
    assert len(set(seats)) == 3 and (6, 7) not in seats and seats[1] == (9, 2)
    assert named[3] == [1, 1, 2, 2], "a cell no one is set on stays"


def test_one_seated_on_his_own_fire_red_place_stays():
    named = [[3, 13, 6, 7]]
    assert anchors.reseat({"npcs": [{"local_id": 3, "at": [3, 13]}]}, {"npc:3": [6, 7]}, named, {(3, 13)}, {(1, 1)}) == []


@pytest.mark.skipif(not MADE, reason="FIRERED_MADE_WORLD names no made world")
def test_no_two_firered_cells_of_a_person_or_seat_share_a_made_cell():
    data = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "data")
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    bad = []
    for name in sorted(os.listdir(os.path.join(MADE, "layers"))):
        with open(os.path.join(MADE, "layers", name), encoding="utf-8") as f:
            top = json.load(f)
        for layer in [top] + top.get("also", []):
            place = maps.get(layer["firered"])
            if not place or not layer.get("named"):
                continue
            seats = walks.read(place, field).seats
            rows = [list(n) for n in layer["named"]]
            if anchors.reseat(place, layer["cells"], rows, seats, {(n[2], n[3] + k) for n in rows for k in range(1, 30)}):
                bad.append("%s (%s)" % (layer["firered"], name))
    assert not bad, bad
