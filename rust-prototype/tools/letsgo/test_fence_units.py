"""C44: a fence's posts and rails are one fence; fences apart are not (gf2glb.fence_units), so the game fits each onto its own run."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402


def box(pos, x0, x1, z0, z1):
    """Two triangles on the floor over [x0, x1] x [z0, z1], four fresh vertices of their own."""
    base = len(pos)
    pos.extend([(x0, 0, z0), (x1, 0, z0), (x1, 0, z1), (x0, 0, z1)])
    return [base, base + 1, base + 2, base, base + 2, base + 3]


def test_a_fences_posts_and_rails_are_one_unit_and_far_fences_are_not():
    pos, idx = [], []
    # Fence one: a rail 300 long with a post at each end (the posts touch its ends, they share no vertex).
    idx += box(pos, 0, 300, 0, 6)
    idx += box(pos, -5, 0, 0, 6)
    idx += box(pos, 300, 305, 0, 6)
    # Fence two, 40 m away, the same.
    idx += box(pos, 4000, 4300, 0, 6)
    idx += box(pos, 3995, 4000, 0, 6)
    # Fence three, in another row a metre and a half off the first: a unit of its own.
    idx += box(pos, 0, 300, 150, 156)
    units = gf2glb.fence_units(pos, idx)
    sizes = sorted(len(u) // 3 for u in units)
    assert sizes == [2, 4, 6], sizes
    # Every triangle is in exactly one unit.
    assert sorted(v for u in units for v in u) == sorted(idx)


def test_one_whole_area_of_fences_is_not_one_unit():
    pos, idx = [], []
    for k in range(20):
        idx += box(pos, k * 1000, k * 1000 + 300, 0, 6)
    assert len(gf2glb.fence_units(pos, idx)) == 20
