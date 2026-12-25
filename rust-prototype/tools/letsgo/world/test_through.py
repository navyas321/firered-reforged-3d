"""Nobody walks through a thing of a room's furniture."""
from world import through

# a room: '#' wall and furniture cells, '.' walked; (3, 2) is a shut cell inside it, the way out is at (2, 5)
ROOM = ['#######',
        '#.....#',
        '#..#..#',
        '#.....#',
        '#.....#',
        '##.####']
OUTLINE = {(x, z) for z, row in enumerate(ROOM) for x, c in enumerate(row) if c == '#' and (x, z) != (3, 2)}
DOOR = [(2, 5)]


def test_a_chair_beside_a_shut_cell_is_moved_into_it():
    moves, shut, left = through.clear(ROOM, [(2.5, 2.5, 0.8, 0.9)], needed=DOOR, outline=OUTLINE, entries=DOOR)
    assert moves == {0: (1, 0)} and not shut and not left


def test_a_chair_with_no_shut_cell_near_has_its_cell_shut():
    table = (3.5, 2.5, 1.0, 1.0)      # holds the one shut cell inside the room
    moves, shut, left = through.clear(ROOM, [(1.5, 4.5, 0.8, 0.9), table], needed=DOOR, outline=OUTLINE, entries=DOOR)
    assert not moves and shut == {(1, 4)} and not left


def test_fireres_own_way_is_neither_shut_nor_cleared():
    hall = ['###', '#.#', '#.#', '#.#']      # one cell wide: a chair in it cannot be shut without cutting the far end off
    around = {(x, z) for z, row in enumerate(hall) for x, c in enumerate(row) if c == '#'}
    moves, shut, left = through.clear(hall, [(1.5, 2.5, 0.8, 0.9)], needed=[(1, 1), (1, 3)], outline=around, entries=[(1, 3)])
    assert not moves and not shut and left == [(0, {(1, 2)})]


def test_a_table_that_only_overhangs_stays():
    moves, shut, left = through.clear(ROOM, [(3.5, 2.5, 1.6, 1.2)], needed=DOOR, outline=OUTLINE, entries=DOOR)
    assert not moves and not shut and not left


def test_two_chairs_do_not_go_to_one_cell():
    moves, shut, left = through.clear(ROOM, [(2.5, 2.5, 0.8, 0.9), (4.5, 2.5, 0.8, 0.9)], needed=DOOR, outline=OUTLINE, entries=DOOR)
    assert moves == {0: (1, 0)} and shut == {(4, 2)} and not left
