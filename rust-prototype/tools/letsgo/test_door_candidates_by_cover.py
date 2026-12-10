"""Door candidates that fit an entry are chosen by how their cover matches the cells FireRed blocks, not by the order they were met in
(row door-candidates-by-cover-match; Saffron's buildings[2], made data: FireRed blocks a 3 x 2 block round a door, one candidate covers
a T of 4 of it and the other all of it)."""
import itertools
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp

# Saffron's entry (40, 12): FireRed blocks (39..41, 11) and (39, 12), (41, 12); the door cell (40, 12) is open.
BLOCKED = {(39, 11), (40, 11), (41, 11), (39, 12), (41, 12)}
T = {(39, 12), (40, 11), (40, 12), (41, 12)}                       # doorway_01, scale 0.95
FULL = {(39, 11), (39, 12), (40, 11), (40, 12), (41, 11), (41, 12)}  # area02_road022_build01_door_frame, scale 0.9


def test_the_cover_that_leaves_fewer_blocked_cells_bare_is_chosen_whatever_the_order():
    fits = [(0, T, 'doorway_01'), (1, FULL, 'door_frame')]
    assert imp.choose_by_cover(fits, BLOCKED) == 'door_frame'
    # the same pick when the candidates come in the other order (alone or with other maps' doors taken out of the list)
    flipped = [(0, FULL, 'door_frame'), (1, T, 'doorway_01')]
    assert imp.choose_by_cover(flipped, BLOCKED) == 'door_frame'
    for perm in itertools.permutations(fits):
        assert imp.choose_by_cover(list(perm), BLOCKED) == 'door_frame'


def test_blocked_cells_bare_are_counted_inside_the_box_round_the_covers_only():
    far = BLOCKED | {(5, 5), (60, 40)}       # a wall elsewhere on the map is not this building's
    assert imp.blocked_missing(T, far, (39, 11, 41, 12)) == 2
    assert imp.blocked_missing(FULL, far, (39, 11, 41, 12)) == 0
    assert imp.choose_by_cover([(0, T, 'a'), (1, FULL, 'b')], far) == 'b'


def test_the_order_is_the_last_tie_break():
    same = [(2, FULL, 'later'), (1, set(FULL), 'earlier')]
    assert imp.choose_by_cover(same, BLOCKED) == 'earlier'
    assert imp.choose_by_cover([(3, set(), 'x'), (1, set(), 'y')], BLOCKED) == 'y'     # no cover at all: the order alone
