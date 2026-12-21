"""saffron-stairs-ramp (decided 12-21): where the border blend raises or lowers the ground under the model's own stairs, flower beds and low walls (Saffron
Connection: Route 5's gate stands 2.9 over the plaza, the game draws one ramp over ten rows and the model's flower beds and walls stand through it), the
game's ramp stays and the pieces it runs through are taken away whole. Made-up parts, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402


def box(key, name, x0, x1, z0, z1, y, h):
    """a piece: a box of material `name` whose foot is at height y and whose top is y + h (two triangles of its floor and two of its top)."""
    lo = [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]
    hi = [(x0, y + h, z0), (x1, y + h, z0), (x1, y + h, z1), (x0, y + h, z1)]
    tris = [(name, (lo[0], lo[1], lo[2])), (name, (lo[0], lo[2], lo[3])), (name, (hi[0], hi[1], hi[2])), (name, (hi[0], hi[2], hi[3]))]
    return dict(key=key, kind='prop', tris=tris, bbox=(x0, x1, z0, z1), low=y, path='town/x', centre=((x0 + x1) / 2, (z0 + z1) / 2))


GROUND = 5.6                       # the game's ramp stands here at the piece (Route 5's end of it)
RAISED = lambda x, z: 2.9          # noqa: E731  (what the seams did to the ground at the piece: the blend raised it 2.9)
GAME = lambda x, z: GROUND         # noqa: E731


def gone(part, ground=GAME, seam=RAISED, lift=None):
    return area_rules.ramp_pieces([part], ground, lift, seam)


def test_a_flower_bed_the_blend_raised_the_ground_from_under_goes_whole():
    bed = box((1, 1), 'flowerbed01_01_area07_2', 3.0, 4.0, 2.0, 3.0, 2.7, 0.2)
    assert gone(bed) == {(1, 1)}, 'its foot stands 2.9 under the ramp the blend made'


def test_a_stair_and_a_low_wall_go_too_and_a_piece_the_blend_lowered_under_goes_when_it_stands_over():
    assert gone(box((2, 2), 'stairs01_01_area04', 3.0, 4.0, 2.0, 3.0, 2.7, 0.4)) == {(2, 2)}
    assert gone(box((3, 3), 'wall01_05_area07_2', 3.0, 4.0, 2.0, 3.0, 2.7, 0.9)) == {(3, 3)}, 'a low wall'
    lowered = lambda x, z: -1.2    # noqa: E731
    over = box((4, 4), 'flowerbed01_01_area07_2', 3.0, 4.0, 2.0, 3.0, 4.4, 0.2)
    assert gone(over, ground=lambda x, z: 3.2, seam=lowered) == {(4, 4)}, 'the ground was lowered 1.2 and the bed stands 1.2 over it'


def test_what_the_rule_does_not_name_stays():
    for name, h in (('flower01_com', 0.2), ('grassdecoration01_com', 0.2), ('fence01_01_area07', 0.6), ('house_area07_minka01_wall01_01_area010', 0.9),
                    ('bldg_pc_wall01_com', 0.9), ('sevii_wall', 0.9), ('cliff03_com_grass01_com', 0.9), ('tree002_newsha', 0.9)):
        assert gone(box((5, 5), name, 3.0, 4.0, 2.0, 3.0, 2.7, h)) == set(), name
    assert gone(box((6, 6), 'wall01_05_area07_2', 3.0, 4.0, 2.0, 3.0, 2.7, 3.5)) == set(), 'a high wall closes the view behind it: it stays'


def test_a_piece_stays_unless_both_the_seams_moved_its_ground_and_its_foot_is_off_the_ground_drawn():
    bed = box((7, 7), 'flowerbed01_01_area07_2', 3.0, 4.0, 2.0, 3.0, 2.7, 0.2)
    assert gone(bed, seam=lambda x, z: 0.4) == set(), 'the seams moved the ground 0.4 only (the model\'s own levelling is not this rule)'
    assert gone(bed, seam=lambda x, z: 0.5) == set(), 'not more than 0.5'
    assert gone(bed, ground=lambda x, z: 3.1) == set(), 'its foot stands 0.4 under the ground drawn: it still meets it'
    assert gone(bed, ground=lambda x, z: 3.3) == {(7, 7)}, 'and 0.6 under it: it does not'
    assert gone(bed, ground=lambda x, z: 3.3, lift=lambda x, z: 0.5) == set(), 'a piece is measured where it is drawn: the importer moves it up by 0.5'


def test_a_map_with_no_blend_is_never_touched():
    bed = box((8, 8), 'flowerbed01_01_area07_2', 3.0, 4.0, 2.0, 3.0, 2.7, 0.2)
    assert area_rules.ramp_pieces([bed], GAME, None, None) == set(), 'no seam field (S.S. Anne\'s dock): nothing goes'
    assert gone(bed, seam=lambda x, z: 0.0) == set()


def test_the_foot_decides_not_the_top_and_a_part_of_two_materials_is_no_piece():
    bed = box((9, 9), 'flowerbed01_01_area07_2', 3.0, 4.0, 2.0, 3.0, 2.7, 0.2)
    bed['tris'][3] = ('flower01_com', bed['tris'][3][1])
    assert gone(bed) == set(), 'one triangle of a card makes it no bed'


def posts(n, name='wall01_02_area04', z=6.0, y=2.7):
    return [box((10, k), name, 16.0 + 2 * k, 16.6 + 2 * k, z, z + 0.1, y, 0.9) for k in range(n)]


def go(parts, blocked=None):
    return area_rules.ramp_pieces(parts, GAME, None, RAISED, blocked=blocked)


def test_a_row_of_posts_along_cells_FireRed_blocks_stays_whole():
    row = posts(8)      # Lavender's north: 28 wall posts in rows at z 6, over a cliff FireRed blocks
    assert go(row, blocked=lambda x, z: True) == set(), 'a fence line along blocked cells is not a leftover'
    assert go(row, blocked=lambda x, z: z < 5.5) == set(), 'a blocked cell beside it (the cliff behind the posts) is enough when half its feet stand beside one'


def test_a_row_with_nothing_blocked_near_goes_whole_or_stays_whole():
    row = posts(5)
    assert go(row, blocked=lambda x, z: False) == {p['key'] for p in row}, 'the row goes whole'
    row[0] = box(row[0]['key'], 'wall01_02_area04', 16.0, 16.6, 6.0, 6.1, 5.5, 0.9)      # its foot stands on the ramp: it meets the ground
    row[1] = box(row[1]['key'], 'wall01_02_area04', 18.0, 18.6, 6.0, 6.1, 5.5, 0.9)
    row[2] = box(row[2]['key'], 'wall01_02_area04', 20.0, 20.6, 6.0, 6.1, 5.5, 0.9)
    assert go(row, blocked=lambda x, z: False) == set(), 'three of five meet the ground: the row stays whole, not post by post'


def test_two_posts_are_no_row_and_a_row_is_of_one_material():
    two = posts(2)
    assert go(two, blocked=lambda x, z: True) == {p['key'] for p in two}, 'two posts judge themselves'
    mixed = posts(3) + [box((10, 3), 'flowerbed01_01_area07_2', 22.0, 22.6, 6.0, 6.1, 2.7, 0.9)]
    assert go(mixed, blocked=lambda x, z: True) == {(10, 3)}, 'the three wall posts are a row and stay; the bed in their line is no part of it and goes'
