"""pewter-ledge-end: a town's ledge whose model steps a row late (south of FireRed's ledge cell) takes its drop at FireRed's ledge: the
walk south of the ledge is the low ground, not the upper level smeared down to the model's bank.
usage: python -m pytest test_town_late_ledge.py"""
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as imp  # noqa: E402
import register_areas  # noqa: E402
import terrain  # noqa: E402

RES = 4
HIGH, LOW = 6.97, 6.37
LEDGES = [(27, 30), (28, 30), (34, 30), (35, 30)]      # Pewter's cells FireRed jumps south over that the model steps below


def pewter():
    fm = register_areas.world()['pewter']
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    assert all(fm['behaviors'][z * w + x] == 0x3b for x, z in LEDGES)
    return fm, w, h


def ground(w, h, points):
    """A made-up ground, the same along x: straight between the (z, height) points."""
    def at(pz):
        for (z0, y0), (z1, y1) in zip(points, points[1:]):
            if pz <= z1:
                return y0 + (y1 - y0) * max(0.0, pz - z0) / (z1 - z0)
        return points[-1][1]
    return [[at((j + 0.5) / RES - 0.5) for _ in range(w * RES)] for j in range(h * RES)]


# Pewter's section at x = 28: a tenth of a tile down at the ledge cell's south edge, the rest at the model's bank a row below.
LATE = [(0.0, HIGH), (30.2, HIGH), (30.6, 6.87), (31.4, 6.87), (31.7, 6.58), (32.4, 6.58), (32.7, LOW)]


def test_the_drop_a_row_below_the_ledge_is_taken_at_the_ledge():
    fm, w, h = pewter()
    grid = ground(w, h, LATE)
    imp.ledge_ground(fm, grid, RES, log=lambda *a: None)
    for x, z in LEDGES:
        assert terrain.sample(RES, grid, x, z) == pytest.approx(HIGH), (x, z)
        for below in (z + 1, z + 2):
            assert terrain.sample(RES, grid, x, below) == pytest.approx(LOW), (x, below)


def test_a_model_that_steps_at_the_ledge_is_left_as_it_is():
    fm, w, h = pewter()
    grid = ground(w, h, [(0.0, HIGH), (30.4, HIGH), (30.6, LOW)])
    before = [row[:] for row in grid]
    imp.ledge_ground(fm, grid, RES, log=lambda *a: None)
    for x, z in LEDGES:
        for cell in (z - 1, z, z + 1, z + 2):
            assert terrain.sample(RES, grid, x, cell) == pytest.approx(terrain.sample(RES, before, x, cell)), (x, cell)


def test_the_whole_run_of_a_late_ledge_drops_with_it():
    fm, w, h = pewter()
    grid = ground(w, h, LATE)
    for row in range(int(29.5 * RES), int(30.5 * RES)):
        for i in range(int(28.5 * RES), int(29.5 * RES)):
            grid[row][i] = HIGH + 0.3                  # (29, 30) stands over its landing cell already: its run is the late one
    imp.ledge_ground(fm, grid, RES, log=lambda *a: None)
    assert terrain.sample(RES, grid, 29, 31) == pytest.approx(LOW)
