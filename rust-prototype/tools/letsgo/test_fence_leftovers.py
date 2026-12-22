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


def test_the_row_names_the_maps_the_rule_reached_on_the_1_3_0_files():
    """The eight maps with a fence cell that only posts (no rail, no fill) stood on in the made files of the 1.3.0 line import (25 cells)."""
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    row = json.load(open(os.path.join(root, 'a-fence-cell-with-no-rail-keeps-the-fills-fence.json'), encoding='utf-8'))
    assert row['at'] == '1.3.0'
    assert sorted(row['areas']) == ['route14', 'route18', 'route2', 'route21_north', 'route22', 'route8', 'saffron', 'vermilion']

