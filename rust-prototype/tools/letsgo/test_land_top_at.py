"""sand-pads-on-planks: a bank face on a made island's pad edge tops out at the pad, not at the height grid's blend toward the water beside it."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wet_rules  # noqa: E402


def grid(x, z):
    """A shore: the land cell (8, 3) is 0.0; a point 0.05 inside its west edge reads the blend toward the water cell at 7: -0.112."""
    return -0.112 if abs(x - 7.55) < 1e-6 else 0.0


def test_a_made_islands_edge_top_is_its_cells_height_not_the_blend():
    top = wet_rules.land_top_at(lambda x, z: [], grid, True)
    assert top(7.55, 3.0) == [0.0]


def test_the_ground_the_files_draw_wins_on_an_island():
    assert wet_rules.land_top_at(lambda x, z: [0.4], grid, True)(7.55, 3.0) == [0.4]


def test_every_other_map_keeps_the_points_own_sample():
    assert wet_rules.land_top_at(lambda x, z: [], grid, False)(7.55, 3.0) == [-0.112]
