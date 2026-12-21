"""bank-under-deck (Vermilion's pier front, wet rules W8): a bank face is the shore of land the files draw. Where the land beside a water cell is a pier's deck (a bridge piece
drawn over it and no ground of its own), the face stood under the deck, half a tile in from the deck's edge, and showed below it as a torn wedge."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wet_rules  # noqa: E402

LEVEL = -0.5


def faces_of(tiles, ground, decked=None):
    levels = {(x, z): LEVEL for z, row in enumerate(tiles) for x, c in enumerate(row) if c == 'W'}
    return wet_rules.bank_faces(tiles, levels, ground, None, decked=decked)


def test_1_a_deck_with_no_ground_beside_the_water_gets_no_face():
    # water at x 0, land at x 1 and 2; a pier deck (no ground) covers the land at x 1 only
    tiles = ['W...']
    ground = lambda x, z: [0.05]      # (the importer's top_at: the grid's height where no ground is drawn)
    deck = lambda x, z: 0.5 < x < 1.5
    assert faces_of(tiles, ground, deck) == []


def test_2_the_same_shore_without_a_deck_keeps_its_face():
    tiles = ['W...']
    faces = faces_of(tiles, lambda x, z: [0.05], decked=None)
    assert [f[5] for f in faces] == [(1, 0)]


def test_3_land_with_ground_under_the_deck_keeps_its_face():
    # `decked` is a deck with NO ground of its own (the importer asks both): a pier on a quay is not decked, the ground is the shore
    tiles = ['W...']
    faces = faces_of(tiles, lambda x, z: [0.05], decked=lambda x, z: False)
    assert [f[5] for f in faces] == [(1, 0)]


def test_4_a_deck_over_part_of_the_edge_keeps_the_face_where_ground_is_drawn():
    # three cells down the shore: the north two have ground, the south one is the deck
    tiles = ['W.', 'W.', 'W.']
    ground = lambda x, z: [0.05]
    deck = lambda x, z: z >= 1.5
    faces = faces_of(tiles, ground, deck)
    assert sorted(round((f[0][1] + f[1][1]) / 2, 1) for f in faces) == [0.0, 1.0]


# bank-loose-parts: a face under the deck on both sides is not drawn, with ground or without (the pier's own white tiles are ground)
def test_5_a_face_with_the_deck_over_both_its_sides_is_not_drawn_though_ground_is_drawn():
    # water at x 0 and 1, land at x 2 and 3; the deck covers x 0.6 to 2.6, so the line at x 1.5 is under it on both sides
    tiles = ['WW..']
    levels = {(0, 0): LEVEL, (1, 0): LEVEL}
    ground = lambda x, z: [0.05]
    over = lambda x, z: 0.6 < x < 2.6
    assert wet_rules.bank_faces(tiles, levels, ground, None, decked=lambda x, z: False, deck_over=over) == []


def test_6_a_deck_over_the_land_side_only_keeps_the_face_where_ground_is_drawn():
    # the deck ends on the line itself: the water side is open, the face is the shore of the ground drawn under the deck
    tiles = ['W...']
    ground = lambda x, z: [0.05]
    over = lambda x, z: x > 0.5
    faces = wet_rules.bank_faces(tiles, {(0, 0): LEVEL}, ground, None, decked=lambda x, z: False, deck_over=over)
    assert [f[5] for f in faces] == [(1, 0)]


def test_7_no_deck_over_it_keeps_the_face():
    tiles = ['WW..']
    faces = wet_rules.bank_faces(tiles, {(0, 0): LEVEL, (1, 0): LEVEL}, lambda x, z: [0.05], None, decked=lambda x, z: False, deck_over=lambda x, z: False)
    assert [f[5] for f in faces] == [(1, 0)]
