"""Celadon's gym sign (16, 31): Let's Go stands it on a brick bed half a tile high, the ground of the map took the bed's top for a step, and the game drew the step's sides
with the cliff picture beside RED (import_letsgo_field.sign_beds). On made-up maps."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import import_letsgo_field as f  # noqa: E402

RES = 4


def made(rows, signs, raised, at=(1, 1), high=0.5):
    fm = dict(tiles=rows, signs=[dict(at=list(s)) for s in signs])
    grid = [[0.0] * (len(rows[0]) * RES) for _ in range(len(rows) * RES)]
    for x, z in raised:
        for j in range(z * RES, (z + 1) * RES):
            for i in range(x * RES, (x + 1) * RES):
                grid[j][i] = high
    return fm, grid


def cell(grid, x, z):
    return {grid[j][i] for j in range(z * RES, (z + 1) * RES) for i in range(x * RES, (x + 1) * RES)}


def test_a_signs_cell_raised_over_the_level_ground_all_round_takes_that_ground():
    fm, grid = made(['...', '.X.', '...'], [(1, 1)], [(1, 1)])
    lines = []
    assert f.sign_beds(fm, grid, RES, log=lines.append) == [(1, 1)]
    assert all(v == 0.0 for row in grid for v in row), 'the sign stands on the ground beside it'
    assert len(lines) == 1 and '(1, 1)' in lines[0]


def test_what_is_no_bed_under_a_sign_keeps_its_height():
    keep = [
        made(['...', '.X.', '...'], [], [(1, 1)]),                              # no sign: a blocked cell's own step
        made(['.X.', '.X.', '...'], [(1, 1)], [(1, 1), (1, 0)]),                 # a side nobody walks: a wall's end
        made(['...', '.X.', '...'], [(1, 1)], [(1, 1), (2, 1)]),                 # the sides at two levels: a terrace
        made(['...', '.X.', '...'], [(1, 1)], [(1, 1)], high=2.0),               # higher than a bed: a cliff
    ]
    for fm, grid in keep:
        before = [row[:] for row in grid]
        assert f.sign_beds(fm, grid, RES, log=lambda *_: None) == []
        assert grid == before
    fm, grid = made(['...', '.X.', '...'], [(1, 1)], [(1, 1)])
    grid[RES][RES] = 0.0      # one sample of the cell already at the ground: a slope, not a bed
    assert f.sign_beds(fm, grid, RES, log=lambda *_: None) == []
