"""pond-bank-smear: the filled quads of land cells beside a pond are not written, and the last pass marks their samples as holes (made-up folders)."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import late_bare
import wet_rules
from test_late_bare import made, cells_of, TILES


def raised(*cells):
    return [(c, 0.0, 'grass01_com') for c in cells]


def test_only_the_raised_cells_beside_a_pond_are_left_out():
    ponds = {(2, 1)}
    got = wet_rules.land_beside_pond(raised((1, 1), (2, 0), (0, 0), (0, 1)), ponds)
    assert got == {(1, 1), (2, 0)}, 'side by side with a pond cell: left out; (0, 0) and (0, 1) are not'
    assert wet_rules.land_beside_pond(raised((1, 1)), set()) == set(), 'no pond, nothing left out'


def test_a_cell_left_out_has_its_samples_marked_as_holes_by_the_last_pass():
    out = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)])      # the wet file has no quad on cell (1, 0): it was left out
    got = late_bare.apply(out, 'm', dict(tiles=TILES))
    assert cells_of(got) == [(1, 0)] and len(got) == 4, 'every sample of the cell is marked, so the game draws its own ground'
    holes = json.load(open(os.path.join(out, 'm_height.json')))['holes']
    assert [r[2:4] for r in holes[:2]] == ['11', '11']


def test_the_corner_cell_of_a_pond_is_left_out_to_the_end_of_the_marking():
    """pond-bank-smear: Pallet's cell that touches the pond at a corner only kept its filled quad, a step under the level ground round it."""
    got = wet_rules.land_beside_pond(raised((1, 0), (0, 0)), {(2, 1)})
    assert got == {(1, 0)}, 'the corner cell goes with the side cells; a cell further off stays'
