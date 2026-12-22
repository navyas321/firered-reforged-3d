"""route2-fence-posts: a fence cell of FireRed left with less than a whole fence piece (rails and posts) after the cull and the cut keeps the fill's fence,
and the posts left over are taken away. Made-up map, no game files. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_fence_leftovers.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import import_letsgo_field as f  # noqa: E402


def fm_row(rows=28, w=24):
    fm = dict(tiles=['.' * w] * rows, cells=[0] * (w * rows), fence_metatiles=[230])
    for x in (16, 17, 19, 20, 21):
        fm['tiles'][26] = fm['tiles'][26][:x] + 'X' + fm['tiles'][26][x + 1:]
        fm['cells'][26 * w + x] = 230
    return fm


def part(tris3d, kind='fence'):
    return dict(key=(0, 0), kind=kind, tris=[('roadfence01', t) for t in tris3d])


def post(x0, x1, scale=f.SCALE):
    z0, z1 = 26.36, 26.6
    return [((x0, 0.0, z0), (x1, 0.0, z0), (x1, 0.6, z1)), ((x0, 0.0, z0), (x1, 0.6, z1), (x0, 0.6, z1))]


def rail(x0, x1):
    return [((x0, 0.3, 26.5), (x1, 0.3, 26.5), (x1, 0.5, 26.52))]


MD = dict(cave=False, root=(0.0, 0.0))


def thing(tris):
    return dict(kind='fence', parts=[part(tris)])      # the kept things stand in tiles, as the cull reads them


def test_posts_alone_on_a_fence_row_are_leftovers_and_a_whole_piece_is_not():
    fm = fm_row()
    posts = post(15.36, 15.6) + post(16.13, 16.33) + post(16.86, 17.1)
    got = f.fence_leftover_trim(MD, [thing(posts)], fm, 'route2')
    assert len(got) == 6, got      # all six triangles: nothing of a fence is left standing on cells 16 and 17
    whole = f.fence_leftover_trim(MD, [thing(posts + rail(15.6, 16.13) + rail(16.33, 16.86))], fm, 'route2')
    assert whole == set(), 'posts joined by their rails are whole'


def test_no_leftover_cut_on_a_cave_a_lane_map_route_17_or_a_fence_off_the_fence_cells():
    fm = fm_row()
    posts = post(15.36, 15.6)
    assert f.fence_leftover_trim(dict(MD, cave=True), [thing(posts)], fm, 'route2') == set()
    assert f.fence_leftover_trim(MD, [thing(posts)], dict(fm, rails={(1, 1)}), 'route2') == set()
    assert f.fence_leftover_trim(MD, [thing(posts)], fm, 'route17') == set()
    far = post(5.0, 5.2)
    assert f.fence_leftover_trim(MD, [thing(far + rail(5.3, 6.0))], fm, 'route2') == set(), 'a post with its rail beside it is a fence post wherever it stands'


def test_the_cut_keys_are_not_asked_twice():
    fm = fm_row()
    t = thing(post(15.36, 15.6))
    first = f.fence_leftover_trim(MD, [t], fm, 'route2')
    assert first and f.fence_leftover_trim(MD, [t], fm, 'route2', already=first) == set()


def test_the_importer_runs_the_leftover_cut_after_the_cull_and_before_the_scene_is_written():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert src.index('area_rules.cull(aparts') < src.index('leftover = fence_leftover_trim(') < src.index('def drop(name, c, seam=md')


def test_the_row_names_the_maps_the_rule_reached_on_the_1_3_0_files():
    """The eight maps with a fence cell that only posts (no rail, no fill) stood on in the made files of the 1.3.0 line import (25 cells)."""
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    row = json.load(open(os.path.join(root, 'a-fence-cell-with-no-rail-keeps-the-fills-fence.json'), encoding='utf-8'))
    assert row['at'] == '1.3.0'
    assert sorted(row['areas']) == ['route14', 'route18', 'route2', 'route21_north', 'route22', 'route8', 'saffron', 'vermilion']


def test_a_post_with_no_rail_beside_it_goes_wherever_it_stands_and_a_post_with_its_rail_stays():
    # fence-doubles: Route 8's six posts at z 8.75, 1 m apart, their rails taken by the cut: nothing of them stays; a row with its rail keeps its posts
    fm = fm_row()
    lone = post(5.0, 5.2) + post(6.0, 6.2) + post(7.0, 7.2)
    got = f.fence_leftover_trim(MD, [thing(lone)], fm, 'route8')
    assert len(got) == 6, got
    held = f.fence_leftover_trim(MD, [thing(lone + rail(5.2, 6.0) + rail(6.2, 7.0))], fm, 'route8')
    assert held == set(), 'posts joined by their rails stay'
    assert f.fence_leftover_trim(MD, [thing(lone)], fm, 'route17') == set(), 'route 17 keeps its fence line (the owner\'s call)'
    assert f.fence_leftover_trim(dict(MD, cave=True), [thing(lone)], fm, 'route8') == set()
