"""BUG-5e1a7c3d, Seven Island: FireRed seats the old woman on her chair; our people have no sitting pose, so she stood through its seat.
All places made up but the census, which reads our own rows."""
import json
import os
import re

from added import seats

ROWS = [{"cells": [1, 1, 1, 1], "from": "t002r0201", "part": "bm_chair02_4"},
        {"cells": [2, 1, 2, 2], "from": "t001r0101", "part": "bm_table03"},
        {"cells": [4, 1, 1, 1], "from": "r025r0101", "part": "plant01"}]
GRID = [".....",
        "..##.",
        "....."]


def npc(n, x, y, movement="MOVEMENT_TYPE_FACE_RIGHT", graphics="OBJ_EVENT_GFX_OLD_WOMAN"):
    return {"local_id": n, "at": [x, y], "movement": movement, "graphics": graphics}


def test_a_person_in_a_seat_stands_on_the_free_floor_beside_it_behind_the_chair_first():
    cells = {"npc:1": (1, 1)}
    moved = seats.clear([npc(1, 1, 1)], ROWS, GRID, cells)
    assert cells["npc:1"] == (0, 1) and moved == ["npc:1"], cells      # facing east, to the table: the cell west of her


def test_a_person_in_a_table_s_shut_cell_is_moved_and_a_taken_cell_is_not_stood_in():
    cells = {"npc:1": (1, 1), "npc:2": (0, 1)}
    seats.clear([npc(1, 1, 1), npc(2, 0, 1)], ROWS, GRID, cells)
    assert cells["npc:1"] not in ((1, 1), (0, 1)) and GRID[cells["npc:1"][1]][cells["npc:1"][0]] == ".", cells
    assert cells["npc:2"] == (0, 1)


def test_a_doll_a_ball_a_table_s_walked_front_and_a_plant_move_nobody():
    cells = {"npc:1": (2, 1), "npc:2": (2, 2), "npc:3": (4, 1)}
    moved = seats.clear([npc(1, 2, 1, graphics="OBJ_EVENT_GFX_SEEL"), npc(2, 2, 2), npc(3, 4, 1)], ROWS, GRID, cells)
    assert moved == [] and cells == {"npc:1": (2, 1), "npc:2": (2, 2), "npc:3": (4, 1)}


def test_nobody_is_put_beside_his_seat_where_he_shuts_a_way_or_stops_a_ride():
    """The Rocket Warehouse's grunt (REACH, 12-28): the cell he was moved to was the one way past; and an arrow's lane beside a chair."""
    import anchors
    rows = [{"cells": [2, 1, 1, 1], "part": "bm_chair02_4"}]
    grid = [".....",
            ".....",
            "....."]
    walked = {(x, z) for z in range(3) for x in range(5)} - {(3, 0), (3, 1)}      # a wall: the bottom row is the one way east
    ledges = anchors.Ledges()
    cells = {"npc:1": (2, 1)}
    seats.clear([npc(1, 2, 1, "MOVEMENT_TYPE_FACE_UP")], rows, grid, cells, ground=(walked, ledges, [(0, 0)]))
    assert cells["npc:1"] == (1, 1), cells      # behind the chair, (2, 2), is the one way past: the next free cell
    ride = anchors.Ledges()
    ride.movers = {(0, 2): ((1, 0), "arrow")}
    cells = {"npc:1": (2, 1)}
    seats.clear([npc(1, 2, 1, "MOVEMENT_TYPE_FACE_UP")], rows, grid, cells, ground=({(x, z) for z in range(3) for x in range(5)}, ride, [(0, 0)]))
    assert cells["npc:1"] == (1, 1), cells      # (2, 2) lies on the lane
    cells = {"npc:1": (2, 1)}
    moved = seats.clear([npc(1, 2, 1, "MOVEMENT_TYPE_FACE_UP")], rows, grid, cells, ground=({(2, 1), (2, 2), (2, 3)}, anchors.Ledges(), [(2, 3)]))
    assert moved == [] and cells["npc:1"] == (2, 1), cells      # no cell keeps the ways: he stays on the seat's own cell


def test_the_warehouse_s_grunt_does_not_stand_in_the_one_way_past_his_chair():
    import anchors
    import zone_form
    place = next(p for p in world() if p["id"] == "rocket_warehouse")
    walked, ledges = zone_form.fr_grid(place)
    grid = ["".join("." if (x, z) in walked else "#" for x in range(len(place["tiles"][0]))) for z in range(len(place["tiles"]))]
    ways = [tuple(w["at"]) for w in place["warps"]]
    cells = {"npc:%d" % n["local_id"]: tuple(n["at"]) for n in place["npcs"]}
    cells.update({"warp:%d,%d" % w: w for w in ways})
    seats.clear(place["npcs"], seats.rows_of("rocket_warehouse"), grid, cells, ground=(walked, ledges, ways))
    for name, cell in cells.items():
        if name.startswith("npc:") and cell != tuple(next(n["at"] for n in place["npcs"] if "npc:%d" % n["local_id"] == name)):
            others = {c for k, c in cells.items() if k.startswith("npc:") and k != name}
            assert seats.keeps_way(cell, others, walked, ledges, ways), (name, cell)
    assert cells["npc:6"] != (27, 5), cells["npc:6"]


def test_the_added_places_rows_name_the_seats_our_people_sit_in():
    """Every person of FireRed's on a chair's cell in an added room is one the rule moves (Seven Island, Resort Gorgeous, One Island's
    center, Lorelei's house, the Rocket Warehouse)."""
    here = os.path.dirname(os.path.abspath(__file__))
    with open(os.path.join(here, "..", "..", "..", "data", "world.json"), encoding="utf-8") as f:
        world = {m["id"]: m for m in json.load(f)["maps"]}
    found = set()
    for name in seats.rows_named():
        for n in world.get(name, {}).get("npcs", []):
            if seats.person(n) and tuple(n["at"]) in seats.seat_cells(seats.rows_of(name), None):
                found.add(name)
    assert {"seven_island_house_room1", "resort_gorgeous_house", "one_island_center", "four_island_lorelei_house"} <= found, found
    assert all(re.match("[a-z0-9_]+$", name) for name in found)


def test_a_hand_row_on_one_of_let_s_go_s_chairs_seats_only_who_the_row_says_sits():
    """D-2128: the game has no sitting pose, so a person a row puts on a chair stands through it unless the row's "sits" switch is on."""
    import plan
    spots = [{"id": "z:person:0", "cell": [1, 1], "pose": "chairwait01"}, {"id": "z:person:1", "cell": [2, 1], "pose": "stand"}]
    rows = [{"event": "npc:1", "spot": "z:person:0"}, {"event": "npc:2", "spot": "z:person:1"}]
    assert plan.seated(rows, spots) == set()
    assert plan.seated([dict(rows[0], sits=True), rows[1]], spots) == {"npc:1"}


def test_no_row_of_ours_keeps_anyone_on_a_chair_yet():
    """Every row file: a "sits" switch is off until Let's Go's people are read to hold a sitting animation."""
    here = os.path.dirname(os.path.abspath(__file__))
    for name in sorted(os.listdir(os.path.join(here, "rows"))):
        with open(os.path.join(here, "rows", name), encoding="utf-8") as f:
            data = json.load(f)
        assert not any(row.get("sits") for row in data.get("rows", [])), name


def world():
    here = os.path.dirname(os.path.abspath(__file__))
    with open(os.path.join(here, "..", "..", "..", "data", "world.json"), encoding="utf-8") as f:
        return json.load(f)["maps"]


def test_every_tile_firered_draws_as_a_seat_under_one_of_its_people_is_listed():
    """BUG-5e1a7c3d, the Rocket Warehouse's grunt on an office chair: the list was read from 90 cells and missed four seats."""
    found = {p["id"]: seats.sitters(p) for p in world()}
    for name, who in (("rocket_warehouse", 25), ("safari_zone_entrance", 7), ("viridian_school", 4), ("celadon_dept_store_3f", 4)):
        place = next(p for p in world() if p["id"] == name)
        mine = ["npc:%d" % n["local_id"] for n in place["npcs"] if n["at"][0] == who and "npc:%d" % n["local_id"] in found[name]]
        assert mine, (name, who)


def test_who_sits_is_who_stands_on_a_seat_s_tile_98_of_them_in_71_maps():
    """FireRed has no seated movement: a person sits when the metatile under him is a seat's (Fixer 4's reading, seat_metatiles.json)."""
    found = {p["id"]: seats.sitters(p) for p in world()}
    assert sum(len(v) for v in found.values()) == 98 and sum(bool(v) for v in found.values()) == 71


def test_the_switch_is_on_who_firered_seats_sits():
    """BUG-5e1a7c3d: the game sits a person (his chair loop) whom the layer seats; with the switch off no layer said so and SEVEN
    ISLAND's old woman, the ONE ISLAND hiker, the ROUTE 11 guard and the GAME CORNER's players stood beside their seats."""
    assert seats.SITS


def test_with_the_switch_off_they_stand_beside_and_with_it_on_they_keep_the_seat():
    cells = {"npc:1": (1, 1)}
    assert seats.clear([npc(1, 1, 1)], ROWS, GRID, dict(cells), keep=()) == ["npc:1"]
    assert seats.clear([npc(1, 1, 1)], ROWS, GRID, cells, keep={"npc:1"}) == [] and cells == {"npc:1": (1, 1)}
