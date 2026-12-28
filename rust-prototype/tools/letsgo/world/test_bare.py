import json
import struct

import numpy as np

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
                    'world: walked cells with nothing drawn under them: 1 in all (here 1)', 'world: land walked or not with no land drawn under it: 0 in all']
    # a run of named places counts those alone (reading every place's models cost each run a minute); a neighbour's ground still counts for them
    said = []
    assert bare.report(str(world), said.append, only={'there'}) == {}
    assert said == ['world: there: walked cells with nothing drawn under them: 0', 'world: walked cells with nothing drawn under them: 0 in all',
                    'world: land walked or not with no land drawn under it: 0 in all']


def flat(x0, z0, x1, z1):
    return np.array([[(x0, 0, z0), (x1, 0, z0), (x0, 0, z1)], [(x1, 0, z0), (x1, 0, z1), (x0, 0, z1)]], float)


def test_a_cell_drawn_beside_its_middle_is_not_bare():
    """Indigo Plateau's stairs: a riser stands at the very middle of three cells, treads on both sides of it."""
    assert bare.covered(np.concatenate([flat(0, 0, 1, 0.45), flat(0, 0.55, 1, 1)])) == {(0, 0)}
    assert bare.covered(flat(0, 0, 1, 0.1)) == set()


def test_land_that_has_only_the_water_s_sheet_under_it_is_counted(tmp_path, monkeypatch):
    """Route 12's missing land lay under its sea, so the cells over it counted as drawn. Water cells (`~`) over water are right."""
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'sea.json').write_text(json.dumps(dict(zone='sea', area='a', origin=[0, 0], cells=['..~'])))
    monkeypatch.setattr(bare, 'drawn', lambda world_, name, pieces: ({(0, 0), (1, 0), (2, 0)}, {(0, 0)}))
    said = []
    assert bare.report(str(world), said.append) == {}
    assert said[-2:] == ['world: walked cells with nothing drawn under them: 0 in all',
                         'world: land walked or not with no land drawn under it: 1 in all (sea 1)']


def test_water_is_told_from_land_by_the_material_s_shader(tmp_path):
    binary = struct.pack('<9f', 0, 0, 0, 1, 0, 0, 0, 0, 1)
    j = dict(accessors=[dict(bufferView=0, componentType=5126, type='VEC3', count=3)], bufferViews=[dict(buffer=0, byteLength=36)], nodes=[dict(mesh=0)],
             materials=[dict(name='sea_com', extras=dict(lg=dict(shader='FieldWaterShader01'))), dict(name='sand')],
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=0), material=0), dict(attributes=dict(POSITION=0), material=1)])])
    head = json.dumps(j).encode()
    head += b' ' * (-len(head) % 4)
    path = tmp_path / 'a.glb'
    path.write_bytes(struct.pack('<III', 0x46546C67, 2, 28 + len(head) + 36) + struct.pack('<II', len(head), 0x4E4F534A) + head
                     + struct.pack('<II', 36, 0x004E4942) + binary)
    every, wet = bare.triangles(str(path))
    assert len(every) == 2 and wet.tolist() == [True, False]


def test_land_is_where_let_s_go_s_own_floor_says_it_is_walked_or_not(tmp_path, monkeypatch):
    """Route 12's missing land was mostly ground no one walks: its floor kind is in the zone's file all the same. A sea or pool floor is
    water, a blank is no floor."""
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'sea.json').write_text(json.dumps(dict(zone='sea', area='a', origin=[0, 0], cells=['#.# #'],
                                                             floor_kinds={'g': 'grass', 's': 'sea', 'p': 'poolice'}, floor=['ggs p'])))
    everywhere = {(x, 0) for x in range(5)}
    monkeypatch.setattr(bare, 'drawn', lambda world_, name, pieces: (everywhere, set()))
    said = []
    bare.report(str(world), said.append)
    assert said[-1] == 'world: land walked or not with no land drawn under it: 2 in all (sea 2)'
    # a floor nothing is drawn under at all (under a room's wall) is not under water
    monkeypatch.setattr(bare, 'drawn', lambda world_, name, pieces: (everywhere - {(0, 0)}, set()))
    said.clear()
    bare.report(str(world), said.append)
    assert said[-1] == 'world: land walked or not with no land drawn under it: 1 in all (sea 1)'
    monkeypatch.setattr(bare, 'drawn', lambda world_, name, pieces: (everywhere, set()))
    said.clear()
    bare.report(str(world), said.append)
    assert said[-1] == 'world: land walked or not with no land drawn under it: 2 in all (sea 2)'


def test_outdoors_a_floor_no_one_walks_with_nothing_drawn_under_it_is_missing_land(tmp_path, monkeypatch):
    """Route 12's missing middle had no water under most of its ground either: no line named it. Indoors a floor runs on under the walls
    and is not drawn, so there only water counts."""
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    for name, kind in (('out', 'route'), ('in', 'room')):
        (world / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, area=name, kind=kind, origin=[0, 0], cells=['##'],
                                                                        floor_kinds={'g': 'grass'}, floor=['gg'])))
    monkeypatch.setattr(bare, 'drawn', lambda world_, name, pieces: ({(0, 0)}, {(0, 0)}))
    said = []
    bare.report(str(world), said.append)
    assert said[-1] == 'world: land walked or not with no land drawn under it: 1 in all (out 1)'



def test_the_land_line_names_a_zone_fire_red_does_not_use_apart_and_does_not_count_it(tmp_path, monkeypatch):
    """Let's Go's GO Park pens hold no place of FireRed's: the game leaves them out, so nothing there is ever seen (as the refusals' line says it)."""
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'layers').mkdir()
    for name in ('town', 'pen'):
        (world / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, area=name, kind='town', origin=[0, 0], cells=['.#'],
                                                                        floor_kinds={'g': 'grass'}, floor=['gg'])))
    (world / 'layers' / 'town.json').write_text('{}')
    monkeypatch.setattr(bare, 'drawn', lambda world_, name, pieces: ({(0, 0)}, {(0, 0)}))
    said = []
    bare.report(str(world), said.append)
    assert said[-1] == "world: land walked or not with no land drawn under it: 1 in all (town 1); and in zones no place of FireRed's holds: 1 (pen)"
    monkeypatch.setattr(bare, 'drawn', lambda world_, name, pieces: (set(), set()))      # nothing is made of the pen: no walked cell of it counts
    said.clear()
    bare.report(str(world), said.append)
    assert said[-2] == 'world: walked cells with nothing drawn under them: 1 in all (town 1)'


def test_a_walk_rock_walls_in_on_every_side_is_rock_and_owes_no_floor(tmp_path):
    """Mt. Ember's summit path: FireRed lets two cells inside a cliff be walked that nothing comes to; they are drawn as the cliff."""
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    zone = lambda cells: dict(zone='cave', area='a', origin=[0, 0], kind='cave', cells=cells, walls=['r' * len(row) for row in cells])
    (world / 'zones' / 'cave.json').write_text(json.dumps(zone(['####', '#..#', '####'])))
    assert bare.report(str(world), [].append) == {}
    (world / 'zones' / 'cave.json').write_text(json.dumps(zone(['####', '#..~', '####'])))      # a walk that reaches water is walked
    assert bare.report(str(world), [].append) == {'cave': 3}


def test_a_waterfall_s_flight_is_water_and_owes_no_land():
    """Icefall Cave: 35 cells of the fall one climbs were counted as land with nothing under them."""
    zone = dict(cells=['...'], floor=['aag'], floor_kinds={'a': 'waterfall', 'g': 'grass'})
    assert bare.floored(zone) == {(2, 0)}


def test_a_flight_s_steep_face_is_drawn_under_its_cell(tmp_path, monkeypatch):
    """Mt. Ember's flight of 2.17 cells a cell: Let's Go draws it with faces steeper than 60 degrees, and its six cells were counted bare."""
    world = tmp_path / 'world'
    for folder in ('models', 'zones'):
        (world / folder).mkdir(parents=True)
    (world / 'models' / 'here.glb').write_bytes(b'')
    steep = np.array([[(0, 0, 0), (1, 0, 0), (0, 2.2, 1)], [(1, 0, 0), (1, 2.2, 1), (0, 2.2, 1)]], float)
    monkeypatch.setattr(bare, 'triangles', lambda path: (steep, np.zeros(2, bool)))
    zone = dict(zone='here', area='a', origin=[0, 0], kind='route', cells=['.'], floor=['x'], floor_kinds={'x': 'stairs'})
    (world / 'zones' / 'here.json').write_text(json.dumps(zone))
    assert bare.report(str(world), [].append) == {}
    (world / 'zones' / 'here.json').write_text(json.dumps(dict(zone, floor_kinds={'x': 'grass'})))      # flat ground owes a flat face
    said = []
    assert bare.report(str(world), said.append) == {'here': 1}
