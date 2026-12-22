"""A ledge whose neighbours are paving wears the paving on its top; a ledge in lawn does not; the face that drops is not covered. Made-up map. No game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ledge_paving  # noqa: E402


def quad(x, z, name):
    a, b, c, d = (x - .5, 0.0, z - .5), (x + .5, 0.0, z - .5), (x + .5, 0.0, z + .5), (x - .5, 0.0, z + .5)
    return [(name, (a, c, b)), (name, (a, d, c))]


def test_only_a_ledge_in_paving_takes_it_and_only_on_its_top():
    fm = dict(tiles=['...', 'L..', '...'])
    paving = [f for x in range(3) for z in (0, 2) for f in quad(x, z, 'tile01_com')]
    lawn = [f for x in range(3) for z in (0, 2) for f in quad(x, z, 'grass01_com')]
    assert ledge_paving.paved(fm, paving) == {(0, 1): 'tile01_com'}
    assert ledge_paving.paved(fm, lawn) == {}
    # res 2: the cell's north samples are the top, the south ones have dropped
    grid = [[0.0] * 6 for _ in range(6)]
    grid[2][0] = grid[2][1] = 0.55
    got = ledge_paving.tops({(0, 1): 'tile01_com'}, grid, 2)
    assert [tuple(round(v, 3) for v in q) for q, _ in got] == [(-.5, .5, 0.0, 1.0, 0.58), (0.0, .5, .5, 1.0, 0.58)], got
