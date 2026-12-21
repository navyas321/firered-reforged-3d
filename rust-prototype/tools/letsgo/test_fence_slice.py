"""route17-fence-rails: a fence donor wider than a fill may be (Route 17's guard rail: one part 9 cells across and 0.7 high) was scaled down to fit one cell, by 0.17:
the fill was a rail 0.12 high and 0.02 thick lying flat on the ground (254 of them on Route 17). The cell takes the middle cell of the run at its own size instead.
Made-up parts, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_area_rules import made_map  # noqa: E402


def long_rail(x0=-4.5, x1=4.5):
    """A panel 9 across along x, 0.7 high, 0.1 thick (the model's own heights), centred on x 0."""
    a, b, c, d = (x0, 0.0, 0.0), (x1, 0.0, 0.0), (x1, 0.7, 0.1), (x0, 0.7, 0.1)
    return dict(kind='fence', key=(0, 1), centre=((x0 + x1) / 2, 0.05), bbox=(x0, x1, 0.0, 0.1), low=0.0, path='', tris=[('roadfence01_com', (a, b, c)), ('roadfence01_com', (a, c, d))])


def fence_cell():
    fm = made_map(['X'], fence_metatiles=[5])
    fm['cells'] = [5]
    return fm


def test_a_wide_donor_is_cut_to_the_cell_about_its_middle():
    t = dict(kind='fence', parts=[long_rail()], centre=(0.0, 0.05), bbox=(-4.5, 4.5, 0.0, 0.1))
    got = area_rules.slice_wide_fence(t)
    assert got['slice'] and got is not t
    xs = [v[0] for _, tri in got['parts'][0]['tris'] for v in tri]
    assert min(xs) == -0.5 and max(xs) == 0.5, 'the middle cell of the run'
    assert max(v[1] for _, tri in got['parts'][0]['tris'] for v in tri) == 0.7, 'at its own height'
    narrow = dict(kind='fence', parts=[long_rail(-0.6, 0.6)], centre=(0.0, 0.05), bbox=(-0.6, 0.6, 0.0, 0.1))
    assert area_rules.slice_wide_fence(narrow) is narrow, 'a donor a cell and a half or less is as it was'


def test_the_fill_of_a_wide_donor_is_the_slice_at_scale_one_not_a_scaled_down_rail():
    models = [('m', [dict(kind='fence', parts=[long_rail()], centre=(0.0, 0.05), bbox=(-4.5, 4.5, 0.0, 0.1))])]
    out = area_rules.fill(fence_cell(), [[0.0]], models, [])
    assert out[0]['source'] is not None
    assert out[0]['scale'] == 1.0, f"scaled to {out[0]['scale']} (0.17 before)"
    assert out[0]['source'].get('slice') is True


def test_the_thing_file_of_a_slice_is_cut_to_the_cell_about_its_middle():
    """place_fills cuts a slice's file with fence_run.to_run, every cell but (0, 0) forbidden: a rail along x from -4.5 to 4.5 is left x -0.5..0.5."""
    import fence_run
    from test_fence_run import FENCE, tris, rail
    from test_over_neighbour import glb
    path = glb(FENCE, rail(-4.5, 4.5, z=0.0))
    fence_run.to_run(path, lambda x, z: (x, z) != (0, 0), lambda x, z: 0.0, lambda own: own == FENCE)
    got = tris(path)
    xs = [v[0] for t in got for v in t]
    assert got and abs(min(xs) + 0.5) < 1e-6 and abs(max(xs) - 0.5) < 1e-6, (min(xs), max(xs))
