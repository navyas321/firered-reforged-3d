"""The narrowest way, however it bends: the fewest walked cells that part the far things from the near ones."""
import cut
from test_anchors import room

WALL = {c for c in room() if c[1] != 3 or c[0] in (4, 5)}


BOTTOM, TOP = [(x, 7) for x in range(8)], [(x, 0) for x in range(8)]


def test_a_way_two_wide_takes_two_cells():
    got = cut.narrowest(WALL, near=BOTTOM, far=TOP)
    assert len(got) == 2 and {c[0] for c in got} == {4, 5}


def test_held_cells_are_never_taken():
    got = cut.narrowest(WALL, near=BOTTOM, far=TOP, held=[(x, y) for x, y in WALL if y != 2])
    assert got == [(4, 2), (5, 2)] or (len(got) > 2 and all(y == 2 for _, y in got))


def test_a_way_wider_than_the_limit_and_things_that_touch_give_none():
    assert cut.narrowest(room(), near=BOTTOM, far=TOP, limit=6) is None
    assert cut.narrowest(WALL, near=[(4, 3)], far=[(4, 3)]) is None


def test_a_way_a_dozen_wide_is_still_cut():
    wide = {(x, y) for x in range(12) for y in range(5)}
    assert len(cut.narrowest(wide, near=[(x, 4) for x in range(12)], far=[(x, 0) for x in range(12)])) == 12
