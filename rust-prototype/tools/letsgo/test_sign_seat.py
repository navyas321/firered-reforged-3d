"""BL-3264: a sign moved onto FireRed's sign cell stands on the ground there (gf2glb.apply_shift), for any ground."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402


def sign(x, y, z):
    """A sign of four vertices (a post and a board) standing at (x, z), its foot at height y."""
    return [(x, y, z), (x, y + 1.0, z), (x + 0.2, y + 1.0, z), (x + 0.2, y, z)]


def test_a_sign_moved_across_a_slope_keeps_its_height_above_the_ground():
    ground = lambda x, z: 0.5 * x            # the model's own ground rises with x
    pos = sign(2.0, ground(2.0, 0.0), 0.0)
    comps = [[0, 1, 2, 3]]
    moved = gf2glb.apply_shift(pos, comps, 0, {(0, 0): (3.0, 0.0)}, seat=ground, seat_keys={(0, 0)})
    feet = min(p[1] for p in moved)
    assert abs(feet - ground(moved[0][0] + 0.0, 0.0)) < 1e-9, "its foot is on the ground at its new place, not 1.5 above it"
    assert abs(moved[1][1] - moved[0][1] - 1.0) < 1e-9, "its shape is kept"


def test_a_sign_moved_down_a_slope_is_not_left_in_the_air_or_in_the_ground_for_any_slope():
    for slope in (-1.0, -0.2, 0.0, 0.3, 2.0):
        ground = lambda x, z, k=slope: k * x + 0.1 * z
        for dx, dz in ((2.5, 0.0), (-2.0, 1.0), (0.0, -2.4)):
            pos = sign(1.0, ground(1.0, 1.0), 1.0)
            moved = gf2glb.apply_shift(pos, [[0, 1, 2, 3]], 0, {(0, 0): (dx, dz)}, seat=ground, seat_keys={(0, 0)})
            cx = sum(p[0] for p in moved) / 4
            assert abs(min(p[1] for p in moved) - ground(1.0 + dx, 1.0 + dz)) < 1e-9, (slope, dx, dz)
            assert cx - 1.0 > dx - 1e-9 and cx - 1.0 < dx + 0.2


def test_a_part_that_is_not_a_sign_moves_flat_as_before_and_without_a_ground_nothing_changes():
    ground = lambda x, z: 0.5 * x
    pos = sign(2.0, 1.0, 0.0)
    flat = gf2glb.apply_shift(pos, [[0, 1, 2, 3]], 0, {(0, 0): (3.0, 0.0)}, seat=ground, seat_keys={(9, 9)})
    assert [p[1] for p in flat] == [p[1] for p in pos], "a building is only moved across"
    bare = gf2glb.apply_shift(pos, [[0, 1, 2, 3]], 0, {(0, 0): (3.0, 0.0)})
    assert [p[1] for p in bare] == [p[1] for p in pos]
