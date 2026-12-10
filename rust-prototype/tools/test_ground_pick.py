import ground_pick


def test_a_map_whose_floor_cells_all_carry_a_behaviour_gets_a_pictured_tile_not_the_void():
    # The Pokemon Tower: the void (641) is the most common cell and blocked, drawn nothing; the floor (642) is walkable with behaviour 8.
    cells = [641 | (1 << 10)] * 5 + [642] * 3 + [644] * 1
    behaviors = [0] * 5 + [8] * 4
    drawn = {641: False, 642: True, 644: True}
    assert ground_pick.counter(cells, behaviors, drawn, set(range(9))).most_common(1)[0][0] == 642


def test_plain_walkable_cells_still_win_where_there_are_some():
    cells = [10] * 2 + [11] * 5
    behaviors = [0, 0] + [8] * 5
    assert ground_pick.counter(cells, behaviors, {10: True, 11: True}, set(range(7))).most_common(1)[0][0] == 10


def room(rows):
    """A made room from rows of letters: F floor (metatile 20), S surround (metatile 10, walkable by collision but walled off), W wall (collision 1, metatile 30)."""
    cells = [{"F": 20, "S": 10, "W": 30 | (1 << 10)}[c] for r in rows for c in r]
    return cells, len(rows[0])


def test_a_surround_that_outnumbers_the_floor_but_no_entry_reaches_is_not_the_ground():
    # The S.S. Anne corridor: a black surround with collision 0 (most of the map), walled off from the small floor the warp opens on.
    cells, w = room(["SSSSSS", "SSSSSS", "SSSSSS", "WWWWWW", "WFFFFW", "WFFFFW"])
    reach = ground_pick.reachable(cells, [0] * len(cells), w, [(1, 4)])
    assert reach == {4 * w + x for x in range(1, 5)} | {5 * w + x for x in range(1, 5)}
    drawn = {10: True, 20: True, 30: True}
    assert ground_pick.counter(cells, [0] * len(cells), drawn, reach).most_common(1)[0][0] == 20


def test_every_entry_kind_starts_the_walk():
    warps = [{"at": [1, 4]}]
    assert ground_pick.entry_cells(6, 6, [2, 2], warps, [[3, 3]], [], {}) == [(2, 2), (1, 4), (3, 3)]
    # A connection's entry cells are the edge cells the neighbour meets: its cell c lies at ours c + offset.
    conns = [{"direction": "up", "map": "a", "offset": 1}, {"direction": "right", "map": "b", "offset": -1}]
    assert ground_pick.entry_cells(5, 4, None, [], [], conns, {"a": (2, 9), "b": (9, 2)}) == [(1, 0), (2, 0), (4, 0)]


def test_the_elevation_rule_of_the_game_stops_the_walk():
    # Elevation 3 floor then elevation 4 floor: a player on 3 cannot step to 4; a cell of elevation 0 or 15 joins any, and one of 15 keeps his own.
    e = lambda metatile, elev: metatile | (elev << 12)
    cells = [e(20, 3), e(20, 3), e(20, 4), e(20, 3), e(20, 15), e(20, 3), e(20, 4)]
    assert ground_pick.reachable(cells, [0] * 7, 7, [(0, 0)]) == {0, 1}
    cells = [e(20, 3), e(20, 0), e(20, 4)]
    assert ground_pick.reachable(cells, [0] * 3, 3, [(0, 0)]) == {0, 1, 2}  # the elevation 0 cell sets his to 0, then 4 is no mismatch
    cells = [e(20, 3), e(20, 15), e(20, 3), e(20, 4)]
    assert ground_pick.reachable(cells, [0] * 4, 4, [(0, 0)]) == {0, 1, 2}  # on the 15 bridge he keeps 3; the next 3 is no mismatch, and 4 would be


def test_an_entry_on_a_blocked_cell_is_stood_on_and_an_entry_off_the_map_is_a_named_error():
    cells, w = room(["WFF"])
    # The player is put on the entry cell whatever it holds; the game checks only the cell he steps to.
    assert ground_pick.reachable(cells, [0] * 3, w, [(0, 0)]) == {0, 1, 2}
    try:
        ground_pick.reachable(cells, [0] * 3, w, [(7, 7)])
    except ValueError:
        return
    raise AssertionError("no entry on the map must stop with a named error")


def test_a_ledge_is_jumped_whatever_the_shut_sides_said():
    # ShouldJumpLedge is asked after the collision and the walls: from a cell whose east side is shut (0x30) the ledge east of it is still jumped.
    L = 20 | (1 << 10)
    assert ground_pick.reachable([20, L, 20, 20], [0x30, 0x38, 0, 0], 4, [(0, 0)]) == {0, 2, 3}
    # Not from the other side: the ledge is one way.
    assert ground_pick.reachable([20, L, 20, 20], [0, 0x38, 0, 0], 4, [(3, 0)]) == {2, 3}
