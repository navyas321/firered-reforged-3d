"""A road with check lines, cut into bands."""
import anchors
import bands

# FireRed: a road up the column, three checks across it, water between the second and the third, the way in at the bottom
FR = {(x, y) for x in range(4) for y in range(20)}


def place(things, rows=(15, 10, 5)):
    coords = [{"at": [x, y], "script": "Route_EventScript_%sBadgeGuardTrigger" % badge} for badge, y in zip(("Cascade", "Thunder", "Rainbow"), rows) for x in range(4)]
    return {"coords": coords, "npcs": [{"local_id": n, "at": list(at), "graphics": "OBJ_EVENT_GFX_MAN"} for n, at in things.items()], "warps": [], "signs": [],
            "hidden_items": [{"at": [1, 9], "item": "ITEM_ETHER"}]}


def plan(things):
    return anchors.Anchored(dict(things), {}, [])


def test_each_line_spans_the_passage_wall_to_wall_over_water_too_and_each_thing_keeps_its_band():
    # the zone: eight wide and thirty long, water across rows 9 to 12; the hidden item lay beyond its line
    walked = {(x, z) for x in range(8) for z in range(30) if not 9 <= z <= 12}
    zone = {"walked": walked, "water": {(x, z) for x in range(8) for z in range(9, 13)}, "spots": []}
    p = place({1: (2, 17), 2: (2, 2)})
    cells = {"npc:1": (2, 27), "npc:2": (2, 3), "hidden:1,9": (3, 6)}
    cells.update({"trigger:%d,%d" % tuple(c["at"]): (0, 0) for c in p["coords"]})
    made = plan(cells)
    lines = bands.lay(p, zone, made, FR, (1, 19), (1, 29))
    rows = [sorted({c[1] for c in line["cells"]}) for line in lines]
    assert [len(r) for r in rows] == [1, 1, 1] and rows[0] > rows[1] > rows[2], "in FireRed's order along the passage"
    assert all(sorted(c[0] for c in line["cells"]) == list(range(8)) for line in lines), "wall to wall, water and all"
    z = [r[0] for r in rows]
    assert z[2] < made.cells["hidden:1,9"][1] < z[1], "FireRed has it between the second and third"
    assert made.cells["npc:1"][1] > z[0] and made.cells["npc:2"][1] < z[2]


def test_a_line_fire_red_s_way_goes_round_cuts_no_road():
    p = place({1: (2, 17)})
    p["coords"] = [c for c in p["coords"] if c["at"][0] < 2]
    made = plan({"npc:1": (2, 27)})
    zone = {"walked": {(x, z) for x in range(8) for z in range(30)}, "water": set(), "spots": []}
    assert bands.lay(p, zone, made, FR, (1, 19), (1, 29)) == []


def test_a_gate_house_with_two_ways_through_is_cut_only_in_the_way_the_line_stands_in():
    """Route 16's gate: the walkers' floor above, the cyclists' below with its line; the entrance is the walkers'."""
    upper, lower = {(x, 0) for x in range(9)}, {(x, y) for x in range(9) for y in (3, 4)}
    coords = [{"at": [4, y], "script": "Gate_EventScript_NeedBikeTrigger"} for y in (3, 4)]
    p = {"coords": coords, "npcs": [], "signs": [], "hidden_items": [], "warps": [{"at": [0, 0], "map": "a"}, {"at": [0, 3], "map": "b"}, {"at": [8, 3], "map": "c"}]}
    zone = {"walked": upper | lower, "water": set(), "spots": []}
    cells = {"warp:0,0": (0, 0), "warp:0,3": (0, 3), "warp:8,3": (8, 3), "trigger:4,3": (4, 3), "trigger:4,4": (4, 4)}
    lines = bands.lay(p, zone, plan(cells), upper | lower, (0, 0), (0, 0))
    assert [sorted(line["cells"]) for line in lines] == [[(4, 3), (4, 4)]]


def test_a_check_s_guard_stands_before_his_own_line():
    """Route 23's Marsh guard stood beyond his line: talked to only after the badge he asks for."""
    walked = {(x, z) for x in range(8) for z in range(30)}
    zone = {"walked": walked, "water": set(), "spots": []}
    p = place({})
    p["npcs"] = [{"local_id": 5, "at": [2, 9], "graphics": "OBJ_EVENT_GFX_POLICEMAN", "script": "Route_EventScript_ThunderBadgeGuard"}]
    cells = {"npc:5": (2, 3)}
    cells.update({"trigger:%d,%d" % tuple(c["at"]): (0, 0) for c in p["coords"]})
    made = plan(cells)
    lines = bands.lay(p, zone, made, FR, (1, 19), (1, 29))
    z = [line["cells"][0][1] for line in lines]
    assert z[1] < made.cells["npc:5"][1] < z[0], (z, made.cells["npc:5"])


def test_a_thing_moved_into_its_band_lands_dry_where_firered_has_it_on_land():
    """Route 23's Marsh guard was put on the water nearest him; the shore rule then carried him back beyond his line."""
    walked = {(x, z) for x in range(8) for z in range(30)}
    water = {(x, z) for x in range(8) for z in range(10, 13)}
    zone = {"walked": walked - water, "water": water, "spots": []}
    p = place({1: (2, 8)})
    p["cells"], p["tiles"] = [0] * 80, [[0] * 4] * 20
    cells = {"npc:1": (2, 11)}  # the plan has him on the water, beyond the line he stands behind
    cells.update({"trigger:%d,%d" % tuple(c["at"]): (0, 0) for c in p["coords"]})
    made = plan(cells)
    bands.lay(p, zone, made, FR, (1, 19), (1, 29))
    assert made.cells["npc:1"] not in water, made.cells["npc:1"]


def test_a_check_s_guard_with_no_dry_ground_in_his_band_stands_on_made_land():
    """Route 23's Marsh guard: Let's Go's stretch between the two lines is all water."""
    p = {"npcs": [{"local_id": 5, "at": [2, 9], "script": "Route_EventScript_ThunderBadgeGuard"}, {"local_id": 6, "at": [1, 9], "script": "Route_EventScript_Swimmer"}],
         "tiles": [[0] * 4] * 20, "terrains": [0] * 80}
    rows = ["....", "~~~~", "~~~~"]
    assert bands.pedestals(p, rows, {"npc:5": (2, 1), "npc:6": (1, 2)}) == [[2, 1]]
    assert bands.pedestals(p, rows, {"npc:5": (2, 0)}) == []
