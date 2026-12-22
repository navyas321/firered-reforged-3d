"""The tree step's shortcuts give what the long way gives (Celadon, Viridian Forest, Route 23: half an hour and more a map): each is run both ways."""
import math
import random

import area_rules


def tri(x, y, z, size):
    return ((x, y, z), (x + size, y + random.uniform(0, 0.4), z), (x, y + random.uniform(0, 0.4), z + size))


def tree(x, z):
    tris = [('miki', tri(x, 0.0, z, 0.2))] + [('leaf', tri(x + random.uniform(-1, 1), random.uniform(0.1, 2.5), z + random.uniform(-1, 1), 0.5)) for _ in range(12)]
    return [dict(kind='tree', key=(x, z), tris=tris, centre=(x + 0.1, z + 0.1), bbox=(x - 1, x + 1.5, z - 1, z + 1.5), low=0.0)]


def a_map(w=12, h=12):
    return dict(tiles=[''.join(random.choice('XXXXXXXXXXXXXXXX.W') for _ in range(w)) for _ in range(h)])


def flat(x, z):
    return 0.0


def test_the_close_trunks_are_the_pairs_every_trunk_against_every_other_finds():
    random.seed(1)
    ids = sorted(random.sample(range(900), 400))
    at = [(random.uniform(-3, 9), random.uniform(-3, 9)) for _ in ids]
    at[1] = at[0]
    long_way = sorted((math.hypot(p[0] - q[0], p[1] - q[1]), a, b) for a, p in zip(ids, at) for b, q in zip(ids, at) if a < b)
    assert area_rules.close_pairs(ids, at, area_rules.TREE_REACH) == [c for c in long_way if c[0] < area_rules.TREE_REACH]


def test_a_tree_with_no_open_cell_under_it_is_fitted_and_cut_as_the_long_way_does(monkeypatch):
    random.seed(2)
    cases = [(a_map(), tree(random.uniform(1, 10), random.uniform(1, 10))) for _ in range(300)]
    fast = [(area_rules.tree_fit(t, fm, flat), area_rules.low_crown_cut(t, fm, flat)) for fm, t in cases]
    skipped = sum(not area_rules.open_under([v for _, a in t[0]['tris'] for v in a], fm) for fm, t in cases)
    monkeypatch.setattr(area_rules, 'open_under', lambda *_: True)
    assert fast == [(area_rules.tree_fit(t, fm, flat), area_rules.low_crown_cut(t, fm, flat)) for fm, t in cases]
    assert skipped > 20 and sum(f is not None for f, _ in fast) > 20 and sum(bool(c) for _, c in fast) > 20


def test_the_roofs_by_tile_give_the_trees_the_whole_list_gives():
    random.seed(3)
    houses = [dict(tris=[('roof', tri(random.uniform(0, 8), random.uniform(0.5, 3), random.uniform(0, 8), random.uniform(0.3, 2.5))) for _ in range(150)])]
    index, roof = area_rules.roof_index(houses), area_rules.roof_array(houses)
    under = inside = 0
    for _ in range(400):
        t = tree(random.uniform(-1, 9), random.uniform(-1, 9))
        long_way = area_rules.tree_under_roof(t, houses)
        assert area_rules.tree_under_roof(t, houses, index=index) == long_way
        under += long_way
        leaves = area_rules.crown_inside(t, houses)
        assert area_rules.crown_inside(t, houses, roof=roof) == leaves
        inside += bool(leaves)
    assert under > 10 and inside > 10
