"""BUG-18d92d0a parts 4 and 5: water that goes on across a border is one body; a body on high ground has one level. Run: python -I -m pytest -q test_one_level_per_body.py"""
import json
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as field  # noqa: E402
import test_wet_rules as helpers  # noqa: E402
import wet_rules  # noqa: E402


def world(out, specs):
    """specs: {map: (rows, connections, water level, record, ground)}: a map of one row of tiles, its water scene at `level`, its height file."""
    maps, manifest = {}, {}
    for mid, (rows, conns, level, record, ground) in specs.items():
        maps[mid] = dict(id=mid, tiles=rows, connections=conns)
        folder = os.path.join(out, 'w_' + mid)
        os.makedirs(folder)
        scene = helpers.water_scene(folder, [x for x, ch in enumerate(rows[0]) if ch == 'W'], level, name=mid + '_0.glb')
        os.replace(scene, os.path.join(out, mid + '_0.glb'))
        manifest[mid] = dict(scenes=[dict(path='letsgo/%s_0.glb' % mid)])
        n = len(rows[0])
        json.dump(dict(res=1, width=n, height=1, grid=[[ground] * (n + 2)], **record), open(os.path.join(out, mid + '_height.json'), 'w'))
    return maps, manifest


def level_of(out, mid):
    return sorted({round(v[1], 3) for t in wet_rules._body_triangles(os.path.join(out, mid + '_0.glb')) for v in t})


def test_a_plateau_pool_held_at_the_datum_and_a_lake_a_hair_off_take_the_lowest_lake_of_their_body():
    out = tempfile.mkdtemp()
    maps, manifest = world(out, {
        'four': (['.W'], [dict(direction='right', map='ceru', offset=0)], -0.5, dict(sea_level=-0.5), 8.74),
        'ceru': (['W.'], [dict(direction='left', map='four', offset=0), dict(direction='right', map='tf', offset=0)], 8.378, dict(lake_levels=[8.378]), 8.3),
        'tf': (['.W'], [dict(direction='left', map='ceru', offset=0)], 8.453, dict(lake_levels=[8.392, 8.453]), 8.3),
    })
    maps['ceru']['tiles'] = ['W.W']
    maps['tf']['tiles'] = ['W.']
    maps['ceru']['connections'] = [dict(direction='left', map='four', offset=0), dict(direction='right', map='tf', offset=0)]
    out_log = []
    field.one_level_per_body(out, manifest, maps, log=out_log.append)
    assert level_of(out, 'four') == [8.378], "Route 4's pool, held at the datum under 8.7 of ground, stands with its body"
    assert level_of(out, 'ceru') == [8.378]
    heights = json.load(open(os.path.join(out, 'four_height.json')))
    assert 'sea_level' not in heights and heights['lake_levels'] == [8.378]
    assert out_log and 'four' in out_log[0]


def test_a_body_that_is_the_sea_is_not_moved():
    out = tempfile.mkdtemp()
    maps, manifest = world(out, {
        'a': (['.W'], [dict(direction='right', map='b', offset=0)], -0.5, dict(sea_level=-0.5), -1.2),
        'b': (['W.'], [dict(direction='left', map='a', offset=0)], -0.5, dict(sea_level=-0.5), -0.9),
    })
    field.one_level_per_body(out, manifest, maps, log=lambda m: None)
    assert level_of(out, 'a') == [-0.5] and level_of(out, 'b') == [-0.5]
    assert 'lake_levels' not in json.load(open(os.path.join(out, 'a_height.json')))


def test_the_setup_row_names_route_4_and_route_24_only():
    """Measured (no import): `water_bodies` and `body_moves` run over the height files of the 1.1.0 made files: of the 15 bodies of two maps or more only the
    Cerulean one moves, Route 4 (-0.5 to 8.378) and Route 24 (8.392 and 8.453 to 8.378); Cerulean already stands at 8.378."""
    row = os.path.join(HERE, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'water-on-a-plateau-has-one-level-across-the-maps-it-runs-through.json')
    assert sorted(json.load(open(row, encoding='utf-8'))['areas']) == ['route24', 'route4']
