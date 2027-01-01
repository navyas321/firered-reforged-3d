"""BUG-5e1a7c9d, the third time (ROUTE 4's BALDING MAN stood in front of the counter and the BOY had his far corner): each of a
Center's people stands where FireRed has him from the nurse, that very cell where it is free floor, else so that the largest single
distance is smallest. A Let's Go spot is no reason to stand elsewhere."""
import anchors
from test_center_sides import FIRERED, NURSE_CELL, OURS, lay

# (FireRed's nurse stands at (7,2), ours at (9,5): a person's own cell is his FireRed one 2 east and 3 south)
ROUTE4 = [(12, 5), (1, 3), (5, 4), (14, 4)]      # gentleman, balding man, boy, youngster
VIRIDIAN = [(12, 5), (4, 7), (2, 3)]      # gentleman, boy, youngster


def test_route_4_s_four_stand_where_firered_has_them_from_the_nurse():
    got = lay(ROUTE4, [(14, 8), (8, 9), (3, 7), (16, 9)]).cells
    assert [got["npc:%d" % n] for n in (2, 3, 4, 5)] == [(14, 8), (3, 6), (7, 7), (16, 7)], got


def test_viridian_s_three_do_too_and_the_boy_is_out_of_the_lane():
    made = lay(VIRIDIAN, [(12, 9), (8, 9), (3, 6)])
    assert [made.cells["npc:%d" % n] for n in (2, 3, 4)] == [(14, 8), (6, 10), (4, 6)], made.cells
    assert "npc:3" not in made.spot_of, "he stands on no Let's Go spot"


def test_where_the_cells_are_not_free_the_largest_distance_is_smallest():
    walked = {(x, 0) for x in range(10)}
    # both wanted cells are shut: nearest-first would send one 1 and the other 3; the deal sends each 2
    deal = anchors.nearest_deal({"a": (4, 1), "b": (4, 2)}, walked, lambda who, c: True)
    assert max(abs(c[0] - w[0]) + abs(c[1] - w[1]) for c, w in zip((deal["a"], deal["b"]), ((4, 1), (4, 2)))) == 2, deal
    deal = anchors.nearest_deal({"a": (4, 0), "b": (4, 0)}, walked, lambda who, c: True)
    assert sorted(deal.values())[0] in {(3, 0), (4, 0)} and (4, 0) in deal.values(), deal
