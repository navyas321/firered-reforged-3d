"""Rule T (BUG-fe5e733b): a tree ends in leaves."""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

import tree_tops          # noqa: E402


def box_trunk(x, z, top, half=0.3):
    c = [(x - half, z - half), (x + half, z - half), (x + half, z + half), (x - half, z + half)]
    out = []
    for (ax, az), (bx, bz) in zip(c, c[1:] + c[:1]):
        out += [((ax, 0.0, az), (bx, 0.0, bz), (bx, top, bz)), ((ax, 0.0, az), (bx, top, bz), (ax, top, az))]
    return out


def side_fan(x, z, y):
    """A leaf fan on a branch east of the trunk at (x, z), height y: a flat diamond 1.2 long."""
    root, tip = (x + 0.2, y, z), (x + 1.4, y + 0.2, z)
    return [(root, (x + 0.8, y + 0.1, z - 0.5), tip), (root, tip, (x + 0.8, y + 0.1, z + 0.5))]


def real_crown(x, z, y):
    ring = [(x + 0.9 * math.cos(math.tau * k / 8), y - 0.2, z + 0.9 * math.sin(math.tau * k / 8)) for k in range(8)]
    return [((x, y + 0.6, z), a, b) for a, b in zip(ring, ring[1:] + ring[:1])]


FM = dict(tiles=['X..X', 'XXXX', 'XXXX', 'XXXX'])
GROUND = lambda x, z: 0.0


def forest():
    return [dict(trunk=box_trunk(0, 2, 9.0), leaves=side_fan(0, 2, 3.0) + side_fan(0, 2, 6.0)),     # the thick trunk, blocked round
            dict(trunk=box_trunk(0, 0, 9.0), leaves=side_fan(0, 0, 3.0)),                           # beside a walked cell
            dict(trunk=box_trunk(3, 3, 8.0), leaves=[]),                                            # no leaf at all
            dict(trunk=box_trunk(3, 1, 5.0, 0.15), leaves=real_crown(3, 1, 5.0))]                   # a slim tree with a real crown


def test_a_fan_beside_a_trunk_hides_nothing_and_a_crown_over_it_does():
    t = forest()
    assert not tree_tops.closed(t[0]['trunk'], t[0]['leaves'])
    assert tree_tops.closed(t[3]['trunk'], t[3]['leaves'])


def test_every_open_tree_is_cut_and_closed_and_a_closed_one_is_left():
    trees = forest()
    plan = tree_tops.plan(trees, FM, GROUND)
    assert plan[3] is None, 'the slim tree is unchanged'
    assert [p is not None for p in plan[:3]] == [True, True, True]
    for tree, p in zip(trees[:3], plan):
        assert p['cut'] == 5.0, "the median top of the map's closed trees"
        leaves = [t for fan in p['crown'] for t in fan]
        cut_trunk = [tuple((v[0], min(v[1], p['cut']), v[2]) for v in t) for t in tree['trunk']]
        assert tree_tops.closed(cut_trunk, leaves), p
        assert len(p['crown']) == tree_tops.RING + 1
    assert plan[2]['fan_of'] != 2, 'a bare trunk takes a neighbour\'s fan'


def test_no_made_leaf_hangs_low_over_a_walked_cell():
    low = [dict(trunk=box_trunk(0, 0, 1.5), leaves=side_fan(0, 0, 1.0))]
    p = tree_tops.plan(low, FM, GROUND)[0]
    walked = [v for fan in p['crown'] for t in fan for v in t if tree_tops.area_rules.walkable(FM, *tree_tops.area_rules.cell_of(v[0], v[2]))]
    assert walked and min(v[1] for v in walked) >= tree_tops.WALKED_CLEAR - 1e-9
