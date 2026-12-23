import json

import make_zone
import made_land
from world import bare


def test_each_place_s_walked_cells_with_nothing_drawn_under_them_are_counted_and_the_places_named(tmp_path):
    """Route 12's middle was never drawn and every check passed: they read cells, not what is drawn."""
    world = tmp_path / 'world'
    for folder in ('pieces', 'models', 'zones'):
        (world / folder).mkdir(parents=True)
    tile = made_land.path_tile(0, [], [dict(name='m', shader='FieldObjectShader', maps=[], switches={}, values={}, colors={})], 0, 1.0)
    settings = [dict(name='m', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[])]
    data, _ = make_zone.zone_glb(tile, settings, make_zone.Pictures(str(world), str(tmp_path)), 'piece', {'piece': (0, 0, 1, 1)})
    (world / 'pieces' / 'a.glb').write_bytes(data)
    row = lambda x: dict(model='pieces/a.glb', at=[x + 0.5, 0, 0.5], turn=0, scale=[1, 1, 1])
    zone = lambda name, origin, cells: (world / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, area='a', origin=origin, cells=cells)))
    zone('here', [0, 0], ['..~.#'])
    zone('there', [4, 0], ['###'])
    (world / 'models' / 'here.json').write_text(json.dumps(dict(pieces=[row(0), row(1)])))
    (world / 'models' / 'there.json').write_text(json.dumps(dict(pieces=[row(-2)])))      # the neighbour's ground reaches our third cell
    said = []
    assert bare.report(str(world), said.append) == {'here': 1}
    assert said == ['world: here: walked cells with nothing drawn under them: 1', 'world: there: walked cells with nothing drawn under them: 0',
                    'world: walked cells with nothing drawn under them: 1 in all (here 1)']
