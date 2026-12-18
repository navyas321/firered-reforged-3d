"""BUG-18d92d0a step 5 (Route 22): a lake that is not the sea never stands above the lowest sample of a walkable cell beside it. Route 22's lake
was lifted with its model to 2.97 over shore cells at 2.56 to 2.79; the land is not raised (that builds a dyke round low ground), the lake comes down."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import import_letsgo_field as field  # noqa: E402

RES = 2


def grid_of(heights):
    """A height grid of RES x RES samples a cell from {(x, z): height}; every other cell is 9.0."""
    w = 1 + max(x for x, _ in heights)
    h = 1 + max(z for _, z in heights)
    g = [[9.0] * (w * RES) for _ in range(h * RES)]
    for (x, z), v in heights.items():
        for j in range(z * RES, z * RES + RES):
            for i in range(x * RES, x * RES + RES):
                g[j][i] = v if isinstance(v, float) else v[(j - z * RES) * RES + (i - x * RES)]
    return g


def test_a_lakes_cap_is_just_under_the_lowest_sample_of_a_walkable_cell_beside_it():
    # lake at (1, 1); shore cells (0, 1) all 2.80, (2, 1) with one sample at 2.70, (1, 0) at 3.0; (3, 3) is far from it
    g = grid_of({(0, 1): 2.80, (1, 1): 0.0, (2, 1): [2.9, 2.70, 2.9, 2.9], (1, 0): 3.0, (3, 3): 1.0, (1, 2): 3.1, (3, 1): 3.0, (0, 0): 3.0, (0, 2): 3.0, (2, 0): 3.0, (2, 2): 3.0})
    walk = {(0, 1), (2, 1), (1, 0), (1, 2), (3, 3), (0, 0), (2, 0), (0, 2), (2, 2)}
    cap = field.lake_cap(g, RES, 0.0, {(1, 1)}, walk)
    assert abs(cap - (2.70 - field.LAKE_UNDER)) < 1e-9, cap


def test_a_lake_with_no_walkable_shore_has_no_cap():
    g = grid_of({(0, 0): 0.0, (1, 0): 5.0})
    assert field.lake_cap(g, RES, 0.0, {(0, 0)}, set()) is None


def test_the_cap_reads_the_map_level_added_to_the_samples():
    g = grid_of({(0, 1): 2.0, (1, 1): 0.0})
    assert abs(field.lake_cap(g, RES, 0.5, {(1, 1)}, {(0, 1)}) - (2.5 - field.LAKE_UNDER)) < 1e-9


def test_the_body_comes_down_by_what_it_stands_over_the_cap_and_never_goes_up():
    levels = [297.0, 298.0, 311.0]               # model units: Route 22's sheet at 2.97 and its waves above
    assert gf2glb.capped_shift(levels, [0.0, 0.0], 268.0) == -29.0
    assert gf2glb.capped_shift(levels, [0.0], 400.0) == 0.0, "a lake already under its shore does not move"
    assert gf2glb.capped_shift(levels, [-10.0, 0.0], 268.0) == -29.0, "the highest part's move counts: the body is one"
    assert gf2glb.capped_shift(levels, [5.0], None) == 0.0, "no walkable shore: no cap"


def test_only_a_lake_is_capped_and_in_model_units():
    fm = dict(id='m', tiles=['.W.'], cells=[0] * 3, behaviors=[0] * 3, warps=[], connections=[], props=[])
    g = grid_of({(0, 0): 2.0, (1, 0): 0.0, (2, 0): 3.0})
    assert field.own_lake_cap(False, fm, g, RES) is None, "the sea is never capped"
    assert abs(field.own_lake_cap(True, fm, g, RES) - (2.0 - field.LAKE_UNDER) / field.SCALE) < 1e-6
