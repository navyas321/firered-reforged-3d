"""BUG-d0ba3668 (rope fences on Diglett's Cave walls), BUG-29bccbe5 (a leaf bush on a rock), BUG-d497c68c (tan lumps): a cave's fills held outdoor pieces
(Route 2's fence and tree, Route 10's tan-topped rock). A cave's fill takes cave pieces only: its own model's rock, else the made rock mass."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

import area_rules          # noqa: E402
import game_data           # noqa: E402

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def thing(kind):
    tri = ((-0.4, 0.0, -0.4), (0.4, 0.8, 0.0), (0.0, 0.8, 0.4))
    part = dict(kind=kind, key=(0, 0), group=0, first=0, centre=(0.0, 0.0), bbox=(-0.4, 0.4, -0.4, 0.4), tris=[('x', tri)], low=0.0, path='x')
    return dict(kind=kind, parts=[part], centre=(0.0, 0.0), bbox=part['bbox'], low=0.0)


def test_no_outdoor_mesh_stands_in_any_caves_fills():
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        world = json.load(f)['maps']
    models = [(name, [thing(k) for k in ('tree', 'fence', 'rock')]) for name in ('cave', 'road')]
    rocks = [(name, [thing('rock')['parts'][0]]) for name in ('cave', 'road')]
    asked = []
    more = lambda: asked.append(1) or (models, rocks)
    caves = 0
    for fm in (world.values() if isinstance(world, dict) else world):
        if fm.get('map_type') != 'MAP_TYPE_UNDERGROUND':
            continue
        caves += 1
        things, stones, late = area_rules.cave_donors(True, models, rocks, {'cave'}, more)
        cover = [[0.0] * len(fm['tiles'][0]) for _ in fm['tiles']]
        out = area_rules.cave_fill_left(True, area_rules.fill(dict(fm, own_models={'cave'}), cover, things, stones, more=late))
        assert not [f for f in out if f['source'] and f['source']['model'] == 'road'], fm['id']
        assert not [f for f in out if not f['source'] and f['kind'] != 'rock'], (fm['id'], 'a cell no cave piece takes is the made rock mass')
    assert caves > 60 and not asked, (caves, len(asked))


def test_outdoors_every_models_things_are_asked_as_before():
    a, b, m = [('own', [])], [('other', [])], object()
    assert area_rules.cave_donors(False, a, b, {'own'}, m) == (a, b, m)
    left = [dict(kind='fence', source=None)]
    assert area_rules.cave_fill_left(False, left) == [dict(kind='fence', source=None)]


def test_the_importer_hands_the_fills_the_caves_own_pieces():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    give = src.index('area_rules.cave_donors(cave, things_by_model, rocks_by_model, mine, rest_of_the_area)')
    assert give < src.index("heights['fill'] = area_rules.cave_fill_left(cave, area_rules.fill(") and give < src.index('lows = None if firered else area_rules.LowFills(')
