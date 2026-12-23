"""FireRed's ledges on a zone whose ground has none there (made-up places)."""
import anchors
import ledges

ROOM = {(x, z) for x in range(8) for z in range(8)}


def fr(cells):
    out = anchors.Ledges()
    out.update({c: (0, 1) for c in cells})
    return out


def test_a_ledge_of_firered_s_lies_beside_the_thing_it_lay_beside():
    got, refused = ledges.lay(fr({(2, 4), (3, 4), (4, 4)}), [((3, 2), (4, 2))], ROOM, {}, (0, 0), [(4, 2)])
    assert got == {(3, 4): (0, 1), (4, 4): (0, 1), (5, 4): (0, 1)} and refused == 0


# Changed 12-23 by the coordinator's order (the rows not laid are things dropped, R15): a row that cannot lie whole is laid with as many
# of its cells as fit, on the nearest ground that takes them, so what was refused is now a shorter row; nobody is cut off as before.
def test_a_ledge_never_shuts_a_thing_away_and_doubles_none_of_the_zone_s_own():
    across = fr({(x, 4) for x in range(8)})
    got, refused = ledges.lay(across, [((0, 0), (0, 0))], ROOM, {}, (0, 0), [(4, 6)])
    assert len(got) == 7 and refused == 0, "one cell left as the way back up"
    short = fr({(x, 4) for x in range(7)})
    assert ledges.lay(short, [((0, 0), (0, 0))], ROOM, {}, (0, 0), [(4, 6)]) == ({(x, 4): (0, 1) for x in range(7)}, 0), "a way round"
    got, _ = ledges.lay(across, [((0, 0), (0, 0))], ROOM - {(4, 4)}, {}, (0, 0), [])
    assert got and (4, 4) not in got and {y for _, y in got} != set(), "a wall's cell is left out"
    assert ledges.lay(across, [((0, 0), (0, 0))], ROOM, {(4, 2): (0, 1)}, (0, 0), []) == ({}, 0), "Let's Go has its own there"
    assert ledges.lay(across, [((0, 0), (0, 0))], {(x, 4) for x in range(8)}, {}, (0, 4), []) == ({}, 1), "no ground to jump from"


def test_a_ledge_with_no_ground_where_it_lay_is_laid_on_the_nearest_ground_that_takes_it():
    """R15: 92 rows were not laid, their spot in a wall or off the zone's ground. The nearest shift that takes the most of the row."""
    walls = {(x, 4) for x in range(8)}
    got, refused = ledges.lay(fr({(2, 4), (3, 4)}), [((0, 0), (0, 0))], ROOM - walls, {}, (0, 0), [])
    assert got == {(2, 2): (0, 1), (3, 2): (0, 1)} and refused == 0, "north of the wall, where one can still drop and get back"


def test_a_laid_ledge_shuts_no_ground_that_was_reached_though_nothing_of_firered_s_lies_there():
    """The line's test_later: 177 places late. A shifted row lay across a zone's only way on; nothing anchored lay past it."""
    across = fr({(x, 4) for x in range(8)})
    got, _ = ledges.lay(across, [((0, 0), (0, 0))], ROOM, {}, (0, 0), [])
    far = anchors.distances(ROOM - set(got), (0, 0), fr(got))
    assert all(c in far for c in ROOM - set(got)), "every cell still walked to"
    assert all((0, 0) in anchors.distances(ROOM - set(got), c, fr(got)) for c in ROOM - set(got)), "and one gets back from each"
    corridor = {(3, y) for y in range(8)}
    assert ledges.lay(fr({(3, 4)}), [((0, 0), (0, 0))], corridor, {}, (3, 0), []) == ({}, 1), "the only way on is never a drop"
    assert ledges.lay(fr({(3, 4)}), [((0, 0), (0, 0))], corridor, {}, (3, 0), [], [(3, 7)]) == ({}, 1), "from the far door neither"


def test_no_ledge_takes_the_only_cell_a_thing_on_a_shut_cell_is_reached_from():
    """Mt. Moon's B2F: two people stood on shut cells; the drop took the floor before them and the plan never reached them."""
    one_side = ROOM - {(4, 1), (4, 2), (4, 3), (5, 2)}  # the thing on (4, 2) has floor west of it alone
    got, _ = ledges.lay(fr({(2, 2), (3, 2)}), [((0, 0), (0, 0))], one_side, {}, (0, 0), [(4, 2)])
    assert got and (3, 2) not in got, "the cell a thing on a shut cell is met from stays floor"


def test_the_ways_into_a_zone_are_its_own_doors_and_joins_not_where_its_doors_lead():
    """Mt. Moon B2F: the doors' arrivals (cells of the floor above) stood in as ways in, and a ledge sealed a grunt and a Star Piece away."""
    zone = {"doors": [{"cells": [[0, 3]], "arrive": [50, 50]}], "joins": [{"side": "north", "to": "other"}]}
    assert ledges.ways_in(zone, {(0, 3), (1, 0), (2, 0), (3, 1)}) == [(0, 3), (1, 0), (2, 0)]


def test_the_cell_a_door_is_walked_into_from_is_kept_free():
    """Route 15 (9,47): a fence lay on the cell west of the gate's door, so the door, walked into eastwards, never opened."""
    zone = {"doors": [{"cells": [[9, 13]], "dir": "east"}, {"cells": [[4, 1], [5, 1]], "dir": "north"}, {"cells": [[7, 7]], "dir": None}]}
    assert ledges.doorsteps(zone) == {(8, 13), (4, 2), (5, 2)}
