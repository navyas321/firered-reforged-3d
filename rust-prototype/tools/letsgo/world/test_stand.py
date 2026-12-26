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
    # (0, 3) has nothing beside it to copy: it gets a low stone block, a thing is never left on the floor
    piece, block = json.loads((world / 'models' / 'lab.json').read_text())['pieces']
    assert block['at'] == [0.5, 0.0, 3.5] and block['model'] != piece['model']
    assert piece['at'] == [3.5, 0, 1.5]
    j, rows = read((world / piece['model']).read_bytes())
    (primitive,) = j['meshes'][0]['primitives']
    assert j['materials'][primitive['material']]['name'] == 'table'
    points = rows(primitive['attributes']['POSITION'])
    assert max(p[1] for p in points) == struct.unpack('<f', struct.pack('<f', 0.6))[0] and min(p[1] for p in points) == 0
    assert max(abs(p[0]) for p in points) == 0.25
    assert all(0.2 - 1e-6 <= u <= 0.4 + 1e-6 and 0.3 - 1e-6 <= v <= 0.5 + 1e-6 for u, v in rows(primitive['attributes']['TEXCOORD_0']))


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


def test_a_pc_is_the_computer_of_a_room_of_let_s_go_s_and_a_tree_row_stands_nothing(tmp_path, monkeypatch):
    # `trees` are cut tree OBJECTS the game stands itself (world_layer.rs more_trees): a piece of the maker's would stay after CUT
    models = {'iaigiri_tree01.gfbmdl': thing(1, ['tree'])}
    model, settings = thing(2, ['pc01_1', 'bm_desk02_1', 'bm_bed01'])
    tex = folder(tmp_path / 'tex', wood=(120, 80, 40, 255))
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (models.get, tex))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, tex))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'layers').mkdir()
    heights = [[0, 0], [50, 0]]
    (world / 'zones' / 'center.json').write_text(json.dumps(dict(origin=[0, 0], width=2, height=2, heights=heights)))
    (world / 'zones' / 'r025r0101.json').write_text(json.dumps(dict(origin=[0, 0], width=1, height=1, source=dict(room='a/house'))))
    (world / 'layers' / 'center.json').write_text(json.dumps(dict(trees=[[1, 0]], pc=dict(cell=[0, 1], **{'from': [0, 2]}))))
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=lambda line: None) == ['center', 'r025r0101']
    pieces = {zone: json.loads((world / 'models' / (zone + '.json')).read_text())['pieces'] for zone in ('center', 'r025r0101') if (world / 'models' / (zone + '.json')).is_file()}
    (pc,) = pieces['center']
    assert (pc['at'], pc['scale']) == ([1.0, 0.5, 1.5], [1, 1, 1])
    j, _ = read((world / pc['model']).read_bytes())
    assert [n['name'] for n in j['nodes']] == ['pc01_1', 'bm_desk02_1']      # not the bed beside them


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


def test_each_cell_s_highest_solid_point_leaves_out_walked_ground_water_and_grass():
    """D-1561: the camera never stands inside a solid piece: the zone's file says how high each cell is solid."""
    cells, heights = ['.#.', '...'], [[0, 0, 0], [50, 0, 0]]
    quad = lambda x, z, y, shader: (shader, [(x + 0.1, y, z + 0.1), (x + 0.9, y, z + 0.1), (x + 0.5, y, z + 0.9)])
    triangles = [
        quad(1, 0, 2.5, 'FieldTreeShader04'),                    # a crown on its shut cell
        quad(0, 0, 0.0, 'FieldGroundShader01'),                  # walked ground: not solid
        quad(0, 0, 0.0, 'FieldCliffShader01'),                   # nothing above the floor
        quad(2, 0, 1.7, 'FieldTreeShader04'),                    # a crown over a walked cell counts for it
        quad(2, 1, 3.0, 'FieldWaterShader01'), quad(2, 1, 3.0, 'FieldGrassShader02'),
        quad(0, 1, 0.55, 'FieldObjectShader'),                   # within a tenth of its raised floor
        quad(1, 1, 8.0, 'FieldForestShadowShader'),              # BUG-e16e9cc9: the forest's sheet of shade is light, no thing
        ('FieldCliffShader01', [(1.3, 0.0, 1.5), (1.7, 0.0, 1.5), (1.5, 1.4, 1.5)]),      # a face standing on edge
    ]
    assert stand.solids(cells, heights, triangles) == [[1, 0, 250], [2, 0, 170], [1, 1, 140]]


def test_a_shut_cell_s_raised_ground_is_solid_at_its_top():
    cells, heights = ['.#'], [[0, 200]]
    top = [('FieldGroundShader01', [(1.1, 2.0, 0.1), (1.9, 2.0, 0.1), (1.5, 2.0, 0.9)])]
    assert stand.solids(cells, heights, top) == [[1, 0, 200]]


def test_a_thing_stands_on_a_placed_piece_as_on_the_model_s_own_part():
    """A gem on its placed stone, a ball on a placed table: drawn on the floor inside them, the model itself having no face there."""
    slab = lambda x, y: ('stone', [[(x, y, 1.0), (x + 1, y, 1.0), (x, y, 2.0)], [(x + 1, y, 1.0), (x + 1, y, 2.0), (x, y, 2.0)]])
    cells = ['...', '.#.', '...']
    parts = [slab(1, 0.8), slab(0, 0.5)]
    assert stand.raised([], parts, {(1, 1), (0, 1)}, cells, None) == [[1, 1, 80]], 'the shut cell a layer names; (0, 1) is walked'
    assert stand.raised([[1, 1, 90], [2, 2, 40]], parts, {(1, 1)}, cells, None) == [[1, 1, 90], [2, 2, 40]], 'the highest of the two'
    assert stand.raised([[1, 1, 30]], parts, set(), cells, None) == [[1, 1, 30]]
