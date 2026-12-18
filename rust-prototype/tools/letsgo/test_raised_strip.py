"""raised-strip (BUG-65bc14c9, D-375 / SF-5): a flat strip of Let's Go's town model, a ground material standing 0.2 to 0.5 over the ground round it, over a cell
one walks on (Lavender Town: a green strip with a white edge on the road beside the south houses) was read as ground, drawn, and walked on at its height.
It is a thing standing on a walkable cell: taken away. Made-up parts, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402


def sheet(key, x0, x1, z0, z1, y, kind='ground', name='flagstones01_area08'):
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)
    p = dict(key=key, kind=kind, tris=[(name, (a, b, c)), (name, (a, c, d))], bbox=(x0, x1, z0, z1), low=y, path='town/x')
    p['centre'] = ((x0 + x1) / 2, (z0 + z1) / 2)
    return p


def road(n=8):
    """the road: flagstones over x 0..n, z 0..n at height 0, cut into 1 x 1 sheets so that triangles lie round the strip"""
    out = []
    for i in range(n):
        for j in range(n):
            out.append(sheet((0, i * n + j), i, i + 1, j, j + 1, 0.0, 'paving'))
    return out


def test_a_small_flat_strip_standing_a_third_over_the_road_is_a_raised_strip():
    strip = sheet((9, 9), 3.2, 3.8, 2.2, 3.0, 0.33)
    assert area_rules.raised_strips(road() + [strip]) == {(9, 9)}


def test_what_is_not_a_raised_strip_is_left_as_it_is():
    for y in (0.1, 0.8):
        assert area_rules.raised_strips(road() + [sheet((9, 9), 3.2, 3.8, 2.2, 3.0, y)]) == set(), 'a step under 0.2 or over 0.5 is no strip'
    assert area_rules.raised_strips(road() + [sheet((9, 9), 0.5, 7.5, 0.5, 7.5, 0.33)]) == set(), 'a wide plinth is not a strip'
    assert area_rules.raised_strips([sheet((9, 9), 3.2, 3.8, 2.2, 3.0, 0.33)]) == set(), 'with no ground round it there is nothing it stands over'
    ramp = sheet((9, 9), 3.2, 3.8, 2.2, 3.0, 0.33)
    ramp['tris'] = [(n, tuple((x, y + (0.2 if i == 0 else 0), z) for i, (x, y, z) in enumerate(t))) for n, t in ramp['tris']]
    assert area_rules.raised_strips(road() + [ramp]) == set(), 'a slope is not a flat strip'
    assert area_rules.raised_strips(road() + [sheet((9, 9), 3.2, 3.8, 2.2, 3.0, 0.33, kind='prop')]) == set(), 'only a part of ground'


def test_the_strip_goes_where_one_walks_and_stays_where_firered_blocks():
    parts = road() + [sheet((9, 9), 3.2, 3.8, 2.2, 3.0, 0.33)]
    area_rules.mark_raised(parts)
    assert parts[-1]['kind'] == 'prop', 'it stands, like the other things of the model'
    fm = dict(id='t', tiles=['........'] * 8)
    gone, kept, n = area_rules.cull(parts, fm, lambda x, z: 0.0)
    assert (9, 9) in gone, 'over a cell one walks on: taken away (SF-5)'
    parts2 = road() + [sheet((9, 9), 3.2, 3.8, 2.2, 3.0, 0.33)]
    area_rules.mark_raised(parts2)
    fm2 = dict(id='t', tiles=['........', '........', '...X....'] + ['........'] * 5)
    gone2, _, _ = area_rules.cull(parts2, fm2, lambda x, z: 0.0)
    assert (9, 9) not in gone2, 'over a cell FireRed blocks: left'
