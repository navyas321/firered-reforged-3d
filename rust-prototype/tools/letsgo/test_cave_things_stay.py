"""A crevice filled inside a walked cell moves no cliff piece with it: Victory Road 1F's own cells through the importer's straightening step (skipped without the map
data)."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402
import register_areas  # noqa: E402
import terrain  # noqa: E402

RES = 4
CELL = (16, 8)


def test_a_filled_crevice_is_not_ground_moving_under_the_cliff():
    try:
        fm = register_areas.world()['victory_road_1f']
    except FileNotFoundError as e:
        pytest.skip(str(e))
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    grid = [[1.0] * (w * RES) for _ in range(h * RES)]
    x, z = CELL
    for j in range(z * RES, z * RES + RES):
        grid[j][x * RES] = 0.68      # the model's crevice through the walked cell, beside its middle
    old = [list(r) for r in grid]
    before = imp.straighten_cave_floor(fm, grid, [[1.0] * (w * RES) for _ in range(h * RES)], RES, log=lambda s: None)
    lifted = [(j, i) for j in range(z * RES, z * RES + RES) for i in range(x * RES, x * RES + 1) if grid[j][i] - old[j][i] > 0.2]
    assert lifted, 'the walked cell is straight, its crevice filled'
    assert before == old, 'what the things move with is the ground before: no change under a cliff piece that stands there'


def test_the_thing_lift_reads_the_ground_before_the_straightening():
    src = open(imp.__file__, encoding='utf-8').read()
    assert 'things_grid = straighten_cave_floor(' in src
    assert 'terrain.sample(res, things_grid or grid, x * s + tx, z * s + tz) - terrain.sample(mres, old, ' in src
