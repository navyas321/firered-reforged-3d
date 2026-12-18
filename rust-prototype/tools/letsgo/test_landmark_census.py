"""The landmark census counts buildings drawn, by their wall triangles, on a tiny made grid."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import landmark_census as lc  # noqa: E402


def wall(kind, x0, z0, n=6):
    """n wall triangles of one landmark, a half tile apart, from (x0, z0)."""
    return [('bldg_%s_wall01_com|tex' % kind, (x0 + 0.5 * i, z0)) for i in range(n)]


def test_a_material_names_its_landmark_kind():
    assert lc.kind_of('bldg_pc_wall01_com|x') == 'pc' and lc.kind_of('bldg_shop_wall01_com') == 'shop' and lc.kind_of('bldg_gym_wall02') == 'gym'
    assert lc.kind_of('bldg_pc_roof01_01_com') is None, 'a roof is no wall'
    assert lc.kind_of('house_wall01') is None


def test_two_buildings_far_apart_are_two_and_one_building_is_one():
    assert lc.drawn_copies(wall('pc', 3.0, 3.0)) == {'pc': 1}
    assert lc.drawn_copies(wall('pc', 3.0, 3.0) + wall('pc', 23.0, 3.0)) == {'pc': 2}, 'a second Center beyond the map edge'
    assert lc.drawn_copies(wall('shop', 3.0, 3.0) + wall('gym', 3.5, 3.0)) == {'shop': 1, 'gym': 1}


def test_the_verdict_names_a_landmark_drawn_twice_and_one_not_drawn():
    entries = {'pc': 1, 'shop': 1, 'gym': 1}
    assert lc.verdict(entries, {'pc': 1, 'shop': 1, 'gym': 1}) == (3, 3, [], [])
    assert lc.verdict(entries, {'pc': 1, 'shop': 2}) == (3, 1, ['shop'], ['gym'])


def test_entries_are_counted_from_the_warps():
    town = dict(warps=[dict(map='x_center'), dict(map='x_mart'), dict(map='x_house1'), dict(map='x_gym')])
    assert lc.entries_of(town) == {'pc': 1, 'shop': 1, 'gym': 1}
