"""seam-gap-closed (Route 18's teeth): two Let's Go models meet at a seam and each keeps the ground triangles whose middle is on its own side. A triangle
of model B whose middle lies past B's seam is left to model A; where A has no ground there (Route 18, z 11 to 15: the game draws it) the triangle is in no
file and its part on B's side of the seam is a wedge the sea shows through. seam_orphans names those triangles; they stay with their model."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import terrain

SEAM_B = {'left': 5.5}
# model B's two triangles of the tile column x 4..5 to 6: one with its middle at x 5.67 (kept), one at 4.67 (past the seam, B's 'left' is 5.5)
KEPT = ('kept', ((5.0, 1.0), (6.0, 1.5), (6.0, 1.0)))
PAST = ('past', ((4.0, 1.0), (4.0, 1.5), (5.0, 1.5)))
NEAR_A = ((3.0, 0.5), (3.0, 2.0), (6.0, 2.0))        # model A's ground over PAST's middle (4.33, 1.33)


def test_a_triangle_past_the_seam_that_the_other_model_does_not_cover_is_an_orphan():
    assert terrain.seam_orphans([KEPT, PAST], [], SEAM_B) == {'past'}


def test_a_triangle_past_the_seam_the_other_model_covers_is_left_to_it():
    assert terrain.seam_orphans([KEPT, PAST], [NEAR_A], SEAM_B) == set()


def test_a_triangle_on_the_models_own_side_is_never_an_orphan():
    assert terrain.seam_orphans([KEPT], [], SEAM_B) == set()
