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
    STAR PIECE reached from above)."""
    place = {"tiles": ["aaaaa"], "cells": [0, 0x0400, 0x0400, 0x0400, 0], "terrains": [2, 2, 2, 2, 0]}
    assert {tuple(b["cell"]) for b in make.shut_rows(place, ["~~~~."]) if b["what"] == "rock"} == {(1, 0), (3, 0)}


def test_the_water_behind_the_rocks_is_shut_with_nothing_drawn():
    """A save surfing out there before the rocks stood is sent to the last heal point only if its cell is shut (persistence.rs, at load):
    water FireRed blocks is never left surfable behind the rocks. A door in it and a cell another layout opens stay."""
    open_later = [0, 0x0400, 0x0400, 0x0400, 0x0400, 0x0400, 0]
    place = {"tiles": ["aaaaaaa"], "cells": [0, 0x0400, 0x0400, 0x0400, 0x0400, 0x0400, 0x0400], "terrains": [2] * 7,
             "warps": [{"at": [4, 0]}], "alt_layouts": [{"cells": open_later[:5] + [0, 0x0400]}]}
    rows = make.shut_rows(place, ["~~~~~~~"])
    shut = {tuple(b["cell"]): b["what"] for b in rows}
    assert shut == {(1, 0): "rock", (2, 0): make.BEHIND, (3, 0): make.BEHIND, (6, 0): make.BEHIND}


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


def test_no_water_of_an_added_place_stays_surfable_where_no_door_leads(tmp_path):
    """Water FireRed lets a surfer on, but walled off from every door (the sea past the rocks, over into the next place): shut too."""
    #         door          rock column     the sea behind it
    west = ["..~~#.~", "..~~#~~"]      # (an islet out there, ground a surfer could step onto)
    east = ["~~~", "~~~"]
    zones = {"a": {"cells": west, "joins": [{"to": "b", "side": "east", "offset": [7, 0]}, {"to": "c", "side": "west", "offset": [-2, 0]}]},
             "b": {"cells": east, "joins": [{"to": "a", "side": "west", "offset": [-7, 0]}]}}
    for name, zone in zones.items():
        for sub, data in (("zones", zone), ("layers", {"cells": {"warp:0,0": [0, 0]} if name == "a" else {}})):
            (tmp_path / sub).mkdir(exist_ok=True)
            (tmp_path / sub / (name + ".json")).write_text(json.dumps(data), encoding="utf-8")

    make.behind(str(tmp_path), ["a", "b"])

    def shut(name):
        rows = json.loads((tmp_path / "layers" / (name + ".json")).read_text(encoding="utf-8")).get("blocked", [])
        return {tuple(b["cell"]) for b in rows if b["what"] == make.BEHIND}

    assert shut("a") == {(x, z) for x in (5, 6) for z in (0, 1)}
    assert shut("b") == {(x, z) for x in (0, 1, 2) for z in (0, 1)}


def test_water_at_an_edge_with_an_unmade_neighbour_stays_open(tmp_path):
    for sub, data in (("zones", {"cells": ["~~~"], "joins": [{"to": "far", "side": "east", "offset": [3, 0]}]}), ("layers", {"cells": {}})):
        (tmp_path / sub).mkdir()
        (tmp_path / sub / "a.json").write_text(json.dumps(data), encoding="utf-8")
    make.behind(str(tmp_path), ["a"])
    assert "blocked" not in json.loads((tmp_path / "layers" / "a.json").read_text(encoding="utf-8"))


def test_the_water_a_boat_s_hull_lies_on_is_no_rock():
    """The island harbours' (8,7) (checker's stills, 12-25): FireRed's shut water under the Seagallop's bow drew as a block of the hall's wall."""
    place = {"tiles": ["aaa"] * 4, "cells": [0, 0, 0, 0, 0x0400, 0, 0, 0, 0, 0, 0, 0], "terrains": [2] * 12,
             "npcs": [{"local_id": 1, "at": [1, 3], "graphics": "OBJ_EVENT_GFX_SEAGALLOP"}]}
    rows = ["~~~"] * 4
    assert make.shut_rows(place, rows) == [{"cell": [1, 1], "what": make.BEHIND}]
    assert make.shut_rows(dict(place, npcs=[]), rows) == [{"cell": [1, 1], "what": "rock"}]
