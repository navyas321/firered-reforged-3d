"""route8-fence-bits: a fence piece of the fills stays on its own cell run, each part level on its own ground."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fence_run
import import_letsgo_field as imp
from test_cut_over_cells import read_tris
from test_over_neighbour import glb

FENCE = 'roadfence01_com_01'
IS_FENCE = lambda own: own == FENCE


def rail(x0, x1, y0=0.3, y1=0.9, z=1.0):
    """A vertical rail face along x at depth z (no area seen from above)."""
    return [((x0, y0, z), (x1, y0, z), (x1, y1, z)), ((x0, y0, z), (x1, y1, z), (x0, y1, z))]


def tris(path):
    return [t for t in read_tris(path) if t[0] != t[1]]


def test_a_vertical_rail_over_a_walked_cell_is_cut_at_the_cell_edge():
    # run on cells 1 and 2 (x 0.5..2.5); the rail is 2.5 long, centred: x 0.25..2.75 overhangs the walked cells 0 and 3 by a quarter tile
    path = glb(FENCE, rail(0.25, 2.75))
    n = fence_run.to_run(path, {(0, 1), (3, 1)}, lambda x, z: 0.0, IS_FENCE)
    got = tris(path)
    assert n and got
    assert all(0.5 - 1e-6 <= v[0] <= 2.5 + 1e-6 for t in got for v in t), got
    assert abs(min(v[0] for t in got for v in t) - 0.5) < 1e-6 and abs(max(v[0] for t in got for v in t) - 2.5) < 1e-6
    assert all(abs(v[2] - 1.0) < 1e-6 for t in got for v in t)


def test_a_rail_wholly_over_a_walked_cell_goes():
    path = glb(FENCE, rail(3.1, 3.4))
    fence_run.to_run(path, {(3, 1)}, lambda x, z: 0.0, IS_FENCE)
    assert tris(path) == []


def test_a_piece_on_its_run_is_left_as_it_was():
    path = glb(FENCE, rail(0.6, 2.4))
    before = open(path, 'rb').read()
    assert fence_run.to_run(path, {(0, 1), (3, 1)}, lambda x, z: 0.0, IS_FENCE) == 0
    assert open(path, 'rb').read() == before


def test_a_rail_across_a_ground_step_is_split_and_each_part_stands_on_its_own_ground():
    path = glb(FENCE, rail(0.6, 2.4, 0.0, 0.9))           # base at 0.0 on the first cell's ground
    ground = lambda x, z: 0.0 if x < 1.5 else -0.5          # a step of 0.5 between cells 1 and 2
    fence_run.to_run(path, set(), ground, IS_FENCE)
    got = tris(path)
    low = [v for t in got for v in t if v[0] > 1.5 + 1e-6]
    high = [v for t in got for v in t if v[0] < 1.5 - 1e-6]
    assert low and high
    assert abs(min(v[1] for v in low) - (-0.5)) < 1e-6 and abs(max(v[1] for v in low) - 0.4) < 1e-6, low
    assert abs(min(v[1] for v in high) - 0.0) < 1e-6 and abs(max(v[1] for v in high) - 0.9) < 1e-6, high


def test_a_slope_under_the_step_does_not_move_the_piece():
    path = glb(FENCE, rail(0.6, 2.4, 0.0, 0.9))
    before = open(path, 'rb').read()
    fence_run.to_run(path, set(), lambda x, z: 0.0 if x < 1.5 else -0.25, IS_FENCE)
    assert open(path, 'rb').read() == before


def test_only_the_fence_material_is_touched():
    path = glb('road008_00_ground_01', rail(0.25, 2.75))
    before = open(path, 'rb').read()
    fence_run.to_run(path, {(0, 1), (3, 1)}, lambda x, z: 0.0, IS_FENCE)
    assert open(path, 'rb').read() == before


def test_a_fence_piece_past_the_maps_own_edge_is_cut_at_the_edge():
    # route7-saffron-piece: a fence on the last column of a map, centred on its cell, lay a quarter tile over the neighbour's cell
    fm = dict(tiles=['XXXX'] * 3, behaviors=[0] * 12, cells=[0] * 12, indoor=False)
    path = glb(FENCE, rail(2.75, 3.75))
    imp.fence_fills_to_run(path, fm, lambda x, z: 0.0)
    got = tris(path)
    assert got and max(v[0] for t in got for v in t) <= 3.5 + 1e-6, got
