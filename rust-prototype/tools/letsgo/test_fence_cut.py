"""BUG-2601b098: fence triangles that stand over a cell FireRed walks are cut (area_rules.fence_cut). Made-up map, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_fence_cut.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402

GROUND = lambda x, z: 0.0


def rail(x0, x1, z, h=0.9):
    """A fence of two rails standing along x from x0 to x1, 0.2 apart across z (a real fence has thickness: the census counts samples in both
    directions), as one fence part."""
    tris = []
    for zz in (z - 0.1, z + 0.1):
        tris += [('roadfence01_com', ((x0, 0.0, zz), (x1, 0.0, zz), (x1, h, zz))), ('roadfence01_com', ((x0, 0.0, zz), (x1, h, zz), (x0, h, zz)))]
    return dict(key=(0, 0), kind='fence', tris=tris, bbox=(x0, x1, z - 0.1, z + 0.1), centre=((x0 + x1) / 2, z))


def test_a_fence_over_the_cell_firered_blocks_is_left_whole():
    fm = dict(tiles=['.....', '.XXX.', '.....'])
    part = rail(0.6, 3.4, 1.0)      # along the blocked cells x 1..3 on row 1
    assert area_rules.fence_cut([part], fm, GROUND) == []


def test_the_triangles_of_a_fence_that_runs_on_over_open_cells_are_cut_and_the_blocked_ones_stay():
    fm = dict(tiles=['......', '.XX...', '......'])
    near = rail(0.6, 2.4, 1.0)       # on the blocked cells 1 and 2
    far = rail(3.6, 5.4, 1.0)        # on the open cells 4 and 5: Let's Go's fence runs past FireRed's blocked run
    cut = area_rules.fence_cut([near, far], fm, GROUND)
    assert cut and all(t in [t for _, t in far['tris']] for t in cut), 'only the far rail goes'
    assert not any(t in cut for _, t in near['tris'])


def test_a_sliver_of_fence_on_an_open_cell_beside_a_blocked_one_stays():
    fm = dict(tiles=['.....', '.X...', '.....'])
    sliver = rail(0.6, 1.62, 1.0)     # reaches 0.12 into the open cell 2 on a 0.9 rail: under half its samples
    assert area_rules.fence_cut([sliver], fm, GROUND) == []


def test_a_door_cell_a_fence_above_head_height_and_a_fence_under_the_census_line_are_left():
    fm = dict(tiles=['.....', '.....', '.....'])
    assert area_rules.fence_cut([rail(1.6, 3.4, 1.0)], fm, GROUND, free={(1, 1), (2, 1), (3, 1)}) == []
    assert area_rules.fence_cut([rail(1.6, 3.4, 1.0, h=0.2)], fm, GROUND) == [], 'under 0.25 high is not counted (a kerb)'
    assert area_rules.fence_cut([rail(1.6, 3.4, 1.0)], fm, lambda x, z: -2.0) == [], 'a rail standing 2 over its ground is above the head'


def test_the_importer_cuts_fences_on_every_map_that_is_not_a_cave_and_leaves_route_17_alone():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "FENCE_CUT_SKIP = ('route17',)" in src      # the Cycling Road's fence line is the owner's call
    assert "area_rules.fence_cut(" in src
    assert "kind == 'fence' and area_rules.tri_key(c[0], c[1], c[2]) in fence_trim" in src
