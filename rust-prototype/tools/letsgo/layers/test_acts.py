"""FireRed's furniture that answers by its cell's behaviour, given a cell of Let's Go's room (D-1540). All places made up."""
import acts

W = 7


def room(marks):
    """A FireRed room: a wall along the north, and `marks` {cell: behaviour} on it."""
    cells = [0x3400 if i < W else 0x3000 for i in range(W * 5)]
    behaviors = [0] * (W * 5)
    for (x, y), b in marks.items():
        behaviors[y * W + x] = b
    return {"id": "made_room", "tiles": ["a" * W] * 5, "cells": cells, "behaviors": behaviors, "npcs": [], "signs": [], "coords": [], "warps": [{"at": [3, 4], "map": "made_town"}]}


GRID = ["#######", "#.....#", "#.....#", "#.....#", "###.###"]
FLOOR = {(x, y) for x in range(W) for y in range(1, 5)}


def lay(marks, spots=(), taken=None, grid=GRID):
    place = room(marks)
    return acts.lay(place, grid, list(spots), {}, taken or {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None)


def test_among_the_cells_of_its_kind_let_s_go_s_answer_spot_is_first_and_a_long_piece_answers_along_its_length():
    shelf = [{"name": "made/bm_shelf01", "cells": [[1, 0], [3, 0], [4, 0]]}]
    got, left = acts.lay(room({(1, 0): 0x81, (2, 0): 0x81}), GRID, [{"id": "z:a:0", "kind": "a", "cell": [4, 0]}], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None, shelf)
    assert got == [{"cell": [4, 0], "behavior": 0x81}, {"cell": [3, 0], "behavior": 0x81}] and left == []


def test_with_no_piece_of_its_kind_it_stands_on_the_wall_where_it_stood_in_firered():
    got, left = lay({(5, 0): 0x9a})
    assert got == [{"cell": [5, 0], "behavior": 0x9a}] and left == []


def test_a_cell_that_holds_something_is_not_taken_and_a_room_with_no_wall_names_what_it_could_not_place():
    got, _ = lay({(5, 0): 0x9a}, taken={"warp:3,4": (3, 4), "sign:5,0": (5, 0)})
    assert got[0]["cell"] != [5, 0]
    got, left = lay({(5, 0): 0x9a}, grid=["......." for _ in range(5)])
    assert got == [] and left == [{"behavior": 0x9a, "from": [5, 0]}]


def test_the_television_answers_one_who_faces_north_so_its_cell_has_floor_south_of_it():
    grid = ["#######", "#...#.#", "#...###", "#.....#", "###.###"]
    got, _ = lay({(5, 0): 0x86}, grid=grid)
    x, z = got[0]["cell"]
    assert grid[z + 1][x] == "."


def test_a_center_s_made_pc_is_not_named_twice():
    place = room({(5, 0): 0x83})
    assert acts.lay(place, GRID, [], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), {"cell": [5, 0]}) == ([], [])


def test_a_piece_of_its_kind_takes_it_before_any_nearer_wall():
    """Let's Go's television stands at the other end of the room from FireRed's: it is the one that answers."""
    furniture = [{"name": "made/bm_tv01/tv01_01", "cells": [[1, 0]]}, {"name": "made/bm_dustbox01", "cells": [[2, 0]]}]
    got, left = acts.lay(room({(5, 0): 0x86}), GRID, [], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None, furniture)
    assert got == [{"cell": [1, 0], "behavior": 0x86}] and left == []


def test_what_finds_no_piece_of_its_kind_keeps_off_the_furniture_of_another():
    furniture = [{"name": "made/bm_tv01", "cells": [[5, 0]]}]
    got, _ = acts.lay(room({(5, 0): 0x9a}), GRID, [], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None, furniture)
    assert got[0]["cell"] != [5, 0]
    got, _ = acts.lay(room({(5, 0): 0x9a, (1, 0): 0x86}), GRID, [], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None, furniture)
    assert {"cell": [5, 0], "behavior": 0x86} in got


def test_a_placed_thing_of_the_zone_s_rows_is_a_piece_too():
    spots = [{"id": "z:object:0", "kind": "object", "model": "pc_machine.gfbmdl", "cell": [1, 0]}]
    got, _ = acts.lay(room({(5, 0): 0x97}), GRID, spots, {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None)
    assert got == [{"cell": [1, 0], "behavior": 0x97}]
    assert acts.of_kind(0x97, spots, ()) == {(1, 0)} and acts.of_kind(0x9a, spots, ()) == set()


def test_a_hole_firered_drops_through_is_a_hole_on_the_cell_its_warp_is_laid_on():
    """Pokemon Mansion 3F: three holes share one way down; a door's warp is no hole."""
    place = room({(1, 1): 0x66, (2, 1): 0x66, (4, 1): 0x66})
    place["warps"] = [{"at": [x, y], "map": "made_below"} for x, y in ((1, 1), (2, 1), (4, 1), (3, 4))]
    cells = {"warp:1,1": (5, 2), "warp:2,1": (5, 2), "warp:4,1": (2, 3), "warp:3,4": (3, 4)}
    assert acts.falls(place, cells) == [{"cell": [5, 2], "behavior": 0x66}, {"cell": [2, 3], "behavior": 0x66}]


def test_tall_grass_is_laid_by_cell_where_let_s_go_s_zone_has_none():
    """Route 21 north: every one of FireRed's grass cells gets a walked cell beside where it lay from the nearest anchored thing."""
    place = room({(1, 1): 0x02, (2, 1): 0x02})
    walked = {(x, y) for x in range(2, 7) for y in range(2, 5)}
    pairs = [((3, 4), (4, 4))]
    assert acts.grass(place, {"grass": []}, walked, pairs) == [[2, 2], [3, 2]]
    assert acts.grass(place, {"grass": [[5, 5]]}, walked, pairs) == []
    assert len(acts.grass(place, {}, {(2, 2), (6, 4)}, pairs)) == 2, "none is dropped while a walked cell is left"


def sea(marks, npcs=(), width=8, height=6):
    """A FireRed sea with `marks` {cell: behaviour} of land in it."""
    n = width * height
    cells = [(x % width, x // width) for x in range(n)]
    return {"id": "made_sea", "tiles": ["a" * width] * height, "cells": [0x3000] * n, "behaviors": [marks.get(c, 0) for c in cells],
            "terrains": [(1 if marks[c] == 0x02 else 0) if c in marks else 2 for c in cells], "npcs": list(npcs), "signs": [], "coords": [], "warps": []}


def test_firered_land_with_something_on_it_that_falls_on_the_sea_is_laid_as_land():
    """Route 21 north: Let's Go's half is all sea. The islet keeps FireRed's shape round where its trainer stands."""
    place = sea({(1, 1): 0x02, (2, 1): 0x02, (1, 2): 0}, [{"local_id": 1, "at": [1, 2]}])
    rows = ["~" * 8] * 6
    land, grass = acts.land(place, rows, {"npc:1": (5, 3)})
    assert sorted(land) == [[5, 2], [5, 3], [6, 2]] and sorted(grass) == [[5, 2], [6, 2]]


def test_an_islet_nothing_places_stands_as_far_along_the_zone_as_firered_has_it():
    place = sea({(4, 3): 0x02})
    assert acts.land(place, ["~" * 16] * 12, {}) == ([[8, 6]], [[8, 6]])
    assert acts.land(place, ["~" * 8] * 6, {}, part=[0, 0, 4, 6]) == ([[2, 3]], [[2, 3]])


def test_no_land_is_made_of_ground_bare_land_or_the_shore():
    """Nothing on it: no islet. On Let's Go's ground already: none either."""
    bare = sea({(1, 1): 0})
    assert acts.land(bare, ["~" * 8] * 6, {}) == ([], [])
    place = sea({(1, 1): 0x02})
    assert acts.land(place, ["." * 8] * 6, {}) == ([], [])


def test_an_islet_that_would_reach_past_the_zone_is_brought_inside_it_whole():
    """Route 21 north: 14 of its 36 grass cells fell off the zone's edge. Every one is laid."""
    place = sea({(0, 1): 0x02, (1, 1): 0x02, (2, 1): 0x02}, [{"local_id": 1, "at": [2, 1]}])
    land, grass = acts.land(place, ["~" * 8] * 6, {"npc:1": (0, 3)})
    assert sorted(grass) == [[0, 3], [1, 3], [2, 3]] == sorted(land)


def test_a_thing_firered_has_on_dry_land_never_stands_on_water():
    """Route 12: a fisher anchored onto the sea beside his pier goes to the nearest free walked cell; a swimmer stays."""
    place = sea({(1, 1): 0, (2, 1): 0}, [{"local_id": 1, "at": [1, 1]}, {"local_id": 2, "at": [5, 5]}, {"local_id": 3, "at": [2, 1]}])
    rows = ["~" * 8] * 5 + [".." + "~" * 6]
    cells = {"npc:1": (4, 4), "npc:2": (6, 5), "npc:3": (1, 5)}
    acts.ashore(place, cells, rows, {(0, 5), (1, 5)})
    assert cells == {"npc:1": (0, 5), "npc:2": (6, 5), "npc:3": (1, 5)}


def test_firered_s_currents_and_waterfall_lie_on_the_zone_s_water_as_they_lie_in_its_own():
    """Seafoam: the made floors had no current at all. FireRed's water, stretched over the zone's, says each water cell's way."""
    place = sea({}, [])
    width, height = len(place["tiles"][0]), len(place["tiles"])
    place["behaviors"] = [{(0, 0): 0x52, (1, 0): 0x50, (0, 1): 0x13}.get((i % width, i // width), 0) for i in range(width * height)]
    place["terrains"] = [2 if (i % width, i // width) in {(0, 0), (1, 0), (0, 1), (1, 1)} else 0 for i in range(width * height)]
    rows = ["    "] + [" ~~~~", " ~~~~", " ~~~.", " ~~~~"]
    got = {(x, z): way for x, z, way in acts.currents(place, rows)}
    assert got[(1, 1)] == got[(2, 2)] == "north" and got[(3, 1)] == got[(4, 2)] == "east" and got[(1, 3)] == got[(2, 4)] == "waterfall"
    assert (4, 4) not in got and (4, 3) not in got, "still water has no way, and nothing lies on ground"
    assert acts.currents(dict(place, behaviors=[0] * width * height), rows) == []


SHELVED = ["#######", "#.###.#", "#.....#", "#.....#", "###.###"]
SHELF = [{"name": "made_obj/bm_table01", "cells": [[2, 1], [3, 1], [4, 1]]}]


def test_what_firered_hangs_on_a_wall_goes_onto_a_wall_face_never_onto_furniture():
    """BUG-893e1a13: a wall town map stood on a table. A wall face is a shut cell with floor south of it that no placed thing covers."""
    got, left = acts.lay(room({(3, 0): 0x85}), SHELVED, [], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None, SHELF)
    assert got == [{"cell": [1, 0], "behavior": 0x85}] and left == []


def test_where_the_room_has_its_own_behind_furniture_it_is_read_from_in_front_of_it():
    furniture = [{"name": "made_obj/bm_picture01", "cells": [[2, 0]]}, {"name": "made_obj/bm_table01", "cells": [[2, 1]]}]
    grid = ["#######", "#.#...#", "#.....#", "#.....#", "###.###"]
    got, left = acts.lay(room({(5, 0): 0x94}), grid, [], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None, furniture)
    assert got == [{"cell": [2, 1], "behavior": 0x94}] and left == []


def test_a_small_thing_is_laid_on_a_table_and_the_room_s_own_is_read_from_in_front():
    """BUG-1a24b07d: FireRed's cup hung in the air in the ship's cabins."""
    grid = ["#######", "#.....#", "#.##..#", "#.....#", "###.###"]
    table = [{"name": "made_obj/bm_desk01", "cells": [[3, 2]]}]
    got, _ = acts.lay(room({(1, 0): 0x9B}), grid, [], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None, table)
    assert got == [{"cell": [3, 2], "behavior": 0x9B}]
    own = table + [{"name": "made_obj/bm_cup01_1/cup01_01", "cells": [[3, 1]]}]
    grid = ["#######", "#.###.#", "#..#..#", "#.....#", "###.###"]
    got, _ = acts.lay(room({(1, 0): 0x9B}), grid, [], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None, own)
    assert got == [{"cell": [3, 2], "behavior": 0x9B}]


def test_the_stopped_layout_keeps_its_own_currents_and_waterfall():
    """FireRed's Seafoam floors with their currents stopped still carry a surfer north and down the fall: the game reads currents_stopped."""
    place = sea({}, [])
    width, height = len(place["tiles"][0]), len(place["tiles"])
    size = width * height
    place["terrains"] = [2 if (i % width, i // width) in {(0, 0), (1, 0)} else 0 for i in range(size)]
    place["behaviors"] = [{(0, 0): 0x50, (1, 0): 0x50}.get((i % width, i // width), 0) for i in range(size)]
    stopped = [{(0, 0): 0x52}.get((i % width, i // width), 0) for i in range(size)]
    place["alt_layouts"] = [{"name": "current_stopped", "behaviors": stopped, "terrains": place["terrains"]}]
    rows = ["~~"]
    assert acts.currents_stopped(place, rows) == [[0, 0, "north"]]
    assert acts.currents(place, rows) == [[0, 0, "east"], [1, 0, "east"]]
    assert acts.currents_stopped(dict(place, alt_layouts=[]), rows) == []


def test_with_no_bare_wall_a_hung_thing_goes_over_a_shelf_not_over_a_window_or_a_fridge():
    """The town maps over a window (Lavender's houses) and over the icebox (Celadon): every face covered, the low piece is taken."""
    grid = ["#######", "#.#.#.#", "#.....#", "#.....#", "###.###"]
    furniture = [{"name": "made_obj/bm_window01", "cells": [[2, 1]]}, {"name": "made_obj/bm_shelf06", "cells": [[4, 1]]},
                 {"name": "made_obj/icebox02", "cells": [[c, 0] for c in range(7)]}]
    got, _ = acts.lay(room({(2, 0): 0x85}), grid, [], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None, furniture)
    assert got == [{"cell": [4, 1], "behavior": 0x85}]


def test_a_telephone_hangs_on_a_wall():
    """Silph Co.: the wall phone floated over a desk."""
    assert 0x96 in acts.HUNG


def test_grass_is_never_laid_on_a_door_s_or_a_warp_s_cell():
    """Rock Tunnel's mouth and four more doors lay under tall grass."""
    place = {"tiles": [[0] * 3], "behaviors": [2, 2, 2]}
    zone = {"doors": [{"cells": [[0, 0]]}], "grass": []}
    assert acts.grass(place, zone, {(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)}, [((0, 0), (0, 0))], {(1, 0)}) == [[2, 0], [3, 0], [4, 0]][:3]


def test_a_hung_thing_goes_to_a_wall_not_to_a_block_in_the_middle_of_the_room():
    """The town map in Saffron's sofa, behind a cooker, and pictures at Silph's fountain: shut cells with floor south, no wall behind them."""
    grid = ["#######", "#.....#", "#..#..#", "#.....#", "###.###"]
    taken = {"warp:3,4": (3, 4), "a": (2, 0), "b": (3, 0), "c": (4, 0)}
    got, left = lay({(3, 0): 0x85}, taken=taken, grid=grid)
    assert got and got[0]["cell"][1] == 0 and left == [], got
    wall = [{"name": "made_room/wall_made", "cells": [[3, 2]]}]
    got, left = acts.lay(room({(3, 0): 0x97}), grid, [], {}, taken, FLOOR, (3, 4), (3, 4), None, wall)
    assert got == [{"cell": [3, 2], "behavior": 0x97}], "a partition of the room's own wall is a wall"


def test_a_wall_thing_never_hangs_on_a_door():
    """Silph Co. 7F: a screen hung on a card-key shutter's own cell."""
    grid = ["#######", "#.....#", "#.....#", "#.....#", "###.###"]
    shutter = [{"name": "made_room/shutter_made", "cells": [[3, 0]]}]
    got, left = acts.lay(room({(3, 0): 0x8D}), grid, [], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None, shutter)
    assert got and got[0]["cell"] != [3, 0] and got[0]["cell"][1] == 0 and left == [], got


def test_a_place_cut_in_two_gives_each_half_only_its_own_cells():
    """Route 4: the 84 grass cells of its east end were laid on the west half, before Mt. Moon's mouth (BUG-396acf7d)."""
    place = {"tiles": [[0] * 6], "behaviors": [0x81, 0, 0, 2, 2, 0x81], "cells": [0] * 6, "walked_part": (0, 0, 3, 1)}
    zone = {"doors": [], "grass": []}
    assert acts.grass(place, zone, {(0, 0), (1, 0), (2, 0)}, [((0, 0), (0, 0))]) == []
    assert [piece for _, piece in acts._pieces(place)] == [[(0, 0)]]
    assert acts.grass(dict(place, walked_part=(3, 0, 6, 1)), zone, {(0, 0), (1, 0), (2, 0)}, [((3, 0), (0, 0))]) == [[0, 0], [1, 0]]


def test_a_small_thing_with_no_table_is_never_put_on_a_plant():
    """Saffron's Copycat house: FireRed's cup lay in a potted plant."""
    grid = ["#######", "#.....#", "#.##..#", "#.....#", "###.###"]
    furniture = [{"name": "made_obj/plant01_tree01", "cells": [[2, 0]]}, {"name": "made_obj/bm_shelf01", "cells": [[4, 0]]}]
    got, _ = acts.lay(room({(2, 0): 0x9B}), grid, [], {}, {"warp:3,4": (3, 4)}, FLOOR, (3, 4), (3, 4), None, furniture)
    assert got and got[0]["cell"] != [2, 0], got


def stream(rows, *boxes, doors=()):
    """A made-up zone: its cell rows and current boxes (x, z of the middle, half x, half z, way), in cells."""
    spots = [dict(id="z:mover:%d" % i, kind="mover", type=1, at=[x, 0.0, z], half=[hx, hz], way=way, cell=[int(x), int(z)])
             for i, (x, z, hx, hz, way) in enumerate(boxes)]
    return dict(cells=rows, spots=spots, doors=[dict(cells=[list(c) for c in doors])] if doors else [])


def test_a_current_is_carried_from_its_box_over_open_water_to_the_stop():
    rows = ["~~#", "~~#", "~~#", "~~#", "~~#"]
    got = {(x, z): way for x, z, way in acts.boxed(stream(rows, (1.0, 0.5, 1.0, 0.5, 1), (1.0, 4.5, 1.0, 0.5, 4)))}
    assert got == {(x, z): "south" for x in (0, 1) for z in range(4)}


def test_two_boxes_on_one_cell_and_the_one_that_covers_most_of_it_wins():
    rows = ["~~~~"]
    got = {(x, z): way for x, z, way in acts.boxed(stream(rows, (1.0, 0.5, 1.0, 0.5, 3), (2.4, 0.5, 0.6, 0.5, 2), doors=[(3, 0)]))}
    assert got == {(0, 0): "east", (1, 0): "east", (2, 0): "west"}


def test_no_current_lies_off_the_water_and_the_four_ways_are_read():
    rows = ["~~~~", "####"]
    ways = [(x + 0.5, 1.0, 0.5, 1.0, way) for x, way in enumerate((0, 1, 2, 3))]
    got = acts.boxed(stream(rows, *ways, doors=[(0, 0)]))
    assert [w for _, z, w in sorted(got)] == ["north", "south", "west", "east"] and all(z == 0 for _, z, _ in got)
    assert acts.boxed(stream(rows)) == [], "a floor's arrows and a zone with no box give none"
    assert acts.boxed(dict(stream(rows, *ways), spots=[dict(kind="mover", type=0, way=1, at=[0.5, 0.0, 0.5], half=[0.5, 0.5])])) == []


def test_every_current_has_a_way_out_or_is_a_fault_line():
    rows = ["~~~~", "####"]
    loop = [[0, 0, "east"], [1, 0, "west"]]
    assert acts.current_faults(stream(rows), loop) == ["a current goes round at 0,0"] or acts.current_faults(stream(rows), loop)[0].startswith("a current goes round")
    assert acts.current_faults(stream(rows), [[2, 0, "east"], [3, 0, "east"]]) == ["a current ends with no way out at 3,0"]
    assert acts.current_faults(stream(rows, doors=[(3, 0)]), [[2, 0, "east"]]) == [], "a door ends it"
    assert acts.current_faults(stream(rows, (3.5, 0.5, 0.5, 0.5, 4)), [[2, 0, "east"]]) == [], "a stop box ends it"
    assert acts.current_faults(stream(["~~~.", "####"]), [[1, 0, "east"], [2, 0, "east"]]) == [], "ashore"


def seafoam(boulders, sunk, rows=("~~~~~~",)):
    place = dict(npcs=[dict(graphics="OBJ_EVENT_GFX_PUSHABLE_BOULDER", script="0x0", at=list(c)) for c in boulders])
    zone = stream(list(rows))
    zone["spots"] += [dict(kind="object", model="kairiki_rock.gfbmdl", cell=list(c), at=[c[0] + 0.5, -1.0, c[1] + 0.5]) for c in sunk]
    return place, zone


def test_a_fall_and_a_landed_boulder_pair_firered_s_water_with_the_zone_s():
    place, zone = seafoam([(8, 3), (9, 3)], [(4, 0), (2, 0)])
    got, faults = acts.water_pairs(place, zone, holes=[((23, 9), (1, 0)), ((24, 9), (1, 0))])
    assert got == [((23, 9), (1, 0)), ((24, 9), (2, 0)), ((8, 3), (2, 0)), ((9, 3), (4, 0))] and faults == []
    place, zone = seafoam([(8, 3), (9, 3), (10, 3)], [(4, 0), (2, 0)])
    assert acts.water_pairs(place, zone) == ([], ["3 landed boulders and 2 sunk ones"])


def test_a_pool_no_box_touches_gets_firered_s_group_and_the_stopped_layout_keeps_its_own():
    # a box's water on the left, a calm pool on the right, ground between
    zone = stream(["~~#~~~", "~~#~~~"], (1.0, 0.5, 1.0, 0.5, 1))
    width = 6
    behaviours = [0x50 if (i % width, i // width) in {(0, 0), (1, 0)} else 0 for i in range(width * 2)]
    still = [0x50 if (i % width, i // width) == (1, 0) else 0 for i in range(width * 2)]
    place = dict(tiles=["." * width] * 2, behaviors=behaviours, alt_layouts=[dict(name="current_stopped", behaviors=still)])
    currents, stopped = acts.currents_laid(place, zone, [((0, 0), (3, 1))])
    assert [3, 1, "east"] in currents and [4, 1, "east"] in currents and [0, 0, "south"] in currents
    assert stopped == [[4, 1, "east"]]
    assert acts.ride_end(stream(["~~~~"], doors=[(3, 0)]), [[0, 0, "east"], [1, 0, "east"], [2, 0, "east"]], (0, 0)) == (2, 0)


def test_a_group_that_turns_moves_as_one_by_the_pair_nearest_any_of_its_cells():
    zone = stream(["~~~~~~"] * 4)
    width = 6
    # north cells touching east cells: (0,2), (0,1) north, then (1,1), (2,1) east
    turned = {(0, 2): 0x52, (0, 1): 0x52, (1, 1): 0x50, (2, 1): 0x50}
    place = dict(tiles=["." * width] * 4, behaviors=[turned.get((i % width, i // width), 0) for i in range(width * 4)])
    currents, stopped = acts.currents_laid(place, zone, [((0, 3), (1, 3)), ((5, 0), (5, 0))])  # the first is 1 from the group's foot
    assert currents == [[1, 1, "north"], [1, 2, "north"], [2, 1, "east"], [3, 1, "east"]] and stopped == []


def test_the_gate_holds_the_island_is_come_to_only_with_the_current_stopped():
    zone = stream([".~~~~.", "#~####", "#~####"])
    running = [[1, 0, "south"], [1, 1, "south"]]
    assert not acts.comes_to(zone, running, (0, 0), (5, 0))
    assert acts.comes_to(zone, [], (0, 0), (5, 0))


def test_the_falls_and_the_hole_doors_of_the_floor_above_are_paired_and_counted():
    above = dict(tiles=["...."], behaviors=[0x66, 0x66, 0, 0], source="above", warps=[dict(at=[0, 0], map="here", to=[5, 6]), dict(at=[1, 0], map="here", to=[6, 6])])
    door = lambda x: dict(cells=[[x, 0]], to="zh", arrive=[1, 0])
    data = {"zh": stream(["~~~~"]), "za": dict(doors=[door(2), door(3)])}
    zones_of = {"above": ["za"], "here": ["zh"]}
    holes, rides, faults = acts.water_places("here", {}, "zh", data, zones_of, {"above": above}, None)
    assert holes == [((5, 6), (1, 0)), ((6, 6), (1, 0))] and rides == [] and faults == []
    data["za"]["doors"].pop()
    assert acts.water_places("here", {}, "zh", data, zones_of, {"above": above}, None)[2] == ["2 falls onto water and 1 hole doors"]


def test_a_waterfall_of_an_added_place_is_water_on_its_own_cells():
    """Cape Brink and the Icefall Cave (12-25): the falls were walked up on foot."""
    place = {"tiles": [[0] * 3] * 3, "behaviors": [0x10, 0, 0, 0x13, 0, 0, 0x10, 0, 0], "terrains": [2, 0, 0, 3, 0, 0, 2, 0, 0]}
    assert acts.currents(place, ["~##", ".##", "~##"], own=True) == [[0, 1, "waterfall"]]


def test_a_step_on_a_current_lies_on_the_made_current_of_the_same_shape():
    """Seafoam's three UpwardCurrent cells stand at the mouth of the pocket one drops into; the made line lay eight rows off on a shore."""
    width = 4
    behaviors = [0] * 16
    for x, y in ((1, 1), (2, 1), (1, 2), (2, 2)):
        behaviors[y * width + x] = next(b for b, way in acts.CURRENTS.items() if way == "north")
    place = {"behaviors": behaviors, "tiles": [[0] * width] * 4}
    flows = [[30, 25, "north"], [31, 25, "north"], [30, 26, "north"], [31, 26, "north"], [5, 5, "north"], [8, 8, "east"]]
    assert acts.on_current(place, ["trigger:1,1", "trigger:2,1"], flows) == [(30, 25), (31, 25)]
    assert acts.on_current(place, ["trigger:0,0"], flows) is None, "a step on no current stays where it was laid"
    assert acts.on_current(place, ["trigger:1,1"], flows[4:]) is None, "no made current of that shape"


def test_a_wall_thing_takes_a_free_rectangle_of_a_real_wall_and_is_read_where_it_is_drawn():
    """BUG-893e1a13: the set stands before the wall under the map's cell; the map hangs beside and above it and is read from in front of it."""
    grid = ["#########", "#########", "#........"]
    wall = [{"z": 1.5, "from": 0.0, "to": 9.0, "top": 2.6, "taken": [[0.0, 6.4, 0.0, 2.6, "shelf"], [6.8, 8.4, 0.0, 1.4, "bm_tv01"]]}]
    tv = [{"name": "x/bm_tv01", "cells": [[6, 1], [7, 1], [8, 1]], "at": [7.6, 0.9, 1.8]}]
    place = room({})
    place["tiles"], place["cells"] = ["a" * 9] * 3, [0x3400] * 9 + [0x3000] * 18
    place["behaviors"] = [{6: 0x86, 8: 0x85}.get(i, 0) for i in range(27)]
    place["warps"] = [{"at": [3, 2], "map": "made_town"}]
    got, left = acts.lay(place, grid, [], {}, {"warp:3,2": (3, 2)}, {(x, 2) for x in range(1, 9)}, (3, 2), (3, 2), None, tv, wall)
    assert left == []
    tv_row, map_row = got[0], got[1]
    assert tv_row == {"cell": [7, 1], "behavior": 0x86}, "Let's Go's set is read on the cell that holds its middle"
    assert map_row["behavior"] == 0x85 and map_row["cell"] == [8, 1] and map_row["from"] == [8, 2] and map_row["hang"][4] == 1.5
    assert map_row["hang"][2] >= 1.4, "over the set, not on it"
