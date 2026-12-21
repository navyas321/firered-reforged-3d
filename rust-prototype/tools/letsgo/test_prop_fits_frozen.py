"""Import clock 1.3.1: rule P (`prop_fits`) tries a prop at up to 288 places and measured its body box at each one point by point, asking the ground in plain code for
every point. `prop_fits` now hands the rule the map's ground as an array (the grid is only read in there): the same props are moved, cut or taken, and the plain
ground is asked far less. Made-up map, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as ilf  # noqa: E402
import terrain  # noqa: E402
from test_over_walked import box  # noqa: E402

FM = dict(tiles=['.........', 'XXXXXXXXX', '.........'])
GRID = [[0.02 * ((x * 3 + z * 5) % 7) for x in range(12)] for z in range(7)]


def parts():
    out = [box((0, i), 0.55 + 2 * i, 2.2 + 2 * i, 0.15, 0.85) for i in range(4)]      # benches whose backs lie over the walked row
    out.append(box((1, 0), 5.9, 6.1, 0.2, 1.8, y1=0.8, name='lamp01'))
    return out


class Counting(terrain.GridGround):
    calls = 0

    def __call__(self, x, z):
        Counting.calls += 1
        return super().__call__(x, z)

    def frozen(self):
        return Frozen(self.res, self.grid)


class Frozen(terrain.FrozenGridGround):
    def __call__(self, x, z):
        Counting.calls += 1
        return super().__call__(x, z)


def run():
    md = dict(cave=False, shift={}, root=(0.0, 0.0))
    Counting.calls = 0
    out = ilf.prop_fits(md, parts(), {}, FM, Counting(1, GRID), lambda *a: None, 't', None, [])
    return md, out, Counting.calls


def test_the_props_are_judged_as_before_and_the_plain_ground_is_asked_far_less():
    md, out, calls = run()
    assert md['shift'], 'the made-up props are moved'
    saved = ilf.area_rules.body_box_cells
    ilf.area_rules.body_box_cells = ilf.area_rules._body_box_cells_py      # (the plain measure, as before)
    try:
        want_md, want_out, want_calls = run()
    finally:
        ilf.area_rules.body_box_cells = saved
    assert md == want_md and out == want_out
    assert calls * 5 < want_calls, (calls, want_calls)
