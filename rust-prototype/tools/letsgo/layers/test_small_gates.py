"""Three places where the made ground walks to what FireRed keeps behind a move (Route 12, Route 14, Four Island): the rows that shut them,
walked on each place's own cells as they lie on the made world."""
import json
import os

import anchors
import held
import ledges
import zone_form
from added import make

HERE = os.path.dirname(os.path.abspath(__file__))


def rows_of(zone):
    with open(os.path.join(HERE, "rows", zone + ".json"), encoding="utf-8") as f:
        return json.load(f)["rows"]


def walked(text, x0, y0, zone, start, held):
    """What is walked to from `start` on the ground `text` (top left at x0, y0 of the zone) under the zone's rows, `held` cutting its trees."""
    rows = rows_of(zone)
    grid = [" " * x0 + line for line in text]
    grid = [""] * y0 + grid
    marked = ledges.marked(grid, [{"cell": [r["ledge"][0], r["ledge"][1]], "way": r["way"]} for r in rows if "ledge" in r])
    made = zone_form.zone({"cells": [line.ljust(x0 + len(text[0])) for line in marked], "spots": [], "doors": [], "joins": [], "grass": [], "zone": zone, "width": x0 + len(text[0]), "height": len(marked)})
    shut = {tuple(c) for r in rows if "block" in r and not (held and r.get("with")) for c in r["block"]}
    trees = set() if held else {r["with"] for r in rows if r.get("with")}
    shut |= {tuple(r["cell"]) for r in rows if r.get("event") in trees}  # the tree itself, where a row puts it
    return set(anchors.distances(made["walked"] - shut, start, made["ledges"]))


# Route 14's west end, made rows 46 to 52: the lane of FireRed's cells 47 and 48 against the open field
ROUTE14 = ["##......",
           "........",
           "........",
           "........",
           "........",
           "........",
           "........"]


def test_route_14_the_field_comes_back_into_the_west_lane_only_by_cut():
    field, lane = (0, 51), (0, 47)
    assert lane not in walked(ROUTE14, 0, 46, "road014", field, held=False)
    assert lane in walked(ROUTE14, 0, 46, "road014", field, held=True)


def test_route_14_no_ledge_leads_out_of_the_west_lane_the_cut_tree_does_both_ways():
    """D-1580: FireRed drops out of the lane over a ledge; Let's Go's ground is flat there, so the lane's way out is the tree's."""
    field, lane = (0, 51), (0, 47)
    assert field not in walked(ROUTE14, 0, 46, "road014", lane, held=False)
    assert field in walked(ROUTE14, 0, 46, "road014", lane, held=True)


# Route 12 round the hidden Rare Candy, made rows 96 to 102 from column 6: the candy lies at (10, 98) and is taken from (10, 99) below it
ROUTE12 = ["##~~~~~~..",
           "##~~~~~~..",
           "######~~..",
           "##...#~~..",
           "##........",
           "##........",
           "########.."]


def test_route_12_the_cell_one_takes_the_rare_candy_from_is_behind_a_cut_tree():
    assert (10, 99) not in walked(ROUTE12, 6, 96, "road012", (9, 101), held=False)
    assert (10, 99) in walked(ROUTE12, 6, 96, "road012", (9, 101), held=True)


def test_route_12_the_iron_and_the_camper_stand_behind_that_tree_on_land():
    """With no tree on the bridge they are walled here: FireRed keeps both behind one Cut tree."""
    rows = rows_of("road012")
    cells = {r["event"]: tuple(r["cell"]) for r in rows if "event" in r}
    closed = walked(ROUTE12, 6, 96, "road012", (9, 101), held=False)
    opened = walked(ROUTE12, 6, 96, "road012", (9, 101), held=True)
    for who in ("npc:7", "npc:11"):
        assert cells[who] not in closed and cells[who] in opened, who
    assert cells["npc:9"] == (8, 100), "the pocket's own tree stands beside the others, off the pier"


def test_water_firered_blocks_beside_its_ground_is_a_rock_in_an_added_place():
    """FireRed's rocks in the water and the water under a cliff: a surfer passes none of them (Green Path was swum round, Four Island's
    STAR PIECE reached from above). Blocked water away from all ground stays open water."""
    place = {"tiles": ["aaaaa"], "cells": [0, 0x0400, 0x0400, 0x0400, 0], "terrains": [2, 2, 2, 2, 0]}
    assert {tuple(b["cell"]) for b in make.shut_rows(place, ["~~~~."])} == {(1, 0), (3, 0)}


# Route 16's east part, made rows 12 to 22: Let's Go's own gate house (its door at (3, 20) and (3, 21)) is a second way past the SNORLAX
ROUTE16 = ["####.....#.#......######",
           "###..#..................",
           "###.....................",
           "###.....................",
           "###.....................",
           "###.....................",
           "###.....................",
           "###.....................",
           "###.....................",
           "###.....................",
           "###....................."]


def test_route_16_lets_gos_own_gate_house_is_shut_until_the_snorlax_is_gone():
    gate = {tuple(c) for r in rows_of("road016_2") if "gate" in r for c in r["gate"]}
    open_ = walked(ROUTE16, 0, 12, "road016_2", (23, 21), held=False)
    far = set(anchors.distances(open_ - gate, (23, 21)))
    assert not {(3, 20), (3, 21)} & far, "no way to its door with the SNORLAX lying"
    assert {(3, 20), (3, 21)} <= set(anchors.distances(open_, (23, 21))), "and it is the gate alone that shuts it"
    assert (3, 15) in far, "the upper road's door stays CUT's"
    assert held.flag_shut([{"cells": [[4, 20]], "opens": [{"flag": 0x80, "set": True}]}], {"cut"}) == {(4, 20)}
    assert held.flag_shut([{"cells": [[4, 20]], "opens": [{"flag": 0x80, "set": True}]}], {"cut", "flute"}) == set()
    assert [r["opens"] for r in rows_of("road016_2") if "gate" in r] == [[{"flag": 0x80, "set": True}]]
