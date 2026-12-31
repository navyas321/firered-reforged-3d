"""CELADON's Gym: the rule for a tree under a bank (test_cut_gap.py) sent a tree of the Gym into a one-cell strip behind the room's wall,
and ERIKA was shut off. Indoors a tree that stands on walked ground stays."""
import anchors
from test_anchors import npc, place

GRID = ["##.....#",
        "#....#.#",
        "#....#.#",
        "#....#.#",
        "#....#.#",
        "#......#",
        "########"]
WALKED = {(x, y) for y, row in enumerate(GRID) for x, c in enumerate(row) if c == "."}


def moved(map_type, at):
    thing = dict(npc(1, (3, 3)), graphics="OBJ_EVENT_GFX_CUT_TREE")
    fr = dict(place(npcs=[thing], tiles=[[0] * 8] * 7), cells=[0] * 56, map_type=map_type)
    cells = {"npc:1": at}
    anchors.workable(fr, cells, WALKED, (1, 5), (), ())
    return cells["npc:1"]


def test_a_tree_of_a_room_on_walked_ground_stays():
    assert moved("MAP_TYPE_INDOOR", (1, 1)) == (1, 1), "in the room's corner, walked, with no two sides opposite walked"


def test_one_in_a_wall_of_a_room_goes_to_the_nearest_floor_not_the_strip():
    assert moved("MAP_TYPE_INDOOR", (5, 2)) == (4, 2)


def test_one_in_the_open_goes_to_the_narrow_way():
    assert moved("MAP_TYPE_ROUTE", (5, 2))[0] == 6
