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


def test_a_fence_is_measured_where_it_is_drawn_on_ground_the_importer_lifts():
    """BUG-2601b098 (Routes 8, 10, 18 kept fences over open cells): the importer moves a part up by `lift` at its middle to meet FireRed's ground, so the
    fence stands over the cell where it is DRAWN; measured at the model's own height (no lift) a fence on lifted ground was read as lying far under
    its ground and nothing of it was cut."""
    fm = dict(tiles=['......', '.XX...', '......'])
    far = rail(3.6, 5.4, 1.0)                      # on the open cells 4 and 5, 8 tiles under the ground it is drawn on
    final = lambda x, z: 8.0
    assert area_rules.fence_cut([far], fm, final) == []            # no lift given: the old reading, left as it was for a map with no lift
    cut = area_rules.fence_cut([far], fm, final, lift=lambda x, z: 8.0)
    assert sorted(cut) == sorted(t for _, t in far['tris'])
    near = rail(0.6, 2.4, 1.0)
    assert area_rules.fence_cut([near], fm, final, lift=lambda x, z: 8.0) == [], 'a fence on the blocked cells stays, lifted or not'


def test_the_importer_hands_the_part_lift_to_the_fence_cut():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "area_rules.fence_cut(parts, fm, ground_final, free, lift, others)" in src
    assert "thing_dy, north, lift=up, maps=maps)" in src      # neighbour-crowns: the call also hands the maps (a fence is measured against the neighbours' walked cells)


def test_the_setup_row_names_the_maps_whose_fences_the_lift_reaches():
    """The row's maps are the ones whose made files (the line's, 12-21) still hold fence pieces over cells FireRed walks and whose fences stand on lifted
    ground; Route 17 is never on it (FENCE_CUT_SKIP)."""
    import json
    here = os.path.dirname(os.path.abspath(__file__))
    row = json.load(open(os.path.join(here, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'fences-on-lifted-ground-are-measured-where-drawn.json'), encoding='utf-8'))
    assert row['at'] == '1.2.2' and sorted(row['areas']) == ['route10', 'route15', 'route16', 'route18', 'route8']
    assert 'route17' not in row['areas']


def test_a_fence_sliver_in_a_cell_a_wall_also_stands_in_is_cut_as_the_census_counts_it():
    """BUG-2601b098, the 16 cells beside gates and houses (Route 2 (7, 13): the gate's wall 7 samples, the fence 1; Route 16 (23, 13): 12 and 4): the cell is
    one the census names (half of its 16 samples over all the low pieces), the fence's own samples never reach half. The fence counts with what else stands there."""
    fm = dict(tiles=['.....', '.X...', '.....'])
    sliver = rail(0.6, 1.62, 1.0)
    assert area_rules.fence_cut([sliver], fm, GROUND) == []      # alone: a sliver, stays (as above)
    wall = rail(1.75, 2.45, 1.0)      # 6 samples of the cell beside the sliver's 2
    wall['kind'] = 'building'
    cut = area_rules.fence_cut([sliver], fm, GROUND, others=[wall])
    assert cut and all(t in [t for _, t in sliver['tris']] for t in cut), 'the fence triangles in the cell go'
    assert not any(t in cut for _, t in wall['tris']), 'the wall is not this rule\'s'
    assert area_rules.fence_cut([sliver], fm, GROUND, free={(2, 1)}, others=[wall]) == [], 'a door cell is never cut'
    far = rail(3.6, 3.9, 1.0)     # a wall that is no half of its cell does not make one
    far['kind'] = 'building'
    assert area_rules.fence_cut([sliver], fm, GROUND, others=[far]) == []


def test_the_importer_hands_the_other_low_pieces_to_the_fence_cut():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "area_rules.fence_cut(parts, fm, ground_final, free, lift, others)" in src


def low_rail(x0, x1, z, y0=0.10, y1=0.22):
    """A rail box low to the ground (Route 8's lower rail runs 0.10 to 0.22 over the grass, under the census line of 0.25), as one fence part."""
    tris = []
    for zz in (z - 0.03, z + 0.03):
        tris += [('roadfence01_com', ((x0, y0, zz), (x1, y0, zz), (x1, y1, zz))), ('roadfence01_com', ((x0, y0, zz), (x1, y1, zz), (x0, y1, zz)))]
    return dict(key=(0, 1), kind='fence', tris=tris, bbox=(x0, x1, z - 0.03, z + 0.03), centre=((x0 + x1) / 2, z))


def test_a_rail_and_post_feet_under_the_census_line_go_with_the_fence_over_cells_one_walks_on():
    """tour-05 Route 8 (36..47, 9): the cut took what stands above 0.25, and the lower rail (0.10 to 0.22) lay on the grass with the posts' feet. A triangle of a
    fence part with a sample on a cell the cut names goes, whatever its height; a rail that runs on into blocked cells goes whole (no rail without its posts)."""
    fm = dict(tiles=['......', '.XX...', '......'])
    tall = rail(3.6, 5.4, 1.0)                  # the fence over the open cells 4 and 5: cut (as before)
    low = low_rail(3.6, 5.4, 1.0)               # its lower rail, under 0.25: the census does not see it, the cut must take it too
    runs_on = low_rail(0.6, 5.4, 1.0)           # a low rail from the blocked cells 1, 2 on over the open ones
    near_low = low_rail(0.6, 2.4, 1.0)          # a low rail on the blocked cells only: stays
    cut = area_rules.fence_cut([tall, low, runs_on, near_low], fm, GROUND)
    assert all(t in cut for _, t in low['tris']), 'the low rail over the open cells goes'
    assert all(t in cut for _, t in runs_on['tris']), 'a low rail that runs on over open cells goes whole'
    assert not any(t in cut for _, t in near_low['tris']), 'a low rail on blocked cells only stays'
