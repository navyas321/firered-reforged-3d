"""What the layers ask to be made in a cell (D-1528's stand, a cut tree, a PC): one rule, no Let's Go data."""
import json
import struct

import make_zone
import stand
from test_make_zone import folder, part, read


def room():
    """A floor and, 0.6 cells up over cell (2, 1), a table top of another material."""
    data = b''
    for x, y, z, u, v in ((0, 0, 0, 0, 0), (400, 0, 0, 1, 0), (0, 0, 400, 0, 1), (200, 60, 100, 0.2, 0.3), (300, 60, 100, 0.4, 0.3),
                          (200, 60, 200, 0.2, 0.5)):
        data += struct.pack('<5f', x, y, z, u, v)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    material = lambda name: dict(name=name, shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})
    model = dict(textures=['wood'], materials=[material('floor'), material('table')], groups=[dict(bone=0, mesh=0)], bones=[part()],
                 meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2]), dict(material=1, faces=[3, 4, 5])], attrs=attrs, data=data)])
    settings = [dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='wood', sampler={})])
                for n in ('floor', 'table')]
    return model, settings


def test_the_surface_under_a_point_is_the_highest_flat_face():
    model, _ = room()
    material, uv, height = stand.surface(make_zone.triangles(model, (0, 0)), 2.25, 1.25)
    assert material == 1 and abs(height - 0.6) < 1e-6 and [round(v, 3) for v in uv] == [0.2, 0.3, 0.4, 0.5]
    assert stand.surface(make_zone.triangles(model, (0, 0)), 0.5, 0.5) is None      # the floor alone is no table


def test_the_stand_the_layers_ask_for_is_made_beside_the_table_in_its_wood(tmp_path, monkeypatch):
    model, settings = room()
    tex = folder(tmp_path / 'tex', wood=(120, 80, 40, 255))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, tex))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'layers').mkdir()
    (world / 'zones' / 'lab.json').write_text(json.dumps(dict(origin=[0, 0], width=4, height=4, source=dict(room='made/up'))))
    (world / 'layers' / 'lab.json').write_text(json.dumps(dict(stands=[[3, 1], [0, 3]], trees=[], pc=None)))
    said = []
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append) == ['lab']
    (piece,) = json.loads((world / 'models' / 'lab.json').read_text())['pieces']
    assert piece['at'] == [3.5, 0, 1.5]
    j, rows = read((world / piece['model']).read_bytes())
    (primitive,) = j['meshes'][0]['primitives']
    assert j['materials'][primitive['material']]['name'] == 'table'
    points = rows(primitive['attributes']['POSITION'])
    assert max(p[1] for p in points) == struct.unpack('<f', struct.pack('<f', 0.6))[0] and min(p[1] for p in points) == 0
    assert max(abs(p[0]) for p in points) == 0.25
    assert all(0.2 - 1e-6 <= u <= 0.4 + 1e-6 and 0.3 - 1e-6 <= v <= 0.5 + 1e-6 for u, v in rows(primitive['attributes']['TEXCOORD_0']))
    assert any('[0, 3]' in line for line in said)      # nothing beside it: said, not made


def thing(width, bones):
    """A model of one flat part per bone name, each `width` cells across."""
    data = b''
    for x, z in ((0, 0), (width, 0), (0, 1)):
        data += struct.pack('<5f', x * 100, 50, z * 100, 0, 0)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    material = dict(name='m', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})
    model = dict(textures=['wood'], materials=[material], bones=[dict(part(), name=n) for n in bones],
                 groups=[dict(bone=k, mesh=0) for k in range(len(bones))], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='m', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='wood', sampler={})])]
    return model, settings


def test_a_cut_tree_and_a_pc_are_lets_go_s_own_on_the_cell_s_floor_shrunk_to_it(tmp_path, monkeypatch):
    models = {'iaigiri_tree01.gfbmdl': thing(1, ['tree']), 'pc_machine.gfbmdl': thing(4, ['com_pc_display_01', 'ball_01', 'box'])}
    tex = folder(tmp_path / 'tex', wood=(120, 80, 40, 255))
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (models.get, tex))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'layers').mkdir()
    heights = [[0, 0], [50, 0]]
    (world / 'zones' / 'center.json').write_text(json.dumps(dict(origin=[0, 0], width=2, height=2, heights=heights)))
    (world / 'layers' / 'center.json').write_text(json.dumps(dict(trees=[[1, 0]], pc=dict(cell=[0, 1], **{'from': [0, 2]}))))
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=lambda line: None) == ['center']
    tree, pc = json.loads((world / 'models' / 'center.json').read_text())['pieces']
    assert (tree['at'], tree['scale']) == ([1.5, 0, 0.5], [1, 1, 1])
    assert (pc['at'], pc['scale']) == ([0.5, 0.5, 1.5], [0.25, 0.25, 0.25])
    j, _ = read((world / pc['model']).read_bytes())
    assert [n['name'] for n in j['nodes']] == ['com_pc_display_01']      # not the healing balls, not the wall


def test_a_way_lets_go_has_no_door_for_gets_its_own_door_in_the_wall_north_of_the_cell(tmp_path, monkeypatch):
    models = {'town008_door03.gfbmdl': thing(1, ['door'])}
    tex = folder(tmp_path / 'tex', wood=(120, 80, 40, 255))
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (models.get, tex))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'layers').mkdir()
    (world / 'zones' / 'hall.json').write_text(json.dumps(dict(origin=[0, 0], width=3, height=3, heights=[[0] * 3] * 3)))
    (world / 'layers' / 'hall.json').write_text(json.dumps(dict(doors_made=[dict(cell=[2, 1], to='attic', event='warp:2,1')])))
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=lambda line: None) == ['hall']
    (door,) = json.loads((world / 'models' / 'hall.json').read_text())['pieces']
    assert (door['at'], door['turn'], door['scale']) == ([2.5, 0.0, 1], 0, [1, 1, 1])


def test_a_blocked_cell_gets_lets_go_s_own_of_what_it_names_also_for_the_zone_s_second_place(tmp_path, monkeypatch):
    models = {'kairiki_rock.gfbmdl': thing(1, ['rock'])}
    tex = folder(tmp_path / 'tex', wood=(120, 80, 40, 255))
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (models.get, tex))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'layers').mkdir()
    (world / 'zones' / 'road.json').write_text(json.dumps(dict(origin=[0, 0], width=3, height=3, heights=[[0] * 3] * 3)))
    (world / 'layers' / 'road.json').write_text(json.dumps(dict(blocked=[dict(cell=[0, 1], what='boulder')],
                                                             also=[dict(blocked=[dict(cell=[2, 1], what='boulder')])])))
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=lambda line: None) == ['road']
    pieces = json.loads((world / 'models' / 'road.json').read_text())['pieces']
    assert [p['at'] for p in pieces] == [[0.5, 0.0, 1.5], [2.5, 0.0, 1.5]]
