import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import float_census  # noqa: E402


def test_a_piece_off_the_ground_is_listed_and_one_on_it_is_not():
    slope = lambda x, z: 0.5 * x                                  # a ground that rises along x
    on = ('tree', 'on', [(2.0, 1.0, 3.0), (2.0, 1.1, 3.1), (2.1, 4.0, 3.0)])            # its foot at 1.0 = 0.5 * 2.0
    floating = ('hedge', 'up', [(4.0, 2.3, 1.0), (4.0, 2.4, 1.1)])                       # ground there 2.0: 0.3 above
    sunk = ('boulder', 'down', [(6.0, 2.9, 2.0)])                                          # ground 3.0: 0.1 under
    near = ('tree', 'near', [(8.0, 4.04, 2.0)])                                            # 0.04 off: within the tolerance
    got = float_census.census([on, floating, sunk, near], slope)
    assert [(k, n) for k, n, _, _ in got] == [('hedge', 'up'), ('boulder', 'down')], got
    assert [round(g, 2) for *_, g in got] == [0.3, -0.1], got
    assert float_census.census([floating], slope, offset=0.3) == [], 'the scene\'s own offset over the grid is taken out'
    assert float_census.piece_kind('tree001_newsha1|tree19_01_com') == 'tree' and float_census.piece_kind('grass01_com') is None


def quad(x0, z0, x1, z1, y):
    """Two ground triangles over a rectangle at height y."""
    return [((x0, y, z0), (x1, y, z0), (x1, y, z1)), ((x0, y, z0), (x1, y, z1), (x0, y, z1))]


def test_a_tree_on_a_mound_the_scene_draws_is_on_the_ground_and_one_over_it_floats():
    # Pallet's case: a lawn at 0.0 with a bank at 0.5 under a tree; the height grid says 0.0 there, the scene draws both.
    ground = float_census.SceneGround(quad(0, 0, 8, 8, 0.0) + quad(2, 2, 4, 4, 0.5), grid=lambda x, z: 0.0)
    good = ('tree', 'on the bank', [(3.0, 0.5, 3.0), (3.1, 0.5, 3.0), (3.0, 3.0, 3.0)])
    bad = ('tree', 'in the air', [(6.0, 0.7, 6.0), (6.1, 0.7, 6.0), (6.0, 3.0, 6.0)])   # 0.7 over the only ground there
    got = float_census.census([good, bad], ground.at)
    assert [(k, n) for k, n, _, _ in got] == [('tree', 'in the air')], got
    # Past the scene's ground the height grid is read.
    assert float_census.census([('tree', 'far', [(20.0, 0.0, 20.0)])], ground.at) == []


def test_one_node_of_many_trees_is_split_into_the_trees_and_only_the_map_is_read():
    tri = lambda x, z, y: [(x, y, z), (x + 0.2, y, z), (x, y + 2, z)]
    two = tri(1.0, 1.0, 0.0) + tri(30.0, 1.0, 0.5)             # two stems far apart in one batch of triangles
    assert sorted(len(p) for p in float_census.separate(two)) == [3, 3]
    pieces = [('tree', 'batch', p) for p in float_census.separate(two)]
    kept = float_census.inside(pieces, {'width': 24, 'height': 20})
    assert [round(min(v[0] for v in p[2])) for p in kept] == [1], 'the stem at x 30 is past the map (24 wide)'

