"""route6-under-saffron: the maps drawn beside a map, connected or not, from ONE source (view_set.py), held against the Rust rule (presentation::in_view) through the
golden file the Rust test `view_set_golden` writes and compares: same maps, same offsets, every outdoor map."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import view_set  # noqa: E402

GOLDEN = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'view_set_golden.json')


def _world():
    import import_letsgo_field as imp
    return imp.world()


def test_the_python_set_is_the_rust_set_for_every_outdoor_map():
    world = _world()
    golden = json.load(open(GOLDEN, encoding='utf-8'))
    now = {m: sorted([k, o[0], o[1]] for k, o in view_set.in_view(world, m)[0]) for m, fm in world.items() if not fm.get('indoor')}
    assert set(now) == set(golden), sorted(set(now) ^ set(golden))
    bad = [m for m in now if now[m] != sorted(golden[m])]
    assert not bad, 'the drawn set differs from Rust for %s' % bad[:5]


def test_saffron_connection_is_drawn_beside_route_6_and_is_not_its_neighbour():
    world = _world()
    far = dict(view_set.drawn_not_connected(world, 'route6'))
    assert far.get('saffron_connection') == (-12, -40), far


def _tiny(connections, size=(4, 4), indoor=False):
    return dict(tiles=['.' * size[0]] * size[1], connections=connections, indoor=indoor)


def test_a_map_within_fill_of_a_connection_is_drawn_and_not_a_neighbour_when_it_is_not_connected():
    maps = dict(a=_tiny([dict(map='b', direction='right', offset=0)]), b=_tiny([dict(map='a', direction='left', offset=0)]), c=_tiny([dict(map='b', direction='down', offset=0)]))
    maps['b']['connections'].append(dict(map='c', direction='up', offset=0))
    # a at (0, 0), b at (4, 0), c at (4, -4)... c sits diagonally above b: touches a's corner only
    drawn = dict(view_set.in_view(maps, 'a')[0])
    assert 'c' in drawn
    assert [k for k, _ in view_set.drawn_not_connected(maps, 'a')] == ['c']
    assert view_set.drawn_not_connected(maps, 'b') == []


def test_route_6_is_cut_over_route_7_as_route_7_is_cut_over_route_6():
    """route7-under-route6: a player on Route 7 gets Route 6 drawn (it touches the Saffron Connection), a player on Route 6 does not get Route 7: the pair is drawn
    together all the same, so each map is cut over the other."""
    world = _world()
    assert 'route6' in dict(view_set.drawn_not_connected(world, 'route7'))
    seen = dict(view_set.drawn_not_connected(world, 'route6'))
    assert 'route7' in seen, sorted(seen)
    ox, oz = dict(view_set.drawn_not_connected(world, 'route7'))['route6']
    assert seen['route7'] == (-ox, -oz), (seen['route7'], (ox, oz))


def test_every_pair_a_player_sees_together_is_cut_over_each_other():
    """For every outdoor map S and every pair (A, B) drawn by S that FireRed does not connect: B is in A's set, placed relative to A as S draws them."""
    world = _world()
    short = []
    for s, fm in world.items():
        if fm.get('indoor'):
            continue
        drawn = view_set.in_view(world, s)[0]
        for a, oa in drawn:
            joined = {c['map'] for c in world[a].get('connections') or ()}
            have = set(view_set.drawn_not_connected(world, a))
            for b, ob in drawn:
                if a == b or b in joined or world[a].get('indoor') or world[b].get('indoor'):
                    continue
                if (b, (ob[0] - oa[0], ob[1] - oa[1])) not in have:
                    short.append((s, a, b))
    assert not short, short[:5]
