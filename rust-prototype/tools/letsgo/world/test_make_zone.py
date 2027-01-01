"""One zone's model on a made-up area of two zones: no Let's Go data."""
import io
import glob
import os
import sys
import re
import json
from pathlib import Path
import math
import struct
import shutil

import numpy as np
import pytest
from PIL import Image

import make_materials
import made_buildings
import gf2glb
import made_ground
import made_water
import make_zone
import made_land
import made_gates
import made_ice
import made_tiled
from door_motion_made import clip as door_clip, fixed_trans, rot_track, trans_track
from test_material_anim import build, clip, track
from test_make_materials import Table, flatbuffer


def png(colour):
    out = io.BytesIO()
    Image.new('RGBA', (4, 4), colour).save(out, 'PNG')
    return out.getvalue()


def folder(path, **pictures):
    path.mkdir(exist_ok=True)
    for name, colour in pictures.items():
        (path / (name + '.png')).write_bytes(png(colour))
    return str(path)


def mesh(*triangles):
    """A mesh of gfbmdl.load's form: positions (kind 0, floats) and first uv (kind 3, floats), one material."""
    data, faces = b'', []
    for tri in triangles:
        for x, z in tri:
            faces.append(len(faces))
            data += struct.pack('<3f2f', x, 0.0, z, 0.25, 0.75)
    return dict(polys=[dict(material=0, faces=faces)], attrs=[dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)], data=data)


def part(trans=(0, 0, 0)):
    return dict(name='part', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=trans)


def made_up():
    """Two zones side by side, 4 x 4 cells each: A at cell 0, B at cell 4. One triangle in each, one past the walls nearest A."""
    inside_a = ((100, 100), (200, 100), (100, 200))
    inside_b = ((500, 100), (600, 100), (500, 200))
    beyond_a = ((-900, 100), (-800, 100), (-900, 200))
    model = dict(textures=['brick', 'gone'], materials=[dict(name='wall', shader='FieldObjectShader', maps=[('Texture01', 0), ('NormalMap', 1)], switches={}, values={'LightSetNo': 2.0}, colors={})], groups=[dict(bone=0, mesh=0)], meshes=[mesh(inside_a, inside_b, beyond_a)], bones=[part()])
    settings = [dict(name='wall', shader='FieldObjectShader', switches={}, values={'LightSetNo': 2.0}, colors={}, render={},
                     maps=[dict(slot='Texture01', picture='brick', sampler={'1': 1}), dict(slot='NormalMap', picture='gone', sampler={})])]
    return model, settings, {'A': (0, 0, 4, 4), 'B': (4, 0, 4, 4)}


def read(data):
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(data[20:20 + n])
    binary = data[28 + n:]

    def rows(i):
        a = j['accessors'][i]
        v = j['bufferViews'][a['bufferView']]
        width = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]
        flat = struct.unpack_from('<%d%s' % (a['count'] * width, 'f' if a['componentType'] == 5126 else 'I'), binary, v['byteOffset'])
        return [flat[k:k + width] for k in range(0, len(flat), width)]
    return j, rows


def test_a_zone_takes_its_own_triangles_in_its_own_cells(tmp_path):
    model, settings, boxes = made_up()
    pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', brick=(200, 80, 40, 255)))
    of_a, missing = make_zone.zone_glb(model, settings, pictures, 'A', boxes)
    of_b, _ = make_zone.zone_glb(model, settings, pictures, 'B', boxes)
    j, rows = read(of_a)
    prim, = j['meshes'][0]['primitives']
    assert len(rows(prim['indices'])) == 6                       # its own and the one past the walls nearest it
    assert rows(prim['attributes']['POSITION'])[0] == (1.0, 0.0, 1.0)
    k, rows_b = read(of_b)
    assert rows_b(k['meshes'][0]['primitives'][0]['attributes']['POSITION'])[0] == (1.0, 0.0, 1.0)      # in B's own cells
    assert len(rows_b(k['meshes'][0]['primitives'][0]['indices'])) == 3
    assert missing == ['gone']
    extras = j['materials'][0]['extras']['lg_world']
    assert extras['values'] == {'LightSetNo': 2.0}
    assert [(m['slot'], m['texture']) for m in extras['maps']] == [('Texture01', 0), ('NormalMap', -1)]
    assert j['samplers'][j['textures'][0]['sampler']]['wrapS'] == 33071
    # one picture file for both zones, named by the model from its own folder
    assert j['images'][0]['uri'] == k['images'][0]['uri'] and j['images'][0]['uri'].startswith('../pictures/')
    assert len(list((tmp_path / 'pictures').iterdir())) == 1
    assert make_zone.zone_glb(model, settings, pictures, 'A', boxes)[0] == of_a


def test_a_part_that_is_moved_moves_its_vertices():
    assert make_zone.placed([dict(parent=-1, scale=(2, 1, 1), rot=(0, 0, 0), trans=(0, 0, 100)), ], 0, (50, 0, 0)) == (100, 0, 100)


def test_every_zone_is_made_and_a_finished_one_is_not_made_again(tmp_path, monkeypatch):
    model, settings, boxes = made_up()
    reads = []
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: reads.append(source) or (model, settings, folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    (tmp_path / 'zones').mkdir()
    for name, box in boxes.items():
        zone = dict(origin=list(box[:2]), width=box[2], height=box[3], source=dict(pack='made/up'))
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(zone))
    (tmp_path / 'zones' / 'added.json').write_text(json.dumps(dict(origin=[0, 0], width=1, height=1)))      # an added zone: no source
    world = str(tmp_path)
    assert make_zone.make_world('no romfs', world, world, log=lambda line: None) == ['A', 'B']
    assert len(reads) == 1                                       # one source, read once for both its zones
    assert make_zone.make_world('no romfs', world, world, log=lambda line: None) == [] and len(reads) == 1
    worn = next((tmp_path / 'pictures').iterdir())
    worn.unlink()                                                # a picture gone: the zones that wear it are made again
    assert make_zone.make_world('no romfs', world, world, log=lambda line: None) == ['A', 'B'] and worn.is_file()


def draws(tmp_path, shader, maps, values=None, switches=None, up=1.0, red=0, colors=None, alpha=None):
    """One triangle of one material of `shader`, its normal's y `up` and its vertex colour's red `red`, made into a zone."""
    names = [name for _, name in maps]
    data = b''
    for x, z in ((100, 100), (200, 100), (100, 200)):
        data += struct.pack('<3f3f2f4B', x, 0.0, z, 0.0, up, (1 - up * up) ** 0.5, 0.25, 0.75, red, 255, 255, 255)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=7, fmt=3, count=4)]
    source = dict(name='m', shader=shader, maps=[(slot, k) for k, (slot, _) in enumerate(maps)], switches=switches or {}, values=values or {}, colors=colors or {})
    model = dict(textures=names, materials=[source], groups=[dict(bone=0, mesh=0)], bones=[part()],
                 meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='m', shader=shader, switches=switches or {}, values=values or {}, colors=colors or {}, render={},
                     maps=[dict(slot=slot, picture=name, sampler={}) for slot, name in maps])]
    pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', **{name: (10 * k + 10, 90, 40, 255) for k, name in enumerate(names)}))
    for name in names if alpha else ():
        card = Image.new('RGBA', (8, 8), (90, 90, 80, 255))
        card.putalpha(Image.frombytes('L', (8, 8), bytes(alpha)))
        card.save(tmp_path / 'tex' / (name + '.png'))
    j, rows = read(make_zone.zone_glb(model, settings, pictures, 'A', {'A': (0, 0, 4, 4)})[0])
    return j, rows


def first_picture(j, material):
    return j['images'][j['textures'][material['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]['name']


def test_the_ground_is_grass_with_its_soil_over_it_by_the_vertex_weight(tmp_path):
    maps = [('GrassTex01', 'grass'), ('GroundTex01', 'soil')]
    j, rows = draws(tmp_path, 'FieldGroundShader01', maps, red=255)
    under, over = j['meshes'][0]['primitives']
    mats = j['materials']
    assert [first_picture(j, mats[p['material']]) for p in (under, over)] == ['grass', 'soil']
    assert mats[over['material']]['alphaMode'] == 'BLEND' and rows(over['attributes']['COLOR_0'])[0][3] == 1.0
    assert rows(over['attributes']['POSITION'])[0][1] > rows(under['attributes']['POSITION'])[0][1]
    assert mats[under['material']]['extras']['lg']['tex'][0] >= 0
    assert len(draws(tmp_path, 'FieldGroundShader01', maps, red=0)[0]['meshes'][0]['primitives']) == 1


def test_a_cliff_wears_its_side_picture_on_a_side_and_the_ground_on_top(tmp_path):
    maps = [('GroundTex01', 'top'), ('CliffTex01', 'side')]
    side, _ = draws(tmp_path, 'FieldCliffShader01', maps, up=0.0)
    top, _ = draws(tmp_path, 'FieldCliffShader01', maps, up=1.0)
    assert [first_picture(j, j['materials'][0]) for j in (side, top)] == ['side', 'top']


def test_cull_mode_two_is_both_sides_and_a_cut_out_is_a_mask(tmp_path):
    j, _ = draws(tmp_path, 'FieldObjectShader', [('Texture01', 'a')], values={'CullMode': 2.0})
    assert j['materials'][0]['doubleSided'] and 'alphaMode' not in j['materials'][0]
    j, _ = draws(tmp_path, 'FieldObjectShader', [('Texture01', 'a')], values={'DiscardValuie': 0.3}, switches={'DiscardEnable': True})
    # the file's discard value is kept; the cut is written at the height the game draws it (0.35 at the least): one answer
    assert (j['materials'][0]['alphaMode'], j['materials'][0]['alphaCutoff']) == ('MASK', 0.35) and j['materials'][0]['extras']['lg']['discard'] == 0.3
    assert not draws(tmp_path, 'FieldObjectShader', [('Texture01', 'a')])[0]['materials'][0]['doubleSided']


def test_a_trees_light_ramp_is_read_clamped(tmp_path):
    j, _ = draws(tmp_path, 'FieldTreeShader02', [('Texture01', 'leaf'), ('Texture02', 'colour'), ('lightToonTable', 'ramp')])
    lg = j['materials'][0]['extras']['lg']
    assert j['samplers'][j['textures'][lg['tex'][4]]['sampler']]['wrapS'] == 33071


def test_a_normal_map_switched_on_is_the_materials_and_a_shadow_switched_off_is_said(tmp_path):
    maps = [('Texture01', 'a'), ('NormalMap', 'n')]
    j, _ = draws(tmp_path, 'FieldObjectShader', maps, switches={'NormalMap': True, 'CastShadow': False, 'ReceiveShadow': True})
    m = j['materials'][0]
    normal = j['images'][j['textures'][m['normalTexture']['index']]['source']]
    assert normal['name'] == 'n'
    assert m['extras']['lg']['no_cast'] == 1 and 'no_receive' not in m['extras']['lg']
    k, _ = draws(tmp_path, 'FieldObjectShader', maps, switches={'ReceiveShadow': False})
    assert 'normalTexture' not in k['materials'][0] and k['materials'][0]['extras']['lg']['no_receive'] == 1 and 'no_cast' not in k['materials'][0]['extras']['lg']


def test_an_object_a_spot_names_is_one_piece_placed_for_each_spot(tmp_path, monkeypatch):
    attrs = [dict(type=0, fmt=0, count=3)]
    data = struct.pack('<9f', 0, 0, 0, 100, 0, 0, 0, 0, 100)
    model = dict(textures=['wood'], materials=[dict(name='s', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='s', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='wood', sampler={})])]
    asked = []
    tex = folder(tmp_path / 'tex', wood=(90, 60, 30, 255))
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: asked.append(name) or ((model, settings) if name == 'sign' else None), tex))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    spot = lambda n, model, **more: dict(id='A:object:%d' % n, kind='object', cell=[1, 1], at=[n, 0, 1], model=model, **more)
    zone = dict(origin=[0, 0], width=4, height=4, spots=[spot(0, 'sign', turn=90, scale=[2, 2, 2]), spot(1, 'sign'), spot(2, 'gone'), dict(id='A:person:0', kind='person')])
    (world / 'zones' / 'A.json').write_text(json.dumps(zone))
    said = []
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append) == ['A']
    placed = json.loads((world / 'models' / 'A.json').read_text())['pieces']
    assert [(p['at'], p['turn'], p['scale']) for p in placed] == [([0, 0, 1], 90, [2, 2, 2]), ([1, 0, 1], 0, [1, 1, 1])]
    assert placed[0]['model'] == placed[1]['model'] and asked == ['sign', 'gone'] and [p.name for p in (world / 'pieces').iterdir()] == [placed[0]['model'][7:]]
    j, rows = read((world / placed[0]['model']).read_bytes())
    assert sorted(rows(j['meshes'][0]['primitives'][0]['attributes']['POSITION'])) == [(0, 0, 0), (0, 0, 1), (1, 0, 0)]
    assert any('gone' in line for line in said)
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append) == []
    zone['spots'] = zone['spots'][:1]      # the zone file changed: made again
    (world / 'zones' / 'A.json').write_text(json.dumps(zone))
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append) == ['A']
    assert len(json.loads((world / 'models' / 'A.json').read_text())['pieces']) == 1


def test_a_zone_that_cannot_be_made_is_named_and_the_others_are_made(tmp_path, monkeypatch):
    model, settings, boxes = made_up()

    def read_source(romfs, source, work):
        if source['pack'] == 'gone/gone':
            raise FileNotFoundError('no such pack')
        return model, settings, folder(tmp_path / 'tex', brick=(1, 2, 3, 255))

    monkeypatch.setattr(make_zone, 'read_source', read_source)
    (tmp_path / 'zones').mkdir()
    for name, source in (('A', 'made/up'), ('X', 'gone/gone')):
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(origin=[0, 0], width=4, height=4, source=dict(pack=source))))
    said = []
    assert make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=said.append) == ['A']
    assert any(line == 'world: X refused: FileNotFoundError: no such pack' for line in said)


def test_a_room_s_moving_materials_lie_beside_its_model_as_the_game_reads_them(tmp_path, monkeypatch):
    model, settings, boxes = made_up()
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    moves = track('Tex01_Translate_U', 3, [0.0, 1.0], [0, 99])
    files = tmp_path / 'romfs' / 'bin' / 'field' / 'model' / 'hall'
    files.mkdir(parents=True)
    (files / 'm.gfbanm').write_bytes(clip([('wall', [moves], []), ('not_drawn', [moves], [])]))
    (files / 'door.gfbanm').write_bytes(build({0: ('tab', {1: ('I', 100), 2: ('I', 30)})}))      # bones only: no material table
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    for name, source in (('A', 'hall/m'), ('D', 'hall/door')):
        (world / 'zones' / (name + '.json')).write_text(json.dumps(dict(origin=[0, 0], width=4, height=4, source=dict(room=source))))
    said = []
    assert make_zone.make_world(str(tmp_path / 'romfs'), str(world), str(tmp_path), log=said.append) == ['A', 'D']
    side = json.loads((world / 'models' / 'A.anim.json').read_text())
    assert (side['frames'], side['fps'], list(side['materials'])) == (100, 30, ['wall'])      # only what a mesh of the zone wears
    assert not (world / 'models' / 'D.anim.json').exists()
    assert any('bones only' in line for line in said) and not any('refused' in line for line in said)
    record = json.loads((world / '.made' / 'A.json').read_text())
    assert 'models/A.anim.json' in record['sizes']


def test_the_switches_and_values_of_the_common_block_count_as_the_material_s_own(tmp_path):
    """Let's Go's files keep most switches and values in the material's common block, which the reader hands over beside the material's own."""
    def said(name, switches, values):
        common = Table({0: [Table({0: k, 1: ('B', int(v))}) for k, v in switches.items()], 1: [Table({0: k, 1: ('i', v)}) for k, v in values.items()]})
        return Table({0: name, 1: 'FieldObjectShader', 11: [Table({0: 'Texture01', 1: ('i', 0)})], 20: common})

    def made(name, switches, values):
        settings = make_materials.settings(flatbuffer(Table({2: ['a'], 6: [said(name, switches, values)]})))
        merged = dict(switches=dict(switches), values=dict(values))      # as gfbmdl.load gives the same material
        source = dict(name=name, shader='FieldObjectShader', maps=[('Texture01', 0)], colors={}, **merged)
        model = dict(textures=['a'], materials=[source], groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
        pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', a=(9, 9, 9, 255)))
        return read(make_zone.zone_glb(model, settings, pictures, 'A', {'A': (0, 0, 4, 4)})[0])[0]['materials'][0]

    cut = made('leaves', dict(DiscardEnable=True, CastShadow=False, ReceiveShadow=False), {})
    assert cut['alphaMode'] == 'MASK' and cut['extras']['lg']['no_cast'] == 1 and cut['extras']['lg']['no_receive'] == 1
    assert made('rock_edge', {}, dict(BlendMode=5))['alphaMode'] == 'MASK'
    for blended in ('glass02_com_pc_alp', 'bm_comlight01_01', 'shadow01_forest'):      # as the scenery's converter writes them
        assert made(blended, {}, dict(BlendMode=5))['alphaMode'] == 'BLEND', blended
    plain = made('wall', dict(CastShadow=True), dict(BlendMode=0))
    assert 'alphaMode' not in plain and 'no_cast' not in plain['extras']['lg']


def test_a_material_s_draw_priority_is_told_to_the_game(tmp_path):
    j, _ = draws(tmp_path, 'FieldObjectShader', [('Texture01', 'a')], values={'Priority': 2})
    assert j['materials'][0]['extras']['lg']['priority'] == 2
    j, _ = draws(tmp_path, 'FieldObjectShader', [('Texture01', 'a')], values={'Priority': 0})
    assert 'priority' not in j['materials'][0]['extras']['lg']


def test_a_clump_of_tall_grass_stands_on_every_cell_of_its_patch(tmp_path, monkeypatch):
    model, settings, _ = made_up()
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings), folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    spot = lambda n, cells: dict(id='A:plant:%d' % n, kind='plant', cell=cells[0], at=[9, 9, 9], model='enc', cells=cells)
    zone = dict(origin=[0, 0], width=3, height=1, heights=[[0, 100, 200]], spots=[spot(0, [[0, 0], [1, 0]]), spot(1, [[1, 0], [2, 0]])])
    (world / 'zones' / 'A.json').write_text(json.dumps(zone))
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=lambda line: None) == ['A']
    placed = json.loads((world / 'models' / 'A.json').read_text())['pieces']
    assert [p['at'] for p in placed] == [[0.5, 0.0, 0.5], [1.5, 1.0, 0.5], [2.5, 2.0, 0.5]]      # each cell once, on its floor


def test_a_zone_made_again_drops_the_list_the_dress_kept_of_its_old_one(tmp_path, monkeypatch):
    """The Sinnoh dress starts every run from <zone>.letsgo.json: one kept from an earlier make would put back the old pieces."""
    model, settings, _ = made_up()
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings), folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'models').mkdir()
    for kept in ('A.letsgo.json', 'A@open.letsgo.json', 'AB.letsgo.json'):
        (world / 'models' / kept).write_text('{"pieces": []}')
    spot = dict(id='A:plant:0', kind='plant', cell=[0, 0], at=[9, 9, 9], model='enc', cells=[[0, 0]])
    (world / 'zones' / 'A.json').write_text(json.dumps(dict(origin=[0, 0], width=1, height=1, heights=[[0]], spots=[spot])))
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=lambda line: None) == ['A']
    assert sorted(f.name for f in (world / 'models').glob('*.letsgo.json')) == ['AB.letsgo.json'], "another zone's is its own"


def test_a_door_s_leaf_stands_as_a_piece_that_names_its_door(tmp_path, monkeypatch):
    model, settings, _ = made_up()
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings), folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    doors = [dict(id='A:door:0', leaf=dict(model='made_door01.gfbmdl', at=[2.5, 0.0, 2.7], turn=90.0)), dict(id='A:door:1')]
    (world / 'zones' / 'A.json').write_text(json.dumps(dict(origin=[0, 0], width=4, height=4, doors=doors)))
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=lambda line: None) == ['A']
    leaf, = json.loads((world / 'models' / 'A.json').read_text())['pieces']
    assert (leaf['door'], leaf['at'], leaf['turn'], leaf['scale']) == ('A:door:0', [2.5, 0.0, 2.7], 90.0, [1, 1, 1])


def test_a_door_s_leaf_keeps_let_s_go_s_own_opening_each_leaf_about_its_joint(tmp_path, monkeypatch):
    """A pair of leaves bound to two joints behind the doorway, and the motion file that turns them, as Let's Go's Center door is."""
    corners = [(-100, 0, 10), (-10, 0, 10), (-10, 100, 10), (100, 0, 10), (10, 0, 10), (10, 100, 10)]
    data = b''.join(struct.pack('<3f2f4B', x, y, z, 0.25, 0.75, 1 if x < 0 else 2, 0, 0, 0) for x, y, z in corners)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=11, fmt=3, count=4)]
    joint = lambda name: dict(part((0, 0, -64)), name=name)
    model = dict(textures=['brick'], materials=[dict(name='wall', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part(), joint('L_joint'), joint('R_joint')],
                 meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2, 3, 4, 5])], attrs=attrs, data=data)])
    settings = [dict(name='wall', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='brick', sampler={})])]
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings), folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    motions = tmp_path / 'romfs' / 'bin' / 'field' / 'model' / 'anm'
    motions.mkdir(parents=True)
    (motions / 'made_door01.gfbanm').write_bytes(door_clip([('L_joint', {**rot_track([0, 10], [0.0, -math.pi / 3]), **fixed_trans((0.0, 0.0, -64.0))}),
                                                            ('R_joint', {**rot_track([0, 10], [0.0, math.pi / 3]), **fixed_trans((0.0, 0.0, -64.0))})]))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    doors = [dict(id='A:door:0', leaf=dict(model='made_door01.gfbmdl', at=[0, 0, 0], turn=0))]
    (world / 'zones' / 'A.json').write_text(json.dumps(dict(origin=[0, 0], width=4, height=4, doors=doors)))
    assert make_zone.make_world(str(tmp_path / 'romfs'), str(world), str(tmp_path), log=lambda line: None) == ['A']
    piece, = json.loads((world / 'models' / 'A.json').read_text())['pieces']
    j, rows = read((world / piece['model']).read_bytes())
    nodes = {n['name']: n for n in j['nodes']}
    assert sorted(nodes) == ['L_joint', 'R_joint'] and nodes['L_joint']['translation'] == [0.0, 0.0, pytest.approx(-0.64)]
    left = rows(j['meshes'][nodes['L_joint']['mesh']]['primitives'][0]['attributes']['POSITION'])
    assert left[0] == (pytest.approx(-1.0), 0.0, pytest.approx(0.74))      # counted from its joint: node + vertex is where the file has it
    opening, = j['animations']
    turned = {j['nodes'][c['target']['node']]['name']: rows(opening['samplers'][c['sampler']]['output']) for c in opening['channels']}
    assert turned['L_joint'][-1] == pytest.approx((0, -0.5, 0, 0.866), abs=1e-3) and turned['R_joint'][-1] == pytest.approx((0, 0.5, 0, 0.866), abs=1e-3)
    assert [c['target']['path'] for c in opening['channels']] == ['rotation', 'rotation']      # a joint that does not move is not written
    assert [v[0] for v in rows(opening['samplers'][0]['input'])] == [0.0, pytest.approx(1 / 3)]


def test_a_placed_machine_keeps_each_of_its_motion_files_as_a_clip_by_its_suffix(tmp_path, monkeypatch):
    """The Center's healing machine holds one model and a motion file a step: `<model>_l`, `_r`, `_s`."""
    corners = [(0, 0, 0), (10, 0, 0), (0, 10, 0)]
    data = b''.join(struct.pack('<3f2f4B', x, y, z, 0.25, 0.75, 1, 0, 0, 0) for x, y, z in corners)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=11, fmt=3, count=4)]
    model = dict(textures=['brick'], materials=[dict(name='wall', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part(), dict(part(), name='ball_joint1')],
                 meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='wall', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='brick', sampler={})])]
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings), folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    motions = tmp_path / 'romfs' / 'bin' / 'field' / 'model' / 'anm'
    motions.mkdir(parents=True)
    for suffix in ('_l', '_s'):
        (motions / ('made_machine%s.gfbanm' % suffix)).write_bytes(door_clip([('ball_joint1', rot_track([0, 6], [0.0, 1.0]))], frames=7))
    (motions / 'made_machine_other.gfbanm').write_bytes(b'not this one')
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    spot = dict(id='A:object:0', kind='object', cell=[1, 1], at=[1, 0, 1], model='made_machine.gfbmdl')
    (world / 'zones' / 'A.json').write_text(json.dumps(dict(origin=[0, 0], width=4, height=4, spots=[spot])))
    assert make_zone.make_world(str(tmp_path / 'romfs'), str(world), str(tmp_path), log=lambda line: None) == ['A']
    piece, = json.loads((world / 'models' / 'A.json').read_text())['pieces']
    j, _ = read((world / piece['model']).read_bytes())
    assert [a['name'] for a in j['animations']] == ['l', 's'] and [n['name'] for n in j['nodes']] == ['ball_joint1']


def test_the_healing_machine_says_where_its_balls_and_cards_stand_and_what_its_screen_does(tmp_path, monkeypatch):
    """The machine's model names six places for the balls (bones `poke0N_posi`), a second model holds the six cards that fly up before its screen,
    one motion file a card, and the heal's clip `_s` slides the screen's pictures: the piece's row says all three."""
    corners = [(0, 0, 0), (10, 0, 0), (0, 10, 0)]
    data = b''.join(struct.pack('<3f2f4B', x, y, z, 0.25, 0.75, 0, 0, 0, 0) for x, y, z in corners)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=11, fmt=3, count=4)]
    bones = [part(), dict(part((46.0, 73.0, 62.0)), name='poke02_posi', parent=0), dict(part((-46.0, 73.0, 62.0)), name='poke01_posi', parent=0)]
    model = dict(textures=['brick'], materials=[dict(name='wall', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=bones, meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='wall', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='brick', sampler={})])]
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings), folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    motions = tmp_path / 'romfs' / 'bin' / 'field' / 'model' / 'anm'
    motions.mkdir(parents=True)
    for name, joint, to in (('pc_poke01', 'joint1', (-93.0, 237.0, 117.0)), ('pc_poke02', 'joint2', (1.0, 237.0, 117.0))):
        (motions / (name + '.gfbanm')).write_bytes(door_clip([(joint, trans_track([0, 1, 4], [(0.0, -84.0, 10.0), to, to]))], frames=5))
    screen = dict(frames=60, fps=30, materials={'box_sha': {'Tex01_Translate_U': dict(kind=2, keys=[[0, 0.0625], [59, 1.0]])}})
    monkeypatch.setattr(make_zone, 'screen_tracks', lambda romfs: screen)
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    spot = dict(id='A:object:0', kind='object', cell=[1, 1], at=[1, 0, 1], model='pc_machine.gfbmdl')
    (world / 'zones' / 'A.json').write_text(json.dumps(dict(origin=[0, 0], width=4, height=4, spots=[spot])))
    assert make_zone.make_world(str(tmp_path / 'romfs'), str(world), str(tmp_path), log=lambda line: None) == ['A']
    piece, = json.loads((world / 'models' / 'A.json').read_text())['pieces']
    heal = piece['heal']
    assert heal['balls'] == [[-0.46, 0.73, 0.62], [0.46, 0.73, 0.62]], 'in the order of their numbers, from the piece'
    assert heal['cards'] == [[-0.93, 2.37, 1.17], [0.01, 2.37, 1.17]], "each card where its own clip leaves it"
    assert heal['screen'] == screen


def test_a_joint_under_a_turned_part_turns_about_that_part_s_axes():
    """The healing machine's ball joints hang from a part turned a quarter about y: a turn about their x is a turn about the model's -z."""
    bones = [dict(part(), name='ball_root', rot=(0.0, math.pi / 2, 0.0)), dict(part(), name='ball_joint1', parent=0)]
    j = dict(nodes=[dict(name='ball_joint1', mesh=0)], accessors=[])
    written = []

    def acc(values, width):
        written.append(values)
        j['accessors'].append({})
        return len(written) - 1

    turn = lambda x: (x, 0.0, 0.0, math.sqrt(1 - x * x))
    motion = dict(fps=30, bones=dict(ball_joint1=dict(rot=[(0, turn(0.0)), (6, turn(0.5))], trans=None, scale=None)))
    make_zone.opening(j, {'l': motion}, acc, bones)
    assert written[-1][-1] == pytest.approx((0.0, 0.0, -0.5, math.sqrt(0.75)), abs=1e-6)


def test_a_shut_cell_says_the_top_of_what_stands_in_it(tmp_path, monkeypatch):
    """A table 0.8 high over cell (1, 1); a roof 3 high over (2, 1); the floor under both; the same table over the walked cell (3, 1)."""
    model, settings, _ = made_up()

    def slab(x, height):
        a, b, c, d = (x, 100), (x + 100, 100), (x + 100, 200), (x, 200)
        return [[(px, height, pz) for px, pz in tri] for tri in ((a, b, c), (a, c, d))]

    faces = slab(100, 0) + slab(100, 80) + slab(200, 0) + slab(200, 300) + slab(300, 80)
    data = b''.join(struct.pack('<3f2f', *p, 0.25, 0.75) for tri in faces for p in tri)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    model['meshes'] = [dict(polys=[dict(material=0, faces=list(range(len(faces) * 3)))], attrs=attrs, data=data)]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    (tmp_path / 'zones').mkdir()
    zone = dict(origin=[0, 0], width=4, height=3, cells=['....', '.##.', '....'], heights=[[0] * 4] * 3, source=dict(pack='made/up'))
    (tmp_path / 'zones' / 'A.json').write_text(json.dumps(zone))
    make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None)
    # D-1561: the file also says how high each cell is solid (`solid`), the roof and the table over the walked cell too
    assert json.loads((tmp_path / 'models' / 'A.json').read_text()) == dict(pieces=[], tops=[[1, 1, 80]], solid=[[1, 1, 80], [2, 1, 300], [3, 1, 80]])


def test_a_step_of_a_moving_object_is_a_clip_named_start_or_end(tmp_path):
    motions = tmp_path / 'bin' / 'field' / 'model' / 'anm'
    motions.mkdir(parents=True)
    for step in ('_anime01_start', '_anime01_end'):
        (motions / ('gate_door02%s.gfbanm' % step)).write_bytes(door_clip([('j', rot_track([0, 6], [0.0, 1.0]))], frames=7))
    (motions / 'gate_door02_wait01_loop.gfbanm').write_bytes(b'one still frame, not read')
    assert sorted(make_zone.motions_of(str(tmp_path), 'gate_door02.gfbmdl')) == ['end', 'start']


def test_a_room_s_own_moving_part_turns_about_its_joint_in_the_zone_s_cells(tmp_path, monkeypatch):
    corners = [(500, 0, 100), (600, 0, 100), (500, 0, 200)]
    data = b''.join(struct.pack('<3f2f4B', x, y, z, 0.25, 0.75, 1, 0, 0, 0) for x, y, z in corners)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=11, fmt=3, count=4)]
    model = dict(textures=['brick'], materials=[dict(name='wall', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part(), dict(part((500, 0, 100)), name='fan')],
                 meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='wall', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='brick', sampler={})])]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    motions = tmp_path / 'romfs' / 'bin' / 'field' / 'model' / 'made'
    motions.mkdir(parents=True)
    (motions / 'made_00.gfbanm').write_bytes(door_clip([('fan', rot_track([0, 30], [0.0, 1.0]))], frames=31))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'B.json').write_text(json.dumps(dict(origin=[4, 0], width=4, height=4, source=dict(room='made/made_00'))))
    said = []
    make_zone.make_world(str(tmp_path / 'romfs'), str(tmp_path), str(tmp_path), log=said.append)
    j, rows = read((tmp_path / 'models' / 'B.glb').read_bytes())
    node, = j['nodes']
    assert node['name'] == 'fan' and node['translation'] == [1.0, 0.0, 1.0]      # the joint, in the zone's own cells
    assert rows(j['meshes'][0]['primitives'][0]['attributes']['POSITION'])[0] == (0.0, 0.0, 0.0)
    assert [a['name'] for a in j['animations']] == ['loop'] and not [line for line in said if 'not written' in line]


def test_a_grass_card_takes_its_shape_from_its_second_picture_read_by_the_second_coordinates(tmp_path):
    """Let's Go's lawn edges and tufts: the grass picture has no alpha, the leaves' shape is the alpha of another picture, on the second UV set."""
    data = b''.join(struct.pack('<3f2f2f', x, 0, z, 0.25, 0.75, u, v) for x, z, u, v in ((100, 100, 0.1, 0.2), (200, 100, 0.3, 0.2), (100, 200, 0.1, 0.4)))
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2)]
    maps = [('TextureMap01', 0), ('green_hikari', 1)]
    switches, values = {'DiscardEnable': True}, {'DiscardValuie': 0.85, 'UVSet01': 1, 'BlendMode': 0}
    model = dict(textures=['grass', 'leaves'], materials=[dict(name='edge', shader='FieldGrassShader02', maps=maps, switches=switches, values=values, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='edge', shader='FieldGrassShader02', switches=switches, values=values, colors={}, render={},
                     maps=[dict(slot='TextureMap01', picture='grass', sampler={}), dict(slot='green_hikari', picture='leaves', sampler={})])]
    tex = folder(tmp_path / 'tex', grass=(40, 140, 40, 255), leaves=(90, 90, 90, 255))
    shape = Image.new('RGBA', (8, 8), (90, 90, 90, 0))
    shape.paste((90, 200, 90, 255), (0, 0, 8, 4))
    shape.save(os.path.join(tex, 'leaves.png'))
    j, rows = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    primitive, = j['meshes'][0]['primitives']
    material = j['materials'][primitive['material']]
    assert j['images'][j['textures'][material['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]['name'] == 'grass__leaves__cards'
    assert material['alphaMode'] == 'MASK'
    assert rows(primitive['attributes']['TEXCOORD_0'])[0] == pytest.approx((0.1, 0.2))
    # the game reads every Let's Go grass picture from the bottom, except a bake that is already turned, and knows that by the material's name
    # (letsgo_material `baked_upside_down`; the importer names them so): without it the fringe over a ledge's edge is cut away (the sky shows through
    # the seam as a thin blue line) and the tufts are read from the wrong rows (flat squares of leaf)
    assert material['name'] == 'edge|grass__leaves__cards'


def test_a_soft_soil_card_is_its_own_soil_all_over_and_fades_out_at_its_rim(tmp_path):
    """Routes 2, 4 and 10: straight-edged pale cobble patches in the dirt road. The card's inside was drawn with its soil picture and its rim
    with that picture's mean colour, so the inside's triangles showed as a shape. It is one soil all over, as see-through at each corner as
    the mask says."""
    data = b''.join(struct.pack('<3f2f2f', x, 0, z, 0.25, 0.75, u, v) for x, z, u, v in ((100, 100, 0.1, 0.8), (200, 100, 0.3, 0.2), (100, 200, 0.3, 0.2)))
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2)]
    maps = [('TextureMap01', 0), ('green_hikari', 1)]
    values = {'BlendMode': 5}
    model = dict(textures=['soil', 'mask'], materials=[dict(name='rockmask', shader='FieldGrassShader02', maps=maps, switches={}, values=values, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='rockmask', shader='FieldGrassShader02', switches={}, values=values, colors={}, render={},
                     maps=[dict(slot='TextureMap01', picture='soil', sampler={}), dict(slot='green_hikari', picture='mask', sampler={})])]
    tex = folder(tmp_path / 'tex', soil=(150, 130, 90, 255), mask=(255, 255, 255, 0))
    shape = Image.new('RGBA', (8, 8), (255, 255, 255, 0))
    shape.paste((255, 255, 255, 255), (0, 4, 8, 8))      # solid where v is under a half (V from the picture's bottom)
    shape.save(os.path.join(tex, 'mask.png'))
    j, rows = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    primitive, = j['meshes'][0]['primitives']
    material = j['materials'][primitive['material']]
    assert j['images'][j['textures'][material['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]['name'] == 'soil'
    assert material['alphaMode'] == 'BLEND'
    assert [round(c[3], 2) for c in rows(primitive['attributes']['COLOR_0'])] == [0.0, 1.0, 1.0]
    assert rows(primitive['attributes']['TEXCOORD_0'])[0] == pytest.approx((0.25, 0.75))


def test_window_glass_is_the_material_s_sky_colour_with_its_picture_as_light_on_it(tmp_path):
    """Let's Go's window shader: the picture is a grey streak on black, the glass's colour is Color02. Drawn as the picture it was black."""
    colours = {'Color01': (0.63, 0.79, 1.0), 'Color02': (0.4, 0.8, 1.0)}
    model = dict(textures=['pane'], materials=[dict(name='window01', shader='FieldWindowShader', maps=[('TextureMap01', 0)], switches={}, values={}, colors=colours)],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
    settings = [dict(name='window01', shader='FieldWindowShader', switches={}, values={}, colors=colours, render={}, maps=[dict(slot='TextureMap01', picture='pane', sampler={})])]
    tex = folder(tmp_path / 'tex', pane=(20, 20, 20, 255))
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    base = j['materials'][0]['pbrMetallicRoughness']['baseColorTexture']['index']
    name = j['images'][j['textures'][base]['source']]['name']
    assert name == 'pane__66ccff__glass'
    assert Image.open(os.path.join(tex, name + '.png')).getpixel((0, 0)) == (122, 224, 255, 255)


@pytest.mark.parametrize('light, laid', [('lighttable01_t', False), ('cloud01', True)])
def test_only_a_cloud_picture_is_laid_as_a_cloud_shadow(tmp_path, light, laid):
    """A material's light-projection picture is the drifting cloud's, but the street lamps' globes name the light table (13 of 255): laid as a
    cloud it stood them dark grey all day."""
    model = dict(textures=['pane', light], materials=[dict(name='globe', shader='FieldObjectShader', maps=[('Texture01', 0), ('LightProjMap', 1)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
    settings = [dict(name='globe', shader='FieldObjectShader', switches={}, values={}, colors={}, render={},
                     maps=[dict(slot='Texture01', picture='pane', sampler={}), dict(slot='LightProjMap', picture=light, sampler={})])]
    tex = folder(tmp_path / 'tex', pane=(200, 200, 200, 255), **{light: (13, 13, 13, 255)})
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    assert (j['materials'][0]['extras']['lg']['cloud'] >= 0) == laid


def test_an_added_place_is_dressed_with_a_floor_in_every_open_cell_and_a_wall_where_it_ends():
    zone = dict(zone='house', width=3, height=3, cells=['###', '#.#', '###'], floor_kinds={'f': 'ground'}, floor=['...', '.f.', '...'])
    rows = make_zone.dressed(zone, dict(floor={'ground': 'pieces/floor.glb'}, wall='pieces/wall.glb'))
    assert [r['at'] for r in rows if r['model'] == 'pieces/floor.glb'] == [[1.5, 0.0, 1.5]]
    assert sorted((r['at'][0], r['at'][2]) for r in rows if r['model'] == 'pieces/wall.glb') == [(0.5, 1.5), (1.5, 0.5), (1.5, 2.5), (2.5, 1.5)]


def test_a_shut_cell_in_a_garden_room_is_a_hedge_not_a_block_of_the_building_s_wall(tmp_path):
    """Celadon Gym: a plain brown box stood in the hedge maze, the building's outer wall on the one cell FireRed shuts there."""
    def glb(name, faces):
        j = dict(materials=[dict(name=m) for m in faces], accessors=[dict(count=c) for c in faces.values()],
                 meshes=[dict(primitives=[dict(material=i, indices=i) for i in range(len(faces))])])
        data = json.dumps(j).encode()
        (tmp_path / 'models').mkdir(exist_ok=True)
        (tmp_path / 'models' / (name + '.glb')).write_bytes(struct.pack('<4sII', b'glTF', 2, 20 + len(data)) + struct.pack('<I4s', len(data), b'JSON') + data)
    glb('gym', {'tree06_01': 900, 'wall01|wall01': 300})
    glb('office', {'floor01': 900, 'tree05': 200, 'wall01': 300})

    class Pieces:
        world, made = str(tmp_path), {('dress', 'town'): (dict(edges=dict(b=dict(model='pieces/hedge.glb', length=1))), set())}

        def worn_rule(self, kind, zone, material, length=1):
            return 'pieces/roomwall.glb', set()

    rows = [dict(cell=[1, 1], what='wall')]
    stood = lambda name: [r['model'] for r in make_zone.made_blocked(rows, dict(zone=name, kind='room', source=dict(room=name), cells=['...'] * 3),
                                                                      Pieces(), lambda *a: None)[0]]
    assert stood('gym') == ['pieces/hedge.glb']
    assert stood('office') == ['pieces/roomwall.glb']


def test_a_market_stall_s_goods_are_each_let_s_go_s_own_crate_pot_flower_tub_or_pole():
    # one Mart display case on every cell was no stall (the coordinator's order): each of FireRed's goods tiles takes the thing that looks like it
    asked = []

    class Pieces:
        def part(self, zone, word):
            asked.append((zone, word))
            return 'pieces/%s.glb' % word, ['pictures/%s.png' % word], 2.0 if word == make_zone.GOODS['m'][1] else 0.5, False

        def by_rule(self, kind):
            asked.append(('by rule', kind))
            return 'pieces/%s.glb' % kind, ['pictures/%s.png' % kind], 0, True

    zone = dict(zone='isle', width=5, height=2, walls=['monim', '?    '], heights=[[0, 50, 0, 100, 0], [0] * 5])
    out, files, taken = make_zone.goods(zone, Pieces(), lambda line: None)
    crate, pot, tub, pole = (make_zone.GOODS[k][1] for k in 'moni')
    assert [(p['model'], p['at'], p['scale'][0]) for p in out] == [
        ('pieces/%s.glb' % w, at, scale) for w, at, scale in ((crate, [0.5, 0.0, 0.5], 0.5), (crate, [4.5, 0.0, 0.5], 0.5), (pot, [1.5, 0.5, 0.5], 1),
                                                             (tub, [2.5, 0.0, 0.5], 1), (pole, [3.5, 1.0, 0.5], 1))]
    assert taken == {(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)} and len(files) == 8 and sorted(set(asked)) == sorted(make_zone.GOODS.values())
    Pieces.part = lambda self, zone, word: None      # no such part: the cells keep their wall block, never nothing
    Pieces.by_rule = lambda self, kind: None
    assert make_zone.goods(zone, Pieces(), lambda line: None) == ([], set(), set())


def test_a_gate_the_layers_name_no_model_for_is_stood_by_its_kind_along_its_cells():
    """A script's set-tile wall: one Let's Go gate piece for each straight run of its cells, as wide as the run, saying whose cells it shuts."""
    class Pieces:
        wide = {('t009r02_door01.gfbmdl', None): 2.0, ('t007r08_door02.gfbmdl', None): 1.6, ('t011r04_door02.gfbmdl', None): 1.6}

        def piece(self, name, parts=None, opens=False):
            return 'pieces/%s.glb' % name.replace('.gfbmdl', ''), set(), []

    asked = [('gate', dict(cells=[[2, 5], [3, 5], [4, 5]], model=None, make='mansion_gate')),
             ('gate', dict(cells=[[7, 1], [7, 2]], model=None, make='shutter'))]
    rows, files = make_zone.make_things(asked, dict(zone='t007r0801', area='t007r08'), None, None, None, Pieces(), 'w', None)
    assert [(r['model'], r['at'], r['turn'], r['gate']) for r in rows] == [
        ('pieces/t009r02_door01.glb', [3.5, 0.0, 5.5], 0, [[2, 5], [3, 5], [4, 5]]),
        ('pieces/t007r08_door02.glb', [7.5, 0.0, 2.0], 90, [[7, 1], [7, 2]])]
    assert [r['scale'] for r in rows] == [[1.5, 1, 1], [1.25, 1, 1]]
    assert files == {'pieces/t009r02_door01.glb', 'pieces/t007r08_door02.glb'}
    two, _ = make_zone.make_things([('gate', dict(cells=[[1, 1], [2, 1], [5, 1]], make='shutter', model=None))], dict(zone='t011r0405'), None, None, None, Pieces(), 'w', None)
    assert [r['gate'] for r in two] == [[[1, 1], [2, 1]], [[5, 1]]] and two[0]['model'] == 'pieces/t011r04_door02.glb'


def test_the_layers_gates_without_a_model_are_asked_for(tmp_path):
    (tmp_path / 'layers').mkdir()
    gates = [dict(cells=[[1, 1]], model=None, make='shutter'), dict(cells=[[2, 2]], model='x.gfbmdl')]
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(gates=gates)))
    assert make_zone.asked_of(str(tmp_path), 'z') == [('gate', gates[0]), ('gate', gates[1])]
    assert make_zone.make_things([('gate', gates[1])], {}, None, None, None, None, 'w', None) == ([], set())


def test_let_s_go_s_own_shutters_are_taken_out_of_the_zone_s_model_one_gate_each():
    """A shutter built into the area's model could not be hidden: each is a model of its own that names the cells it shuts; its floor strip stays."""
    materials = [dict(name=n) for n in ('wall01', 'shutter01_hide_wall', 'shutter01_hide_floor')]
    model = dict(materials=materials, groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[])
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    spots_ = [(100, 100), (500, 500), (900, 500), (100, 100)]      # the wall, two shutters four cells apart, the floor strip
    data = b''.join(struct.pack('<3f2f', x + dx, 0, z, 0, 0) for x, z in spots_ for dx in (0, 90, 45))
    polys = [dict(material=m, faces=[3 * k, 3 * k + 1, 3 * k + 2]) for k, m in enumerate((0, 1, 1, 2))]
    model['meshes'] = [dict(polys=polys, attrs=attrs, data=data)]
    rest, gates = make_zone.built_gates(model, (0, 0))
    assert [p['material'] for p in rest['meshes'][0]['polys']] == [0, 2]
    assert [cells for _, cells in gates] == [[[5, 5]], [[9, 5]]]
    assert [p['faces'] for p in gates[0][0]['meshes'][0]['polys']] == [[3, 4, 5]]
    assert len(model['meshes'][0]['polys']) == 4, 'the read model is not changed: zones share it'


def test_a_spot_a_gate_row_names_says_the_cells_it_shuts():
    class Pieces:
        def piece(self, name, parts=None, opens=False):
            return 'pieces/a.glb', set(), []

    zone = dict(spots=[dict(id='z:object:0', model='d.gfbmdl', at=[1, 0, 2])])
    rows, _ = make_zone.place(zone, Pieces(), None, shut={'z:object:0': [[1, 2]]})
    assert rows[0]['gate'] == [[1, 2]]


def test_a_zone_with_a_shutter_and_the_layers_gates_is_made_to_its_end(tmp_path, monkeypatch):
    materials = ['wall', 'shutter01_hide']
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    data = b''.join(struct.pack('<3f2f', x, 0, z, 0, 0) for x, z in ((100, 100), (200, 100), (100, 200), (250, 250), (290, 250), (250, 290)))
    model = dict(textures=['wood'], materials=[dict(name=n, shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={}) for n in materials],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2]), dict(material=1, faces=[3, 4, 5])], attrs=attrs, data=data)])
    settings = [dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='wood', sampler={})]) for n in materials]
    tex = folder(tmp_path / 'tex', wood=(90, 60, 30, 255))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, tex))
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (dict(model, materials=model['materials'][:1], meshes=[dict(model['meshes'][0], polys=model['meshes'][0]['polys'][:1])]), settings), tex))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'layers').mkdir()
    (world / 'zones' / 't007r0801.json').write_text(json.dumps(dict(zone='t007r0801', origin=[0, 0], width=6, height=6, source=dict(pack='made/up'),
                                                                   spots=[dict(id='t007r0801:object:0', kind='object', at=[1, 0, 1], model='door.gfbmdl')])))
    (world / 'layers' / 't007r0801.json').write_text(json.dumps(dict(gates=[dict(cells=[[4, 4]], model=None, make='mansion_gate'),
                                                                           dict(cells=[[1, 1]], model='door.gfbmdl', spot='t007r0801:object:0')])))
    said = []
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append) == ['t007r0801'], said
    j, _ = read((world / 'models' / 't007r0801.glb').read_bytes())
    assert [m['name'] for m in j['materials']] == ['wall']
    assert sorted(p['gate'] for p in json.loads((world / 'models' / 't007r0801.json').read_text())['pieces']) == [[[1, 1]], [[2, 2]], [[4, 4]]]


def box_of(path):
    """(x0, x1, y0, y1, z0, z1) and the material names of a piece's glb."""
    j, rows = read(path.read_bytes())
    points = [p for m in j['meshes'] for prim in m['primitives'] for p in rows(prim['attributes']['POSITION'])]
    return [f(p[i] for p in points) for i in range(3) for f in (min, max)], [m['name'] for m in j['materials']]


def placed_v(tmp_path, monkeypatch, shader):
    """The V written for one material of `shader` of a model of the placed pack (the file's V is 0.75), and the material written."""
    model = dict(textures=['leaf'], materials=[dict(name='r', shader=shader, maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((0, 0), (100, 0), (0, 100)))])
    settings = [dict(name='r', shader=shader, switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='leaf', sampler={})])]
    texdir = folder(tmp_path / 'tex', leaf=(90, 90, 90, 255))
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings), texdir))
    uri = make_zone.Pieces('no romfs', str(tmp_path / 'world'), str(tmp_path)).piece('kairiki_rock.gfbmdl')[0]
    j, rows = read((tmp_path / 'world' / uri).read_bytes())
    return rows(j['meshes'][0]['primitives'][0]['attributes']['TEXCOORD_0'])[0][1], j['materials'][0]


def test_no_placed_material_is_turned_both_by_the_maker_and_by_the_game(tmp_path, monkeypatch):
    """Pewter's bushes and flower beds were thin leaves with no flowers: every model of the placed pack counts V from the bottom of its
    pictures, the maker wrote 1 - V, and the game turns most of those materials itself (letsgo_material::turned_family): turned twice, a leaf
    card read the empty part of its picture. One turn each: the game's where it turns, the maker's where it does not. The game's list is read
    from its own source, so the two never part."""
    with open(os.path.join(os.path.dirname(make_zone.__file__), '..', '..', '..', 'src', 'letsgo_material.rs'), encoding='utf-8') as f:
        rule = f.read().split('fn turned_family')[1].split('}')[0]
    family = tuple(re.findall(r'"(\w+)"', rule))
    assert len(family) == 6 and 'matches!(kind, 0 | KIND_TREE | KIND_BLEND2 | KIND_SKY)' in rule
    # every shader a material of the placed pack's made pieces wears, and the family's own
    shaders = ['FieldObjectShader', 'FieldObjectShader_Emission', 'FieldObjectShader_room', 'FieldDefaultShader', 'FieldWindowShader',
               'FieldTreeShader01', 'FieldTreeShader02', 'FieldTreeShader04', 'FieldTreeShader05', 'FieldEncGrassShader01', 'FieldGrassShader02',
               'FieldCliffShader01', 'FieldGroundShader01', 'FieldRockShader', 'PokeDefaultShader']
    for i, shader in enumerate(shaders):
        (tmp_path / str(i)).mkdir()
        v, material = placed_v(tmp_path / str(i), monkeypatch, shader)
        kind = material['extras']['lg']['kind']
        game = shader.startswith(family) and kind in (0, gf2glb.KIND_TREE, gf2glb.KIND_BLEND2, gf2glb.KIND_SKY)
        maker = v == 0.25
        assert maker != game and v in (0.25, 0.75), (shader, kind, v)


def test_no_ground_is_drawn_over_a_walked_cell_that_has_its_ground_at_the_walk(tmp_path):
    """Route 23 (11,28): the player was not drawn: the collision is flat grass where the model also draws a terrace's cliff top two cells up, in
    a neighbour's model or the zone's own. A walked cell that has ground at its walk height wears none above it; the cells of every zone of the
    area count, whichever model is made."""
    def flat(x, y, z):      # one triangle over the middle of cell (x, z), at height y
        return [(100 * x + 10, y, 100 * z + 10), (100 * x + 90, y, 100 * z + 10), (100 * x + 50, y, 100 * z + 90)]
    faces = [(0, flat(0, 0, 0)), (1, flat(0, 200, 0)),      # walked, ground at the walk: the top goes
             (0, flat(1, 0, 0)), (1, flat(1, 200, 0)),      # not walked: kept
             (1, flat(2, 200, 0)),                          # walked, no ground at the walk: kept (nothing else would be there)
             (0, flat(3, 0, 0)), (2, flat(3, 200, 0))]      # a tree's crown over a walked cell: kept
    data, idx = b'', {}
    for material, corners in faces:
        for c in corners:
            data += struct.pack('<3f', *c)
    for i, (material, _) in enumerate(faces):
        idx.setdefault(material, []).extend(range(3 * i, 3 * i + 3))
    shaders = ('FieldGroundShader01', 'FieldCliffShader01', 'FieldTreeShader02')
    model = dict(textures=['rock'], materials=[dict(name=n, shader=n, maps=[('Texture01', 0), ('GroundTex01', 0)], switches={}, values={}, colors={}) for n in shaders],
                 groups=[dict(bone=0, mesh=0)], bones=[part()],
                 meshes=[dict(polys=[dict(material=m, faces=f) for m, f in idx.items()], attrs=[dict(type=0, fmt=0, count=3)], data=data)])
    settings = [dict(name=n, shader=n, switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='rock', sampler={})]) for n in shaders]
    pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', rock=(90, 90, 90, 255)))
    zones = {'A': dict(area='area01', origin=[0, 0], cells=['.#'], heights=[[0, 0]]),
             'B': dict(area='area01', origin=[2, 0], cells=['..'], heights=[[0, 0]]),
             'C': dict(area='area02', origin=[1, 0], cells=['.'], heights=[[0]])}
    walk = make_zone.walk_of(zones, zones['A'])
    assert walk == {(0, 0): 0, (2, 0): 0, (3, 0): 0}
    data, _ = make_zone.zone_glb(model, settings, pictures, 'A', {'A': (0, 0, 4, 1)}, walk=walk)
    j, rows = read(data)
    drawn = sorted((round(min(p[0] for p in tri)), round(tri[0][1])) for mesh in j['meshes'] for prim in mesh['primitives']
                   for tri in zip(*[iter(rows(prim['attributes']['POSITION'])[i[0]] for i in rows(prim['indices']))] * 3))
    assert drawn == [(0, 0), (1, 0), (1, 2), (2, 2), (3, 0), (3, 2)]


def sheets(*faces):
    """A model of triangles, each (shader, cell x, cell z, height) over the middle of its cell."""
    shaders = sorted({f[0] for f in faces})
    data, idx = b'', {}
    for i, (shader, x, z, y) in enumerate(faces):
        for c in ((100 * x + 10, y, 100 * z + 10), (100 * x + 90, y, 100 * z + 10), (100 * x + 50, y, 100 * z + 90)):
            data += struct.pack('<3f2f', *c, 0.0, 0.0)
        idx.setdefault(shaders.index(shader), []).extend(range(3 * i, 3 * i + 3))
    return dict(textures=['rock'], materials=[dict(name=n, shader=n, maps=[('Texture01', 0), ('GroundTex01', 0)], switches={}, values={}, colors={}) for n in shaders],
                groups=[dict(bone=0, mesh=0)], bones=[part()],
                meshes=[dict(polys=[dict(material=m, faces=f) for m, f in idx.items()], attrs=[dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)], data=data)])


def test_a_cliff_over_a_neighbour_s_walked_cell_is_left_out_where_the_neighbour_s_model_draws_its_ground(tmp_path):
    """road020's walked cells stood hidden under road020_2's cliffs: the model that draws the cliff has no ground there; the zone that walks the
    cell has. The owner's model is asked."""
    mine = sheets(('FieldCliffShader01', 0, 0, 200), ('FieldCliffShader01', 1, 0, 200))
    theirs = sheets(('FieldGroundShader01', 0, 0, 0))
    zones = {'a': dict(area='area01', origin=[0, 0], cells=['..'], heights=[[0, 0]], source=dict(pack='area01/a')),
             'b': dict(area='area01', origin=[0, 0], cells=['..'], heights=[[0, 0]], source=dict(pack='area01/b'))}
    walk = make_zone.walk_of(zones, zones['a'])
    asked = []
    below = make_zone.owners_ground(mine, walk, zones, 'a', lambda source: asked.append(source['pack']) or theirs)
    assert below == {(0, 0)} and asked == ['area01/b']
    settings = [dict(name=m['name'], shader=m['shader'], switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='rock', sampler={})])
                for m in mine['materials']]
    pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', rock=(90, 90, 90, 255)))
    data, _ = make_zone.zone_glb(mine, settings, pictures, 'a', {'a': (0, 0, 2, 1)}, walk=walk, below=below)
    j, rows = read(data)
    assert [min(p[0] for p in rows(m['primitives'][0]['attributes']['POSITION'])) > 1 for m in j['meshes']] == [True]      # cell 1's alone


def test_a_water_cell_under_a_bank_is_shut_unless_the_way_by_water_would_be_cut():
    """A surfing player went into the shore bank Let's Go draws over its water's collision. Such a cell is shut; never where that cuts a way
    (inside the zone, or off one of its edges), and a named cell stays: those are said."""
    cells = ['~~~~~',
             '~~~~~',
             '~~#~~']
    model = sheets(('FieldWaterShader01', 1, 0, -50), ('FieldGroundShader01', 1, 0, 0),      # a bank half a cell over its water
                   ('FieldGroundShader01', 3, 0, -45),                                       # the water's bed or lip, under or at the surface
                   ('FieldGroundShader01', 4, 1, 100))
    zone = dict(zone='z', origin=[0, 0], cells=cells, doors=[], spots=[])
    under = make_zone.under_a_bank(zone, list(make_zone.triangles(model, (0, 0))), model)
    assert under == {(1, 0), (4, 1)}
    rows, kept = make_zone.shut_water(cells, under, set())
    assert rows == ['~#~~~', '~~~~#', '~~#~~'] and not kept
    # a channel one cell wide: shutting its cell would cut it, so it stays
    rows, kept = make_zone.shut_water(['~~~'], {(1, 0)}, set())
    assert rows == ['~~~'] and kept == [[(1, 0)]]
    # of a bank only the cells a way needs stay; the rest of it is shut
    assert make_zone.shut_water(['~~~', '~~#'], {(1, 0), (1, 1)}, set()) == (['~~~', '~##'], [[(1, 0)]])
    # the only way off an edge stays; a named cell stays
    assert make_zone.shut_water(['##', '~#', '##'], {(0, 1)}, set()) == (['##', '~#', '##'], [[(0, 1)]])
    assert make_zone.shut_water(['~~', '~~'], {(0, 0)}, {(0, 0)}) == (['~~', '~~'], [])


def test_the_bank_is_left_out_over_a_water_cell_that_cannot_be_shut(tmp_path):
    """The water cells a way needs, or a layer names, stay open under their bank: the bank's ground is left out over those cells alone, so a
    surfer is seen there; its water stays, and the bank beside them."""
    model = sheets(('FieldWaterShader01', 0, 0, -50), ('FieldGroundShader01', 0, 0, 40), ('FieldGroundShader01', 1, 0, 100),
                   ('FieldGroundShader01', 2, 0, -45), ('FieldTreeShader02', 0, 0, 200))
    settings = [dict(name=m['name'], shader=m['shader'], switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='rock', sampler={})])
                for m in model['materials']]
    pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', rock=(90, 90, 90, 255)))
    data, _ = make_zone.zone_glb(model, settings, pictures, 'a', {'a': (0, 0, 3, 1)}, banks={(0, 0): -0.5})
    j, rows = read(data)
    drawn = sorted((int(min(p[0] for p in tri)), round(tri[0][1], 2)) for mesh in j['meshes'] for prim in mesh['primitives']
                   for tri in zip(*[iter(rows(prim['attributes']['POSITION'])[i[0]] for i in rows(prim['indices']))] * 3))
    assert drawn == [(0, -0.5), (0, 2.0), (1, 1.0), (2, -0.45)]
    zone = dict(cells=['~~~'])
    surfaces = {}
    assert make_zone.under_a_bank(zone, list(make_zone.triangles(model, (0, 0))), model, surfaces) == {(0, 0), (1, 0)}
    assert surfaces == {(0, 0): -0.5, (1, 0): 0.0}


def game_source(name):
    """The game's own source (the tests of one answer read its rules from it, so the maker's and the game's never part)."""
    with open(os.path.join(os.path.dirname(make_zone.__file__), '..', '..', '..', 'src', name), encoding='utf-8') as f:
        return f.read()


def test_the_second_coordinates_are_written_as_the_file_has_them_by_every_maker(tmp_path, monkeypatch):
    """One answer: the game's shader reads the second set as the file has it and turns it itself where a picture is read from its bottom (the
    tree's ramp: 1 - uv_b.y). The maker turned it too for the placed pack's models, never for an area's."""
    data = b''
    for x, z in ((0, 0), (100, 0), (0, 100)):
        data += struct.pack('<3f3f2f2f', x, 0.0, z, 0.0, 1.0, 0.0, 0.25, 0.75, 0.25, 0.75)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2)]
    for i, shader in enumerate(('FieldObjectShader', 'FieldTreeShader02', 'FieldGroundShader01', 'FieldRockShader', 'PokeDefaultShader')):
        model = dict(textures=['leaf'], materials=[dict(name='r', shader=shader, maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                     groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
        settings = [dict(name='r', shader=shader, switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='leaf', sampler={})])]
        (tmp_path / str(i)).mkdir()
        texdir = folder(tmp_path / str(i) / 'tex', leaf=(90, 90, 90, 255))
        monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings), texdir))
        uri = make_zone.Pieces('no romfs', str(tmp_path / str(i) / 'world'), str(tmp_path / str(i))).piece('tree.gfbmdl')[0]
        j, rows = read((tmp_path / str(i) / 'world' / uri).read_bytes())
        attributes = j['meshes'][0]['primitives'][0]['attributes']
        assert [tuple(r) for r in rows(attributes['TEXCOORD_1'])] == [(0.25, 0.75)] * 3, shader


def test_the_maker_writes_no_blend_or_cut_the_game_answers_otherwise(tmp_path):
    """One answer for a material's blend and its cut's height: where the game decides (water is never cut into holes; BlendMode 5 is blended on
    the laid-on cards, water, foam and flame; a cut is at the file's discard value between 0.35 and 0.6) the maker writes what the game does."""
    rule = game_source('letsgo_material.rs')
    assert 'matches!(kind, KIND_BLEND2 | KIND_WATER | KIND_WAVE | KIND_FIRE)' in rule
    assert 'kind == KIND_WATER && matches!(mode, AlphaMode::Mask(_))' in rule
    assert 'clamp(0.0, 0.6).max(if discard > 0. { 0.35 }' in rule
    cases = [(shader, values, switches) for shader in ('FieldGroundShader01', 'FieldObjectShader', 'FieldGrassShader02', 'FieldWaterShader01',
                                                       'FieldWaterShader02', 'FieldTreeShader02')
             for values, switches in (({}, {'DiscardEnable': True}), ({'DiscardValuie': 0.2}, {'DiscardEnable': True}),
                                      ({'DiscardValuie': 0.9}, {'DiscardEnable': True}), ({'BlendMode': 5}, {}))]
    for i, (shader, values, switches) in enumerate(cases):
        (tmp_path / str(i)).mkdir()
        j, _ = draws(tmp_path / str(i), shader, [('Texture01', 'sheet')], values=values, switches=switches)
        for material in j['materials']:
            lg, mode = material['extras']['lg'], material.get('alphaMode')
            kind, discard = lg['kind'], lg.get('discard', 0.0)
            game = mode
            if kind == gf2glb.KIND_WATER and game == 'MASK':
                game = 'BLEND'
            if lg.get('blend5') and kind in (gf2glb.KIND_BLEND2, gf2glb.KIND_WATER, gf2glb.KIND_WAVE, 9):
                game = 'BLEND'
            assert mode == game, (shader, values, kind, mode)
            if mode == 'MASK' and discard > 0:
                assert material['alphaCutoff'] == pytest.approx(min(max(discard, 0.35), 0.6)), (shader, values, material['alphaCutoff'])


def test_the_game_reads_the_maker_s_sides_and_shadows_and_answers_neither_again(tmp_path):
    """Two more answers with one place each. Both sides: the maker's (the game reads doubleSided off the file and sets none, but for a room's own shell). Shadows: the
    maker's switches, each of which the game reads."""
    drawn = game_source('letsgo_material.rs')
    # The one answer of the game's own: a room's own shell is drawn from behind too, in the picture alone (the owner: "Stay solid")
    shell = re.search(r'fn back_drawn\(.*?\n\}', drawn, re.S)
    assert shell and len(re.findall(r'cull_mode\s*=[^=]', shell[0])) == 1 and 'PREPASS_PIPELINE' in shell[0]
    assert not re.search(r'\.double_sided\s*=[^=]|cull_mode\s*=[^=]', drawn.replace(shell[0], ''))
    switched = game_source('world_material.rs')
    assert 'v["lg"]["no_cast"]' in switched and 'v["lg"]["no_receive"]' in switched and 'lg["caster"]' in drawn


def test_a_beam_a_barrier_and_a_counter_let_s_go_lacks_are_made_by_rule_along_their_cells(tmp_path):
    """R15: a card door is no electric beam: each is made as FireRed draws it: two bars between two posts, a low barrier, a counter."""
    asked = [('gate', dict(cells=[[2, 3], [3, 3], [4, 3]], make='electric_beam')), ('gate', dict(cells=[[8, 7], [9, 7]], make='gym_barrier')),
             ('gate', dict(cells=[[4, 7], [4, 8]], make='counter'))]
    rows, files = make_zone.make_things(asked, dict(zone='z'), None, None, None, None, str(tmp_path), None)
    assert [(r['at'], r['turn'], r['scale'], r['gate']) for r in rows] == [
        ([3.5, 0.0, 3.5], 0, [1, 1, 1], [[2, 3], [3, 3], [4, 3]]), ([9.0, 0.0, 7.5], 0, [1, 1, 1], [[8, 7], [9, 7]]), ([4.5, 0.0, 8.0], 90, [1, 1, 1], [[4, 7], [4, 8]])]
    (beam, beam_of), (bar, bar_of), (counter, counter_of) = (box_of(tmp_path / r['model']) for r in rows)
    assert beam[:2] == [-1.5, 1.5] and 1.0 < beam[3] <= 1.4 and beam_of == ['gate_post', 'gate_beam']
    assert bar[:2] == [-1.0, 1.0] and bar[3] < 1.0 and bar_of == ['gate_barrier']
    assert counter[:2] == [-1.0, 1.0] and 0.6 < counter[3] < 0.9 and counter_of == ['gate_counter']
    assert all(r['model'] in files for r in rows) and any(f.startswith('pictures/') for f in files)


def test_a_counter_made_by_rule_wears_the_zone_s_own_counter(tmp_path):
    maps = [('Texture01', 0)]
    model = dict(textures=['wood'], materials=[dict(name='counter01_shop', shader='FieldObjectShader', maps=maps, switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
    settings = [dict(name='counter01_shop', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='wood', sampler={})])]
    pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', wood=(90, 60, 30, 255)))
    rows, _ = make_zone.make_things([('gate', dict(cells=[[1, 1]], make='counter'))], dict(zone='z'), model, settings, pictures, None, str(tmp_path), None)
    assert box_of(tmp_path / rows[0]['model'])[1] == ['counter01_shop']


def test_an_added_place_is_made_with_a_floor_and_walls_to_its_end(tmp_path):
    """A place Let's Go lacks has no model: the maker stands pieces for it, by rule where no dress file names others."""
    (tmp_path / 'zones').mkdir()
    zone = dict(zone='house', origin=[0, 0], width=4, height=3, cells=['####', '#..#', '####'], floor_kinds={'f': 'ground'}, floor=['....', '.ff.', '....'])
    (tmp_path / 'zones' / 'house.json').write_text(json.dumps(zone))
    said = []
    assert make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=said.append) == ['house'], said
    pieces = json.loads((tmp_path / 'models' / 'house.json').read_text())['pieces']
    floor, wall = sorted({p['model'] for p in pieces}, key=lambda m: box_of(tmp_path / m)[0][3])
    assert [p['at'] for p in pieces if p['model'] == floor] == [[1.5, 0.0, 1.5], [2.5, 0.0, 1.5]]
    assert len([p for p in pieces if p['model'] == wall]) == 6      # the two ends and the two cells above and below; corners are not beside a floor
    assert box_of(tmp_path / floor)[0][:4] == [-0.5, 0.5, pytest.approx(-0.02), 0.0] and box_of(tmp_path / wall)[0][3] > 1


def test_a_floor_of_several_forms_has_the_pieces_of_each(tmp_path):
    """Trainer Tower lays a floor out by its kind of challenge (`forms`): each layout has its own floor and walls."""
    (tmp_path / 'zones').mkdir()
    zone = dict(zone='tower', origin=[0, 0], width=3, height=3, cells=['###', '#.#', '###'], forms=dict(knockout=dict(cells=['###', '..#', '###'])))
    (tmp_path / 'zones' / 'tower.json').write_text(json.dumps(zone))
    assert make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None) == ['tower']
    floors = lambda name: sum(1 for p in json.loads((tmp_path / 'models' / name).read_text())['pieces'] if p['at'][1] == 0 and box_of(tmp_path / p['model'])[0][3] <= 0)
    assert (floors('tower.json'), floors('tower@knockout.json')) == (1, 2)


def test_an_added_cave_wears_the_floor_and_wall_of_a_let_s_go_cave(tmp_path, monkeypatch):
    names = ('greenblend01_com', 'cliff002_01_r020d01_grd004')
    maps = [('Texture01', 0)]
    model = dict(textures=['rock'], materials=[dict(name=n, shader='FieldObjectShader', maps=maps, switches={}, values={}, colors={}) for n in names],
                 groups=[dict(bone=0, mesh=0), dict(bone=0, mesh=1)], bones=[part()],
                 meshes=[mesh(((100, 100), (200, 100), (100, 200))), mesh(((100, 100), (200, 100), (100, 200)))])
    model['meshes'][1]['polys'][0]['material'] = 1
    settings = [dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='rock', sampler={})]) for n in names]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, folder(tmp_path / 'tex', rock=(90, 80, 70, 255))))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'r010d0101.json').write_text(json.dumps(dict(zone='r010d0101', origin=[0, 0], width=4, height=4, source=dict(pack='made/up'))))
    (tmp_path / 'zones' / 'cavern.json').write_text(json.dumps(dict(zone='cavern', kind='cave', origin=[0, 0], width=3, height=3, cells=['###', '#.#', '###'])))
    assert make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None) == ['cavern', 'r010d0101']
    worn_by = {tuple(box_of(tmp_path / p['model'])[1]) for p in json.loads((tmp_path / 'models' / 'cavern.json').read_text())['pieces']}
    assert worn_by == {('greenblend01_com',), ('cliff002_01_r020d01_grd004',)}


def test_furniture_that_answers_and_has_no_piece_is_stood_on_its_cell(tmp_path, monkeypatch):
    """R15: FireRed's text answers there, so a thing of that kind stands there: the named part of a Let's Go room, on the cell, facing the floor."""
    maps = [('Texture01', 0)]
    shape = dict(textures=['wood'], materials=[dict(name='s', shader='FieldObjectShader', maps=maps, switches={}, values={}, colors={})],
                 groups=[dict(bone=1, mesh=0)], bones=[part(), dict(part(), name='bm_picture01', parent=0)], meshes=[mesh(((100, 100), (300, 100), (100, 300)))])
    settings = [dict(name='s', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='wood', sampler={})])]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (shape, settings, folder(tmp_path / 'tex', wood=(90, 60, 30, 255))))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'zones' / 't001r0201.json').write_text(json.dumps(dict(zone='t001r0201', origin=[0, 0], width=4, height=4, source=dict(pack='made/up'))))
    (tmp_path / 'zones' / 'z.json').write_text(json.dumps(dict(zone='z', origin=[0, 0], width=4, height=3, cells=['####', '#..#', '####'],
                                                              spots=[], furniture=[dict(name='bm_tv01', cells=[[2, 0]])])))
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(acts=[dict(cell=[0, 1], behavior=0x94), dict(cell=[2, 0], behavior=0x86)],
                                                                also=[dict(acts=[dict(cell=[1, 0], behavior=0x9C), dict(cell=[1, 1], behavior=0x26),
                                                                                  dict(cell=[2, 1], behavior=0x27)])])))
    said = []
    make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=said.append)
    pieces = json.loads((tmp_path / 'models' / 'z.json').read_text())['pieces']
    made = [p for p in pieces if box_of(tmp_path / p['model'])[1] == ['s']]
    assert [(p['at'], p['turn'], p['scale']) for p in made] == [([0.5, 0.0, 1.5], 90, [0.5, 0.5, 0.5])], said
    # (every answering kind has a piece now, so the example is a behaviour outside the answering set: it is still named, not passed over)
    assert any('0x9c' in line.lower() for line in said), 'a kind nothing is made of yet is named'
    assert not any('0x26' in line or '0x27' in line for line in said), 'thin ice is the floor (cell_things), no furniture'


def test_every_answering_kind_of_firered_s_furniture_has_a_thing_to_stand_there():
    """R15: none of FireRed's answering furniture falls to nothing, on any place: each kind has Let's Go's part of it, or is made by rule."""
    from world import made_furniture
    assert sorted(hex(b) for b in made_furniture.acts.ACTS if b not in made_furniture.FROM and b not in made_furniture.MADE_BY_RULE) == []


def test_an_added_tree_is_a_trunk_with_its_crown_over_it():
    """The added places' trees were bare spikes with the leaves at their foot: the table named a low sprig's material as the crown. A crown
    that does not reach over its trunk makes no tree, and every row of the table that names a tree names the crown that does."""
    def model(crown_top):
        data = struct.pack('<9f', 0, 0, 0, 40, 0, 0, 0, 600, 0) + struct.pack('<9f', 0, crown_top - 100, 0, 40, crown_top - 100, 0, 0, crown_top, 40)
        return dict(textures=[], materials=[dict(name='trunk'), dict(name='crown')], bones=[part()], groups=[dict(bone=0, mesh=0)],
                    meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2]), dict(material=1, faces=[3, 4, 5])], attrs=[dict(type=0, fmt=0, count=3)], data=data)])
    assert make_zone.one_tree(model(400), 'trunk', 'crown') is None      # leaves at the foot
    cut = make_zone.one_tree(model(700), 'trunk', 'crown')[0]
    assert sum(len(p['faces']) for p in cut['meshes'][0]['polys']) == 6
    with open(make_zone.DRESS, encoding='utf-8') as f:
        kinds = json.load(f)['kinds']
    # the crown read from each zone's own model (its mesh reaches over the trunk's top)
    crowns = {'road001': 'tree004_sha', 'gogo_park01': 'tree001_sha', 'forest001': 'tree08_01'}
    rows = {k: (v['from'], v['tree']['crown']) for k, v in kinds.items() if 'tree' in v}
    assert rows and all(crowns[zone] == crown for zone, crown in rows.values()), rows


def test_an_added_route_wears_let_s_go_s_grass_and_one_of_its_trees(tmp_path, monkeypatch):
    """Let's Go's forests are one mesh: a tree is one trunk and the crown about it, cut out, stood where the place's ground ends."""
    names = ('grass01_com_soil01_com', 'area02_tree2_tree_miki', 'tree004_sha')
    maps = [('Texture01', 0)]
    materials = [dict(name=n, shader='FieldObjectShader', maps=maps, switches={}, values={}, colors={}) for n in names]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    at = [(100, 100), (500, 500), (900, 500), (520, 520), (920, 520)]      # grass, two trunks, their crowns
    high = lambda k, dz: (0, 100, 100, 150, 150)[k] if dz else 0      # the trunks a cell high, the crowns over them
    data = b''.join(struct.pack('<3f2f', x + dx, high(k, dz), z + dz, dx / 100, dz / 100) for k, (x, z) in enumerate(at) for dx, dz in ((0, 0), (40, 0), (0, 40)))
    model = dict(textures=['leaf'], materials=materials, groups=[dict(bone=0, mesh=0)], bones=[part()],
                 meshes=[dict(polys=[dict(material=m, faces=[3 * k, 3 * k + 1, 3 * k + 2]) for k, m in enumerate((0, 1, 1, 2, 2))], attrs=attrs, data=data)])
    settings = [dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='leaf', sampler={})]) for n in names]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, folder(tmp_path / 'tex', leaf=(40, 120, 40, 255))))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'road001.json').write_text(json.dumps(dict(zone='road001', origin=[0, 0], width=10, height=10, source=dict(pack='made/up'))))
    (tmp_path / 'zones' / 'isle.json').write_text(json.dumps(dict(zone='isle', kind='route', origin=[0, 0], width=3, height=3, cells=['###', '#.#', '###'])))
    assert make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None) == ['isle', 'road001']
    # the zone's own pieces: D-1557's ground carried past the edges (test_skirt.py) lies outside it
    pieces = [p for p in json.loads((tmp_path / 'models' / 'isle.json').read_text())['pieces'] if 0 <= p['at'][0] < 3 and 0 <= p['at'][2] < 3]
    worn_by = [tuple(box_of(tmp_path / p['model'])[1]) for p in pieces]
    assert set(worn_by) == {('grass01_com_soil01_com',), ('area02_tree2_tree_miki', 'tree004_sha')} and len(pieces) == 5
    tree = next(p for p, w in zip(pieces, worn_by) if len(w) == 2)
    box, _ = box_of(tmp_path / tree['model'])
    assert box[1] - box[0] < 1 and abs(box[0] + box[1]) < 0.5      # one tree, about its own trunk


@pytest.mark.parametrize('name, kind, source, floor, rest', [
    ('house', 'room', 't001r0101', 'floor01_t001r01', ('wall01_t001r01',)),
    ('isle_town', 'town', 'road001', 'grass01_com_soil01_com', ('area02_tree2_tree_miki', 'tree004_sha')),
    ('safari_zone_center', 'route', 'gogo_park01', 'greenblend01_com', ('area02_tree2_tree_miki', 'tree001_sha')),
])
def test_an_added_room_town_and_safari_each_wear_their_own_let_s_go_zone(tmp_path, monkeypatch, name, kind, source, floor, rest):
    names = (floor,) + rest
    maps = [('Texture01', 0)]
    materials = [dict(name=n, shader='FieldObjectShader', maps=maps, switches={}, values={}, colors={}) for n in names]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    data = b''.join(struct.pack('<3f2f', 500 + dx, 100 * k if dz else 0, 500 + dz, dx / 100, dz / 100) for k in range(len(names)) for dx, dz in ((0, 0), (40, 0), (0, 40)))
    model = dict(textures=['leaf'], materials=materials, groups=[dict(bone=0, mesh=0)], bones=[part()],
                 meshes=[dict(polys=[dict(material=m, faces=[3 * m, 3 * m + 1, 3 * m + 2]) for m in range(len(names))], attrs=attrs, data=data)])
    settings = [dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='leaf', sampler={})]) for n in names]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, src, work: (model, settings, folder(tmp_path / 'tex', leaf=(40, 120, 40, 255))))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / (source + '.json')).write_text(json.dumps(dict(zone=source, origin=[0, 0], width=10, height=10, source=dict(pack='made/up'))))
    (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, kind=kind, origin=[0, 0], width=3, height=3, cells=['###', '#.#', '###'])))
    assert name in make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None)
    pieces = json.loads((tmp_path / 'models' / (name + '.json')).read_text())['pieces']
    assert {tuple(box_of(tmp_path / p['model'])[1]) for p in pieces if not p.get('fourth_wall')} - {('bm_combg_made',), ('wall_cap',)} == {(floor,), tuple(sorted(rest))}      # (a room's black lid and the cap on its sill; its south wall apart)


def test_an_added_town_s_door_gets_a_let_s_go_building_of_its_kind_and_no_tree_stands_in_it(tmp_path, monkeypatch):
    """The source town's house is two meshes and a door frame shared with a house far off; it is cut whole, its door cell on FireRed's."""
    names = ('house01', 'rooftile01', 'doorway01', 'grass01_com_soil01_com', 'area02_tree2_tree_miki', 'tree004_sha')
    materials = [dict(name=n, shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={}) for n in names]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]

    def mesh(material, corners):
        data = b''.join(struct.pack('<3f2f', x * 100, y * 100, z * 100, 0, 0) for x, y, z in corners)
        return dict(polys=[dict(material=material, faces=list(range(len(corners))))], attrs=attrs, data=data)

    wall = lambda x0, x1, z, y: [(x0, 0, z), (x1, 0, z), (x0, y, z), (x1, 0, z), (x1, y, z), (x0, y, z)]
    meshes = [mesh(0, wall(3, 7, 3, 3) + wall(3, 7, 5, 3)), mesh(1, wall(3, 7, 4, 2)),      # the house: cells 3..7 x 3..5, its door cell (5, 5)
              mesh(2, wall(4.6, 5.4, 5, 1.5) + wall(14.6, 15.4, 5, 1.5)),
              mesh(3, [(1, 0, 8), (2, 0, 8), (1, 0, 9)]), mesh(4, [(9, 0, 9), (9.4, 0, 9), (9, 2, 9)]), mesh(5, [(9, 2, 9), (9.4, 2, 9), (9, 3, 9)])]
    model = dict(textures=['leaf'], materials=materials, bones=[part()], meshes=meshes, groups=[dict(bone=0, mesh=i) for i in range(6)])
    model['bones'] = [part() for i in range(6)]
    model['groups'] = [dict(bone=i, mesh=i) for i in range(6)]
    settings = [dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='leaf', sampler={})]) for n in names]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, src, work: (model, settings, folder(tmp_path / 'tex', leaf=(40, 120, 40, 255))))
    (tmp_path / 'zones').mkdir()
    write = lambda name, **z: (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, origin=[0, 0], **z)))
    write('town001', width=20, height=12, source=dict(pack='made/up'), doors=[dict(id='town001:door:0', cells=[[5, 5]], to='t001r0101')])
    write('road001', width=20, height=12, source=dict(pack='made/up'))
    cells = ['#' * 12] * 7 + ['#..........#', '#' * 12]
    cells[6] = '######.#####'
    write('isle', kind='town', width=12, height=9, cells=cells, doors=[dict(id='isle:door:0', cells=[[6, 6]], to='isle_house', dir=None)])      # (a door warp has no arrow: what the layers write)
    write('isle_house', kind='room', width=1, height=1, cells=['.'])
    assert 'isle' in make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None)
    pieces = json.loads((tmp_path / 'models' / 'isle.json').read_text())['pieces']
    worn_by = {p['model']: tuple(box_of(tmp_path / p['model'])[1]) for p in pieces}
    house = [p for p in pieces if 'house01' in worn_by[p['model']]]
    assert [(p['at'], sorted(worn_by[p['model']])) for p in house] == [([6.5, 0.0, 6.5], ['doorway01', 'house01', 'rooftile01'])]
    box, _ = box_of(tmp_path / house[0]['model'])
    assert -2.6 < box[0] < -2.4 and 1.4 < box[1] < 1.6      # its own 4 cells about its own door, not the far house's frame
    trees = [tuple(p['at'][::2]) for p in pieces if 'tree004_sha' in worn_by[p['model']]]
    assert trees and not any(4 < x < 8 and 4 < z < 6 for x, z in trees)


def test_a_building_cut_at_its_door_takes_the_walls_and_roof_that_stand_mostly_on_it():
    """Trainer Tower's island: the gym's entrance and windows were cut and its walls and roof, standing a little further back than 0.6 cells
    behind them, were left in Viridian: a roof strip and window slats round the door with no walls. A part mostly on the house is its own."""
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]

    def shape(x0, x1, z0, z1, y):      # a part's footprint x0..x1 by z0..z1, `y` high
        corners = [(x0, 0, z0), (x1, 0, z0), (x0, y, z1), (x1, 0, z0), (x1, y, z1), (x0, y, z1)]
        data = b''.join(struct.pack('<3f2f', x, height, z, 0, 0) for x, height, z in corners)
        return dict(polys=[dict(material=0, faces=list(range(len(corners))))], attrs=attrs, data=data)

    # the door at cell (5, 8): the entrance and the windows stand at it; the walls 0.7 behind them; the next house 1.5 cells off
    parts = [shape(4, 7, 6.8, 8.1, 2), shape(3, 9, 4.8, 7.8, 3), shape(2.9, 9.1, 4.1, 7.2, 3), shape(10.5, 14, 4.8, 7.8, 3)]
    model = dict(materials=[dict(name='wall')], meshes=parts, groups=[dict(bone=i, mesh=i) for i in range(4)])
    house, covers = make_zone.made_buildings.cut(model, lambda bone, point: list(point), (5, 8))
    assert [g['mesh'] for g in house['groups']] == [0, 1, 2], 'the walls behind are in, the next house is not'
    assert covers == (-2.1, -3.9, 4.1, 0.1)


def test_an_added_route_s_door_into_a_cave_gets_let_s_go_s_cave_gate(tmp_path, monkeypatch):
    """FireRed's cave door (no arrow) in a place Let's Go lacks: Let's Go's own cave gate, its parts alone (not the ground, not a far gate),
    stands about the door cell as it stands about its own; an arrow warp is a way through and gets nothing."""
    names = ('cavegate01', 'grass01_com_soil01_com', 'area02_tree2_tree_miki', 'tree004_sha')
    materials = [dict(name=n, shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={}) for n in names]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]

    def shape(material, corners):
        data = b''.join(struct.pack('<3f2f', x * 100, y * 100, z * 100, 0, 0) for x, y, z in corners)
        return dict(polys=[dict(material=material, faces=list(range(len(corners))))], attrs=attrs, data=data)

    wall = lambda x0, x1, z, y: [(x0, 0, z), (x1, 0, z), (x0, y, z), (x1, 0, z), (x1, y, z), (x0, y, z)]
    meshes = [shape(0, wall(3.9, 7.1, 5, 2)), shape(0, wall(16, 19, 5, 2)),      # the gate at the door cell (5, 5), and another far off
              shape(1, [(1, 0, 8), (2, 0, 8), (1, 0, 9)]), shape(2, [(9, 0, 9), (9.4, 0, 9), (9, 2, 9)]), shape(3, [(9, 2, 9), (9.4, 2, 9), (9, 3, 9)])]
    bones = [dict(part(), name=n) for n in ('a_combldg_cave_gate01', 'b_combldg_cave_gate01', 'ground', 'miki', 'crown')]
    model = dict(textures=['leaf'], materials=materials, bones=bones, meshes=meshes, groups=[dict(bone=i, mesh=i) for i in range(5)])
    settings = [dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='leaf', sampler={})]) for n in names]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, src, work: (model, settings, folder(tmp_path / 'tex', leaf=(40, 120, 40, 255))))
    (tmp_path / 'zones').mkdir()
    write = lambda name, **z: (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, origin=[0, 0], **z)))
    write('road010_1', width=20, height=12, source=dict(pack='made/up'), doors=[dict(id='road010_1:door:0', cells=[[5, 5]], to='r010d0101')])
    write('road001', width=20, height=12, source=dict(pack='made/up'))
    cells = ['#' * 12] * 7 + ['#..........#', '#' * 12]
    cells[6] = '######.#####'
    write('isle', kind='route', width=12, height=9, cells=cells,
          doors=[dict(id='isle:door:0', cells=[[6, 6]], to='isle_cave', dir=None), dict(id='isle:door:1', cells=[[10, 7]], to='isle_cave', dir='east')])
    write('isle_cave', kind='cave', width=1, height=1, cells=['.'])
    assert 'isle' in make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None)
    pieces = json.loads((tmp_path / 'models' / 'isle.json').read_text())['pieces']
    worn_by = {p['model']: tuple(box_of(tmp_path / p['model'])[1]) for p in pieces}
    gates = [p for p in pieces if 'cavegate01' in worn_by[p['model']]]
    assert [(p['at'], p['house']) for p in gates] == [([7.0, 0.0, 6.5], 'isle:door:0')]      # one, for the cave door alone, its mouth on the door
    box, _ = box_of(tmp_path / gates[0]['model'])
    assert -1.7 < box[0] < -1.5 and 1.5 < box[1] < 1.7      # this door's gate about its own cell, not the far one


def test_an_outdoor_place_s_own_triangles_are_walked_once(tmp_path, monkeypatch):
    """The stand tops and the ground carried past the edges read the same triangles of the place's own model: they were made twice over."""
    maps = [('Texture01', 0)]
    shape = dict(textures=['wood'], materials=[dict(name='s', shader='FieldObjectShader', maps=maps, switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (300, 100), (100, 300)))])
    settings = [dict(name='s', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='wood', sampler={})])]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (shape, settings, folder(tmp_path / 'tex', wood=(90, 60, 30, 255))))
    real, walked = make_zone.triangles, []

    def counted(model, origin):
        if list(origin) == [3, 0]:
            walked.append(model)
        return real(model, origin)
    monkeypatch.setattr(make_zone, 'triangles', counted)
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'z.json').write_text(json.dumps(dict(zone='z', kind='route', origin=[3, 0], width=4, height=3, cells=['####', '#..#', '####'], source=dict(pack='made/up'), spots=[])))
    said = []
    assert make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=said.append) == ['z'], said
    assert len(walked) == 1, len(walked)


def test_a_sign_is_let_s_go_s_notice_board_and_a_telephone_is_made_by_rule(tmp_path, monkeypatch):
    maps = [('Texture01', 0)]
    shape = dict(textures=['wood'], materials=[dict(name='s', shader='FieldObjectShader', maps=maps, switches={}, values={}, colors={})],
                 groups=[dict(bone=1, mesh=0)], bones=[part(), dict(part(), name='signboard_keiziban_001', parent=0)], meshes=[mesh(((100, 100), (300, 100), (100, 300)))])
    settings = [dict(name='s', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='wood', sampler={})])]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (shape, settings, folder(tmp_path / 'tex', wood=(90, 60, 30, 255))))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'zones' / 'r004d0101.json').write_text(json.dumps(dict(zone='r004d0101', origin=[0, 0], width=4, height=4, source=dict(pack='made/up'))))
    (tmp_path / 'zones' / 'z.json').write_text(json.dumps(dict(zone='z', origin=[0, 0], width=4, height=3, cells=['####', '#..#', '####'], spots=[])))
    signs = [dict(cell=[x, 0], behavior=b) for x, b in zip(range(4), (0x87, 0x88, 0x91, 0x92))]
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(acts=signs + [dict(cell=[0, 1], behavior=0x96)])))
    said = []
    make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=said.append)
    pieces = json.loads((tmp_path / 'models' / 'z.json').read_text())['pieces']
    worn_by = {p['model']: tuple(box_of(tmp_path / p['model'])[1]) for p in pieces}
    assert sorted(p['at'][0] for p in pieces if worn_by[p['model']] == ('s',)) == [0.5, 1.5, 2.5, 3.5], said
    phone = [p for p in pieces if 'phone_body' in worn_by[p['model']]]
    assert [(p['at'], p['turn']) for p in phone] == [([1.0, 0.0, 1.5], 90)], said      # at its wall's face, facing the floor
    box, _ = box_of(tmp_path / phone[0]['model'])
    assert box[1] - box[0] < 0.5 and not any('nothing made' in line for line in said)


def test_a_building_stands_on_no_walked_cell_and_an_island_s_center_is_a_center():
    """Let's Go's houses are deeper than FireRed's: the facade goes back to the door cell's far edge, then the house shrinks."""
    walked_behind = ['.' * 9, '#' * 9, '#' * 9, '####.####', '.' * 9]      # the door cell is (4, 3); two rows of house behind it
    covers, leaf_z = (-2.5, -3.2, 3.5, 0.3), -0.55
    scale, south = made_buildings.fit(walked_behind, (4, 3), covers, leaf_z, taken=set())
    stands = made_buildings.covered((4, 3 + south), [v * scale for v in covers])
    assert stands and all(walked_behind[z][x] == '#' or (x, z) == (4, 3) for x, z in stands) and scale >= 0.8
    assert made_buildings.fit(['#' * 9] * 5, (4, 3), covers, leaf_z, taken=set()) == (1, round(-0.5 - leaf_z, 4))      # room enough: as Let's Go has it
    assert [made_buildings.kind_of(to, dict(kind='room')) for to in ('one_island_center', 'two_island_mart', 'safari_zone_center_rest_house')] == ['center', 'mart', 'house']


def test_a_ground_s_soil_is_opened_by_its_blend_picture_read_by_the_third_coordinates(tmp_path):
    """Let's Go lays grass over soil by BlendTex's alpha: brown patches and paths are its holes. The soil layer carries those coordinates."""
    data = b''
    for x, z, u, v in ((100, 100, 0.1, 0.2), (200, 100, 0.3, 0.2), (100, 200, 0.1, 0.9)):
        data += struct.pack('<3f2f2f2f4f', x, 0, z, 0.25, 0.75, 9.0, 9.0, u, v, 255.0, 255.0, 255.0, 255.0)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2), dict(type=5, fmt=0, count=2), dict(type=7, fmt=0, count=4)]
    maps = [('GrassTex01', 0), ('GroundTex01', 1), ('BlendTex', 2)]
    model = dict(textures=['grass', 'soil', 'holes'], materials=[dict(name='lawn', shader='FieldGroundShader01', maps=maps, switches={}, values={'UV_tex02': 2}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='lawn', shader='FieldGroundShader01', switches={}, values={'UV_tex02': 2}, colors={}, render={},
                     maps=[dict(slot=s, picture=p, sampler={}) for s, p in (('GrassTex01', 'grass'), ('GroundTex01', 'soil'), ('BlendTex', 'holes'))])]
    tex = folder(tmp_path / 'tex', grass=(40, 140, 40, 255), soil=(180, 130, 60, 255), holes=(255, 255, 255, 128))
    j, rows = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    ground, soil = j['meshes'][0]['primitives']
    assert rows(soil['attributes']['TEXCOORD_1'])[0] == pytest.approx((0.1, 0.8))      # counted from the picture's bottom, as every Let's Go model counts
    assert rows(ground['attributes']['TEXCOORD_1'])[0] == pytest.approx((9.0, 9.0))
    lg = j['materials'][soil['material']]['extras']['lg']
    assert lg['soil_mask'] == 1
    assert j['images'][j['textures'][lg['tex'][5]]['source']]['name'] == 'holes'
    assert 'soil_mask' not in j['materials'][ground['material']]['extras']['lg']


def one_layer_lawn(tmp_path, reds, alpha=1.0):
    data = b''
    for (x, z, u, v), red in zip(((100, 100, 0.1, 0.2), (200, 100, 0.3, 0.2), (100, 200, 0.1, 0.9)), reds):
        data += struct.pack('<3f2f2f2f4f', x, 0, z, 0.25, 0.75, 9.0, 9.0, u, v, red * 255.0, 255.0, 255.0, alpha * 255.0)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2), dict(type=5, fmt=0, count=2), dict(type=7, fmt=0, count=4)]
    slots = ('GrassTex01', 'GrassTex02', 'GroundTex01', 'GroundTex02', 'GrassBlendTex', 'BlendTex')
    names = ('grass', 'grass2', 'soil', 'soil2', 'cloud', 'holes')
    colors = {'Alpha_light': [0.25, 0.5, 0.75, 1.0]}
    model = dict(textures=list(names), materials=[dict(name='lawn', shader='FieldGroundShader01', maps=list(zip(slots, range(6))), switches={}, values={'UV_tex02': 2}, colors=colors)],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='lawn', shader='FieldGroundShader01', switches={}, values={'UV_tex02': 2}, colors=colors, render={},
                     maps=[dict(slot=s, picture=p, sampler={}) for s, p in zip(slots, names)])]
    tex = folder(tmp_path / 'tex', **{n: (40 * i + 20, 140, 40, 128 if n == 'holes' else 255) for i, n in enumerate(names)})
    return read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])


def test_a_ground_opened_by_its_blend_picture_is_one_layer(tmp_path):
    """BUG-352e0dbe: the vertex colour is a painted tint, never a soil weight; the mask picture alone says where soil lies (Let's Go's own program)."""
    j, rows = one_layer_lawn(tmp_path, (0.18, 0.51, 1.0), alpha=0.5)
    assert len(j['meshes'][0]['primitives']) == 1
    prim = j['meshes'][0]['primitives'][0]
    assert not any(m['name'].endswith('_soil') for m in j['materials'])
    lg = j['materials'][prim['material']]['extras']['lg']
    assert lg['mix'] == 6
    assert rows(prim['attributes']['TEXCOORD_1'])[0] == pytest.approx((0.1, 0.8))
    colours = rows(prim['attributes']['COLOR_0'])
    assert [c[0] for c in colours] == pytest.approx([0.18, 0.51, 1.0], abs=0.01)
    assert colours[0][3] == pytest.approx(0.5, abs=0.01)


def test_a_lawn_with_no_soil_weight_anywhere_still_takes_its_mask(tmp_path):
    """BUG-9e836fbe, Viridian Forest: a lawn whose tint holds no red had no soil layer, so the mask's tufts and shade never reached it: smooth
    mottled green."""
    j, rows = one_layer_lawn(tmp_path, (0.0, 0.0, 0.0))
    prim, = j['meshes'][0]['primitives']
    assert j['materials'][prim['material']]['extras']['lg']['mix'] == 6
    assert rows(prim['attributes']['TEXCOORD_1'])[0] == pytest.approx((0.1, 0.8))


def test_a_ground_s_alpha_light_is_carried(tmp_path):
    j, _ = one_layer_lawn(tmp_path, (1.0, 1.0, 1.0))
    lg = j['materials'][j['meshes'][0]['primitives'][0]['material']]['extras']['lg']
    assert lg['deep_color'] == pytest.approx([0.25, 0.5, 0.75])


def test_a_sheet_of_ground_over_a_floor_shows_that_floor_in_its_openings(tmp_path):
    """BUG-1d1559bc, Mt. Moon's grey outlines: a path sheet lies just over the cave's floor, its soil cut along its edges; drawn with a pale grass
    of its own under the cut, it showed a square grey outline on the floor. Under the cut is the floor's soil, as round the sheet."""
    data = b''
    for y in (0.0, 0.5):      # the floor, then the sheet half a unit above it
        for x, z, u in ((100, 100, 0.1), (300, 100, 0.3), (100, 300, 0.1)):
            x, z = (x, z) if not y else (x // 2 + 60, z // 2 + 60)
            data += struct.pack('<3f2f2f2f4f', x, y, z, 0.25, 0.75, 9.0, 9.0, u, 0.2, 255.0, 255.0, 255.0, 255.0)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2), dict(type=5, fmt=0, count=2), dict(type=7, fmt=0, count=4)]
    pictures = ('pale', 'earth', 'track', 'holes')
    of = {'floor': [('GrassTex01', 0), ('GroundTex01', 1), ('BlendTex', 3)], 'sheet': [('GrassTex01', 0), ('GroundTex01', 2), ('BlendTex', 3)]}
    model = dict(textures=list(pictures), materials=[dict(name=n, shader='FieldGroundShader01', maps=m, switches={}, values={'UV_tex02': 2}, colors={}) for n, m in of.items()],
                 groups=[dict(bone=0, mesh=0)], bones=[part()],
                 meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2]), dict(material=1, faces=[3, 4, 5])], attrs=attrs, data=data)])
    settings = [dict(name=n, shader='FieldGroundShader01', switches={}, values={'UV_tex02': 2}, colors={}, render={},
                     maps=[dict(slot=s, picture=pictures[k], sampler={}) for s, k in m]) for n, m in of.items()]
    tex = folder(tmp_path / 'tex', **{p: (40 * i + 40, 140, 40, 255) for i, p in enumerate(pictures)})
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    made = [j['materials'][p['material']] for p in j['meshes'][0]['primitives']]
    seen = [(first_picture(j, m), m.get('alphaMode') == 'BLEND') for m in made]
    assert sorted(seen) == [('earth', False), ('earth', True), ('pale', False), ('track', True)], seen


def test_a_material_that_carries_let_s_go_s_shade_tint_says_so(tmp_path):
    """A colour the maker fills in by itself (gf2glb.lg_extras) is no tint of the file's: only a carried Shadow_Color is said."""
    def said_of(colours):
        model = dict(textures=['wall'], materials=[dict(name='wall', shader='FieldCliffShader01', maps=[('Texture01', 0)], switches={}, values={}, colors=colours)],
                     groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
        settings = [dict(name='wall', shader='FieldCliffShader01', switches={}, values={}, colors=colours, render={}, maps=[dict(slot='Texture01', picture='wall', sampler={})])]
        tex = folder(tmp_path / 'tex', wall=(200, 200, 150, 255))
        j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
        return j['materials'][0]['extras']['lg']
    assert said_of({'Shadow_Color': (0.45, 0.45, 0.45)})['tint'] == 1
    assert 'tint' not in said_of({})


@pytest.mark.parametrize('shader, slot, at', [('FieldCliffShader02', 'HightlightMap', 3), ('FieldDefaultShader', 'HighlightMap', 5)])
def test_a_material_s_highlight_picture_is_taken_with_its_light_colour(tmp_path, shader, slot, at):
    def said_of(colours, values, switches={}):
        model = dict(textures=['wall', 'shine'], materials=[dict(name='wall', shader=shader, maps=[('Texture01', 0)], switches=switches, values=values, colors=colours)],
                     groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
        settings = [dict(name='wall', shader=shader, switches=switches, values=values, colors=colours, render={},
                         maps=[dict(slot='Texture01', picture='wall', sampler={}), dict(slot=slot, picture='shine', sampler={})])]
        tex = folder(tmp_path / 'tex', wall=(200, 200, 150, 255), shine=(90, 90, 90, 255))
        j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
        return j, j['materials'][0]['extras']['lg']
    j, lg = said_of({'lightColor': (0.1, 0.2, 0.3)}, {'HighrightMap_Val': 1.25})
    assert lg['gleam'] == pytest.approx([0.1, 0.2, 0.3, 1.25])
    assert j['images'][j['textures'][lg['tex'][at]]['source']]['name'] == 'shine'
    assert said_of({'lightColor': (0.1, 0.2, 0.3)}, {})[1]['gleam'][3] == 1.0
    assert 'gleam' not in said_of({}, {})[1]      # no colour of its own: nothing to add
    # With the highlight from the light's direction switched on, the colour is where the light catches, by the light's own ramp: no
    # flat wash over every lit face (the Center's counter turned pale and its silver front brown).
    assert 'gleam' not in said_of({'lightColor': (1.0, 0.3, 0.05)}, {}, {'LightDir_Hilight': True})[1]


@pytest.mark.parametrize('shader', ['FieldCliffShader01', 'FieldRockShader', 'FieldGroundShader01', 'FieldObjectShader_Emission'])
def test_a_material_whose_shadow_ramp_is_flat_white_says_so(tmp_path, shader):
    def said_of(maps, colors={}, lamp=()):
        model = dict(textures=['wall', 'white', 'grey'], materials=[dict(name='wall', shader=shader, maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                     groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
        settings = [dict(name='wall', shader=shader, switches={}, values={}, colors=colors, render={},
                         maps=[dict(slot='Texture01', picture='wall', sampler={})] + [dict(slot='ShadowToonTable', picture=p, sampler={}) for p in maps]
                         + [dict(slot='EmissionMap', picture=p, sampler={}) for p in lamp])]
        tex = folder(tmp_path / 'tex', wall=(200, 200, 150, 255), white=(255, 255, 255, 255), grey=(90, 90, 90, 255))
        j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
        return j['materials'][0]['extras']['lg']
    assert said_of(['white'])['flat'] == 1
    assert 'flat' not in said_of(['grey']) and 'flat' not in said_of([])
    if shader == 'FieldObjectShader_Emission':      # a lamp's globe or Victory Road's column: what glows keeps the lighting that draws its glow
        assert 'flat' not in said_of(['white'], colors={'EmissionColor': (0.2, 0.6, 1.0)}, lamp=['white'])


def test_a_card_laid_on_the_ground_takes_the_ground_s_flat_light(tmp_path):
    """BUG-5e1a7ca2, MT. MOON 1F: the rubble cards on the floor name the floor's own white shadow ramp. The floor was drawn by that flat
    light and the cards by the standard lighting: grey patches with a straight edge."""
    shader = 'FieldGrassShader02'
    switches, values = {'DiscardEnable': True}, {'BlendMode': 0, 'UVSet01': 1}
    model = dict(textures=['soil', 'white'], materials=[dict(name='rockmask', shader=shader, maps=[('TextureMap01', 0)], switches=switches, values=values, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
    settings = [dict(name='rockmask', shader=shader, switches=switches, values=values, colors={}, render={},
                     maps=[dict(slot=a, picture=p, sampler={}) for a, p in (('TextureMap01', 'soil'), ('ShadowToonTable', 'white'))])]
    tex = folder(tmp_path / 'tex', soil=(160, 142, 111, 255), white=(255, 255, 255, 255))
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    lg = j['materials'][0]['extras']['lg']
    assert lg['kind'] == make_zone.gf2glb.KIND_BLEND2 and lg['flat'] == 1


def test_a_flat_cliff_with_no_light_ramp_keeps_no_picture_where_the_ramp_lies(tmp_path):
    """BUG-1d1559bc, Mt. Moon's striped walls: the game reads a flat cliff's slot 2 as its light ramp and clamps that picture to its
    edge. With no ramp the wall's own picture stayed there, so past its first width the wall was its last column drawn out."""
    colours = {'Base_Color1': (0.5, 0.5, 0.5)}
    model = dict(textures=['wall', 'white'], materials=[dict(name='wall', shader='FieldCliffShader01', maps=[('CliffTex01', 0)], switches={}, values={}, colors=colours)],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
    settings = [dict(name='wall', shader='FieldCliffShader01', switches={}, values={}, colors=colours, render={},
                     maps=[dict(slot=s, picture=p, sampler={}) for s, p in (('CliffTex01', 'wall'), ('ShadowToonTable', 'white'))])]
    tex = folder(tmp_path / 'tex', wall=(200, 200, 150, 255), white=(255, 255, 255, 255))
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    lg = j['materials'][0]['extras']['lg']
    assert lg['flat'] == 1 and lg['kind'] == 2
    assert lg['tex'][2] == -1


def test_the_heal_screen_slides_the_way_a_still_picture_is_moved(tmp_path, monkeypatch):
    """BUG-7387c648, the Center's big screen blue for Let's Go's orange: a still material's move is taken from the coordinate (the made
    offset is minus Tex01_Translate_U), and the screen's clip was handed to the game with the plus sign, so its first frame stood on blue."""
    anm = tmp_path / 'bin' / 'field' / 'model' / 'anm'
    anm.mkdir(parents=True)
    (anm / 'pc_machine_s.gfbanm').write_bytes(b'x')
    monkeypatch.setattr(make_zone.material_anim, 'decode', lambda data: dict(frames=60, fps=30, materials={
        'box_sha': {'Tex01_Translate_U': dict(kind=2, keys=[[0, 0.0625], [59, 1.0]])}}))
    keys = make_zone.screen_tracks(str(tmp_path))['materials']['box_sha']['Tex01_Translate_U']['keys']
    assert keys == [[0, -0.0625], [59, -1.0]]


def test_the_heal_screen_keeps_the_colours_its_clip_turns(tmp_path, monkeypatch):
    """The ball and its rings turn cyan with the screen: the clip's `EmissionColor` and `RimColor` go to the game as the file has them
    (only a coordinate's move is turned in sign)."""
    anm = tmp_path / 'bin' / 'field' / 'model' / 'anm'
    anm.mkdir(parents=True)
    (anm / 'pc_machine_s.gfbanm').write_bytes(b'x')
    colour = dict(kind=2, keys=[[0, [1.0, 0.443, 0.0]], [59, [0.0, 0.635, 1.0]]])
    monkeypatch.setattr(make_zone.material_anim, 'decode', lambda data: dict(frames=60, fps=30, materials={
        'ball_sha': {'Tex01_Translate_U': dict(kind=2, keys=[[0, 0.04], [59, 1.0]]), 'EmissionColor': colour, 'RimColor': colour,
                     'Tex01_Translate_V': dict(kind=2, keys=[[0, 0.0], [59, 0.0]])}}))
    ball = make_zone.screen_tracks(str(tmp_path))['materials']['ball_sha']
    assert sorted(ball) == ['EmissionColor', 'RimColor', 'Tex01_Translate_U']
    assert ball['EmissionColor'] == colour and ball['RimColor'] == colour
    assert ball['Tex01_Translate_U']['keys'] == [[0, -0.04], [59, -1.0]]


@pytest.mark.parametrize('glow, shaded', [(None, True), ([1.0, 0.5, 0.0], False)])
def test_an_emission_object_that_glows_nowhere_is_shaded_as_an_object(tmp_path, glow, shaded):
    """BUG-7387c648, the Center's counter salmon for Let's Go's deep red: FieldObjectShader_Emission wears the object's shadow ramp, and
    with nothing that glows it was lit by the standard lighting, brighter than its picture."""
    shader = 'FieldObjectShader_Emission'
    colours = {'EmissionColor': glow} if glow else {}
    names = [('Texture01', 'wood'), ('ShadowToonTable', 'shade')] + ([('EmissionMap', 'wood')] if glow else [])
    model = dict(textures=['wood', 'shade'], materials=[dict(name='counter', shader=shader, maps=[('Texture01', 0)], switches={}, values={}, colors=colours)],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
    settings = [dict(name='counter', shader=shader, switches={}, values={}, colors=colours, render={},
                     maps=[dict(slot=a, picture=p, sampler={}) for a, p in names])]
    tex = folder(tmp_path / 'tex', wood=(200, 100, 80, 255), shade=(90, 90, 90, 255))
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    lg = j['materials'][0]['extras']['lg']
    assert (lg.get('toon') == 1) is shaded
    assert (lg['tex'][3] >= 0) is shaded


def test_a_rock_that_wears_a_normal_map_carries_tangents_for_the_game_to_read_it(tmp_path):
    """normal-maps-unread: the made file named a rock's normal map, but its meshes had no tangents, so the game drew the mesh's own normal."""
    j, out = draws(tmp_path, 'FieldRockShader02', [('Rock_tex', 'a'), ('NormalMap', 'n')], switches={'NormalMap': True})
    prim = j['meshes'][0]['primitives'][0]
    assert 'normalTexture' in j['materials'][prim['material']]
    a = j['accessors'][prim['attributes']['TANGENT']]
    assert a['type'] == 'VEC4' and a['count'] == j['accessors'][prim['attributes']['POSITION']]['count']
    (tmp_path / 'plain').mkdir()
    plain, _ = draws(tmp_path / 'plain', 'FieldRockShader02', [('Rock_tex', 'a')])
    assert 'TANGENT' not in plain['meshes'][0]['primitives'][0]['attributes']


def test_a_picture_the_game_turns_has_its_up_on_the_other_side():
    pos = [(0.0, 0.0, 0.0), (2.0, 0.0, 0.0), (0.0, 2.0, 0.0)]
    upright = [(0.0, 1.0), (1.0, 1.0), (0.0, 0.0)]
    for t in make_zone.tangents(pos, [(0.0, 0.0, 1.0)] * 3, upright, [0, 1, 2], turned=True):
        assert t == pytest.approx((1.0, 0.0, 0.0, -1.0))


def test_a_tangent_runs_along_the_picture_s_width_and_says_which_way_is_up():
    pos = [(0.0, 0.0, 0.0), (2.0, 0.0, 0.0), (0.0, 2.0, 0.0)]
    normals = [(0.0, 0.0, 1.0)] * 3
    upright = [(0.0, 1.0), (1.0, 1.0), (0.0, 0.0)]      # glTF: v runs down the picture
    for t in make_zone.tangents(pos, normals, upright, [0, 1, 2]):
        assert t == pytest.approx((1.0, 0.0, 0.0, 1.0))
    for t in make_zone.tangents(pos, normals, [(1.0, 1.0), (0.0, 1.0), (1.0, 0.0)], [0, 1, 2]):      # mirrored
        assert t == pytest.approx((-1.0, 0.0, 0.0, -1.0))


def test_a_black_picture_of_soft_alpha_laid_over_a_room_is_a_shade_and_is_blended(tmp_path):
    """Viridian Gym at Giovanni, the player cut off at the legs: the gym's gradient of darkness was cut at half its alpha, a black block."""
    from PIL import Image
    colours = {}
    model = dict(textures=['dark'], materials=[dict(name='ShaderfxShader27', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={'BlendMode': 5}, colors=colours)],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
    settings = [dict(name='ShaderfxShader27', shader='FieldObjectShader', switches={}, values={'BlendMode': 5}, colors=colours, render={},
                     maps=[dict(slot='Texture01', picture='dark', sampler={})])]
    tex = folder(tmp_path / 'tex', dark=(0, 0, 0, 255))
    im = Image.new('RGBA', (4, 4), (0, 0, 0, 255))
    for x in range(4):
        im.putpixel((x, 0), (0, 0, 0, 0))
        im.putpixel((x, 1), (0, 0, 0, 90))
    im.save(os.path.join(tex, 'dark.png'))
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    assert j['materials'][0]['alphaMode'] == 'BLEND'


def test_a_shade_over_a_room_is_read_as_its_picture_is_stored(tmp_path):
    """Viridian Gym's walkway: the gym's darkness stood solid black over the player, where Let's Go shows him whole on the carpet. The game turns
    every object picture's V, so the maker writes a shade's V turned: the two cancel, and the clear end stays where the piece's coordinates say."""
    from PIL import Image
    colours = {}
    model = dict(textures=['dark'], materials=[dict(name='ShaderfxShader27', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={'BlendMode': 5}, colors=colours)],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
    settings = [dict(name='ShaderfxShader27', shader='FieldObjectShader', switches={}, values={'BlendMode': 5}, colors=colours, render={},
                     maps=[dict(slot='Texture01', picture='dark', sampler={})])]
    tex = folder(tmp_path / 'tex', dark=(0, 0, 0, 255))
    im = Image.new('RGBA', (4, 4), (0, 0, 0, 255))
    for x in range(4):
        im.putpixel((x, 0), (0, 0, 0, 0))
        im.putpixel((x, 1), (0, 0, 0, 90))
    im.save(os.path.join(tex, 'dark.png'))

    def first_v(picture_colour=None):
        if picture_colour:
            Image.new('RGBA', (4, 4), picture_colour).save(os.path.join(tex, 'dark.png'))
        j, rows = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / ('world%s' % (picture_colour is not None))), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
        primitive, = j['meshes'][0]['primitives']
        return [v for _, v in rows(primitive['attributes']['TEXCOORD_0'])]

    shade = first_v()
    plain = first_v((200, 40, 40, 255))      # no shade: the file's V as it is, which the game turns
    assert shade == pytest.approx([1.0 - v for v in plain])


def test_a_rock_with_a_flat_shadow_ramp_carries_its_light_ramp_and_colour(tmp_path):
    def said_of(switches):
        colours = {'lightColor': (0.3, 0.25, 0.15), 'Base_Color1': (0.5, 0.5, 0.5)}
        model = dict(textures=['wall', 'white', 'spot'], materials=[dict(name='wall', shader='FieldRockShader', maps=[('Texture01', 0)], switches=switches, values={}, colors=colours)],
                     groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
        settings = [dict(name='wall', shader='FieldRockShader', switches=switches, values={}, colors=colours, render={},
                         maps=[dict(slot=s, picture=p, sampler={}) for s, p in (('Texture01', 'wall'), ('ShadowToonTable', 'white'), ('lightToonTable', 'spot'))])]
        tex = folder(tmp_path / 'tex', wall=(200, 200, 150, 255), white=(255, 255, 255, 255), spot=(200, 200, 200, 255))
        j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
        return j, j['materials'][0]['extras']['lg']
    j, lg = said_of({'LightDir_Hilight': True})
    assert lg['flat'] == 1 and lg['deep_color'] == pytest.approx([0.3, 0.25, 0.15])
    at = j['textures'][lg['tex'][2]]
    assert j['images'][at['source']]['name'] == 'spot' and j['samplers'][at['sampler']]['wrapS'] == 33071
    assert said_of({})[1]['deep_color'] == [0.0, 0.0, 0.0]      # as for objects: the switch says whether the light colour is added at all


def test_an_object_s_material_carries_let_s_go_s_shadow_and_light_ramps(tmp_path):
    """Let's Go lights an object by two ramp pictures and two colours, not by falloff: a room's walls stay pale."""
    maps = [('ShadowToonTable', 0), ('lightToonTable', 1), ('Texture01', 2)]
    colours = {'Shadow_Color': (0.45, 0.45, 0.45), 'lightColor': (0.3, 0.25, 0.15)}
    switches = {'LightDir_Hilight': True}
    model = dict(textures=['shade', 'high', 'wall'], materials=[
        dict(name='wall', shader='FieldObjectShader_room', maps=maps, switches=switches, values={}, colors=colours),
        dict(name='card', shader='FieldObjectShader', maps=[('Texture01', 2)], switches={}, values={}, colors={})],
        groups=[dict(bone=0, mesh=0), dict(bone=0, mesh=1)], bones=[part()],
        meshes=[mesh(((100, 100), (200, 100), (100, 200))), dict(mesh(((200, 200), (300, 200), (200, 300))))])
    model['meshes'][1]['polys'][0]['material'] = 1
    said_ = lambda name, of, on, c: dict(name=name, shader=of, switches=on, values={}, colors=c, render={})
    settings = [dict(said_('wall', 'FieldObjectShader_room', switches, colours), maps=[dict(slot=s, picture=p, sampler={}) for s, p in (('ShadowToonTable', 'shade'), ('lightToonTable', 'high'), ('Texture01', 'wall'))]),
                dict(said_('card', 'FieldObjectShader', {}, {}), maps=[dict(slot='Texture01', picture='wall', sampler={})])]
    tex = folder(tmp_path / 'tex', shade=(90, 90, 90, 255), high=(0, 0, 0, 255), wall=(200, 200, 150, 255))
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    wall, card = (next(m for m in j['materials'] if m['name'] == n) for n in ('wall', 'card'))
    lg = wall['extras']['lg']
    assert lg['toon'] == 1 and lg['deep_color'] == pytest.approx([0.3, 0.25, 0.15]) and lg['shadow'][:3] == pytest.approx([0.45, 0.45, 0.45])
    assert [j['images'][j['textures'][lg['tex'][i]]['source']]['name'] for i in (3, 4)] == ['shade', 'high']
    assert [j['samplers'][j['textures'][lg['tex'][i]]['sampler']]['wrapS'] for i in (3, 4)] == [33071, 33071]
    # A home's wall names no ramp picture and is still Let's Go's object shading: as bright in the sun as turned from it, darkened by cast
    # shadows only. (This asserted no `toon` before: such a wall was lit by falloff and came out greyer than Let's Go's, BUG-11729a3a.)
    lg = card['extras']['lg']
    assert lg['toon'] == 1 and lg['deep_color'] == [0.0, 0.0, 0.0] and lg['tex'][3:5] == [-1, -1]


def test_a_room_copied_under_another_name_wears_the_whole_model_and_so_does_its_source(tmp_path, monkeypatch):
    """An added Center is Let's Go's Center under FireRed's name (layers/added/copy.py): the same source and the same cells, both with a model."""
    maps = [('Texture01', 0)]
    shape = dict(textures=['wood'], materials=[dict(name='s', shader='FieldObjectShader', maps=maps, switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (300, 100), (100, 300)))])
    settings = [dict(name='s', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='wood', sampler={})])]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (shape, settings, folder(tmp_path / 'tex', wood=(90, 60, 30, 255))))
    (tmp_path / 'zones').mkdir()
    for name in ('five_island_center', 't002pc01'):
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, origin=[0, 0], width=4, height=4, source=dict(pack='made/up'))))
    assert sorted(make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None)) == ['five_island_center', 't002pc01']
    for name in ('five_island_center', 't002pc01'):
        assert box_of(tmp_path / 'models' / (name + '.glb'))[1] == ['s'], name


def test_a_floor_switch_and_a_boulder_s_hole_are_stood_flat_in_their_own_walked_cells(tmp_path):
    """Victory Road's switches (0x20) and the holes a boulder falls through (0x66): walked floor the maker draws by rule, nothing blocking."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'zones' / 'z.json').write_text(json.dumps(dict(zone='z', origin=[0, 0], width=4, height=3, cells=['####', '#..#', '####'], spots=[])))
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(acts=[dict(cell=[1, 1], behavior=0x20), dict(cell=[2, 1], behavior=0x66)])))
    said = []
    make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=said.append)
    pieces = json.loads((tmp_path / 'models' / 'z.json').read_text())['pieces']
    by = {tuple(box_of(tmp_path / p['model'])[1]): p for p in pieces if not p.get('dress')}
    switch, hole = by[('switch_rim', 'switch_plate')], by[('hole_soft',)]
    assert switch['at'] == [1.5, 0.0, 1.5] and hole['at'] == [2.5, 0.0, 1.5], said
    for piece in (switch, hole):      # flat on the floor, inside its own cell
        box, _ = box_of(tmp_path / piece['model'])
        assert box[3] <= 0.08 and -0.5 <= box[0] and box[1] <= 0.5 and not [line for line in said if 'nothing made' in line]



def test_a_floor_hole_is_a_soft_dark_opening_with_no_frame():
    """Seafoam 1F: two flat squares read as a black box in a brown frame where Let's Go's hole is soft and dark."""
    import made_gates
    model, settings, folder = made_gates.own('floor_hole', 1)
    assert [m['name'] for m in model['materials']] == ['hole_soft'] and settings[0]['switches'].get('DiscardEnable')
    picture = Image.open(os.path.join(folder, 'hole_soft.png')).convert('RGBA')
    wide = picture.width
    at = lambda x, y: picture.getpixel((int(x * (wide - 1)), int(y * (wide - 1))))
    assert [at(x, y)[3] for x in (0, 1) for y in (0, 1)] == [0] * 4 and at(0.04, 0.5)[3] == 0      # round: nothing at the corners or the sides' edge
    assert max(at(0.5, 0.5)[:3]) <= 20 and at(0.5, 0.5)[3] == 255
    ring = [max(at(0.5 + d, 0.5)[:3]) for d in (0.0, 0.26, 0.34, 0.39)]
    assert ring == sorted(ring) and 30 <= ring[-1] <= 90, ring      # the dark goes over into the floor in steps, no bright rim


def test_a_floor_hole_is_one_flat_face_with_no_edge_to_show_a_square():
    """A block's four sides wore the whole picture squeezed into a centimetre: a thin dark line round each hole, a square."""
    import made_gates
    model = made_gates.own('floor_hole', 1)[0]
    (mesh,) = model['meshes']
    (poly,) = mesh['polys']
    heights = {struct.unpack_from('<3f', mesh['data'], 32 * i)[1] for i in poly['faces']}
    assert len(poly['faces']) == 6 and len(heights) == 1


def test_every_cell_the_layers_shut_has_the_thing_it_names_standing_on_it(tmp_path, monkeypatch):
    """A layer's `blocked` rows were read by nobody: a shut cell with nothing on it, an unseen wall (49 of them on the laid places)."""
    edge = lambda name, length: dict(model='pieces/%s.glb' % name, length=length, top=0, lift=0.0, line=True)
    town = dict(floor={}, wall='pieces/tree.glb', wall_scale=0.5, wall_lift=0.1, edges=dict(b=edge('hedge', 1), f=edge('fence', 2), w=edge('rocks', 2)))
    cave = dict(floor={}, wall='pieces/cavewall.glb')
    monkeypatch.setattr(make_zone, 'kind_dress', lambda romfs, world, work, kind: (cave if kind == 'cave' else town, set()))
    rows = [('fence', 0, 0), ('fence', 1, 0), ('fence', 2, 0), ('rock', 4, 0), ('made_rock', 4, 1), ('bush', 0, 2), ('wall', 2, 2), ('wall', 3, 2), ('tree', 5, 2)]
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(blocked=[dict(cell=[x, z], what=w) for w, x, z in rows[:5]],
                                                               also=[dict(blocked=[dict(cell=[x, z], what=w) for w, x, z in rows[5:]])])))
    asked = make_zone.asked_of(str(tmp_path), 'z')
    assert [what for what, _ in asked] == ['blocked'] * len(rows)

    def stood(kind):
        pieces = make_zone.Pieces('no romfs', str(tmp_path), str(tmp_path))
        made, _ = make_zone.make_things(asked, dict(zone='z', kind=kind, source=dict(pack='made/up')), None, None, None, pieces, str(tmp_path), lambda line: None)
        cells = {}
        for row in made:
            name, (x, _, z) = row['model'][len('pieces/'):-len('.glb')], row['at']
            length = dict(hedge=1, fence=2, rocks=2).get(name)
            long = round(row['scale'][0] * length) if length else 1
            for i in range(long):
                d = i - (long - 1) / 2
                cells[(int(x + d), int(z)) if not row['turn'] else (int(x), int(z + d))] = name
        return cells
    out = stood('town')
    assert [out.get((x, z)) for _, x, z in rows] == ['fence'] * 3 + ['rocks'] * 2 + ['hedge'] * 3 + ['tree']
    inside = stood('cave')
    assert [inside.get((x, z)) for _, x, z in rows] == ['fence'] * 3 + ['cavewall'] * 6


def test_a_ledge_s_hop_wears_let_s_go_s_ledge_and_no_fence(tmp_path, monkeypatch):
    """BUG-4e661329, white fences half sunk: where Let's Go's ground already steps down at FireRed's hop, that step is the ledge and nothing is
    laid on it; where it is flat, Let's Go's own ledge lip lies across the hop, turned to the low side; a fence that is no hop stays a fence."""
    edge = lambda name, length: dict(model='pieces/%s.glb' % name, length=length, top=0, lift=0.0, line=True)
    town = dict(floor={}, wall='pieces/tree.glb', edges=dict(f=edge('fence', 2), l=edge('lip', 1)))
    monkeypatch.setattr(make_zone, 'kind_dress', lambda romfs, world, work, kind: (town, set()))
    south, east = 0x3B, 0x38
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(
        blocked=[dict(cell=c, what='fence') for c in ([1, 2], [3, 2], [5, 2], [7, 2])],
        acts=[dict(cell=[1, 2], behavior=south), dict(cell=[3, 2], behavior=south), dict(cell=[5, 2], behavior=east)])))
    heights = [[100 if x < 3 and z < 2 else 50 for x in range(9)] for z in range(5)]
    pieces = make_zone.Pieces('no romfs', str(tmp_path), str(tmp_path))
    zone = dict(zone='z', kind='route', source=dict(pack='made/up'), cells=['.' * 9] * 5, heights=heights)
    made, _ = make_zone.make_things(make_zone.asked_of(str(tmp_path), 'z'), zone, None, None, None, pieces, str(tmp_path), lambda line: None)
    got = sorted((r['model'][len('pieces/'):-len('.glb')], r['at'][0], r['turn'] % 360) for r in made)
    assert got == [('fence', 7.5, 0), ('lip', 3.5, 0), ('lip', 5.5, 90)], got


def test_a_cave_s_hop_on_flat_ground_wears_let_s_go_s_cave_lip(tmp_path, monkeypatch):
    """BUG-4e661329 in a cave: a hop on flat ground kept our fence there. It wears Let's Go's own low rock lip (Mt. Moon's), turned to the low side."""
    edge = lambda name, length: dict(model='pieces/%s.glb' % name, length=length, top=0, lift=0.0)
    town = dict(floor={}, wall='pieces/tree.glb', edges=dict(f=edge('fence', 2), l=edge('lip', 1), c=edge('rocklip', 1)))
    monkeypatch.setattr(make_zone, 'kind_dress', lambda romfs, world, work, kind: (town, set()))
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(blocked=[dict(cell=[1, 2], what='fence')], acts=[dict(cell=[1, 2], behavior=0x39)])))
    pieces = make_zone.Pieces('no romfs', str(tmp_path), str(tmp_path))
    zone = dict(zone='z', kind='cave', source=dict(pack='made/up'), cells=['.' * 9] * 5, heights=[[0] * 9 for _ in range(5)])
    made, _ = make_zone.make_things(make_zone.asked_of(str(tmp_path), 'z'), zone, None, None, None, pieces, str(tmp_path), lambda line: None)
    assert [(r['model'], r['turn'] % 360) for r in made] == [('pieces/rocklip.glb', 270)], made
    with open(make_zone.DRESS, encoding='utf-8') as f:
        lip = json.load(f)['edges']['c']
    assert lip['from'] == 'r004d0101' and lip['material'].startswith('cliff001') and lip['tall'] <= 0.5


def test_a_ledge_s_hop_on_paving_wears_a_low_kerb_and_no_soil_lip(tmp_path, monkeypatch):
    """Seen wrong (Pewter's and Viridian's streets): the ledge lip's soil and grass teeth lay across the paving. A hop on paved ground is a low
    kerb of stone; on grass it keeps Let's Go's lip."""
    edge = lambda name, length: dict(model='pieces/%s.glb' % name, length=length, top=0, lift=0.0, line=True)
    town = dict(floor={}, wall='pieces/tree.glb', edges=dict(f=edge('fence', 2), l=edge('lip', 1)))
    monkeypatch.setattr(make_zone, 'kind_dress', lambda romfs, world, work, kind: (town, set()))
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(
        blocked=[dict(cell=c, what='fence') for c in ([1, 2], [3, 2])], acts=[dict(cell=c, behavior=0x3B) for c in ([1, 2], [3, 2])])))
    pieces = make_zone.Pieces('no romfs', str(tmp_path), str(tmp_path))
    monkeypatch.setattr(pieces, 'by_rule', lambda kind, length=1: ('pieces/%s.glb' % kind, set(), 0, True))
    zone = dict(zone='z', kind='town', source=dict(pack='made/up'), cells=['.' * 5] * 5, heights=[[100] * 5 for _ in range(5)],
                floor=['abaaa'] * 5, floor_kinds=dict(a='grass', b='tile'))
    made, _ = make_zone.make_things(make_zone.asked_of(str(tmp_path), 'z'), zone, None, None, None, pieces, str(tmp_path), lambda line: None)
    assert sorted((r['model'], r['at'], r['turn']) for r in made) == [('pieces/kerb.glb', [1.5, 1.0, 2.5], 0), ('pieces/lip.glb', [3.5, 1.0, 2.5], 0)], made
    low = made_gates.parts('kerb', 1)
    assert all(y0 == 0.0 and y1 <= 0.12 and x1 - x0 == 1.0 for _, (x0, x1, y0, y1, _, _) in low), low


def test_a_blended_card_whose_picture_is_soft_is_blended_not_cut(tmp_path):
    """Seen wrong (Route 2's path, Cinnabar's gym front): grey stones with hard edges in the dirt. Let's Go blends their card by its picture's
    alpha, which is nearly nowhere whole; cut at a half it stood solid. A card whose picture is whole where it is drawn stays a cut-out."""
    def mode(name, alpha):
        make_zone.WRITTEN.clear()
        here = tmp_path / name
        here.mkdir()
        j, _ = draws(here, 'FieldObjectShader', [('Texture01', name)], values={'BlendMode': 5}, alpha=alpha)
        return j['materials'][0]['alphaMode']
    assert mode('roadstone', [60] * 49 + [0] * 14 + [255]) == 'BLEND'
    assert mode('plant', [255] * 40 + [0] * 24) == 'MASK'


def test_a_room_s_sheet_of_tints_is_multiplied_twice_as_strong(tmp_path, monkeypatch):
    """Seen wrong (Silph's ground floor): the slate tiles lay half again as pale as Let's Go's, by about the tint of each tile's swatch on the
    room's second picture. That sheet is written multiplied by itself; a sheet of marks (mostly white) is as it was."""
    (tmp_path / 'hall').mkdir()
    maps = [('Texture01', 'slate'), ('Texture02', 'tints')]
    blend = dict(values={'TextureBlendType': 2, 'Tex02_UV': 1}, switches={'TextureBlend': True})
    seen = make_zone.tint_sheet
    monkeypatch.setattr(make_zone, 'tint_sheet', lambda path: True)      # the fixture's pictures are of one colour
    j, _ = draws(tmp_path / 'hall', 'FieldObjectShader_room', maps, **blend)
    at = j['materials'][0]['extras']['lg']['tex'][2]
    assert j['images'][j['textures'][at]['source']]['name'] == 'tints__twice'
    with Image.open(tmp_path / 'hall' / 'tex' / 'tints__twice.png') as im:
        assert im.getpixel((0, 0)) == (20 * 20 // 255, 90 * 90 // 255, 40 * 40 // 255, 255)
    swatches = Image.new('RGBA', (64, 64))
    swatches.putdata([(100 + 2 * x, 100 + 2 * y, 150, 255) for y in range(64) for x in range(64)])
    marks = Image.new('RGBA', (64, 64), (255, 255, 255, 255))
    marks.paste(swatches.crop((0, 0, 64, 16)), (0, 0))
    cut = swatches.copy()
    cut.putalpha(100)
    for name, picture, expected in (('tints', swatches, True), ('marks', marks, False), ('cut', cut, False), ('one', Image.new('RGBA', (64, 64), (40, 40, 40, 255)), False)):
        picture.save(tmp_path / (name + '.png'))
        assert seen(str(tmp_path / (name + '.png'))) is expected, name


def test_a_harbour_s_ferry_house_is_a_low_house_as_wide_as_fire_red_s_cells_with_its_front_at_the_door(tmp_path):
    """The Sevii harbours are walked into going south: FireRed's flat red roof over the water is a low house. It was Cerulean's gym, of which
    only the glass showed."""
    cells = ['~~~~~...~~~~~'] * 4 + ['~~~~~###~~~~~'] * 3 + ['~~~~~~~~~~~~~'] * 4
    zone = dict(zone='isle', kind='town', width=13, height=11, cells=cells, doors=[dict(id='isle:door:0', cells=[[6, 3]], to='isle_harbor', dir='south')])
    asked = []

    class Houses:
        def building(self, source, to, *cut):
            asked.append(to)
            return 'pieces/house.glb', set(), (-2.0, -3.0, 3.0, 1.0), 0.0, None
    rows, _, taken = make_zone.buildings(zone, {'isle': zone, 'isle_harbor': dict(kind='room')}, Houses())
    with open(make_zone.DRESS, encoding='utf-8') as f:
        assert asked == [json.load(f)['buildings']['ferry']['door']]
    row, size = rows[0], 0.6
    deep = 0.75      # FireRed's three rows, a house four deep
    assert len(rows) == 1 and row['house'] == 'isle:door:0' and row['turn'] == 180 and row['scale'] == [size, size, deep], 'three cells, a house five wide'
    # turned half round about its own place: its front edge is at the door's south edge, its middle over the three cells
    assert row['at'][2] - deep * (1.0 - 0.5) == 4 and row['at'][2] + deep * (3.0 + 0.5) == 7 and row['at'][0] - size * ((-2.0 + 3.0) / 2 - 0.5) == 6.5
    assert {(5, 4), (6, 4), (7, 4)} <= taken
    # its roof alone stands over the sea: a house at its full height south of the door stood between the camera and RED
    assert row['at'][1] == round(-make_zone.FERRY_SINK * size, 4)


@pytest.mark.parametrize('below', [['~~~~~###~~~~~'] + ['~~~~#####~~~~'] * 2, ['~~~~~###~~~~~']])
def test_a_ferry_house_keeps_its_full_width_where_the_first_row_s_end_cells_are_walked(below):
    """Two Island and One Island: FireRed marks the hall's two end cells of the first row walked, water and wall all round them. The width was
    read from that row's blocked cells alone and the house stood at 0.6 of its size. (One Island's map ends after that row.)"""
    cells = ['~~~~~...~~~~~'] * 4 + ['~~~~' + below[0][4:9].replace('~', '.') + '~~~~'] + below[1:]
    zone = dict(zone='isle', kind='town', width=13, height=len(cells), cells=cells, doors=[dict(id='isle:door:0', cells=[[6, 3]], to='isle_harbor', dir='south')])

    class Houses:
        def building(self, source, to, *cut):
            return 'pieces/house.glb', set(), (-2.0, -3.0, 3.0, 1.0), 0.0, None
    rows, _, _ = make_zone.buildings(zone, {'isle': zone, 'isle_harbor': dict(kind='room')}, Houses())
    assert rows[0]['scale'] == [1, 1, 0.75 if len(below) > 1 else 0.25], 'five cells, a house five wide, as deep as FireRed\'s rows'
    assert rows[0]['at'][0] - ((-2.0 + 3.0) / 2 - 0.5) == 6.5, 'its middle over the five'


def test_what_is_read_of_one_model_is_let_go_before_the_next_zone_is_made(tmp_path, monkeypatch):
    """gf2glb keeps every mesh it has decoded until it is told to let go. The maker makes every zone of the world in one process: held over
    them all, the stage's memory passed 11 GB."""
    import gc
    import weakref
    import gf2glb

    class Alive(dict):      # a mesh that can be counted as long as anything holds it
        pass
    meshes, alive = [], []
    maps = [('Texture01', 0)]
    settings = [dict(name='s', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='wood', sampler={})])]

    def read_source(romfs, source, work):      # a model of its own for every zone
        model = dict(textures=['wood'], materials=[dict(name='s', shader='FieldObjectShader', maps=maps, switches={}, values={}, colors={})],
                     groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[Alive(mesh(((100, 100), (300, 100), (100, 300))))])
        meshes.append(weakref.ref(model['meshes'][0]))
        return model, settings, folder(tmp_path / 'tex', wood=(90, 60, 30, 255))
    monkeypatch.setattr(make_zone, 'read_source', read_source)
    (tmp_path / 'zones').mkdir()
    names = ['z%d' % n for n in range(6)]
    for name in names:
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, origin=[0, 0], width=4, height=4, source=dict(pack='made/' + name))))
    held = []
    caches = lambda: (gf2glb._FILES, gf2glb._MODELS, gf2glb._DECODED, gf2glb._COMPS, gf2glb._CANOPY, gf2glb._OWNERS, gf2glb._PICTURES, gf2glb._SOURCES, gf2glb._KEPT)
    for cache in caches():
        cache.clear()
    def after_each(line):
        if ' made (' in line:
            gc.collect()
            held.append(sum(map(len, caches())))
            alive.append(sum(ref() is not None for ref in meshes))
    make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=after_each)
    assert held == [0] * len(names) and max(alive) <= 1 and len(meshes) == len(names), 'no zone\'s mesh outlives the next zone'


def test_a_fire_red_building_with_no_door_is_built_and_no_roof_cell_is_left_bare(tmp_path):
    """FireRed's roof or house wall ('h') that no door's building covers is a building all the same: scenery, so no door leaf. A cell too
    narrow for a house, or beside one, gets a hedge: never an unseen wall on bare ground."""
    cells = ['.' * 12, '.####.......', '.####.......', '.####....#..', '.' * 12]
    walls = ['.' * 12, '.hhhh.......', '.hhhh.......', '.hhhh....h..', '.' * 12]
    zone = dict(zone='isle', kind='town', width=12, height=5, cells=cells, walls=walls, doors=[])

    class Houses:
        def building(self, source, to, *cut):
            return 'pieces/house.glb', set(), (-1.5, -2.5, 2.5, 0.5), 0.0, ('leaf.gfbmdl', [0, 0, 0], 0)

        def piece(self, *a, **k):
            raise AssertionError('a building with no door has no door leaf')
    rows, _, taken = make_zone.buildings(zone, {'isle': zone}, Houses())
    assert [row['model'] for row in rows] == ['pieces/house.glb'] and 'door' not in rows[0] and 'house' not in rows[0]
    roof = {(x, z) for z, row in enumerate(walls) for x, c in enumerate(row) if c == 'h'}
    walked = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '.'}
    assert len(taken & roof) >= 8 and not taken & walked
    dress = dict(floor={'ground': 'pieces/floor.glb'}, wall='pieces/tree.glb',
                 edges=dict(b=dict(model='pieces/hedge.glb', length=1, top=0, line=True), h=dict(model=None, length=1, top=0)))
    out = make_zone.dressed(zone, dress, taken)
    hedged = {(int(row['at'][0]), int(row['at'][2])) for row in out if row['model'] == 'pieces/hedge.glb'}
    assert roof - taken - hedged == set() and (9, 3) in hedged


def test_a_harbour_s_roof_is_its_hall_s_and_no_second_house_stands_in_the_sea(tmp_path):
    """Two Island: FireRed's red roof ('h') below the harbour door was not covered by the hall, so a second house was built for it, on the
    water beside the pier."""
    cells = ['~~~~~...~~~~~'] * 4 + ['~~~~~###~~~~~'] * 2 + ['~~~~~~~~~~~~~'] * 6
    walls = ['.' * 13] * 4 + ['.....hhh.....'] + ['.' * 13] * 7
    zone = dict(zone='isle', kind='town', width=13, height=12, cells=cells, walls=walls, doors=[dict(id='isle:door:0', cells=[[6, 3]], to='isle_harbor', dir='south')])

    class Halls:
        def building(self, source, to, *cut):
            return 'pieces/hall.glb', set(), (-0.5, 0.5, 0.5, 1.5), 0.0, None

        def piece(self, *a, **k):
            return None
    rows, _, taken = make_zone.buildings(zone, {'isle': zone, 'isle_harbor': dict(kind='room')}, Halls())
    assert [row.get('house') for row in rows] == ['isle:door:0'] and {(5, 4), (6, 4), (7, 4)} <= taken


def test_tall_grass_the_layers_lay_where_the_zone_has_none_is_let_s_go_s_clump_on_each_cell(tmp_path):
    """Route 21's north has FireRed's grass and Let's Go's zone none: the layers list the cells (`grass`), the maker stands the clumps."""
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(grass=[[1, 0], [2, 0]], also=[dict(grass=[[3, 1]])])))
    asked = make_zone.asked_of(str(tmp_path), 'z')
    assert asked == [('grass', [1, 0]), ('grass', [2, 0]), ('grass', [3, 1])]
    stood = []

    class Grass:
        def piece(self, name, *a, **k):
            stood.append(name)
            return 'pieces/clump.glb', set(), []
    zone = dict(zone='z', kind='route', width=4, height=2, cells=['....', '....'], heights=[[0] * 4, [0, 0, 0, 200]], spots=[])
    said = []
    made, files = make_zone.make_things(asked, zone, None, None, None, Grass(), str(tmp_path), said.append)
    assert [(row['model'], row['at']) for row in made] == [('pieces/clump.glb', [1.5, 0.0, 0.5]), ('pieces/clump.glb', [2.5, 0.0, 0.5]), ('pieces/clump.glb', [3.5, 2.0, 1.5])]
    assert set(stood) == {'enc_grass01.gfbmdl'} and 'pieces/clump.glb' in files and not said
    zone['spots'] = [dict(kind='plant', model='enc_grass02.gfbmdl', cells=[[0, 0]])]      # a zone with grass of its own lays its own kind
    stood.clear()
    make_zone.make_things(asked, zone, None, None, None, Grass(), str(tmp_path), said.append)
    assert set(stood) == {'enc_grass02.gfbmdl'}


def test_a_zone_whose_model_is_refused_is_still_drawn_from_plain_pieces(tmp_path):
    # the maker could not read this zone's source: it is not left as an empty void, its floor and walls are pieces, as an added place's
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    zone = dict(zone='isle', kind='room', origin=[0, 0], width=3, height=3, cells=['###', '#.#', '###'], source=dict(room='no/such'))
    (world / 'zones' / 'isle.json').write_text(json.dumps(zone))
    said = []
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append) == []
    assert sum('refused' in line for line in said) == 1, said
    pieces = json.loads((world / 'models' / 'isle.json').read_text())['pieces']
    assert [1.5, 0.0, 1.5] in [p['at'] for p in pieces] and len(pieces) > 1
    assert all((world / p['model']).is_file() for p in pieces)


def test_only_the_named_zones_are_made_and_the_others_left_as_they_are(tmp_path, monkeypatch):
    model, settings, _ = made_up()
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings), folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    spot = lambda n: dict(id='%s:plant:0' % n, kind='plant', cell=[0, 0], at=[9, 9, 9], model='enc', cells=[[0, 0]])
    for name in ('A', 'B'):
        (world / 'zones' / (name + '.json')).write_text(json.dumps(dict(origin=[0, 0], width=1, height=1, heights=[[0]], spots=[spot(name)])))
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=lambda line: None, only=['B']) == ['B']
    assert not (world / 'models' / 'A.json').exists()
    with pytest.raises(ValueError, match='C'):
        make_zone.make_world('no romfs', str(world), str(tmp_path), log=lambda line: None, only=['C'])


def test_a_cave_s_shut_cells_are_let_s_go_s_rock_by_their_shape_not_a_block_each():
    """The cave's walls were one upright block a cell: with rock pieces in its dress every shut cell is rock and takes them by its run's shape."""
    zone = dict(zone='den', width=6, height=2, cells=['######', '......'], heights=[[0] * 6, [0] * 6])
    edge = dict(model='pieces/long.glb', length=2, top=1.0, lengths={2: [('pieces/long.glb', 0.0), ('pieces/other.glb', 0.0)], 1: [('pieces/one.glb', 0.0)]}, corner=None)
    dress = dict(floor={'ground': 'pieces/floor.glb'}, wall='pieces/block.glb', edges={'r': edge}, rock=True)
    out = make_zone.dressed(zone, dress)
    assert not [p for p in out if p['model'] == 'pieces/block.glb']
    faces = [p for p in out if p['model'] in ('pieces/long.glb', 'pieces/other.glb')]
    assert sorted(p['at'][0] for p in faces if p['turn'] == 0) == [1.0, 3.0, 5.0]
    assert sorted(p['at'][0] for p in out if p['model'] == 'pieces/floor.glb' and p['at'][1] == 1.0) == [x + 0.5 for x in range(6)]
    assert any(p['model'] == 'pieces/block.glb' for p in make_zone.dressed(zone, dict(dress, edges={})))      # no rock cut: the blocks


def test_an_added_room_s_back_and_side_walls_are_let_s_go_s_and_what_stands_free_stays_a_block():
    """A room's walls were one upright block a cell. With wall cuts in its dress the walls of its outline take them on the sides Let's Go's rooms
    have walls (none on the near side, which the camera looks over); a shut cell standing free in the room keeps the low block."""
    zone = dict(zone='house', width=6, height=5, cells=['######', '#....#', '#.#..#', '#....#', '####.#'], heights=[[0] * 6] * 5)
    edge = dict(model='pieces/long.glb', length=2, top=0, faces=[0, 90, 270], lengths={2: [('pieces/long.glb', 0.0)], 1: [('pieces/one.glb', 0.0)]}, corner=None)
    dress = dict(floor={'ground': 'pieces/floor.glb'}, wall='pieces/block.glb', edges={'r': edge}, rock=True)
    out = make_zone.dressed(zone, dress)
    cuts = [p for p in out if p['model'] in ('pieces/long.glb', 'pieces/one.glb')]
    assert {p['turn'] for p in cuts} == {0, 90, 270}
    assert not [p for p in cuts if p['at'][0] in (2.0, 2.5) and p['at'][2] == 3], 'the free cell has no tall wall'
    blocks = {(p['at'][0], p['at'][2]) for p in out if p['model'] == 'pieces/block.glb'}
    assert (2.5, 2.5) in blocks and (2.5, 4.5) in blocks, 'the free cell and the near side keep the block'


def test_an_added_room_s_low_wall_wears_the_wall_s_skirting_and_top_on_the_sides_one_sees():
    """The low block of a shut cell standing free was bare: it wears the same cut of the wall, as low as the block, just outside its open faces."""
    zone = dict(zone='house', width=5, height=4, cells=['#####', '#...#', '#.#.#', '#...#'], heights=[[0] * 5] * 4)
    edge = dict(model='pieces/long.glb', length=2, top=0, faces=[0, 90, 270], lengths={2: [('pieces/long.glb', 0.0)], 1: [('pieces/one.glb', -0.5)]},
                corner=None, low=0.5)
    dress = dict(floor={'ground': 'pieces/floor.glb'}, wall='pieces/block.glb', edges={'r': edge}, rock=True)
    low = [p for p in make_zone.dressed(zone, dress) if p['scale'] == [1, 0.5, 1]]
    assert sorted((p['turn'], p['at']) for p in low) == [(0, [2.5, -0.25, 3.04]), (90, [3.04, -0.25, 2.5]), (270, [1.96, -0.25, 2.5])]
    assert {p['model'] for p in low} == {'pieces/one.glb'}


def test_an_added_room_wears_the_wall_of_let_s_go_s_room_of_its_own_kind():
    """A Center, a Mart, a gym, a cave room and a home all wore one house's wall: FireRed's second tileset says which room it is."""
    of = lambda tileset, kind='room', name='x': make_zone.dress_kind(dict(zone=name, kind=kind, **({'tileset': tileset} if tileset else {})))
    # (the Trainer Tower wears its own kind since its one design: the gym's room with the Center's counter)
    assert [of('pokemon_center'), of('mart'), of('department_store'), of('trainer_tower'), of('pewter_gym'), of('cave'), of('generic_building_2'), of(None)] == [
        'room_center', 'room_mart', 'room_mart', 'room_tower', 'room_gym', 'cave', 'room', 'room']
    # the Seven Island house is the one room with the Seafoam pictures (FireRed's shut door): a home, not a cave
    assert of('seafoam_islands', name='seven_island_house_room1') == 'room_warden'      # the warden's home: the nearest Let's Go room
    assert of('mart', kind='cave') == 'cave' and of('cave', kind='town') == 'town' and of(None, kind='route', name='safari_center') == 'safari'
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    for kind, own in (('room_center', 't002pc01'), ('room_mart', 't002fs01'), ('room_gym', 't002gym01')):
        entry = table['kinds'][kind]
        assert kind in table['made'] and entry['from'] == entry['rock']['from'] == own and entry['rock']['faces'] == [0, 90, 270]
    # the nine harbour halls wore the Viridian house: the design's row is Let's Go's dock room (the S.S. Anne's quay), once for all of them
    harbor = table['kinds'].get('room_harbor', {})
    assert of('island_harbor') == 'room_harbor' and 'room_harbor' in table['made'] and (harbor['from'], harbor['floor'], harbor['wall']) == (
        't006r0301', 'asphalt01_area02', 'tile03_01_area09')


def test_the_maker_counts_every_place_it_passes_kept_ones_too(tmp_path, monkeypatch):
    """Setup's bar moves by places: each place is counted once, one a stopped or earlier run made included."""
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    (tmp_path / 'zones').mkdir()
    for name in ('a', 'b'):
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, origin=[0, 0], width=1, height=1, cells=['.'])))
    counted = []
    run = lambda: make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None, tick=lambda done, of: counted.append((done, of)))
    run()
    assert counted == [(1, 2), (2, 2)]
    del counted[:]
    run()
    assert counted == [(1, 2), (2, 2)], 'the kept ones are counted'


def test_a_kept_zone_s_people_leave_the_crowns_again(tmp_path, monkeypatch):
    """An update lays the layers anew and keeps the zones it need not make: their people stood in the leaves, on an updated install alone."""
    asked = []
    monkeypatch.setattr(make_zone.under_crowns, 'clear_layers', lambda world, name, zone, rows, own=True: asked.append((name, rows, own)))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'models').mkdir()
    zone = dict(zone='r', kind='route', cells=['.'], source=dict(pack='made/up'))
    (tmp_path / 'models' / 'r.json').write_text(json.dumps(dict(pieces=['as kept'])))
    make_zone.lay_again(str(tmp_path), 'r', zone, None, None)
    (tmp_path / 'models' / 'r.letsgo.json').write_text(json.dumps(dict(pieces=['the maker s own'])))      # dressed since
    make_zone.lay_again(str(tmp_path), 'r', zone, None, None)
    make_zone.lay_again(str(tmp_path), 'h', dict(zone='h', kind='room', cells=['.']), None, None)
    assert asked == [('r', ['as kept'], True), ('r', ['the maker s own'], True)]


def test_the_route_s_and_the_town_s_dress_has_a_path_floor_of_let_s_go_s_soil(tmp_path, monkeypatch):
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    assert table['kinds']['route']['path'] == table['kinds']['town']['path'] == 'soil01_com'
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'road001.json').write_text(json.dumps(dict(source=dict(pack='made/up'))))
    names = [table['kinds']['route']['floor'], 'soil01_com', 'trunk', 'crown']
    few = tmp_path / 'dress.json'
    few.write_text(json.dumps(dict(made=['route'], kinds=dict(route=dict(table['kinds']['route'], tree=dict(trunk='trunk', crown='crown'))))))
    monkeypatch.setattr(make_zone, 'DRESS', str(few))
    model = dict(materials=[dict(name=n) for n in names], textures=[])
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, [], str(tmp_path)))
    monkeypatch.setattr(make_zone, 'Pictures', lambda world, texdir: None)
    monkeypatch.setattr(make_zone, 'triangles', lambda *a: [])
    monkeypatch.setattr(make_zone, 'repeat_of', lambda *a: 1.0)
    monkeypatch.setattr(make_zone.made_gates, 'parts', lambda kind, n: [(0, None)])
    monkeypatch.setattr(make_zone.made_gates, 'built', lambda kind, blocks, textures, materials: blocks[0][0])
    monkeypatch.setattr(make_zone, 'zone_glb', lambda built, *a: (('material %s' % built).encode(), []))
    monkeypatch.setattr(make_zone, 'write', lambda path, data: None)
    monkeypatch.setattr(make_zone, 'worn', lambda data: set())
    monkeypatch.setattr(make_zone, 'one_tree', lambda *a: ('tree', (0, 0), 0.0))
    monkeypatch.setattr(make_zone, 'footprint', lambda tree: 1.0)
    dress, files = make_zone.kind_dress('romfs', str(tmp_path), str(tmp_path), 'route')
    assert dress['floor']['ground'] != dress['floor']['path'] and dress['floor']['path'] in files


def test_a_hung_thing_is_made_once_and_not_at_all_where_the_room_has_its_own():
    """BUG-893e1a13: FireRed's two-cell town map was made twice side by side, and beside the room's own picture of the map."""
    from world import made_furniture
    two = [{"cell": [1, 0], "behavior": 0x85}, {"cell": [2, 0], "behavior": 0x85}]
    assert made_furniture.lacking(two, {}) == [((1, 0), 0x85)]
    own = {"furniture": [{"name": "made_obj/bm_picture01", "cells": [[5, 0]]}]}
    assert made_furniture.lacking([{"cell": [2, 1], "behavior": 0x94}], own) == []
    assert made_furniture.lacking([{"cell": [1, 0], "behavior": 0x81}, {"cell": [2, 0], "behavior": 0x81}], {}) == [((1, 0), 0x81), ((2, 0), 0x81)]


def test_a_sign_two_cells_wide_is_one_board_and_none_stands_before_a_doorway():
    """BUG-5e1a7b79: Viridian's Mart and Cerulean's Center had two boards side by side, the second over the glass door."""
    from world import made_furniture
    pair = [{"cell": [3, 2], "behavior": 0x88}, {"cell": [4, 2], "behavior": 0x88}]
    assert made_furniture.lacking(pair, {}) == [((3, 2), 0x88)]
    assert made_furniture.lacking(pair, {"doors": [{"cells": [[3, 3]]}]}) == [((4, 2), 0x88)]
    assert made_furniture.lacking(pair[:1], {"doors": [{"cells": [[3, 3]]}]}) == []


def test_a_small_thing_lies_on_the_holder_under_it_or_on_the_floor():
    """BUG-1a24b07d: never at a height with nothing under it."""
    from world import made_furniture
    zone = {"furniture": [{"name": "made_obj/bm_desk01", "cells": [[3, 2]]}]}
    assert made_furniture.lift(0x9B, (3, 2), zone, 0.8) == 0      # the desk holds it at the height it has in its own room
    assert made_furniture.lift(0x9B, (5, 2), zone, 0.8) == -0.8   # nothing under it: down to the floor
    assert made_furniture.lift(0x85, (5, 2), zone, 1.4) == 0      # a hung thing stays on its wall
    assert made_furniture.lacking([{"cell": [3, 2], "behavior": 0x9B}], {"furniture": [{"name": "made/cup01", "cells": [[5, 0]]}]}) == []


def test_a_cup_on_a_cell_the_desk_s_top_does_not_reach_stands_on_the_desk_beside_it(monkeypatch):
    """Cinnabar's Lab: a desk's box took in the chair's cell beside it, and the cup hung at desk height over the chair's seat."""
    class Fake:
        low, size, wide = {'cup': 0.65}, {}, {}

        def part(self, zone, word, one=False):
            return 'cup', [], 0.3, False

    top = [((0.0, 0.67, 1.0), (1.0, 0.67, 1.0), (1.0, 0.67, 2.0)), ((0.0, 0.67, 1.0), (1.0, 0.67, 2.0), (0.0, 0.67, 2.0))]      # over cell (0, 1) alone
    monkeypatch.setattr(make_zone, 'furniture_faces', lambda model, origin: iter(top))
    zone = {'zone': 'made', 'origin': [0, 0], 'cells': ['...', '.#.', '...'], 'furniture': [{'name': 'made_obj/desk02', 'cells': [[0, 1], [1, 1]]}]}
    cup = [('act', {'cell': [1, 1], 'behavior': 0x9B})]
    out, _ = make_zone.make_things(cup, zone, {'materials': []}, None, None, Fake(), 'nowhere', print)
    assert [(p['model'], p['at']) for p in out] == [('cup', [0.75, 0.0, 1.5])]      # the nearest spot the desk's top holds it whole
    monkeypatch.setattr(make_zone, 'furniture_faces', lambda model, origin: iter([]))
    out, _ = make_zone.make_things(cup, zone, {'materials': []}, None, None, Fake(), 'nowhere', print)
    assert [p['at'] for p in out] == [[1.5, 0.0, 1.5]], 'no surface read anywhere: it stays where FireRed has it'


def test_firered_s_computer_is_the_centers_pc_on_its_desk_at_their_own_size():
    """OWNER 12-24: "Why wasn't the previous pc in pkmn centers used?": the computer is the one the Center wore before, the monitor on its
    low desk (r025r0101), never shrunk to a cell. (The one cut from the healing machine was a thin frame at the floor, no screen.)"""
    class Fake:
        low, size, wide = {}, {}, {}

        def part(self, zone, word, one=False):
            assert zone == 'r025r0101' and set(word.split('|')) == {'pc01_1', 'bm_desk02_1'} and not one, (zone, word)
            return 'computer', ['pictures/screen.png'], 1.76, False

        def piece(self, name, parts=None):
            raise AssertionError('cut from a placed model: %s' % name)

    zone = {'zone': 'made', 'cells': ['###', '#.#', '...'], 'heights': [[50] * 3] * 3}
    for asked in [('act', {'cell': [1, 0], 'behavior': 0x83})], [('pc', [1, 0])]:
        out, files = make_zone.make_things(asked, zone, None, None, None, Fake(), 'nowhere', print)
        assert [(p['model'], p['at'], p['scale']) for p in out] == [('computer', [1.88, 0.5, 0.5], [1, 1, 1])]
        assert {'computer', 'pictures/screen.png'} <= set(files)


def test_a_computer_stands_clear_of_the_counter_beside_it():
    """The checker saw the Center's desk inside the counter (BUG-eda610d3): Let's Go's counter is drawn into the PC's cell. The desk goes to
    the free side by as much as it takes, whole and on the floor; where neither side has its width it keeps to the free end."""
    class Fake:
        low, size = {}, {}

        def part(self, zone, word, one=False):
            return 'computer', [], 1.76, False

    def lay(left, right):
        return [(p['at'], p['scale']) for p in make_zone.computer(Fake(), 12, 4, 0.0, 0, (left, right))[0]]

    assert lay(9.0, 16.0) == [([12.88, 0.0, 4.5], [1, 1, 1])]                    # free: it lies over its cell and the next
    assert lay(12.43, 15.0) == [([13.31, 0.0, 4.5], [1, 1, 1])]                  # Viridian's counter reaches 12.43
    assert lay(9.0, 13.0) == [([12.12, 0.0, 4.5], [1, 1, 1])]
    assert lay(12.43, 13.0) == [([13.31, 0.0, 4.5], [1, 1, 1])]                  # no room: clear of the counter first


def test_a_part_is_cut_by_any_of_its_names():
    from world import made_furniture
    bones = [dict(name='root', parent=-1), dict(name='a_obj/bm_pc01', parent=0), dict(name='a_trans/pclight2', parent=0),
             dict(name='a_trans/pclight1', parent=0)]
    got = made_furniture.part_of(dict(bones=bones, groups=[dict(bone=k) for k in (1, 2, 3)]), 'bm_pc01|pclight2')
    assert [g['bone'] for g in got['groups']] == [1, 2]


def test_a_door_stands_in_a_wall_never_alone_on_open_ground():
    """BUG-2a3e0a32: a cabin's door stood by itself on the ship's pier and hid the player. The way is walked onto as before."""
    class Fake:
        wide, low = {make_zone.THINGS['door']: 1.0}, {}

        def piece(self, name, parts=None):
            return 'pieces/door.glb', [], 0

    zone = {'zone': 'made', 'cells': ['#.#', '#..', '...']}
    out, _ = make_zone.make_things([('door', [0, 1]), ('door', [1, 1])], zone, None, None, None, Fake(), 'nowhere', print)
    assert [p['at'][0] for p in out] == [0.5]


def test_a_door_is_made_only_against_a_plain_wall_of_the_room():
    """A leaf made where the room's model draws no wall stood free in the floor (the Safari Zone's entrance), and on a hung picture it hid part
    of it (Silph Co. 7F): both read as a board in the way."""
    def face(material, z):      # an upright face, two cells wide and three high, looking south
        return [(material, [(0.0, 0.0, z), (2.0, 0.0, z), (2.0, 3.0, z)]), (material, [(0.0, 0.0, z), (2.0, 3.0, z), (0.0, 3.0, z)])]
    plain = face('wall01_room', 5.0)
    assert make_zone.plain_wall(plain, 0, 5, 0.0)
    assert not make_zone.plain_wall([], 0, 5, 0.0)      # no wall at all
    assert not make_zone.plain_wall(face('wall01_room', 4.0), 0, 5, 0.0)      # the wall stands a cell behind
    assert not make_zone.plain_wall(face('machine_room', 5.0), 0, 5, 0.0)      # something that is no wall
    assert not make_zone.plain_wall(plain + face('picture03_room', 5.02), 0, 5, 0.0)      # a picture hangs there


def test_a_ground_s_second_picture_and_blend_picture_are_marked_to_be_laid(tmp_path):
    """Pallet's lawn was one pale picture: Let's Go lays GrassTex02 over GrassTex01 (GroundTex02 over GroundTex01 in the soil) by GrassBlendTex."""
    data = b''
    for x, z in ((100, 100), (200, 100), (100, 200)):
        data += struct.pack('<3f2f4f', x, 0, z, 0.25, 0.75, 255.0, 255.0, 255.0, 255.0)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=7, fmt=0, count=4)]
    slots = (('GrassTex01', 'grass'), ('GrassTex02', 'grass2'), ('GroundTex01', 'soil'), ('GroundTex02', 'soil2'), ('GrassBlendTex', 'noise'))
    made = []
    for names in (slots, slots[:1] + slots[2:3]):      # all five, then a ground with neither second picture nor blend picture
        model = dict(textures=[n for _, n in names], groups=[dict(bone=0, mesh=0)], bones=[part()],
                     materials=[dict(name='lawn', shader='FieldGroundShader01', maps=[(s, i) for i, (s, _) in enumerate(names)], switches={}, values={}, colors={})],
                     meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
        settings = [dict(name='lawn', shader='FieldGroundShader01', switches={}, values={}, colors={}, render={},
                         maps=[dict(slot=s, picture=p, sampler={}) for s, p in names])]
        tex = folder(tmp_path / ('tex%d' % len(names)), grass=(40, 140, 40, 255), grass2=(90, 160, 40, 255), soil=(180, 130, 60, 255), soil2=(190, 140, 60, 255),
                     noise=(128, 128, 128, 255))
        j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / ('world%d' % len(names))), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
        made.append([j['materials'][p['material']]['extras']['lg'].get('mix') for p in j['meshes'][0]['primitives']])
    assert made == [[1, 2], [None, None]]


def test_a_path_s_side_against_grass_is_a_leaf_edged_strip_of_let_s_go_s_blend_picture(tmp_path):
    """Added places' paths ended in a straight line: Let's Go opens the soil over the grass along each path side by its mask's leaf band."""
    maps = (('GrassTex01', 'grass'), ('GroundTex01', 'soil'), ('BlendTex', 'holes'))
    textures = [n for _, n in maps]
    material = dict(name='road', shader='FieldGroundShader01', maps=[(s, i) for i, (s, _) in enumerate(maps)], switches={}, values={'UV_tex02': 2}, colors={})
    settings = [dict(name='road', shader='FieldGroundShader01', switches={}, values={'UV_tex02': 2}, colors={}, render={},
                     maps=[dict(slot=s, picture=p, sampler={}) for s, p in maps])]
    tex = folder(tmp_path / 'tex', grass=(40, 140, 40, 255), soil=(180, 130, 60, 255), holes=(255, 255, 255, 128))
    model = made_land.path_tile(0, textures, [material], 1 | 4, 1.0)      # grass west and east
    j, rows = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 1, 1)})[0])
    ground, soil = j['meshes'][0]['primitives']
    assert j['materials'][soil['material']]['extras']['lg']['soil_mask'] == 1
    at = list(zip(rows(soil['attributes']['POSITION']), rows(soil['attributes']['TEXCOORD_1'])))
    out = {(round(p[0], 2), round(p[2], 2)) for p, uv in at if uv[1] == pytest.approx(0.09)}
    assert out == {(-0.5, -0.5), (-0.5, 0.5), (0.5, -0.5), (0.5, 0.5)}
    inner = [uv[1] for p, uv in at if (round(p[0], 2), round(p[2], 2)) == (0.0, 0.0)]
    assert len(inner) == 4 and inner == pytest.approx([0.01] * 4)
    south = [uv[1] for p, uv in at if (round(p[0], 2), round(p[2], 2)) in ((-0.5, 0.5), (0.5, 0.5))]
    assert south.count(pytest.approx(0.01)) == 2, 'the south side meets no grass: its corners are soil there'


def test_a_path_cell_takes_the_tile_whose_strips_meet_its_grass(tmp_path):
    zone = dict(cells=['...', '...', '.#~'], floor=['apa', 'ppa', 'aaa'], floor_kinds=dict(a='grass', p='path'))
    dress = dict(floor={'ground': 'g', 'path': 'p0'}, wall='w', path_sides={m: 'p%d' % m for m in range(1, 16)})
    at = {(r['at'][0], r['at'][2]): r['model'] for r in make_zone.dressed(zone, dress)}
    assert at[1.5, 0.5] == 'p%d' % (1 | 4), 'grass west and east, path south, the zone ends north'
    assert at[0.5, 1.5] == 'p%d' % (2 | 8), 'grass north and south'
    assert at[1.5, 1.5] == 'p%d' % (4 | 2), 'grass east, a wall south, path north and west'


def test_the_route_s_dress_makes_a_path_tile_for_every_set_of_grass_sides(tmp_path, monkeypatch):
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    entry = dict(table['kinds']['route'], tree=dict(trunk='trunk', crown='crown'))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'road001.json').write_text(json.dumps(dict(source=dict(pack='made/up'))))
    few = tmp_path / 'dress.json'
    few.write_text(json.dumps(dict(made=['route'], kinds=dict(route=entry))))
    floor = dict(name=entry['floor'], shader='FieldGroundShader01', maps=[('BlendTex', 0)], values={'UV_tex02': 2})
    model = dict(materials=[floor] + [dict(name=n) for n in (entry['path'], 'trunk', 'crown')], textures=[])
    monkeypatch.setattr(make_zone, 'DRESS', str(few))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, [], str(tmp_path)))
    monkeypatch.setattr(make_zone, 'Pictures', lambda world, texdir: None)
    monkeypatch.setattr(make_zone, 'triangles', lambda *a: [])
    monkeypatch.setattr(make_zone, 'repeat_of', lambda *a: 1.0)
    monkeypatch.setattr(make_zone.made_gates, 'parts', lambda kind, n: [(0, None)])
    monkeypatch.setattr(make_zone.made_gates, 'built', lambda kind, blocks, textures, materials: blocks[0][0])
    monkeypatch.setattr(make_zone, 'zone_glb', lambda built, *a: (repr(built).encode(), []))
    monkeypatch.setattr(make_zone, 'write', lambda path, data: None)
    monkeypatch.setattr(make_zone, 'worn', lambda data: set())
    monkeypatch.setattr(make_zone, 'one_tree', lambda *a: ('tree', (0, 0), 0.0))
    monkeypatch.setattr(make_zone, 'footprint', lambda tree: 1.0)
    dress, files = make_zone.kind_dress('romfs', str(tmp_path), str(tmp_path), 'route')
    assert sorted(dress['path_sides']) == list(range(1, 16)) and len(set(dress['path_sides'].values())) == 15
    assert set(dress['path_sides'].values()) <= files and dress['wall_scale'] == 1
    # road001 names `soil01_com` only as the floor's second layer: no strips there. Sevii's sand is a cell or two wide, and strips open to
    # grass on three sides made each cell a diamond (Memorial Pillar's patch)
    model['materials'] = [floor] + [dict(name=n) for n in ('trunk', 'crown')]
    dress, files = make_zone.kind_dress('romfs', str(tmp_path), str(tmp_path), 'route')
    assert 'path_sides' not in dress


def test_a_way_through_with_no_building_gets_let_s_go_s_doorway_behind_its_cell():
    """22 arrow doors of the added towns and routes stood as bare openings: a dark doorway of Let's Go's stands beyond the cell, open to it."""
    zone = dict(zone='isle', kind='route', cells=['.' * 8] * 8, heights=[[50] * 8] * 8, doors=[
        dict(id='isle:door:0', cells=[[3, 6], [4, 6]], dir='south', to='far'),
        dict(id='isle:door:1', cells=[[1, 3]], dir='west', to='far'),
        dict(id='isle:door:2', cells=[[5, 2]], dir=None, to='far')])

    class Doors:
        def doorway(self):
            return 'pieces/frame.glb', {'pictures/dark.ktx2'}, 0.1
    rows, files, taken = make_zone.buildings(zone, {'isle': zone, 'far': {}}, Doors())      # under the sky both sides: none (below)
    assert [(r['at'], r['turn'], r['way']) for r in rows] == [([0.5, 0.6, 3.5], 90, 'isle:door:1')]      # none for a south way (below)
    assert files == {'pieces/frame.glb', 'pictures/dark.ktx2'} and not taken


def test_no_doorway_stands_where_firered_s_stair_runs_on():
    """The way up to MOLTRES (BUG-5e1a7bc7): an arrow door with a rock stair beyond it takes no doorway, so the stair lies on."""
    floor = ['x.......'] + ['........'] * 7
    zone = dict(zone='isle', kind='route', cells=['.' * 8] * 8, heights=[[50] * 8] * 8, floor=[row.replace('.', 'r') for row in floor],
                floor_kinds={'x': 'stairs', 'r': 'rock'}, doors=[dict(id='isle:door:0', cells=[[0, 1]], dir='north', to='top')])

    class Doors:
        def building(self, *wanted):
            return None

        def doorway(self):
            return 'pieces/frame.glb', {'pictures/dark.ktx2'}, 0.1
    assert make_zone.buildings(zone, {'isle': zone, 'top': {'kind': 'cave'}}, Doors())[0] == []


def test_a_stair_past_a_way_out_is_laid_as_a_climbing_flight_and_stands_no_block():
    """Mt. Ember (29,2..6): the stair FireRed draws past the way up was four wall blocks stacked like crates (BUG-5e1a7bc7)."""
    cells = ['.#.', '.#.', '...', '...']
    zone = dict(zone='isle', kind='route', cells=cells, heights=[[50, 125, 50], [50, 75, 50], [50] * 3, [50] * 3], floor=['rxr', 'rxr', 'rrr', 'rrr'],
                floor_kinds={'x': 'stairs', 'r': 'rock'}, doors=[dict(id='isle:door:0', cells=[[1, 2]], dir='north', to='top')])
    assert made_ground.shut_flights(zone) == {(1, 1), (1, 0)}
    cuts = {part: (part, 0.0) for part in ('left', 'middle', 'right', 'narrow_left', 'narrow_right')}
    got = make_zone.stair_pieces(zone, cuts)
    assert sorted((r['model'], r['at'], r['turn']) for r in got) == [
        ('narrow_left', [1.25, 0.535, 1.5], 0), ('narrow_left', [1.25, 1.035, 0.5], 0),
        ('narrow_right', [1.75, 0.535, 1.5], 0), ('narrow_right', [1.75, 1.035, 0.5], 0)]
    assert all(r['scale'][1] == 1 for r in got)


def test_a_boulder_firered_draws_against_a_wall_is_one_on_a_place_with_rocks_of_its_own():
    """Mt. Ember (28,7) and (31,10): a mountain's own rocks stand only in cells walked on all four sides, so the drawn boulder against the
    wall was a wall's block (BUG-5e1a7bc7)."""
    class Pieces:
        low = {}

        def boulder(self, zone, which, skin=None, small=False):
            return 'pieces/round.glb' if small else 'pieces/tall.glb', set(), 1.0, False

        def part(self, zone, word):
            return 'pieces/point.glb', set(), 1.0, False
    cells = ['#####', '#.#.#', '#...#', '#####']
    zone = dict(zone='isle', kind='route', cells=cells, walls=['rrrrr', 'r w r', 'r   r', 'rrrrr'], boulders=[[2, 1, 1, 1]])
    rows, _, taken = make_zone.mounds(zone, 'mountain', Pieces(), lambda line: None)
    assert taken == {(2, 1)} and [r['model'] for r in rows] == ['pieces/round.glb']


def test_one_piece_is_the_smallest_run_of_a_material_s_faces_that_share_corners():
    data = b''
    for x, z in ((100, 100), (200, 100), (100, 200), (900, 900), (1000, 900), (900, 1000), (1000, 1000)):
        data += struct.pack('<3f', x, 30.0, z)
    model = dict(materials=[dict(name='doorway01_com')], textures=[], groups=[dict(bone=0, mesh=0)], bones=[part()],
                 meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2, 3, 4, 5, 4, 6, 5])], attrs=[dict(type=0, fmt=0, count=3)], data=data)])
    found, (mx, mz), low = make_zone.one_piece(model, 'doorway01_com')
    assert found['meshes'][0]['polys'][0]['faces'] == [0, 1, 2] and (mx, mz, low) == (1.5, 1.5, 0.3)
    assert make_zone.one_piece(model, 'no_such') is None


def test_a_zone_s_solid_heights_are_read_from_its_written_model_and_its_placed_pieces(tmp_path):
    world = tmp_path / 'world'
    (world / 'pieces').mkdir(parents=True)
    wall = made_land.path_tile(0, [], [dict(name='m', shader='FieldObjectShader', maps=[], switches={}, values={}, colors={})], 0, 1.0)
    settings = [dict(name='m', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[])]
    data, _ = make_zone.zone_glb(wall, settings, make_zone.Pictures(str(world), str(tmp_path)), 'piece', {'piece': (0, 0, 1, 1)})
    (world / 'pieces' / 'a.glb').write_bytes(data)
    zone = dict(cells=['...', '...'], heights=[[0] * 3] * 2)
    rows = [dict(model='pieces/a.glb', at=[2.5, 1.5, 0.5], turn=90, scale=[1, 1, 1])]
    assert make_zone.solid_of(str(world), zone, None, rows) == [[2, 0, 150]]
    assert make_zone.solid_of(str(world), zone, 'pieces/a.glb', []) == []      # as the zone's own model it lies at the origin, at the floor


def test_a_market_stall_s_two_poles_carry_its_awning_cloth():
    """Two Island's stall stood as two bare posts: FireRed draws a yellow awning from them over the two rows behind (R15: made by rule)."""
    walls = ['      ', '      ', ' i  i ']
    zone = dict(zone='isle', walls=walls, heights=[[20] * 6] * 3)
    asked = []

    class Rule:
        def by_rule(self, kind, length=1):
            asked.append((kind, length))
            return 'pieces/%s%d.glb' % (kind, length), set(), 0, True

        def part(self, *a):
            return None
    rows, files, taken = make_zone.goods(zone, Rule(), lambda line: None)
    assert ('awning', 4) in asked
    assert [r for r in rows if r['model'] == 'pieces/awning4.glb'] == [dict(model='pieces/awning4.glb', at=[3.0, 0.2, 1.75], turn=0, scale=[1, 1, 1])]
    assert 'pieces/awning4.glb' in files and taken == {(1, 2), (4, 2)}, 'the cloth takes no cell: it hangs over walked ones'


def test_the_awning_is_a_cloth_at_the_poles_height_with_an_edge_in_front():
    model, _, folder_ = made_gates.own('awning', 4)
    shutil.rmtree(folder_)
    assert [m['name'] for m in model['materials']] == ['awning_cloth', 'awning_edge']
    assert made_gates.parts('awning', 4) == [('awning_cloth', (-2.0, 2.0, 1.25, 1.33, -0.75, 0.75)), ('awning_edge', (-2.0, 2.0, 1.07, 1.25, 0.69, 0.75))]


def water(tmp_path, shader):
    colors = dict(Base_Color1=[0.0, 0.19, 0.9], Base_Color2=[0.0, 0.29, 1.0], WaterNetTex01_Color=[0.871, 0.871, 0.871], WaterNetTex02_Color=[0.776, 0.776, 0.776],
                  WaterLight_Color=[1.0, 0.9, 0.8])
    values = dict(Min=0.4, Max=1.0, Strength=1.0, tex01_U=-3.0, tex01_V=-3.0, tex02_U=-2.0, tex02_V=-2.0, tex03_U=2.0, tex03_V=2.0,
                  Tex01_Translate_U=0.25, Tex01_Translate_V=0.0, Tex02_Translate_U=0.0, Tex02_Translate_V=-0.1)
    j, _ = draws(tmp_path, shader, [('WaterNetTex01', 'net'), ('Texture01', 'band')], values=values, colors=colors)
    return j['materials'][j['meshes'][0]['primitives'][0]['material']]['extras']['lg']


def test_a_water_material_tells_its_net_colours_crest_band_and_third_speed(tmp_path):
    """W1 of the water design: what Let's Go's sheet is drawn with and the file did not say (BUG-18d92d0a)."""
    lg = water(tmp_path, 'FieldWaterShader01')
    assert lg['net_color'] == [0.871, 0.776] and lg['light_color'] == [1.0, 0.9, 0.8] and lg['fleck'] == [0.4, 1.0, 1.0]
    assert lg['scroll'][:6] == [-3.0, -3.0, -2.0, -2.0, 2.0, 2.0]


def test_a_wave_material_keeps_its_two_translate_pairs_and_gets_no_water_keys(tmp_path):
    lg = water(tmp_path, 'FieldWaterShader02')
    assert lg['scroll'][4:8] == [0.25, 0.0, 0.0, -0.1] and not {'net_color', 'light_color', 'fleck'} & set(lg)


def flat_model(shader, name, triangles, alpha=255):
    """(model, settings) of one material of `shader`: a flat triangle at each (x, z) in cells of `triangles`, its vertex alpha `alpha`."""
    data = b''
    for x, z in triangles:
        for dx, dz in ((0, 0), (20, 0), (0, 20)):
            data += struct.pack('<3f3f2f4B', x * 100 + dx - 7, -50.0, z * 100 + dz - 7, 0.0, 1.0, 0.0, 0.25, 0.75, 255, 255, 255, alpha)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=7, fmt=3, count=4)]
    model = dict(textures=['brick'], materials=[dict(name=name, shader=shader, maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=list(range(3 * len(triangles))))], attrs=attrs, data=data)])
    return model, [dict(name=name, shader=shader, switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='brick', sampler={})])]


def area(tmp_path, monkeypatch, packs):
    """A made-up area `a`: zones A (x 0 to 2) and B (x 2 to 4), and `packs` {name: (model, settings)} no zone names. Returns the maker's run."""
    romfs = tmp_path / 'romfs'
    (romfs / 'bin' / 'field' / 'param' / 'placement' / 'table').mkdir(parents=True)
    (romfs / 'bin' / 'field' / 'param' / 'placement' / 'table' / 'ZoneNameHashTable.tbl').write_bytes(
        bytes(8) + b''.join(struct.pack('<QH', h, len(n) + 1) + n + b'\0' for h, n in enumerate((b'za', b'zb', b'zc_1'))))
    (romfs / 'bin' / 'archive' / 'field' / 'a').mkdir(parents=True)
    for name in ['za_00', 'zb_00', 'zc_1_00', 'zb_2_00'] + list(packs):
        (romfs / 'bin' / 'archive' / 'field' / 'a' / (name + '.gfpak')).write_bytes(b'')
    models = dict({'a/zc_1_00': flat_model('FieldWaterShader01', 'own', [(0.5, 1.5)]), 'a/zb_2_00': flat_model('FieldWaterShader01', 'own', [(2.5, 1.5)]), 'a/za_00': flat_model('FieldGroundShader01', 'grass', [(0.5, 0.5)]), 'a/zb_00': flat_model('FieldGroundShader01', 'grass', [(2.5, 0.5)])},
                  **{'a/' + name: made for name, made in packs.items()})
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (*models[source['pack']], folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    for name, x in (('A', 0), ('B', 2)):
        (world / 'zones' / (name + '.json')).write_text(json.dumps(dict(origin=[x, 0], width=2, height=2, source=dict(pack='a/z%s_00' % name.lower()))))
    assert make_zone.make_world(str(romfs), str(world), str(tmp_path), log=lambda line: None) == ['A', 'B']

    def worn(zone):
        j, rows = read((world / 'models' / (zone + '.glb')).read_bytes())
        return {j['materials'][p['material']]['name']: (rows(p['attributes']['POSITION']), rows(p['attributes']['COLOR_0']))
                for m in j['meshes'] for p in m['primitives']}
    return worn


def test_an_area_s_water_pack_is_cut_to_each_zone_it_lies_over(tmp_path, monkeypatch):
    """W4 of the water design: Let's Go's sea lies in packs no zone names, and the maker never opened them (BUG-18d92d0a)."""
    sheet, settings = flat_model('FieldWaterShader01', 'sea', [(1.5, 1.5), (3.5, 1.5), (9.5, 1.5)], alpha=127)
    worn = area(tmp_path, monkeypatch, {'sea_00': (sheet, settings)})
    for zone, x in (('A', 1.5), ('B', 1.5)):      # each in its own cells: A's triangle at area x 1.5, B's at area x 3.5
        positions, colours = worn(zone)['sea']
        assert len(positions) == 3 and abs(min(p[0] for p in positions) - (x - 0.07)) < 1e-4, zone
        assert {round(c[3] * 255) for c in colours} == {127}
        assert 'own' not in worn(zone), 'a zone\'s own pack, and its further part, are no water pack'


def test_a_pack_without_a_water_material_is_not_a_water_pack(tmp_path, monkeypatch):
    worn = area(tmp_path, monkeypatch, {'rocks_00': flat_model('FieldGroundShader01', 'rocks', [(1.5, 1.5)])})
    assert 'grass' in worn('A') and 'rocks' not in worn('A')


def test_a_thing_firered_takes_away_says_the_cell_of_the_object_it_stands_for(tmp_path):
    """A static cut tree never goes away: its piece names the FireRed object's cell, so the game can hide it. Scenery and a tree nothing
    stands for say nothing."""
    class Pieces:
        def piece(self, name, parts=None, opens=False):
            return 'pieces/a.glb', set(), []

    spot = lambda i, model, cell, **more: dict(id='z:object:%d' % i, model=model, cell=cell, at=[cell[0] + 0.5, 0, cell[1] + 0.5], **more)
    zone = dict(zone='z', spots=[spot(0, 'iaigiri_tree01.gfbmdl', [1, 1]), spot(1, 'obj_amber01.gfbmdl', [2, 2]), spot(2, 'kairiki_rock', [3, 3], event='npc:4'),
                                 spot(3, 'iaigiri_tree01.gfbmdl', [4, 4]), spot(4, 'windmill01.gfbmdl', [5, 5])])
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(cells={'npc:1': [1, 1], 'npc:2': [5, 5]},
                                                               also=[dict(cells={'npc:1': [8, 8]}, spots={'npc:1': 'z:object:1'})])))
    taken = make_zone.removable(str(tmp_path), zone)
    assert taken == {'z:object:0': [1, 1], 'z:object:1': [8, 8], 'z:object:2': [3, 3]}
    rows, _ = make_zone.place(zone, Pieces(), None, taken=taken)
    assert [r.get('removable') for r in rows] == [[1, 1], [8, 8], [3, 3], None, None]


def test_where_fire_red_lays_on_a_zone_a_tree_or_boulder_of_let_s_go_s_that_none_of_its_objects_is_does_not_stand(tmp_path):
    """FireRed's own cut trees and boulders are drawn on their cells: Let's Go's, a cell or some cells beside, stood there for good, walked through."""
    class Pieces:
        def piece(self, name, parts=None, opens=False):
            return 'pieces/a.glb', set(), []

    spot = lambda i, model, cell: dict(id='z:object:%d' % i, model=model, cell=cell, at=[cell[0] + 0.5, 0, cell[1] + 0.5])
    zone = dict(zone='z', cells=['......', '.....#'], spots=[spot(0, 'iaigiri_tree01.gfbmdl', [1, 0]), spot(1, 'iaigiri_tree02.gfbmdl', [2, 0]), spot(2, 'kairiki_rock.gfbmdl', [3, 0]),
                                                          spot(3, 'kairiki_rock.gfbmdl', [5, 1]), spot(4, 'obj_vent01.gfbmdl', [4, 0])])
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(firered='route2', cells={'npc:1': [1, 0]})))
    taken = make_zone.removable(str(tmp_path), zone)
    assert make_zone.idle(str(tmp_path), zone, taken) == {'z:object:1', 'z:object:2'}      # (one on a shut cell stays as scenery)
    rows, _ = make_zone.place(zone, Pieces(), None, taken=taken, idle=make_zone.idle(str(tmp_path), zone, taken))
    assert [r['at'][0] for r in rows] == [1.5, 5.5, 4.5]
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(cells={})))
    assert make_zone.idle(str(tmp_path), zone, {}) == set()      # no FireRed here: Let's Go's zone as it is


def test_a_building_whose_door_is_shut_until_later_has_its_door_where_fire_red_s_is(tmp_path):
    """The Rocket Warehouse: its warp is no door in the zone's file, so its house stood with no door at all."""
    cells = ['.' * 12, '.####.......', '.####.......', '.' * 12]
    walls = ['.' * 12, '.hhhh.......', '.hhhh.......', '.' * 12]
    zone = dict(zone='isle', kind='town', width=12, height=4, cells=cells, walls=walls, doors=[])

    class Houses:
        def building(self, source, to, *cut):
            return 'pieces/house.glb', set(), (-1.5, -2.5, 2.5, 0.5), 0.0, ('leaf.gfbmdl', [0, 0, 0.5], 0)

        def piece(self, *a, **k):
            return 'pieces/leaf.glb', set(), []
    rows, files, _ = make_zone.buildings(zone, {'isle': zone}, Houses(), warps=[[2, 2], [9, 3]])
    assert [r['model'] for r in rows] == ['pieces/house.glb', 'pieces/leaf.glb'] and 'pieces/leaf.glb' in files
    assert rows[1]['at'][0] == 2.5 and 2.0 <= rows[1]['at'][2] <= 3.5 and 'door' not in rows[1]


def test_a_cliff_keeps_its_second_ground_its_blend_and_its_edge_band(tmp_path):
    """A cliff's top is two grounds mixed by BlendTex, as the lawn is; BorderTex is a fringe laid along its edge by the third coordinates. Both
    were carried and nothing read them: the top's material says `mix` 1 and the fringe is a layer of its own."""
    data = b''
    # three vertices a face: a top face without the fringe (u2 -0.05), a side face with it
    corners = [((100, 0, 100), (0, 1, 0), -0.05, 0.85), ((200, 0, 100), (0, 1, 0), -0.05, 0.85), ((100, 0, 200), (0, 1, 0), -0.05, 0.85),
               ((100, 0, 300), (0, 0, 1), 3.0, 0.8), ((200, 0, 300), (0, 0, 1), 4.0, 0.8), ((100, -100, 300), (0, 0, 1), 3.0, 0.75)]
    for p, n, u, v in corners:
        data += struct.pack('<3f3f2f2f2f', *p, *n, 0.5, 0.5, 0.25, 0.25, u, v)
    attrs = [dict(type=t, fmt=0, count=c) for t, c in ((0, 3), (1, 3), (3, 2), (4, 2), (5, 2))]
    slots = ('CliffTex01', 'GroundTex01', 'GroundTex02', 'BlendTex', 'BorderTex')
    pictures = ('rock', 'grass', 'grass2', 'blots', 'fringe')
    model = dict(textures=list(pictures), materials=[dict(name='cliff01', shader='FieldCliffShader01', maps=list(zip(slots, range(5))), switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2, 3, 4, 5])], attrs=attrs, data=data)])
    settings = [dict(name='cliff01', shader='FieldCliffShader01', switches={}, values={}, colors={}, render={},
                     maps=[dict(slot=s, picture=p, sampler={}) for s, p in zip(slots, pictures)])]
    tex = folder(tmp_path / 'tex', **{p: (90, 140, 40 * i, 255) for i, p in enumerate(pictures)})
    j, rows = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    made = [(p, j['materials'][p['material']]) for p in j['meshes'][0]['primitives']]
    assert len(made) == 3, [m['name'] for _, m in made]
    edge = next(x for x in made if x[1]['extras']['lg'].get('edge') == 1)
    top = next(x for x in made if x[1]['extras']['lg'].get('mix') == 1 and x is not edge)
    side = next(x for x in made if x is not edge and x is not top)
    assert 'mix' not in side[1]['extras']['lg']
    for m, slot, picture in ((top, 1, 'grass2'), (top, 4, 'blots'), (edge, 5, 'fringe')):
        assert j['images'][j['textures'][m[1]['extras']['lg']['tex'][slot]]['source']]['name'] == picture, slot
    prim, material = edge
    # the fringe alone, over its own face, unseen until the shader reads it (the base alpha 0), its picture's coordinates counted from the bottom
    assert len(rows(prim['indices'])) == 3 and material['alphaMode'] == 'BLEND' and material['pbrMetallicRoughness']['baseColorFactor'][3] == 0
    assert material['extras']['lg']['side_uv'] == 0 and material['extras']['lg']['no_cast'] == 1
    assert rows(prim['attributes']['TEXCOORD_1'])[0] == pytest.approx((3.0, 0.2))
    lifted = [p[2] for p in rows(prim['attributes']['POSITION'])]
    assert min(lifted) > max(p[2] for p in rows(side[0]['attributes']['POSITION'])) - 1e-6


def test_a_paving_s_stones_lie_under_the_ground_its_own_mask_lays(tmp_path):
    """BUG-69834ce4, Lavender's street: a rock ground whose BorderTex is its Rock_tex picture's own mask is paving. Where the third coordinates lay
    the mask, the stones lie on the flat by the same coordinates and the ground over them shows in the gaps; drawn as ground it had no stone."""
    data = b''
    for p, u, v in (((100, 0, 100), 0.5, 0.8), ((200, 0, 100), 1.0, 0.8), ((100, 0, 200), 0.5, 0.75)):
        data += struct.pack('<3f3f2f2f2f', *p, 0, 1, 0, 0.5, 0.5, 0.25, 0.25, u, v)
    attrs = [dict(type=t, fmt=0, count=c) for t, c in ((0, 3), (1, 3), (3, 2), (4, 2), (5, 2))]
    slots = ('Rock_tex', 'GroundTex01', 'GroundTex02', 'BlendTex', 'BorderTex')
    pictures = ('flags01', 'soil', 'soil2', 'blots', 'flagsmask01')
    model = dict(textures=list(pictures), materials=[dict(name='flags', shader='FieldRockShader', maps=list(zip(slots, range(5))), switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='flags', shader='FieldRockShader', switches={}, values={}, colors={}, render={},
                     maps=[dict(slot=s, picture=p, sampler={}) for s, p in zip(slots, pictures)])]
    tex = folder(tmp_path / 'tex', **{p: (90, 140, 40 * i, 255) for i, p in enumerate(pictures)})
    j, rows = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    made = [(p, j['materials'][p['material']]) for p in j['meshes'][0]['primitives']]
    assert len(made) == 2, [m['name'] for _, m in made]
    first = lambda m: j['images'][j['textures'][m['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]['name']
    ground, mask = sorted(made, key=lambda x: x[1]['extras']['lg'].get('edge', 0))
    assert first(ground[1]) == 'flags01' and rows(ground[0]['attributes']['TEXCOORD_0'])[0] == pytest.approx((0.5, 0.2))
    assert first(mask[1]) == 'soil' and mask[1]['extras']['lg']['mix'] == 1


def test_a_paving_s_mask_coordinates_below_zero_still_lay_its_stones(tmp_path):
    """Lavender's side path past the west house: its stone mask repeats, so its third coordinates are all below zero; read as "no band" the path
    was bare ground. Only u at -0.05 on every corner says a face has none."""
    slots = ('Rock_tex', 'GroundTex01', 'GroundTex02', 'BlendTex', 'BorderTex')
    pictures = ('flags01', 'soil', 'soil2', 'blots', 'flagsmask01')

    def layers(us, at):
        data = b''
        for p, u, v in zip(((100, 0, 100), (200, 0, 100), (100, 0, 200)), us, (0.8, 0.8, 0.75)):
            data += struct.pack('<3f3f2f2f2f', *p, 0, 1, 0, 0.5, 0.5, 0.25, 0.25, u, v)
        attrs = [dict(type=t, fmt=0, count=c) for t, c in ((0, 3), (1, 3), (3, 2), (4, 2), (5, 2))]
        model = dict(textures=list(pictures), materials=[dict(name='flags', shader='FieldRockShader', maps=list(zip(slots, range(5))), switches={}, values={}, colors={})],
                     groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
        settings = [dict(name='flags', shader='FieldRockShader', switches={}, values={}, colors={}, render={},
                         maps=[dict(slot=s, picture=p, sampler={}) for s, p in zip(slots, pictures)])]
        (tmp_path / at).mkdir()
        tex = folder(tmp_path / at / 'tex', **{p: (90, 140, 40 * i, 255) for i, p in enumerate(pictures)})
        j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / at / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
        return len(j['meshes'][0]['primitives'])

    assert layers((-3.5, -3.0, -3.5), 'below') == 2, 'the stones and the ground over them'
    assert layers((-0.05, -0.05, -0.05), 'none') == 1, 'no band: the ground alone'


def test_an_emission_material_of_let_s_go_s_glows_by_its_picture_and_colour(tmp_path, monkeypatch):
    """The Center's screen: a blue picture, an orange EmissionColor on an EmissionMap. Both were dropped and the screen stayed blue."""
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    data = b''.join(struct.pack('<3f2f', x, 0, z, 0, 0) for x, z in ((100, 100), (200, 100), (100, 200)))
    names = ('ball', 'dark', 'plain')
    model = dict(textures=['wood'], materials=[dict(name=n, shader='FieldObjectShader_Emission', maps=[('Texture01', 0)], switches={}, values={}, colors={}) for n in names],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=i, faces=[0, 1, 2]) for i in range(3)], attrs=attrs, data=data)])
    maps = [dict(slot=slot, picture='wood', sampler={}) for slot in ('Texture01', 'EmissionMap')]
    said_ = dict(ball=([1.0, 0.44, 0.0], 1.1), dark=([0.5, 0.5, 0.5], 0.5), plain=([0.0, 0.0, 0.0], 5.0))
    settings = [dict(name=n, shader='FieldObjectShader_Emission', switches={}, values=dict(Emissive_Intensity=said_[n][1]), colors=dict(EmissionColor=said_[n][0]),
                     render={}, maps=maps) for n in names]
    tex = folder(tmp_path / 'tex', wood=(90, 60, 30, 255))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, tex))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'z.json').write_text(json.dumps(dict(zone='z', origin=[0, 0], width=6, height=6, source=dict(pack='made/up'), spots=[])))
    said = []
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append) == ['z'], said
    j, _ = read((world / 'models' / 'z.glb').read_bytes())
    out = {m['name']: m for m in j['materials']}
    assert out['ball']['emissiveFactor'] == [1.0, 0.44, 0.0] and 'emissiveTexture' in out['ball']
    assert out['dark']['emissiveFactor'] == [0.25, 0.25, 0.25]
    # a strength over 1 is the file's own too (the lamps' globes say 10): held at 1 they stood mid blue by day beside Let's Go's white
    assert out['ball']['extensions']['KHR_materials_emissive_strength'] == dict(emissiveStrength=1.1)
    assert 'extensions' not in out['dark'] or 'KHR_materials_emissive_strength' not in out['dark']['extensions']
    assert 'emissiveFactor' not in out['plain'] and 'emissiveTexture' not in out['plain']


def test_a_second_picture_with_a_clear_part_is_laid_over_the_first_at_the_second_coordinates(tmp_path, monkeypatch):
    """The Center counter's gold ball is its Texture02 (TextureBlend, type 0, the second coordinates), and it was not laid. A second picture with
    no clear part, a material with the switch off and another kind of blend stay as they are."""
    from PIL import Image
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2)]
    data = b''.join(struct.pack('<3f4f', x, 0, z, 0, 0, 0, 0) for x, z in ((100, 100), (200, 100), (100, 200)))
    names = ('counter', 'opaque', 'off', 'multiply')
    shader = 'FieldObjectShader_Emission'
    model = dict(textures=['wood'], materials=[dict(name=n, shader=shader, maps=[('Texture01', 0)], switches={}, values={}, colors={}) for n in names],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=i, faces=[0, 1, 2]) for i in range(4)], attrs=attrs, data=data)])
    second = dict(counter='ball', opaque='wood', off='ball', multiply='ball')
    common = {n: dict(switches=dict(TextureBlend=n != 'off'), values=dict(TextureBlendType=2 if n == 'multiply' else 0, Tex02_UV=1)) for n in names}
    settings = [dict(name=n, shader=shader, switches={}, values={}, colors={}, common=common[n], render={},
                     maps=[dict(slot='Texture01', picture='wood', sampler={}), dict(slot='Texture02', picture=second[n], sampler={})]) for n in names]
    tex = folder(tmp_path / 'tex', wood=(90, 60, 30, 255), ball=(230, 180, 40, 255))
    ball = Image.open(os.path.join(tex, 'ball.png')).convert('RGBA')
    ball.paste((0, 0, 0, 0), (0, 0, ball.width // 2, ball.height))
    ball.save(os.path.join(tex, 'ball.png'))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, tex))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'z.json').write_text(json.dumps(dict(zone='z', origin=[0, 0], width=6, height=6, source=dict(pack='made/up'), spots=[])))
    said = []
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append) == ['z'], said
    j, _ = read((world / 'models' / 'z.glb').read_bytes())
    lg = {m['name']: m['extras']['lg'] for m in j['materials']}
    assert lg['counter'].get('mix') == 3 and j['images'][j['textures'][lg['counter']['tex'][1]]['source']]['name'] == 'ball', lg['counter']
    for n in ('opaque', 'off', 'multiply'):
        assert 'mix' not in lg[n], (n, lg[n])
    assert all('TEXCOORD_1' in p['attributes'] for p in j['meshes'][0]['primitives'])


def test_a_still_picture_that_is_moved_along_its_width_is_written_moved(tmp_path):
    """The Center's big screen is one column of a blue-to-orange picture, and its material moves that picture: Let's Go takes the
    move from the coordinate, so the column comes from the orange end. Unmoved, the screen was blue."""
    def said_of(shader, moved):
        model = dict(textures=['wall'], materials=[dict(name='wall', shader=shader, maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                     groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
        settings = [dict(name='wall', shader=shader, switches={}, values={'Tex01_Translate_U': moved}, colors={}, render={},
                         maps=[dict(slot='Texture01', picture='wall', sampler={})])]
        tex = folder(tmp_path / 'tex', wall=(200, 200, 150, 255))
        j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
        return j.get('extensionsUsed', []), j['materials'][0]['pbrMetallicRoughness']['baseColorTexture'].get('extensions')
    used, moved = said_of('FieldObjectShader', 0.0625)
    assert used == ['KHR_texture_transform'] and moved == {'KHR_texture_transform': {'offset': [-0.0625, 0.0]}}
    for shader, by in (('FieldObjectShader', 0.0), ('FieldObjectShader', 2.0), ('FieldDefaultShader', 0.0625)):
        assert said_of(shader, by) == ([], None), (shader, by)


def test_a_second_picture_of_light_is_written_to_be_added(tmp_path, monkeypatch):
    """TextureBlendType 1: nothing was written, and the gate houses' floor light and the Mansion carpet's glow were not drawn."""
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2)]
    data = b''.join(struct.pack('<3f4f', x, 0, z, 0, 0, 0, 0) for x, z in ((100, 100), (200, 100), (100, 200)))
    kinds = dict(floor=('FieldObjectShader_Emission', 1), carpet=('FieldObjectShader_room', 1), dirt=('FieldObjectShader_room', 2))
    model = dict(textures=['wood'], materials=[dict(name=n, shader=s, maps=[('Texture01', 0)], switches={}, values={}, colors={}) for n, (s, _) in kinds.items()],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=i, faces=[0, 1, 2]) for i in range(3)], attrs=attrs, data=data)])
    settings = [dict(name=n, shader=s, switches={}, values={}, colors={}, common=dict(switches=dict(TextureBlend=True), values=dict(TextureBlendType=t, Tex02_UV=1)),
                     render={}, maps=[dict(slot='Texture01', picture='wood', sampler={}), dict(slot='Texture02', picture='glow', sampler={})]) for n, (s, t) in kinds.items()]
    tex = folder(tmp_path / 'tex', wood=(90, 60, 30, 255), glow=(40, 40, 40, 255))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, tex))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'z.json').write_text(json.dumps(dict(zone='z', origin=[0, 0], width=6, height=6, source=dict(pack='made/up'), spots=[])))
    said = []
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append) == ['z'], said
    j, _ = read((world / 'models' / 'z.glb').read_bytes())
    lg = {m['name']: m['extras']['lg'] for m in j['materials']}
    for n in kinds:
        assert lg[n]['tex'][2] >= 0, (n, lg[n])
        assert j['images'][j['textures'][lg[n]['tex'][2]]['source']]['name'] == 'glow', (n, lg[n])
    assert [lg[n].get('mix') for n in kinds] == [4, 4, None]


def test_a_place_the_design_names_a_set_for_wears_it_on_floor_and_shut_cells():
    """Mt. Ember's outside wore Route 1's grass and Rock Tunnel's rock, Icefall's back cave Rock Tunnel's, the Rocket Warehouse a house: the
    design's rows name Victory Road, Seafoam and the Rocket Hideout."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    rows = (('mt_ember_exterior', 'route', 'r023d0101'), ('icefall_cave_back', 'cave', 'r020d0101'), ('icefall_cave_entrance', 'cave', 'r020d0101'),
            ('icefall_cave_1f', 'cave', 'r020d0101'), ('icefall_cave_b1f', 'cave', 'r020d0101'), ('rocket_warehouse', 'room', 't007r0801'))
    for name, kind, own in rows:
        worn = make_zone.dress_kind(dict(zone=name, kind=kind, tileset='seafoam_islands' if kind == 'cave' else 'x'))
        entry = table['kinds'].get(worn, {})
        assert worn in table['made'] and entry.get('from') == entry.get('rock', {}).get('from') == own, (name, worn)

    class Pieces:
        made = {('dress', k): (dict(wall='pieces/%s.glb' % k), []) for k in ('cave', 'town', table['places']['mt_ember_exterior'])}

        def piece(self, name, parts=None, opens=False):
            return None

    out, _ = make_zone.made_blocked([dict(cell=[1, 1], what='boulder_bank')], dict(zone='mt_ember_exterior', kind='route'), Pieces(), print)
    assert [r['model'] for r in out] == ['pieces/%s.glb' % table['places']['mt_ember_exterior']]


def test_a_room_let_s_go_has_no_copy_of_gets_its_things_on_fire_red_s_cells(tmp_path, monkeypatch):
    """Two Island's game corner: no Let's Go room matches its plan, and it wore walls alone. The world stage run to its end on it."""
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (tmp_path / 'work').mkdir()
    cells = ['#' * 12, '#' * 12] + ['..#######...'] + ['..#######...'] + ['.' * 12] + ['........##..'] * 2 + ['.' * 12] * 3
    zone = dict(zone='two_island_game_corner', origin=[0, 0], width=12, height=10, kind='room', cells=cells)
    (world / 'zones' / 'two_island_game_corner.json').write_text(json.dumps(zone))
    said_ = b'{"asset":{"version":"2.0"},"meshes":[],"nodes":[]}  '
    said_ += b' ' * (-len(said_) % 4)
    empty = b'glTF' + struct.pack('<II', 2, 20 + len(said_)) + struct.pack('<I', len(said_)) + b'JSON' + said_
    asked = []

    def part(self, frm, word):
        asked.append((frm, word))
        uri = 'pieces/%s.glb' % len(asked)
        self.size[uri] = (7.0, 2.2) if word == 'bm_counter02_1' else (2.0, 0.2) if 'poster' in word else (0.0, 2.8) if 'window' in word else (1.5, 1.5)
        make_zone.write(str(world / uri), empty)
        return uri, set(), 1.0, False
    monkeypatch.setattr(make_zone.Pieces, 'part', part)
    monkeypatch.setattr(make_zone, 'kind_dress', lambda *how: None)
    monkeypatch.setattr(make_zone, 'plain_dress', lambda world: (dict(floor={'ground': 'pieces/floor.glb'}, wall='pieces/wall.glb'), set()))
    make_zone.write(str(world / 'pieces' / 'floor.glb'), empty)
    make_zone.write(str(world / 'pieces' / 'wall.glb'), empty)
    said = []
    assert make_zone.make_world(str(tmp_path / 'romfs'), str(world), str(tmp_path / 'work'), log=said.append) == ['two_island_game_corner'], said
    rows = json.loads((world / 'models' / 'two_island_game_corner.json').read_text())['pieces']
    counter = next(r for r in rows if r['model'] == 'pieces/1.glb')
    assert counter['at'] == [5.5, 0.0, 2.5] and counter['scale'] == [1, 1, 1]
    on = lambda model: [(r['at'][0], r['at'][2]) for r in rows if r['model'] == model]
    assert (5.5, 2.5) in on('pieces/floor.glb') and (5.5, 2.5) not in on('pieces/wall.glb') and (5.5, 1.5) in on('pieces/wall.glb')
    poster = next(r for r in rows if r['at'] == [0.5, 0.0, 2.06])
    assert poster['scale'] == [0.5, 1, 1]
    window = next(r for r in rows if r['at'] == [3.5, 0.0, 2.06])
    assert window['turn'] == 270 and window['scale'] == [1, 1, 0.3571]
    assert any(word == 'table1' for _, word in asked)


def test_a_nameless_part_is_cut_by_its_bone_s_name():
    from world import made_furniture
    model = dict(bones=[dict(name='fb2558fe0', parent=-1), dict(name='c2f6bf9d0', parent=-1)], groups=[dict(bone=0), dict(bone=1)])
    assert made_furniture.part_of(model, ('fb2558fe',))['groups'] == [dict(bone=0)]


def test_a_lone_mound_of_icefall_wears_a_seafoam_rock_on_the_floor(tmp_path):
    """A shut cell standing free was a lump of cliff: Seafoam's own rock, its foot on the floor, the floor under it."""
    class Pieces:
        low = {}

        def part(self, zone, word):
            uri = 'pieces/%s.glb' % word[-10:]
            self.low[uri] = 0.5
            return uri, set(), 2.0, False

        def snowed(self, uri, deep, scale):
            return 'snow of ' + uri, [], 0, True

        def triangles(self, uri):
            return [[(-0.4, 0.0, -0.4), (0.4, 1.2, 0.0), (-0.4, 0.0, 0.4)]]
    cells = ['#####', '#...#', '#.#.#', '#...#', '#####']
    zone = dict(zone='icefall_cave_1f', cells=cells)
    rows, files, taken = make_zone.mounds(zone, 'cave_seafoam', Pieces(), lambda line: None)
    assert [r['model'] for r in rows[1:]] == ['snow of ' + rows[0]['model']]      # Icefall's rocks wear snow (BUG-5e1a7c4b)
    rows = rows[:1]
    assert taken == {(2, 2)} and len(rows) == 1 and rows[0]['model'] in files
    assert rows[0]['at'] == [2.5, -0.25, 2.5] and rows[0]['scale'] == [0.5, 0.5, 0.5]
    assert make_zone.floored(cells, taken)[2] == '#...#'
    # (a kind whose dress names no rocks: every cave kind names some now, so a room is asked)
    assert make_zone.mounds(zone, 'room', Pieces(), lambda line: None) == ([], set(), set())


def test_a_single_boulder_on_an_island_s_lawn_is_one_rock_and_no_terrace(tmp_path):
    """Green Path, Tanoby: FireRed's lone brown boulder was a small square terrace with lawn on top."""
    class Pieces:
        low = {}

        def boulder(self, zone, which, skin=None, small=False):
            return 'pieces/rock.glb', set(), 1.0, False
    cells = ['~......', '.##..#.', '.##....', '.......', '#####..']
    walls = [' ' * 7, ' rr  r ', ' rr    ', ' ' * 7, 'rrrrr  ']
    zone = dict(zone='path', kind='route', cells=cells, walls=walls)
    rows, files, taken = make_zone.mounds(zone, 'route', Pieces(), lambda line: None)
    assert taken == {(1, 1), (2, 1), (1, 2), (2, 2), (5, 1)}, 'a block of two and a single cell; a long wall of rock stays rock'
    assert [(r['at'], r['scale'][0]) for r in rows] == [([2.0, 0.0, 2.0], 2.0), ([5.5, 0.0, 1.5], 1.0)] and files == {'pieces/rock.glb'}


def test_a_harbour_hall_stands_over_water_and_not_on_squares_of_lawn():
    """FireRed's harbour roof is over the sea: the ground under Let's Go's hall was laid as floor, squares of lawn in the water."""
    cells = ['~~~~...~~~~', '~~~~.#.~~~~', '~~~~###~~~~', '~~~~~~~~~~~']
    zone = dict(zone='isle', kind='town', cells=cells, doors=[dict(cells=[[5, 0]], to='isle_harbor', dir='south')])
    feet = make_zone.harbour_feet(zone)
    assert feet == {(5, 1), (4, 2), (5, 2), (6, 2)}
    assert make_zone.flooded(cells, feet) == ['~~~~...~~~~', '~~~~.~.~~~~', '~~~~~~~~~~~', '~~~~~~~~~~~']
    assert make_zone.harbour_feet(dict(zone, doors=[dict(cells=[[5, 0]], to='isle_house', dir='south')])) == set()


def test_a_cell_nobody_can_reach_beside_the_hall_is_water_too():
    """Two Island: under the hall's eaves FireRed marks a cell each side walked, with water and wall all round: lawn squares at the pier's corners."""
    cells = ['~~~~...~~~~', '~~~~~.~~~~~', '~~~~.#.~~~~', '~~~~###~~~~', '~~~~~~~~~~~']
    zone = dict(zone='isle', kind='town', cells=cells, doors=[dict(cells=[[5, 1]], to='isle_harbor', dir='south')])
    assert make_zone.harbour_feet(zone) == {(4, 2), (5, 2), (6, 2), (4, 3), (5, 3), (6, 3)}
    assert (5, 1) not in make_zone.harbour_feet(zone)


def test_the_ground_under_a_lone_boulder_is_the_ground_round_it():
    """Green Path: the boulder stood on a square of lawn in the sand."""
    zone = dict(zone='path', kind='route', cells=['...', '.#.', '...'], walls=['   ', ' r ', '   '], floor=['sss', 'sgs', 'sss'])
    assert make_zone.under_boulders(zone) == ['sss', 'sss', 'sss']
    assert make_zone.under_boulders(dict(zone, walls=['   '] * 3)) == ['sss', 'sgs', 'sss']


def test_a_boulder_at_the_water_s_edge_is_one_rock_too_and_a_sea_rock_stays():
    """Green Path's west edge: two cells of rock over two of rocky shore stood as a brown block with a lawn top."""
    cells = ['~....', '~##..', '~##..', '~....', '~~~~~', '~##~~', '~~~~~']
    walls = [' ' * 5, ' ww  ', ' rr  ', ' ' * 5, ' ' * 5, ' rr  ', ' ' * 5]
    zone = dict(zone='path', kind='route', cells=cells, walls=walls)
    assert [(sorted(group), side) for group, _, _, side in make_zone.boulder_blocks(zone)] == [([(1, 1), (1, 2), (2, 1), (2, 2)], 2)]


def test_a_boulder_stands_level_with_the_ground_beside_it_and_in_no_pit():
    """Green Path's west boulder: FireRed's rock cells lie at the water's height, so their floor was a pit with a sand rim full of water."""
    zone = dict(zone='path', kind='route', cells=['~...', '~##.', '~##.', '~...'], walls=['    ', ' ww ', ' rr ', '    '],
                heights=[[0, 31, 31, 31], [0, 0, 0, 31], [0, 0, 31, 31], [0, 31, 31, 31]])
    assert [row[1:3] for row in make_zone.boulder_heights(zone)[1:3]] == [[31, 31], [31, 31]]


def test_the_two_rooms_door_and_escalator_have_their_let_s_go_piece_on_fire_red_s_cells():
    # (the stair is its steps and banisters: 002 is the shaft's box alone, a black slab in the room, BUG-5e1a7c7c)
    with open(make_zone.DRESS, encoding='utf-8') as f:
        rows = json.load(f)['furnished']
    assert [(r['from'], r['cells'], r.get('turn')) for r in rows['two_island_game_corner'] if r['part'] == 'door01_t007r0401'] == [('t007r0401', [5, 1, 1, 0], 270)]
    assert [(r['from'], r['cells']) for r in rows['one_island_center'] if r['part'] == 'stairs_01_02_001|stairs_01_02_003'] == [('t007r0801', [0, 4, 2, 3])]


def test_a_sheet_s_long_triangle_is_cut_at_the_zone_s_box_and_not_taken_or_left_whole(tmp_path):
    """Pallet's pond: the area pack's sheet has triangles from inside the zone to past it; kept by their middle, half of each quad was left
    out: long blades across the pond."""
    u = make_zone.UNITS
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=3, count=4)]
    rows = [(x * u, 0.0, z * u, 0, 0, 0, a) for x, z, a in ((1, 1, 0), (3, 1, 0), (1, 7, 240), (3, 7, 240))]
    data = b''.join(struct.pack('<3f4B', *r) for r in rows)
    mesh = dict(attrs=attrs, data=data, polys=[dict(material=0, faces=[0, 1, 2, 1, 3, 2])])
    water = dict(bones=[], groups=[dict(bone=0, mesh=0)], meshes=[mesh], textures=[], materials=[dict(name='sea', maps=[])])
    theirs = tmp_path / 'their'
    theirs.mkdir()
    model, _ = make_zone.with_water(dict(bones=[], groups=[], meshes=[], textures=[], materials=[]), [], str(tmp_path), [(water, [{}], str(theirs))], (0, 0, 4, 4))
    cut = model['meshes'][0]
    _, cols = gf2glb.decode_vertices(cut)
    area, faces = 0.0, cut['polys'][0]['faces']
    for t in range(0, len(faces), 3):
        a, b, c = (cols[0][i] for i in faces[t:t + 3])
        area += abs((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])) / 2 / u / u
        assert all(cols[0][i][2] / u <= 4 + 1e-4 for i in faces[t:t + 3])
    assert abs(area - 6) < 1e-3, area      # the whole 2 x 3 of the quad inside the box
    assert {cols[3][i][3] for i in faces if abs(cols[0][i][2] / u - 4) < 1e-4} == {120}


def test_a_cliff_s_wall_wears_its_side_picture_by_the_side_set_at_every_corner(tmp_path):
    """BUG-b9977181: the wall's picture (the stones) was laid by the ground's top-down set; the game swaps to the side set only at corners no
    face turned up shares, so half the wall's triangles ran between two sets and drew flat stripes."""
    data = b''
    for x, z in ((100, 100), (200, 100), (100, 200)):      # a face the maker calls a wall (normal y 0.3); ground set then side set
        data += struct.pack('<3f3f2f2f', x, 0.0, z, 0.0, 0.3, 0.95, 0.25, 0.75, 0.5, 0.125)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2)]
    for shader, side, want in (('FieldCliffShader01', 1, (0.5, 0.875)), ('FieldRockShader', 1, (0.5, 0.875)), ('FieldCliffShader01', 0, (0.25, 0.75))):
        values, maps = dict(Tex01_UV=side), [('CliffTex01', 'stones'), ('GroundTex01', 'soil')]
        source = dict(name='cliff', shader=shader, maps=[(slot, k) for k, (slot, _) in enumerate(maps)], switches={}, values=values, colors={})
        model = dict(textures=['stones', 'soil'], materials=[source], groups=[dict(bone=0, mesh=0)], bones=[part()],
                     meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
        settings = [dict(name='cliff', shader=shader, switches={}, values=values, colors={}, render={},
                         maps=[dict(slot=slot, picture=name, sampler={}) for slot, name in maps])]
        pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', stones=(9, 9, 9, 255), soil=(90, 40, 9, 255)))
        j, rows = read(make_zone.zone_glb(model, settings, pictures, 'A', {'A': (0, 0, 4, 4)})[0])
        prim, = j['meshes'][0]['primitives']
        assert rows(prim['attributes']['TEXCOORD_0'])[0] == want, (shader, side)


def test_an_added_place_s_cut_tree_and_boulder_are_asked_by_their_files_names(tmp_path):
    """Berry Forest's cut trees and Victory Road's boulders: the added places name the kind (`iaigiri_tree`), the files hold `..01.gfbmdl`."""
    asked = []
    pieces = make_zone.Pieces('romfs', str(tmp_path), str(tmp_path))
    pieces.source = asked.append, None
    assert pieces.piece('iaigiri_tree', opens=True) is None and pieces.piece('kairiki_rock') is None
    assert asked == ['iaigiri_tree01.gfbmdl', 'kairiki_rock.gfbmdl']


def test_a_placed_thing_whose_model_is_not_found_refuses_its_zone():
    """It was a line nothing read: a tree a player must cut stood unseen and the run said no refusal."""
    class Pieces:
        def piece(self, name, parts=None, opens=False):
            return None
    for zone in (dict(zone='z', spots=[dict(id='z:object:0', model='nothing', at=[0, 0, 0], cell=[0, 0])]),
                 dict(zone='z', spots=[], doors=[dict(id='z:door:0', leaf=dict(model='nothing'))])):
        said = []
        make_zone.place(zone, Pieces(), said.append)
        hit = re.match(r'^world: (\S+) refused: (.*)$', said[0])      # the stage's own rule of a refusal (import_letsgo_world.REFUSED)
        assert hit and hit.group(1) == 'z' and 'nothing' in hit.group(2), said


def test_a_tree_s_crown_keeps_the_normals_the_file_stores(tmp_path):
    """BUG-557b7d3c: Let's Go's leaf normals already point out from the crown; bending them toward a centre of our own put the light table on other numbers."""
    data = b''
    for x, z in ((100, 100), (200, 100), (100, 200)):
        data += struct.pack('<3f3f2f', x, 0.0, z, 0.6, 0.8, 0.0, 0.25, 0.75)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    source = dict(name='crown', shader='FieldTreeShader04', maps=[('Texture01', 0)], switches={}, values={}, colors={})
    model = dict(textures=['leaf'], materials=[source], groups=[dict(bone=0, mesh=0)], bones=[part()],
                 meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='crown', shader='FieldTreeShader04', switches={}, values={}, colors={}, render={},
                     maps=[dict(slot='Texture01', picture='leaf', sampler={})])]
    pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', leaf=(10, 90, 9, 255)))
    j, rows = read(make_zone.zone_glb(model, settings, pictures, 'A', {'A': (0, 0, 4, 4)})[0])
    prim, = j['meshes'][0]['primitives']
    assert [tuple(round(c, 3) for c in n) for n in rows(prim['attributes']['NORMAL'])] == [(0.6, 0.8, 0.0)] * 3


def test_an_object_s_second_picture_lies_over_its_first(tmp_path):
    """wall-ornaments-missing: a wall's trim is its second picture, laid over the first by its own alpha at the second coordinates
    (TextureBlend, type 2). The maker names it in slot 2; anything else keeps the slot empty."""
    maps = [('Texture01', 'wall'), ('Texture02', 'trim')]
    on, over = {'TextureBlend': True}, {'TextureBlendType': 2, 'Tex02_UV': 1}

    def slot(folder_name, shader, switches, values):
        (tmp_path / folder_name).mkdir()
        j, _ = draws(tmp_path / folder_name, shader, maps, switches=switches, values=values)
        i = j['materials'][0]['extras']['lg']['tex'][2]
        return None if i < 0 else j['images'][j['textures'][i]['source']]['name']

    assert slot('wall', 'FieldObjectShader', on, over) == 'trim'
    assert slot('glow', 'FieldObjectShader_Emission', on, over) == 'trim'
    assert slot('off', 'FieldObjectShader', {}, over) is None, 'the switch off'
    assert slot('other', 'FieldObjectShader', on, dict(over, TextureBlendType=0)) is None, 'another kind of blend'      # (type 1 is written too: added)
    assert slot('first', 'FieldObjectShader', on, dict(over, Tex02_UV=0)) is None, 'read at the first coordinates'


def test_what_fire_red_s_scripts_make_appear_is_written_with_when_it_shows(tmp_path, monkeypatch):
    """The Rocket Warehouse's two arrows and the network machine's Ruby, Sapphire and screens: FireRed sets their cells and nothing was drawn.
    Each is a piece row in its zone's `shown`, not in `pieces` (which the game draws at once): the removable key's form and `shown_when`."""
    monkeypatch.setattr(make_zone, 'read_source', lambda *a: pytest.fail('an added place reads no source'))
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    for name, cells in (('rocket_warehouse', [(26, 20), (27, 20)]), ('one_island_center', [(13, 4), (14, 4), (15, 4), (16, 4)])):
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, kind='room', origin=[0, 0], width=30, height=22)))
        (tmp_path / 'layers' / (name + '.json')).write_text(json.dumps(dict(named=[[x, z, x, z] for x, z in cells])))
    make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None)
    warehouse = json.loads((tmp_path / 'models' / 'rocket_warehouse.json').read_text())
    assert [(r['removable'], r['at'], r['shown_when']) for r in warehouse['shown']] == [
        ([26, 20], [26.5, 0.0, 20.5], [{'flag': 1823, 'set': True}]), ([27, 20], [27.5, 0.0, 20.5], [{'flag': 1823, 'set': True}])]
    assert not warehouse['pieces'] and all((tmp_path / r['model']).is_file() for r in warehouse['shown'])
    machine = json.loads((tmp_path / 'models' / 'one_island_center.json').read_text())
    assert [(r['removable'], r['shown_when'][0]) for r in machine['shown']] == [
        ([13, 4], {'var': 16502, 'op': '>=', 'value': 5}), ([16, 4], {'flag': 2116, 'set': True}),
        ([14, 4], {'flag': 2116, 'set': True}), ([15, 4], {'flag': 2116, 'set': True})]
    assert len({r['model'] for r in machine['shown']}) == 3      # a ruby, a sapphire, one lit screen twice


def test_a_light_patch_on_black_is_added_to_the_room_and_a_dark_framed_screen_is_not(tmp_path):
    """The Mansion's window light (light01/light02 of t009r02): a soft patch on black, every point opaque, BlendMode 5. Let's Go adds it to what
    lies under it; drawn as a cut card it was a black rectangle with a grey blur."""
    tex = folder(tmp_path / 'tex', screen=(0, 0, 0, 255))
    patch = Image.new('RGBA', (16, 16), (0, 0, 0, 255))
    patch.paste((255, 216, 208, 255), (5, 8, 11, 16))      # the patch reaches the bottom edge, as the second card's does
    patch.save(os.path.join(tex, 'light.png'))
    Image.new('RGBA', (16, 16), (90, 120, 200, 255)).save(os.path.join(tex, 'pane.png'))
    made = {}
    for name in ('light', 'pane'):
        model = dict(textures=[name], materials=[dict(name=name, shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                     groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
        settings = [dict(name=name, shader='FieldObjectShader', switches={}, values={}, colors={}, render={'6': 5}, common=dict(values={'BlendMode': 5}),
                         maps=[dict(slot='Texture01', picture=name, sampler={})])]
        j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / name), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
        made[name] = j['materials'][0]
    light = made['light']
    assert light['alphaMode'] == 'BLEND' and light['extras']['lg']['blend'] == 'add' and light['extras']['lg']['no_cast'] == 1
    assert not light['extras']['lg'].get('blend5')
    assert 'blend' not in made['pane']['extras']['lg'] and made['pane']['alphaMode'] == 'MASK'


def test_every_added_room_of_fire_red_s_furniture_is_furnished_and_what_let_s_go_lacks_is_made(tmp_path):
    """The twenty added rooms with rows (harbours, lifts, houses, the warehouse, the prize room): dress.json's own rows run through the
    maker. (The Trainer Tower's ten floors have none: their things are read from their tiles, test_one_maker_a_thing.py.) A kind Let's Go has a part of is cut from it (stood in for here: it needs the game's files); the rest is made by rule."""
    class Pieces(make_zone.Pieces):
        def part(self, zone, word, run=False):
            uri = 'pieces/%s.glb' % str(word)[-12:]
            self.size[uri] = [1.0, 1.0]
            return uri, set(), 1.0, False

        def worn_rule(self, kind, zone, material, length=1):      # the Tower's lift's panel and rail, in the Center's counter material
            return self.by_rule(kind, length)
    pieces = Pieces('', str(tmp_path), str(tmp_path))
    rooms = ['%s_island_harbor' % n for n in 'one two three four five six seven'.split()] + ['navel_rock_harbor', 'birth_island_harbor',
             'celadon_dept_store_elevator', 'silph_co_elevator', 'rocket_hideout_elevator', 'trainer_tower_elevator', 'three_island_house1',
             'four_island_lorelei_house', 'resort_gorgeous_house', 'seven_island_house_room1', 'seven_island_house_room2', 'celadon_prize_room',
             'rocket_warehouse']
    assert len(rooms) == 20
    said, made = [], {}
    for room in rooms:
        rows, _, _ = make_zone.furnished(dict(zone=room, width=40, height=40, cells=['.' * 40] * 40), pieces, said.append)
        assert rows, room
        made[room] = rows
    assert not said
    uri = lambda kind, length=1: pieces.by_rule(kind, length)[0]
    rail = next(r for r in made['one_island_harbor'] if r['model'] == uri('rail', 7))
    assert rail['at'] == [3.5, 0.0, 4.5] and rail['scale'] == [1, 1, 1]
    assert any(r['model'] == uri('handrail', 3) for r in made['silph_co_elevator'])
    rug = next(r for r in made['resort_gorgeous_house'] if r['model'] == uri('rug'))
    assert rug['scale'] == [6, 1, 4] and rug['at'] == [6.0, 0.0, 5.0]
    for kind in ('doll', 'curtain', 'statue', 'lift_panel'):
        assert uri(kind), kind


def tiled(*things, wide=19, deep=17, tileset='trainer_tower'):
    """The rows made_tiled reads off a made-up layout: floor, with each (tile, cells)."""
    tiles = [[0x281] * wide for _ in range(deep)]
    for tile, cells in things:
        for x, z in cells:
            tiles[z][x] = tile
    return made_tiled.of_tiles(tiles, tileset)['rows']


def block(x, z, w=2, d=2):
    return [(cx, cz) for cx in range(x, x + w) for cz in range(z, z + d)]


def test_the_trainer_tower_s_stairs_stand_where_fire_red_s_do_and_a_stair_down_has_an_open_well():
    """FireRed's stair warps of the Tower (lobby, eight floors, roof) had no stairs drawn (R15): Let's Go's stair pieces in the shut cells beside
    the warp; under a stair that goes down no floor and no wall. (The cells are read from the stairs' own tiles, no row names them.)"""
    class Pieces:
        size = {}

        def part(self, zone, word):
            self.size['pieces/%s.glb' % word] = [3.0, 6.0]
            return 'pieces/%s.glb' % word, set(), 3.0, False
    cells = ['#' * 19] * 17
    of = lambda rows: make_zone.furnished(dict(zone='trainer_tower_x', width=19, height=17, cells=cells, tiled_rows=rows), Pieces(), print)
    stair = lambda rows, name: [(r['at'][0], r['at'][2], r['turn']) for r in rows if r['model'] == 'pieces/%s.glb' % name]
    floor = tiled((0x303, block(13, 6)), (0x30D, block(2, 6)))
    rows, _, taken = of(floor)
    assert stair(rows, 'floor_stairs') == [(3.0, 7.0, 90)] and stair(rows, 'stairs_01_02_001|stairs_01_02_003') == [(14.0, 7.0, 90)]
    wells = make_zone.stairwells(dict(zone='trainer_tower_x', tiled_rows=floor))
    assert wells == {(x, z) for x in (2, 3) for z in (6, 7)} and not wells & taken and (13, 6) in taken
    lobby = tiled((0x2E1, block(10, 1)))
    assert stair(of(lobby)[0], 'stairs_01_02_001|stairs_01_02_003') == [(11.0, 2.0, 270)]
    assert stair(of(tiled((0x363, block(2, 6))))[0], 'floor_stairs') == [(3.0, 7.0, 90)]
    assert make_zone.stairwells(dict(zone='trainer_tower_x', tiled_rows=lobby)) == set()


def test_a_rail_closes_the_shut_cells_under_the_trainer_tower_lobby_s_stairs():
    """The lobby's two shut cells south of its stairs (10..11,3) held floor and nothing on it: bare floor nobody can walk on."""
    class Pieces:
        size = {}

        def worn_rule(self, kind, zone, material, length=1):
            self.size['pieces/%s.glb' % kind] = [float(length), 1.0]
            return 'pieces/%s.glb' % kind, set(), 0, True
    rows, _, taken = make_zone.furnished(dict(zone='trainer_tower_lobby', width=19, height=17, cells=['#' * 19] * 17,
                                              tiled_rows=tiled((0x2E6, [(10, 3)]), (0x2E7, [(11, 3)]))), Pieces(), print)
    assert [(r['at'][0], r['at'][2]) for r in rows if r['model'] == 'pieces/rail.glb'] == [(11.0, 3.5)]
    assert {(10, 3), (11, 3)} <= taken


def test_pattern_bush_and_berry_forest_wear_viridian_forest_and_a_clump_of_one_material_is_taken_once():
    for name in ('pattern_bush', 'berry_forest'):
        assert make_zone.dress_kind(dict(zone=name, kind='route')) == 'forest'
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    assert 'forest' in table['made'] and table['kinds']['forest']['from'] == 'forest001'
    model = dict(textures=['a'], materials=[dict(name='leaf', shader='FieldTreeShader02', maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((0, 0), (50, 0), (0, 50)))])
    tree, _, _ = make_zone.one_tree(model, 'leaf', 'leaf')
    assert len(tree['meshes'][0]['polys'][0]['faces']) == 3


def test_an_added_cave_s_kind_is_by_fire_red_s_tileset_and_its_wall_is_the_low_course():
    """D-1665: Let's Go builds a cave's wall from its low course (cliff001_01); cliff002 is loose rock at its foot, and read as grey slabs."""
    cave = lambda tileset: make_zone.dress_kind(dict(zone='x', kind='cave', tileset=tileset))
    assert [cave(t) for t in ('cave', 'rock_tunnel', 'tanoby_ruins', 'mt_ember', 'sevii_islands_123', 'seafoam_islands', 'navel_rock', 'digletts_cave')] == \
        ['cave'] * 3 + ['mountain'] * 2 + ['cave_seafoam', 'cave_navel', 'cave_diglett']
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    # one cave has a dress of its own: Altering Cave, which FireRed draws blue-grey on Rock Tunnel's tiles (BUG-5e1a7c4c)
    own = {n: table['places'][n] for n in table['places'] if 'cave' in n and table['places'][n].startswith(('cave', 'mountain'))}
    assert own == {'altering_cave': 'cave_altering'}
    for kind in set(table['cave_sets'].values()) | set(own.values()):
        assert kind in table['made'] and table['kinds'][kind]['rock']['material'] == 'cliff001_01', kind


def test_a_forest_of_one_material_gives_one_bush_of_its_commonest_cut_and_nothing_hung_above_it():
    """Viridian Forest's canopy (tree08_01) is loose clusters at many heights; a hedge made of every cluster near the first would hang in the
    air. The wall is one cluster of the shape the forest repeats most."""
    def at(x, y, size):
        return [(x, y, 0), (x + size, y, 0), (x, y, size)]
    column = [(1300, 100, 0), (1340, 100, 0), (1300, 600, 40)]      # tall and narrow, and a leaf (40 units): neither is a bush
    points = at(0, 500, 40) + at(100, 300, 100) + at(500, 100, 100) + at(900, 200, 100) + column + column
    attrs = [dict(type=0, fmt=0, count=3)]
    data = b''.join(struct.pack('<3f', *p) for p in points)
    mesh_ = dict(attrs=attrs, data=data, polys=[dict(material=0, faces=list(range(len(points))))])
    model = dict(textures=[], materials=[dict(name='leaf', maps=[])], groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh_])
    tree, (mx, mz), low = make_zone.one_tree(model, 'leaf', 'leaf')
    assert tree['meshes'][0]['polys'][0]['faces'] == [3, 4, 5] and low == 300 / make_zone.UNITS
    # its own middle, not the first cluster's: Berry Forest's trees all stood 27 cells off their walls and the forest was a bare lawn
    assert (mx, mz) == (150 / make_zone.UNITS, 50 / make_zone.UNITS)


def fir(x):
    """[the triangles] of a fir standing at x as Let's Go builds it, in cells: a trunk 0.9 wide and 4.8 high, a skirt 4.4 wide whose low edge is
    1.4 up, a bough 1.8 wide set 1.2 off the axis, a cap; no two share a corner."""
    mid = x + 0.45
    return [[(x, 0, 0), (x + 0.9, 0, 0), (x, 4.8, 0.9)],
            [(mid - 2.2, 1.4, 0.45), (mid + 2.2, 1.4, 0.45), (mid, 2.4, 0.45)],
            [(mid + 0.3, 3.5, 0.45), (mid + 2.1, 3.5, 0.45), (mid + 1.2, 3.8, 0.45)],
            [(mid - 0.35, 4.7, 0.45), (mid + 0.35, 4.7, 0.45), (mid, 5.0, 0.45)]]


def as_faces(triangles):
    return [(0, 0, [3 * n, 3 * n + 1, 3 * n + 2], 0, points) for n, points in enumerate(triangles)]


def test_a_forest_of_one_material_gives_a_whole_tree_every_cluster_of_its_own_trunk():
    """Berry Forest's trees were poles with a tuft: the skirts begin low on the trunk and reach 2.5 cells out, and only a cluster within 1.3 of the
    trunk and over its middle was kept (7 of the fir's 26). A leaf cluster is its nearest trunk's, whole."""
    u = make_zone.UNITS
    bush = [[(30, 1, 0), (31, 1, 0), (30, 2, 0)]]
    points = [tuple(c * u for c in p) for face in fir(0) + fir(8) + bush for p in face]
    data = b''.join(struct.pack('<3f', *p) for p in points)
    mesh_ = dict(attrs=[dict(type=0, fmt=0, count=3)], data=data, polys=[dict(material=0, faces=list(range(len(points))))])
    model = dict(textures=[], materials=[dict(name='leaf', maps=[])], groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh_])
    tree, (mx, mz), low = make_zone.one_tree(model, 'leaf', 'leaf')
    assert tree['meshes'][0]['polys'][0]['faces'] == list(range(12)) and tree['whole'] and low == 0
    assert (mx, mz) == pytest.approx((0.45, 0.45))


def test_a_trunk_with_no_leaf_low_on_it_is_not_taken():
    trunk, skirt, _, cap = fir(0)
    assert make_zone.whole_tree(as_faces([trunk, cap])) is None
    skirt = [(x, 0.3 * 4.8, z) for x, _, z in skirt]
    faces, mx, _ = make_zone.whole_tree(as_faces([trunk, cap, skirt]))
    assert len(faces) == 3 and mx == pytest.approx(0.45)


def test_a_tree_alone_is_cut_where_its_crown_stands():
    """The dress took the first trunk of the map and whatever crown was near it: Route 1's first trunks are its far edge's, whose crown is a
    plain hull."""
    attrs = [dict(type=0, fmt=0, count=3)]
    points = [(0, 0, 0), (50, 0, 0), (0, 50, 0), (900, 0, 900), (950, 0, 900), (900, 50, 900), (900, 60, 900), (950, 60, 900), (900, 110, 900)]
    data = b''.join(struct.pack('<3f', *p) for p in points)
    mesh_ = dict(attrs=attrs, data=data, polys=[dict(material=0, faces=list(range(6))), dict(material=1, faces=[6, 7, 8])])
    model = dict(textures=[], materials=[dict(name=n, maps=[]) for n in ('trunk', 'crown')], groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh_])
    tree, (mx, _), _ = make_zone.one_tree(model, 'trunk', 'crown')
    assert mx > 8 and [p['faces'] for p in tree['meshes'][0]['polys']] == [[3, 4, 5], [6, 7, 8]]
    with open(make_zone.DRESS, encoding='utf-8') as f:
        kinds = json.load(f)['kinds']
    assert kinds['route']['tree']['crown'] == kinds['town']['tree']['crown'] == 'tree004_sha', 'the crown of the trees beside the way'


def test_the_safari_houses_have_fire_red_s_furniture():
    """The rest houses' plants, stools and boxes are read from their tiles (no rows of theirs); the secret house keeps its rows."""
    class Pieces:
        size = {}

        def part(self, zone, word):
            self.size[word] = [1.0, 1.0]
            return word, set(), 1.0, False

        def by_rule(self, kind, length=1):
            self.size[kind] = [1.0, 1.0]
            return kind, set(), 0, True
    cells = ['#' * 13] * 11
    said = []
    of = lambda room, **more: make_zone.furnished(dict(zone=room, width=13, height=11, cells=cells, **more), Pieces(), said.append)
    boxes = [(x, 7) for x in (11, 12)] + [(x, 8) for x in (10, 11, 12)] + [(x, 9) for x in (10, 11, 12)]
    rows, _, taken = of('safari_center_rest_house', tiled_rows=tiled((0x296, [(0, 2), (1, 2), (7, 2), (8, 2)]), (0x291, [(2, 4), (5, 4), (2, 7), (5, 7)]),
                                                                     (0x2AF, boxes), wide=13, deep=11, tileset='safari_zone_building'))
    assert sum(r['model'] == 'plant01' for r in rows) == 4 and sum(r['model'] == 'chair05_01' for r in rows) == 4
    assert set(boxes) <= taken
    rows, _, taken = of('safari_secret_house')
    assert sum(r['model'] == 'pc01_' for r in rows) == 2 and {(3, 5), (9, 5), (0, 9), (12, 5)} <= taken and not said


def test_no_computer_hangs_in_the_air_every_one_has_its_desk_under_it():
    """BUG-5e1a7c51: Let's Go's computer alone is screen, keys and tower at desk height; a row that stands it must stand its desk too (in
    the same part, or by another row on the same cells)."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        rooms = json.load(f)['furnished']
    bare = []
    for name, rows in rooms.items():
        if not isinstance(rows, list):
            continue
        desks = {tuple(r['cells']) for r in rows if 'desk' in r.get('part', '')}
        bare += [(name, r['cells']) for r in rows
                 if str(r.get('part', '')).startswith('pc01_') and 'desk' not in r['part'] and tuple(r['cells']) not in desks and not r.get('on')]
    assert not bare, bare


def test_fire_red_s_ice_spikes_stand_as_made_cones_in_seafoam_s_rock(tmp_path, monkeypatch):
    """Icefall's pointed ice (metatile 0x2a7: 1F (5,9), (5,10), (14,9); B1F (21,3), (21,5)): Let's Go has no icicle, so one is made by rule
    and wears Seafoam's wall material; no rock of the mounds' rule stands in it."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'r020d0101.json').write_text(json.dumps(dict(source={'pack': 'x'})))
    tex = folder(tmp_path / 'tex', ice=(150, 190, 230, 255))
    colours = {}
    model = dict(textures=['ice'], materials=[dict(name='rock', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors=colours)],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((0, 0), (100, 0), (0, 100)))])
    settings = [dict(name='rock', shader='FieldObjectShader', switches={}, values={}, colors=colours, render={}, maps=[dict(slot='Texture01', picture='ice', sampler={})])]
    monkeypatch.setattr(make_zone, 'read_source', lambda *a: (model, settings, tex))
    pieces = make_zone.Pieces('', str(tmp_path), str(tmp_path))
    made = pieces.worn_rule('ice_spike', 'r020d0101', 'rock')
    j, _ = read((tmp_path / made[0]).read_bytes())
    assert [m['name'] for m in j['materials']] == ['rock']
    assert pieces.worn_rule('ice_spike', 'r020d0101', 'no_such') is None
    heights = [box[3] for _, box in make_zone.made_gates.parts('ice_spike', 1)]
    assert max(heights) >= 1.2 and min(box[2] for _, box in make_zone.made_gates.parts('ice_spike', 1)) == 0.0

    said = []

    class Rows(make_zone.Pieces):
        def worn_rule(self, kind, zone, material, length=1):
            self.size['spike'] = [1.0, 1.0]
            return 'spike', set(), 0, True
    cells = ['#' * 30] * 30
    for room, at in (('icefall_cave_1f', [(5, 9), (5, 10), (14, 9)]), ('icefall_cave_b1f', [(21, 3), (21, 5)])):
        rows, _, taken = make_zone.furnished(dict(zone=room, width=30, height=30, cells=cells), Rows('', str(tmp_path), str(tmp_path)), said.append)
        assert sorted((int(r['at'][0]), int(r['at'][2])) for r in rows) == sorted(at) and taken == set(at), room
    assert not said


def test_five_island_houses_wear_the_floor_and_wall_of_the_nearest_let_s_go_room():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    for name, kind, zone in (('resort_gorgeous_house', 'room_museum', 't003r0102'), ('seven_island_house_room2', 'room_gate', 'r022g0101'),
                             ('four_island_lorelei_house', 'room_lorelei', 's001r0101'), ('two_island_game_corner', 'room_corner', 't007r0601'),
                             ('seven_island_house_room1', 'room_warden', 't008r0201')):
        assert make_zone.dress_kind(dict(zone=name, kind='room', tileset='house')) == kind, name
        entry = table['kinds'].get(kind, {})
        assert kind in table['made'] and entry.get('from') == zone, name
        if kind != 'room_gate':      # the gate house's wall has nothing to cut: the block stands
            assert entry['rock']['from'] == zone and entry['wall'] in entry['rock']['material'] and entry['rock']['faces'] == [0, 90, 270], name
    assert make_zone.dress_kind(dict(zone='three_island_house1', kind='room', tileset='house')) == 'room_lodge'      # never the plain room's, which is Oak's lab's (BUG-147b0868)
    # Route 16's gate house is made on FireRed's plan (its two ways never join): Let's Go's gate dress
    assert make_zone.dress_kind(dict(zone='route16_gate_1f', kind='room', tileset='GenericBuilding2')) == 'room_gate'


def test_celadon_s_prize_room_wears_the_game_corner_s_wall():
    """It wore the plain room's (Oak's lab): bare pale mint walls, and the low front wall's mint tops read as holes in the boards."""
    assert make_zone.dress_kind(dict(zone='celadon_prize_room', kind='room', tileset='game_corner')) == 'room_corner'


def test_a_model_without_indices_is_read_as_its_corners_in_order():
    """Two Pokemon models carry none: the solid heights' reader stopped Route 24 and Cinnabar Island (KeyError)."""
    binary = struct.pack('<9f', 0, 0, 0, 256, 0, 0, 0, 0, 256)
    j = dict(accessors=[dict(bufferView=0, componentType=5126, type='VEC3', count=3)], bufferViews=[dict(buffer=0, byteLength=36)],
             nodes=[dict(mesh=0)], meshes=[dict(primitives=[dict(attributes=dict(POSITION=0))])])
    head = json.dumps(j).encode()
    head += b' ' * (-len(head) % 4)
    data = struct.pack('<III', 0x46546C67, 2, 28 + len(head) + 36) + struct.pack('<II', len(head), 0x4E4F534A) + head + struct.pack('<II', 36, 0x004E4942) + binary
    ((_, corners),) = make_zone.made_triangles(data)
    assert corners == [(0, 0, 0), (256, 0, 0), (0, 0, 256)]


def test_a_picture_already_written_for_one_zone_is_not_encoded_again_for_the_next(tmp_path, monkeypatch):
    """Every place encoded its area's pictures anew, most of step 4's minutes. The same pixels and sampler give the same file."""
    from PIL import Image
    world = tmp_path / 'world'
    for folder in ('one', 'two'):
        (tmp_path / folder).mkdir()
        Image.new('RGBA', (8, 8), (10, 200, 30, 255)).save(tmp_path / folder / 'leaf.png')
    real, encoded = make_zone.mips.picture, []

    def counted(data, name=''):
        encoded.append(name)
        return real(data, name)
    monkeypatch.setattr(make_zone.mips, 'picture', counted)
    first = make_zone.Pictures(str(world), str(tmp_path / 'one')).uri('leaf', {'wrap': 1})
    again = make_zone.Pictures(str(world), str(tmp_path / 'two')).uri('leaf', {'wrap': 1})
    other = make_zone.Pictures(str(world), str(tmp_path / 'two')).uri('leaf', {'wrap': 2})
    assert first == again != other and (world / first).read_bytes() == real((tmp_path / 'two' / 'leaf.png').read_bytes()) and len(encoded) == 2
    (world / first).unlink()      # a world folder emptied since: the file is written again
    assert make_zone.Pictures(str(world), str(tmp_path / 'one')).uri('leaf', {'wrap': 1}) == first and (world / first).is_file()


def test_let_s_go_s_black_backdrop_is_no_ground_to_walk_on():
    """The Cinnabar lab's entrance is free in the collision over its whole box, the black round it too: the backdrop counted as drawn and 754 cells
    of black were walked."""
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    at = lambda x: b''.join(struct.pack('<5f', x + dx, 0, dz, 0, 0) for dx, dz in ((0, 0), (300, 0), (0, 300)))
    poly = lambda material: [dict(material=material, faces=[0, 1, 2])]
    model = dict(materials=[dict(name='floor01_t009r01'), dict(name='bm_combg01_01')], bones=[part()], groups=[dict(bone=0, mesh=0), dict(bone=0, mesh=1)],
                 meshes=[dict(attrs=attrs, data=at(0), polys=poly(0)), dict(attrs=attrs, data=at(1000), polys=poly(1))])
    drawn = make_zone.ground_drawn(model, (0, 0))
    assert (0, 0) in drawn and (10, 0) not in drawn
    zone = dict(cells=['.' * 12], doors=[], spots=[])
    assert make_zone.undrawn(zone, drawn, [{}])[0][10] == ' '


def test_the_top_of_a_room_s_own_wall_frame_is_no_floor():
    """BUG-5d77d7e4: the Cinnabar lab's walked ring lay under its wall frame's top, 3 cells up, with no floor: the player walked into the wall.
    The frame's strip lying on the floor still counts."""
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    at = lambda x, y: b''.join(struct.pack('<5f', x + dx, y, dz, 0, 0) for dx, dz in ((0, 0), (100, 0), (0, 100)))
    poly = lambda material: [dict(material=material, faces=[0, 1, 2])]
    model = dict(materials=[dict(name='floor01_t009r01'), dict(name='base_frame01_t009r01')], bones=[part()],
                 groups=[dict(bone=0, mesh=0), dict(bone=0, mesh=1), dict(bone=0, mesh=2)],
                 meshes=[dict(attrs=attrs, data=at(0, 0), polys=poly(0)), dict(attrs=attrs, data=at(500, 300), polys=poly(1)), dict(attrs=attrs, data=at(1000, 2), polys=poly(1))])
    drawn = make_zone.ground_drawn(model, (0, 0))
    assert (0, 0) in drawn and (10, 0) in drawn and (5, 0) not in drawn


def test_a_long_zone_s_model_is_all_its_packs_not_the_first(tmp_path, monkeypatch):
    """Route 12 is three packs (`more`): only the first was drawn, so the route's middle and south were open sea under a walked boardwalk."""
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    at = lambda z: b''.join(struct.pack('<5f', dx, 0, z + dz, 0, 0) for dx, dz in ((0, 0), (100, 0), (0, 100)))
    part_of_the_route = lambda name, z: dict(textures=[name], materials=[dict(name=name, maps=[('Texture01', 0)])], bones=[part()],
                                             groups=[dict(bone=0, mesh=0)], meshes=[dict(attrs=attrs, data=at(z), polys=[dict(material=0, faces=[0, 1, 2])])])
    models = {b'first': part_of_the_route('grass', 0), b'second': part_of_the_route('plank', 4200)}
    monkeypatch.setattr(make_zone.gfpak, 'read', lambda path: [] if path.endswith('area08.gfpak') else
                        [(0, b'first' if path.endswith('road012_00.gfpak') else b'second')])
    monkeypatch.setattr(make_zone.gfbmdl, 'load', lambda data: dict(models[data]))
    monkeypatch.setattr(make_zone.make_materials, 'settings', lambda data: [dict(name=data.decode())])
    model, settings, texdir = make_zone.read_source('r', dict(pack='area08/road012_00', more=['area08/road012_2_00']), str(tmp_path))
    drawn = {(x, z, model['materials'][m]['name']) for m, corners, _ in make_zone.triangles(model, (0, 0)) for x, z in [(int(corners[0][0]), int(corners[0][2]))]}
    assert drawn == {(0, 0, 'grass'), (0, 42, 'plank')} and [s['name'] for s in settings] == ['first', 'second']
    assert [model['textures'][model['materials'][g_]['maps'][0][1]] for g_ in (0, 1)] == ['grass', 'plank']


def test_a_vertex_many_triangles_share_is_stood_once(monkeypatch):
    """Standing vertices in their bones' frames was 43 % of the model step: one vertex serves about six triangles."""
    bones = [dict(parent=-1, scale=(2.0, 2.0, 2.0), rot=(0.0, 0.0, 0.0), trans=(100.0, 0.0, 0.0))]
    cols = {0: [(0.0, 0.0, 0.0, 1.0), (100.0, 0.0, 0.0, 1.0), (0.0, 0.0, 100.0, 1.0), (100.0, 0.0, 100.0, 1.0)], 3: [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]}
    monkeypatch.setattr(make_zone.gf2glb, 'decoded', lambda mesh: (None, cols))
    meshes = sys.modules[make_zone.triangles.__module__]
    stood, real = [], meshes.placed
    # (a mesh's vertices are handed over at once, as columns: the points counted are the columns' length)
    monkeypatch.setattr(meshes, 'placed', lambda b, bone, p, direction=False: stood.extend(zip(*p)) or real(b, bone, p, direction))
    model = dict(bones=bones, meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2, 1, 3, 2])])], groups=[dict(bone=0, mesh=0)])
    got = list(make_zone.triangles(model, (0, 0)))
    assert [corners for _, corners, _ in got] == [[(1.0, 0.0, 0.0), (3.0, 0.0, 0.0), (1.0, 0.0, 2.0)], [(3.0, 0.0, 0.0), (3.0, 0.0, 2.0), (1.0, 0.0, 2.0)]]
    assert len(stood) == 4


def test_a_sheet_of_pictures_many_places_share_is_decoded_once(tmp_path, monkeypatch):
    """An area's shared sheet was decoded anew for every place of it: decoding was about a quarter of the model step."""
    decoded = []

    def export(sheet, out):
        decoded.append(sheet)
        with open(os.path.join(out, sheet.decode() + '.png'), 'wb') as f:
            f.write(sheet + b'!')

    monkeypatch.setattr(make_zone.bntx, 'export', export)
    work, one, two = tmp_path / 'work', tmp_path / 'one', tmp_path / 'two'
    for folder in (work, one, two):
        folder.mkdir()
    make_zone.sheets_into([b'area', b'own1'], str(one), str(work))
    make_zone.sheets_into([b'area', b'own2'], str(two), str(work))
    assert decoded == [b'area', b'own1', b'own2']
    assert {f.name: f.read_bytes() for f in two.iterdir()} == {'area.png': b'area!', 'own2.png': b'own2!'}


def test_a_room_that_is_not_made_again_still_has_its_black_cells_shut(tmp_path, monkeypatch):
    """The reader writes every zone file anew at each run; the maker shuts a room's walked cells over black only while it makes the room.
    A run that took the finished room from its record left the Cinnabar lab's black walked again."""
    model, settings, boxes = made_up()
    reads = []
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: reads.append(source) or (model, settings, folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    (tmp_path / 'zones').mkdir()
    raw = json.dumps(dict(kind='room', origin=[0, 0], width=40, height=4, cells=['.' * 40] * 4, source=dict(pack='made/up')))
    path = tmp_path / 'zones' / 'A.json'
    path.write_text(raw)
    assert make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None) == ['A']
    shut = json.loads(path.read_text())['cells']
    assert any(' ' in row for row in shut)
    for _ in range(2):
        path.write_text(raw)      # the reader, at the next run
        assert make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None) == [] and len(reads) == 1
        assert json.loads(path.read_text())['cells'] == shut


def test_a_town_that_is_not_made_again_keeps_the_water_its_model_draws(tmp_path, monkeypatch):
    """The reader writes every zone file anew at each run; a town's drawn water is laid only while the town is made. A later run that took the
    town from its record, or that was asked for another place, left Cinnabar with no sea."""
    model, settings, boxes = made_up()
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))

    def drawn(zone, faces, model):
        rows = list(zone['cells'][:-1]) + ['~' * zone['width'], '~' * zone['width']]
        return dict(zone, cells=rows, height=len(rows), heights=[[0] * zone['width']] * len(rows), floor=['a' * zone['width']] * len(rows), floor_kinds={'a': 'sea'})
    monkeypatch.setattr(make_zone, 'drawn_water', drawn)
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    (tmp_path / 'zones').mkdir()
    raw = json.dumps(dict(kind='town', origin=[0, 0], width=40, height=4, cells=['.' * 40] * 4, source=dict(pack='made/up')))
    path = tmp_path / 'zones' / 'A.json'
    path.write_text(raw)
    (tmp_path / 'zones' / 'B.json').write_text(json.dumps(dict(kind='route', origin=[50, 0], width=1, height=1, cells=['.'])))
    assert make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None).count('A') == 1
    wet = json.loads(path.read_text())
    assert wet['height'] == 5 and '~' in wet['cells'][-1]
    for only in (None, ['B']):
        path.write_text(raw)      # the reader, at the next run
        assert make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None, only=only).count('A') == 0
        assert json.loads(path.read_text()) == wet, only


def test_only_the_pictures_a_model_names_are_decoded_and_written_for_it(tmp_path, monkeypatch):
    """An area's shared sheet holds every place's pictures (212 in one, a route wearing 39): all were decoded and copied for each place."""
    drawn = []
    monkeypatch.setattr(make_zone.bntx, 'textures', lambda sheet: [dict(name=n, fmt=next(iter(make_zone.bntx.FMTS)) << 8) for n in sheet.decode().split()])
    monkeypatch.setattr(make_zone.bntx, 'to_image', lambda t: drawn.append(t['name']) or Image.new('RGBA', (1, 1)))
    work, one, two = tmp_path / 'work', tmp_path / 'one', tmp_path / 'two'
    for folder_ in (work, one, two):
        folder_.mkdir()
    make_zone.sheets_into([b'grass rock sign'], str(one), str(work), wanted=['grass'])
    make_zone.sheets_into([b'grass rock sign'], str(two), str(work), wanted=['grass', 'rock', 'elsewhere'])
    assert drawn == ['grass', 'rock']
    assert sorted(os.listdir(one)) == ['grass.png'] and sorted(os.listdir(two)) == ['grass.png', 'rock.png']


def test_a_zone_the_game_never_takes_and_fire_red_holds_no_place_in_is_not_made(tmp_path, monkeypatch):
    """Let's Go's GO Park pens (safari001_00 to 08, gogo_play01) hold no walked cell and no place of FireRed's: the game leaves them out, and
    Setup made and shipped them all the same."""
    model, settings, boxes = made_up()
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    shut = ['####'] * 4
    zones = dict(pen=dict(cells=shut), meadow=dict(cells=shut, shut=[[0, 0]]), held=dict(cells=shut), road=dict(cells=['....'] * 4))
    for name, zone in zones.items():
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone, kind='route', origin=[0, 0], width=4, height=4, heights=[[0] * 4] * 4,
                                                                          source=dict(pack='made/up'))))
    for name in ('meadow', 'held'):
        (tmp_path / 'layers' / (name + '.json')).write_text('{}')
    passed = []
    made = make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None, tick=lambda done, of: passed.append((done, of)))
    assert sorted(made) == ['held', 'meadow']      # the pens have walked ground too: with no place of FireRed's it is never seen
    assert not (tmp_path / 'models' / 'pen.glb').exists() and not (tmp_path / 'models' / 'road.glb').exists()
    assert passed[-1] == (4, 4), 'Setup\'s bar still ends'


def test_a_let_s_go_room_s_shut_cell_wears_that_room_s_own_wall(tmp_path):
    """Silph 5F: FireRed's shut cell Let's Go's room has no wall on was stood in Red's house wall, a plain pale green block in an office."""
    (tmp_path / 'models').mkdir()
    materials = [dict(name=n) for n in ('floor01', 'wall02', 'wall03')]
    body = json.dumps(dict(materials=materials, accessors=[dict(count=c) for c in (300, 6, 60)],
                           meshes=[dict(primitives=[dict(indices=i, material=i) for i in range(3)])])).encode()
    (tmp_path / 'models' / 'silph.glb').write_bytes(struct.pack('<4sIIII', b'glTF', 2, 20 + len(body), len(body), 0x4E4F534A) + body)

    class Pieces:
        world = str(tmp_path)

        def worn_rule(self, kind, zone, material, length=1):
            return ('pieces/%s-%s-%s.glb' % (kind, zone, material), set(), 0, True)

        def piece(self, *a):
            return None
    room = dict(zone='silph', kind='room', source=dict(room='t011r04/t011r0405_00'))
    out, files = make_zone.made_blocked([dict(cell=[1, 1], what='wall')], room, Pieces(), print)
    assert [row['model'] for row in out] == ['pieces/dress_wall-silph-wall03.glb'] and files == {out[0]['model']}, 'the wall with the most faces'


def test_two_quiz_desk_cells_side_by_side_are_one_low_desk_of_let_s_go_s_and_their_own_thing_is_not_drawn_over():
    """D-1876: Cinnabar's quiz machines stand as Let's Go's own quiz desk, its seat and mount alone, foot on the floor."""
    class Pieces:
        world, made, low = '.', {}, {'pieces/desk.glb': 0.37}

        def part(self, zone, word, one=False):
            assert (zone, word) == ('t009gym01', make_zone.QUIZ_DESK)
            return 'pieces/desk.glb', {'maps/desk.png'}, 1.72, False

        def piece(self, *a):
            raise AssertionError(a)
    room = dict(zone='t009gym01', kind='room', source=dict(room='t009gym/t009gym01_00'))
    rows = [dict(cell=c, what='quiz desk') for c in ([16, 17], [17, 17], [11, 9], [12, 9])] + [dict(cell=[14, 18], what=make_zone.THEIRS)]
    out, files = make_zone.made_blocked(rows, room, Pieces(), print)
    assert [(r['model'], r['at']) for r in out] == [('pieces/desk.glb', [12.0, -0.37, 9.5]), ('pieces/desk.glb', [17.0, -0.37, 17.5])]
    assert files == {'pieces/desk.glb', 'maps/desk.png'} and make_zone.made_gates.DESK_TOP <= 0.65


def test_wall_cells_side_by_side_are_one_length(tmp_path):
    """A wall of ours stood one block a cell read as steps (BUG-20759543): four in a row are one piece four long, a turned arm its own."""
    (tmp_path / 'models').mkdir()
    materials = [dict(name='wall02')]
    body = json.dumps(dict(materials=materials, accessors=[dict(count=6)], meshes=[dict(primitives=[dict(indices=0, material=0)])])).encode()
    (tmp_path / 'models' / 'silph.glb').write_bytes(struct.pack('<4sIIII', b'glTF', 2, 20 + len(body), len(body), 0x4E4F534A) + body)

    class Pieces:
        world = str(tmp_path)

        def worn_rule(self, kind, zone, material, length=1):
            return ('pieces/%s-%d.glb' % (kind, length), set(), 0, True)

        def piece(self, *a):
            return None
    room = dict(zone='silph', kind='room', source=dict(room='t011r04/t011r0405_00'))
    rows = [dict(cell=[x, 1], what='wall') for x in range(1, 5)] + [dict(cell=[4, z], what='wall') for z in (2, 3)]
    out, _ = make_zone.made_blocked(rows, room, Pieces(), print)
    assert [(r['model'], r['at'], r['turn']) for r in out] == [('pieces/dress_wall-4.glb', [3.0, 0.0, 1.5], 0), ('pieces/dress_wall-2.glb', [4.5, 0.0, 3.0], 90)]


def test_a_room_s_wall_with_walked_floor_north_of_it_stands_low_enough_to_be_seen_over(tmp_path):
    """RED stood behind our own block in the Rocket Hideout B4F and the Mansion 2F: a wall FireRed draws across a room hides him to the knee at
    most (made_rooms.PARTITION). A wall anyone can stand behind is that low all along: two heights in one wall read as steps (BUG-20759543)."""
    (tmp_path / 'models').mkdir()
    materials = [dict(name='wall02')]
    body = json.dumps(dict(materials=materials, accessors=[dict(count=6)], meshes=[dict(primitives=[dict(indices=0, material=0)])])).encode()
    (tmp_path / 'models' / 'silph.glb').write_bytes(struct.pack('<4sIIII', b'glTF', 2, 20 + len(body), len(body), 0x4E4F534A) + body)

    class Pieces:
        world = str(tmp_path)

        def worn_rule(self, kind, zone, material, length=1):
            return ('pieces/%s-%d.glb' % (kind, length), set(), 0, True)

        def piece(self, *a):
            return None
    room = dict(zone='silph', kind='room', source=dict(room='t011r04/t011r0405_00'), cells=['###..#', '......', '......'])
    rows = [dict(cell=[x, 1], what='wall') for x in range(1, 5)]
    out, _ = make_zone.made_blocked(rows, room, Pieces(), print)
    low = round(make_zone.made_rooms.PARTITION / 1.2, 4)
    assert [(r['at'][0], r['model'], r['scale']) for r in out] == [(3.0, 'pieces/dress_wall-4.glb', [1, low, 1])], 'one run, one height'
    # an arm of the same wall nobody stands behind is as low; a wall apart with nobody behind it keeps the block's height
    rows = [dict(cell=c, what='wall') for c in ([4, 1], [4, 2], [1, 0])]
    out, _ = make_zone.made_blocked(rows, room, Pieces(), print)
    assert sorted((r['at'][0], r['at'][2], r['scale'][1]) for r in out) == [(1.5, 0.5, 1), (4.5, 2.0, low)]


def test_a_mesh_s_vertices_stood_at_once_are_the_same_numbers_to_the_last_bit():
    """One at a time through every part of the chain was a fifth of the model step."""
    bones = [dict(parent=-1, scale=(1.3, 0.7, 2.1), rot=(0.4, -1.1, 0.25), trans=(10.5, -3.0, 0.125)),
             dict(parent=0, scale=(1.0, 1.0, 1.0), rot=(0.0, 0.0, 0.0), trans=(0.1, 0.2, 0.3)),
             dict(parent=1, scale=(0.9, 1.1, 1.0), rot=(0.0, 0.9, 0.0), trans=(-7.0, 0.0, 33.3))]
    points = [(12.34, -5.6, 7.8, 1.0), (0.0, -0.0, 1e-3, 1.0), (-1000.5, 2.25, 3.0, 1.0)]
    for bone in (2, 1, -1):
        for direction in (False, True):
            alone = [make_zone.placed(bones, bone, v[:3], direction) for v in points]
            assert repr(make_zone.stood_all(bones, bone, points, direction)) == repr(alone)
    assert make_zone.stood_all(bones, 2, []) == []


def test_a_cut_edge_lets_its_whole_source_model_go(tmp_path, monkeypatch):
    """An edge is cut from a whole zone's model; its decoded vertices stayed until the zone was done, one whole model for each cut (a town
    that cuts three held 500 MB more than it needs)."""
    data = b''.join(struct.pack('<3f3f', *p, 0, 0, 1) for p in ((0, 0, 100), (200, 0, 100), (0, 50, 100), (200, 50, 100)))
    attrs = [dict(type=t, fmt=0, count=3) for t in (0, 1)]
    model = dict(textures=[], materials=[dict(name='wall')], bones=[dict(parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))],
                 groups=[dict(bone=0, mesh=0)], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2, 2, 1, 3])], attrs=attrs, data=data)])
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'from.json').write_text(json.dumps(dict(source=dict(pack='a/b'))), encoding='utf-8')
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, {}, str(tmp_path)))
    cuts = []
    monkeypatch.setattr(make_zone, 'edge_model', lambda world, source, found: cuts.append(found) or ('pieces/x.glb', {'pieces/x.glb'}, 0.0))
    asked = dict(material='wall', length=1)
    for cut, row in ((make_zone.edge_piece, asked), (make_zone.edge_shapes, dict(asked, lengths=[1]))):
        cut('', str(tmp_path), str(tmp_path), dict(row, **{'from': 'from'}))
        assert not [got for got in gf2glb._DECODED.values() if got[0] is model['meshes'][0]]
    assert len(cuts) >= 2      # both did cut


def test_a_zone_s_pictures_are_packed_on_other_threads_and_come_out_the_same(tmp_path, monkeypatch):
    """Deflating the pictures one after another was the model step's next largest part (11 of 89 s)."""
    import threading
    maps = [('GrassTex01', 'grass'), ('GroundTex01', 'soil')]
    packed, real = [], make_zone.mips.picture
    monkeypatch.setattr(make_zone.mips, 'picture', lambda data, name='': packed.append((name, threading.current_thread())) or real(data, name))

    def made(folder_name):
        make_zone.WRITTEN.clear()
        (tmp_path / folder_name).mkdir()
        j, _ = draws(tmp_path / folder_name, 'FieldGroundShader01', maps)
        return j, {f.name: f.read_bytes() for f in (tmp_path / folder_name / make_zone.PICTURES).iterdir()}
    together = made('ahead')
    assert sorted(n for n, _ in packed) == ['grass', 'soil'], 'each once'
    assert all(t is not threading.main_thread() for _, t in packed)
    monkeypatch.setattr(make_zone.Pictures, 'ahead', lambda self, names: None)
    assert made('alone') == together


def test_a_door_two_cells_deep_is_one_door():
    """Rocket Hideout B4F: FireRed's two-by-two door stood as two rows of leaves one behind the other."""
    class Made:
        wide = {}

        def piece(self, *a, **k):
            return "pieces/door.glb", {"pieces/door.glb"}, None

    gate = {"make": "shutter", "cells": [[2, 3], [3, 3], [4, 3], [2, 4], [3, 4], [4, 4]]}
    got, _ = make_zone.gate_pieces(gate, {"zone": "t007r0804"}, Made(), print)
    assert [(p["at"][0], p["at"][2], sorted(map(tuple, p["gate"]))) for p in got] == [(3.5, 4.0, sorted(map(tuple, gate["cells"])))]


def test_let_s_go_s_forest_shade_card_only_casts_its_shadow(tmp_path):
    """Viridian Forest's floor was a pale grey sheet with its shade card drawn as it stands, and as bright as a lawn with it left out: the card
    hangs at the trees' height to shade the floor in flecks, so it is written as a cut-out that only casts (the game: letsgo_material::only_casts)."""
    (tmp_path / 'wood').mkdir()
    j, _ = draws(tmp_path / 'wood', 'FieldForestShadowShader', [('Texture01', 'shadow01_forest')])
    assert [m['extras']['lg'].get('caster') for m in j['materials']] == [1] and j['materials'][0]['alphaMode'] == 'MASK', j['materials']
    assert any(m['primitives'] for m in j['meshes'])


def test_a_cave_of_our_own_wears_let_s_go_s_litter_on_free_cells():
    """A FireRed-only cave was one even floor. Let's Go's second floor patch lies on some inner floor: never under a door or a thing, never
    over the rock, the same cells every run. Walking is not changed. Its floor-rock spot is not laid: that piece is a cut-out card whose
    picture is half a mark, two brown scraps with a knife-straight upper edge (BUG-5e1a7c2c)."""
    cells = ['#' * 16] + ['#' + '.' * 14 + '#'] * 10 + ['#' * 16]
    zone = dict(zone='isle_cave', kind='cave', width=16, height=12, cells=cells, doors=[dict(id='isle_cave:door:0', cells=[[1, 1], [2, 1]])])
    litter = dict(patch=('pieces/patch.glb', 0.01, (4, 2)))
    dress = dict(floor={'ground': 'pieces/floor.glb'}, wall='pieces/wall.glb', litter=litter)
    busy = {(x, 10) for x in range(1, 15)}
    out = make_zone.dressed(zone, dress, busy=busy)
    patches = [p['at'] for p in out if p['model'] == 'pieces/patch.glb']
    open_ = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '.'}
    beside = {(x, z) for x, z in open_ if x in (1, 14) or z in (1, 10)}
    assert patches
    for x, _, z in patches:      # its footprint: four cells by two about its middle, all inner floor
        under = {(cx, cz) for cx in range(int(x) - 2, int(x) + 2) for cz in range(int(z) - 1, int(z) + 1)}
        assert under <= open_ - beside - busy
    assert out == make_zone.dressed(zone, dress, busy=busy)
    bare_dress = dict(floor=dress['floor'], wall=dress['wall'])
    assert [p for p in out if p['model'] != 'pieces/patch.glb'] == make_zone.dressed(zone, bare_dress), 'nothing else is laid'


def test_a_cave_where_fire_red_draws_a_second_ground_takes_no_patch_of_litter():
    """BUG-5e1a7c2c: a litter patch is a rectangle of another floor; beside FireRed's own patch of sand it read as more sand, cut in three."""
    cells = ['#' * 16] + ['#' + '.' * 14 + '#'] * 10 + ['#' * 16]
    zone = dict(zone='isle_cave', kind='cave', width=16, height=12, cells=cells, floor=['c' * 16] * 5 + ['c' * 7 + 'ss' + 'c' * 7] + ['c' * 16] * 6,
                floor_kinds={'c': 'cave', 's': 'sand'})
    litter = dict(patch=('pieces/patch.glb', 0.01, (4, 2)))
    out = make_zone.dressed(zone, dict(floor={'ground': 'pieces/floor.glb'}, wall='pieces/wall.glb', litter=litter))
    assert not [p for p in out if p['model'] == 'pieces/patch.glb']


def test_the_cave_dress_names_let_s_go_s_litter(monkeypatch, tmp_path):
    with open(make_zone.DRESS, encoding='utf-8') as f:
        kinds = json.load(f)['kinds']
    assert kinds['cave']['litter'] == {'from': 'r004d0101', 'patch': 'grd007_r004d01'}
    # the step to its end: the patch alone is cut from the named zone's model
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones/r004d0101.json').write_text(json.dumps({'source': 'x'}))
    monkeypatch.setattr(make_zone, 'read_source', lambda *a: ({'m': 1}, {}, str(tmp_path)))
    monkeypatch.setattr(make_zone, 'one_piece', lambda model, name: ({}, (0, 0), 0.0) if name == 'grd007_r004d01' else None)
    monkeypatch.setattr(make_zone, 'Pictures', lambda *a: None)
    monkeypatch.setattr(make_zone, 'zone_glb', lambda *a, **k: (b'glb', {}))
    monkeypatch.setattr(make_zone, 'write', lambda path, data: None)
    monkeypatch.setattr(make_zone, 'worn', lambda data: set())
    monkeypatch.setattr(make_zone, 'triangles', lambda cut, at: [(0, [(0, 0, 0), (3.5, 0, 1.5)], 0)])
    made, files = make_zone.litter_pieces('r', str(tmp_path), 'w', kinds['cave']['litter'])
    assert set(made) == {'patch'} and made['patch'][2] == (4, 2) and files


def test_a_cave_s_boulders_are_the_single_rocks_in_let_s_go_s_merged_rock_meshes():
    """Let's Go names no single boulder in most caves: each is a run of faces sharing corners inside a rock mesh of many. A rock is one about a
    cell wide that stands up; a slab of floor rock and a flat card are none."""
    data, faces = b'', []

    def rock(x, z, wide, high):      # a pyramid: four corners, four faces
        nonlocal data
        at = len(data) // 12
        for c in ((x, 0, z), (x + wide, 0, z), (x, 0, z + wide), (x + wide / 2, high, z + wide / 2)):
            data += struct.pack('<3f', *c)
        faces.extend(at + i for i in (0, 1, 3, 1, 2, 3, 2, 0, 3, 0, 2, 1))
    rock(100, 100, 100, 80)       # a boulder
    rock(500, 500, 140, 150)      # a taller one
    rock(1000, 1000, 2000, 300)   # a slab of rock many cells wide
    rock(3000, 100, 100, 5)       # a flat card
    model = dict(materials=[dict(name='cliff002')], textures=[], groups=[dict(bone=0, mesh=0)], bones=[dict(part(), name='cave_iwa_group')],
                 meshes=[dict(polys=[dict(material=0, faces=faces)], attrs=[dict(type=0, fmt=0, count=3)], data=data)])
    found = make_zone.boulders(model)
    assert [(middle, low) for _, middle, low in found] == [((5.7, 5.7), 0.0), ((1.5, 1.5), 0.0)]      # the tallest first
    assert [len(cut['meshes'][0]['polys'][0]['faces']) for cut, _, _ in found] == [12, 12]
    assert make_zone.boulders(dict(model, bones=[dict(part(), name='floor')])) == []


def test_fire_red_s_small_boulder_is_the_lowest_rock_and_its_tall_one_the_tallest():
    """BUG-5e1a7bbb: FireRed's small round one-cell boulders stood as thin cones; its tall ones are right as tall pointed rocks."""
    data, faces = b'', []

    def rock(x, wide, high):
        nonlocal data
        at = len(data) // 12
        for c in ((x, 0, 100), (x + wide, 0, 100), (x, 0, 100 + wide), (x + wide / 2, high, 100 + wide / 2)):
            data += struct.pack('<3f', *c)
        faces.append([at + i for i in (0, 1, 3, 1, 2, 3, 2, 0, 3, 0, 2, 1)])
    rock(100, 100, 60)         # low and round
    rock(600, 100, 190)        # a tall spike
    rock(1100, 100, 100)
    model = dict(materials=[dict(name='cliff002')], textures=[], bones=[dict(part(), name='cave_iwa_group'), dict(part(), name='cave_stone')],
                 groups=[dict(bone=0, mesh=0), dict(bone=0, mesh=2), dict(bone=1, mesh=1)],
                 meshes=[dict(polys=[dict(material=0, faces=faces[i])], attrs=[dict(type=0, fmt=0, count=3)], data=data) for i in (0, 1, 2)])
    middles = lambda **kw: [middle for _, middle, _ in make_zone.boulders(model, **kw)]
    assert middles() == [(6.5, 1.5), (11.5, 1.5)]
    assert middles(small=True) == [(1.5, 1.5), (11.5, 1.5)]


def test_every_cave_kind_stands_let_s_go_s_boulders_in_its_lone_shut_cells():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        kinds = json.load(f)['kinds']
    for kind, donor in (('cave', 'r010d0101'), ('cave_moon', 'r004d0101'), ('cave_diglett', 'r011d0101'), ('mountain', 'r023d0101'), ('cave_cerulean', 't004d0103')):
        assert kinds[kind]['lone'] == {'from': donor, 'boulder': True}, kind
    assert kinds['cave_navel']['lone'] == {'from': 't004d0103', 'boulder': True, 'skin': 'white', 'slate': 'pale'}

    class Pieces:
        low = {}

        def boulder(self, zone, which, skin=None, small=False):
            self.low['pieces/%s%d.glb' % (zone, which)] = 0.0
            return 'pieces/%s%d.glb' % (zone, which), set(), 1.0, False
    rows, _, taken = make_zone.mounds(dict(zone='isle_cave', cells=['#####', '#...#', '#.#.#', '#...#', '#####']), 'cave', Pieces(), print)
    assert taken == {(2, 2)} and [r['model'] for r in rows] == ['pieces/r010d01014.glb']


def test_every_cut_of_a_cliff_says_its_height_for_the_side_it_stands_on(tmp_path, monkeypatch):
    """Which side a cut dresses is judged at the side (rock_on_sides): every length is kept, each with its own height."""
    monkeypatch.setattr(make_zone, 'edge_source', lambda *a: ({}, None, None, None))
    monkeypatch.setattr(make_zone.made_edges, 'straights', lambda model, placed, material, length, *a, **k: [({'height': {4: 3.0, 2: 0.8, 1: 1.0}[length]}, (length, 0, 0))])
    monkeypatch.setattr(make_zone.made_edges, 'raised', lambda *a: None)
    monkeypatch.setattr(make_zone, 'edge_model', lambda world, source, found: ('cut%d' % found[1][0], set(), 0.5))
    made, _ = make_zone.edge_shapes('romfs', str(tmp_path), str(tmp_path), dict(material='cliff', lengths=[4, 2, 1], top=1.0))
    assert sorted(made['lengths']) == [1, 2, 4] and made['heights'] == {'cut4': 3.0, 'cut2': 0.8, 'cut1': 1.0}
    assert made['model'] == 'cut4' and made['tall'] == 3.0      # a wall the layers shut still wears one


def test_an_added_room_stands_made_walls_over_its_outline_and_a_sill_to_the_south(tmp_path, monkeypatch):
    model, settings, _ = made_up()
    (tmp_path / 'pieces').mkdir()
    donor = (dict(textures=model['textures'], materials=model['materials']), settings, make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', brick=(90, 60, 40, 255))))
    zone = dict(zone='isle_house', kind='room', cells=['#####', '#...#', '#.#.#', '#...#', '#####'])
    dress = dict(room_wall=(donor, 0, 1.0), edges=dict(r=dict(tall=2.0)))
    pieces, files, walled = make_zone.room_walls(str(tmp_path), zone, dress, zone['cells'])
    assert {p['dress'] for p in pieces} == {'wall'} and pieces[0]['model'] in files and {(2, 2), (0, 1), (2, 4)} <= walled, 'every shut cell is drawn'
    corners = [c for _, three in make_zone.made_triangles((tmp_path / pieces[0]['model']).read_bytes()) for c in three]
    assert max(c[1] for c in corners if c[2] < 2.5) == 2.0      # north, east and west: the donor wall's height
    assert max(c[1] for c in corners if c[2] >= 4 - 1e-6 and 1 < c[0] < 4) == pytest.approx(0.24)      # the south: the sill


def test_each_ground_role_wears_one_donor_and_a_kind_without_a_row_wears_the_floor(tmp_path, monkeypatch):
    worn_by = []
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, wear, donor, rim=(): worn_by.append((donor, sorted(shapes), dict(wear))))
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='piece'), set()))
    floor, rock, sand = [('floor',), ('rock',), ('sand',)]
    dress = dict(ground=[(floor, dict(ground=1)), (rock, dict(wall=2, lid=2, shore=2, stairs=2)), (sand, dict(sand=3))])
    zone = dict(kind='route', cells=['#..'], walls=['r  '], floor=[' sk'], floor_kinds={'s': 'sand', 'k': 'plank'})
    make_zone.ground_of_place(str(tmp_path), zone, dress)
    got = {donor: wear for donor, _, wear in worn_by}
    assert got['sand'] == {'sand': 3} and got['floor'] == {'plank': 1} and set(got['rock']) == {'lid', 'wall'}


def test_the_ground_kinds_are_read_from_their_donors_to_the_end(tmp_path, monkeypatch):
    """A kind's own donor has no sand cells: the sand comes from `ground_from`'s donor, and ice with no sheet of its own is made and worn."""
    model, settings, _ = made_up()
    model['materials'][0]['name'] = settings[0]['name'] = 'cliff_sand'
    texdir = folder(tmp_path / 'tex', brick=(90, 60, 40, 255))
    (tmp_path / 'zones').mkdir()
    for name in ('road001', 'road020', 'cave01'):
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, origin=[0, 0], source=dict(pack='made/up'), floor=[], floor_kinds={})))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, texdir))
    table = dict(ground_from=dict(sand={'from': 'road020', 'material': 'cliff_sand'}, ice={'from': 'cave01', 'material': 'cliff', 'sheet': True}))
    got = make_zone.kind_ground('romfs', str(tmp_path), str(tmp_path), dict({'from': 'road001'}, floor='grass'), table)
    roles = {role: donor for donor, wear in got for role in wear}
    assert set(roles) == {'sand', 'ice', 'thin_ice', 'frost'} and roles['ice'] is roles['thin_ice'] is roles['frost']
    wear = {role: w for _, each in got for role, w in each.items()}
    assert wear['ice'][2] == 0.25, 'the sheet runs on over four cells'
    assert roles['ice'][0]['materials'][0]['name'] == 'ice_made' and roles['sand'][0]['materials'][0]['name'] == 'cliff_sand'


def test_an_added_places_grass_cells_each_stand_a_clump(tmp_path):
    """An added zone's own `grass` (FireRed's tall grass, where land encounters roll) is seen: Let's Go's clump on each cell, once."""
    class Grass:
        def piece(self, name, *a, **k):
            return 'pieces/clump.glb', set(), []
    zone = dict(zone='z', kind='route', width=3, height=2, cells=['...', '...'], heights=[[0] * 3, [50, 0, 0]], grass=[[0, 1], [1, 0]], spots=[])
    made, _ = make_zone.make_things([('grass', [1, 0])], zone, None, None, None, Grass(), str(tmp_path), print)
    assert sorted(row['at'] for row in made) == [[0.5, 0.5, 1.5], [1.5, 0.0, 0.5]]
    made, _ = make_zone.make_things([], dict(zone, source=dict(pack='area01/town001')), None, None, None, Grass(), str(tmp_path), print)
    assert made == []      # Let's Go's zones stand their own


def test_a_tree_mass_stands_a_tree_on_every_cell():
    zone = dict(cells=['.####'], walls=[' ttt?'])
    dress = dict(floor=dict(ground='g'), wall='tree', wall_scale=0.5, wall_lift=0.0)
    stood = sorted(p['at'][0] for p in make_zone.dressed(zone, dress, ground=False) if p['model'] == 'tree')
    assert stood == [1.5, 2.5, 3.5]      # deep in the wood as at its edge; a cell in no list that touches no way stays bare ground


def test_a_rock_a_layer_shuts_on_land_is_a_boulder_and_only_in_water_a_sea_rock():
    """Route 23's diagonal of shut cells stood the sea's rocks on a lawn: half sunk, grey splinters out of the grass."""
    class Pieces:
        made, low = {('dress', 'town'): (dict(wall='tree', edges=dict(w=dict(model='searock', length=2, top=0))), set())}, {}

        def boulder(self, zone, which, skin=None, small=False):
            return 'pieces/boulder.glb', set(), 0, True

        def piece(self, *a, **k):
            return None
    zone = dict(zone='z', kind='route', cells=['...~', '....'], heights=[[0] * 4] * 2)
    rows = [dict(cell=[0, 1], what='rock'), dict(cell=[3, 1], what='made_rock')]
    made, files = make_zone.made_blocked(rows, zone, Pieces(), print)
    assert [(p['model'], p['at']) for p in made if p['at'][0] < 2] == [('pieces/boulder.glb', [0.5, 0.0, 1.5])] and 'pieces/boulder.glb' in files
    assert [p['model'] for p in made if p['at'][0] > 2] == ['searock']


def test_a_face_turned_from_the_camera_hides_no_cell_it_stands_behind(monkeypatch):
    """BUG-5e1a7c46, Mt. Ember (27,49): a level rock cell between the walk north of it and higher rock south of it. The camera looks north and
    never sees that face, so the cell read as open floor: it takes a rock. With the higher rock north of it the face is seen, and it takes none."""
    class Pieces:
        made, low = {('dress', 'town'): (dict(wall='tree', edges={}), set())}, {}

        def boulder(self, zone, which, skin=None, small=False):
            return 'pieces/boulder.glb', set(), 1, True

        def piece(self, *a, **k):
            return None

    def stand(high):
        monkeypatch.setattr(make_zone.made_ground, 'rock_field', lambda zone: ({}, {(1, 1): (0.0, 'rock'), (1, high): (1.0, 'rock')}))
        cells = [''.join('#' if (x, z) in ((1, 1), (1, high)) else '.' for x in range(3)) for z in range(3)]
        zone = dict(zone='z', kind='route', cells=cells, walls=[''.join('r' if c == '#' else ' ' for c in row) for row in cells], heights=[[0] * 3] * 3)
        return [p['model'] for p in make_zone.made_blocked([dict(cell=[1, 1], what='wall')], zone, Pieces(), print)[0]]
    assert stand(2) == ['pieces/boulder.glb']
    assert stand(0) == []


def test_a_boulder_is_what_fire_red_draws_as_one_and_a_ledge_takes_no_rock():
    """Kindle Road's boulders stood as green shrubs, and pointed rocks stood in the corners and side runs of ledges (BUG-5e1a7bbb): the size of
    a group of rock cells told the two apart, and told them wrong both ways. FireRed's tile says which is which."""
    asked = []

    class Pieces:
        made, low = {('dress', 'town'): (dict(wall='tree', edges=dict(b=dict(model='hedge', length=1, top=0))), set())}, {}

        def boulder(self, zone, which, skin=None, small=False):
            asked.append(zone)
            return 'pieces/boulder.glb', set(), 1, True

        def piece(self, *a, **k):
            return None

    def stand(zone, cells):
        del asked[:]
        made, _ = make_zone.made_blocked([dict(cell=c, what='wall') for c in cells], zone, Pieces(), lambda line: None)
        return [p['model'] for p in made]
    ledge = dict(zone='z', kind='route', cells=['.#.', '.#.'], walls=[' r ', ' r '], heights=[[31, 31, 81]] * 2)
    assert stand(ledge, [[1, 0], [1, 1]]) == [] and asked == [], 'a ledge is the ground\'s own: no rock in it and no hedge on it'
    level = dict(zone='z', kind='route', cells=['.####', '.....'], walls=[' rrrr', '     '], heights=[[31, 81, 81, 81, 81], [81] * 5])
    assert stand(level, [[3, 0]]) == ['pieces/boulder.glb'], 'rock level with every walk beside it looked like floor: it takes a rock'
    assert stand(level, [[1, 0]]) == [], 'with a drop to a walk beside it the ground draws it'
    hedge = dict(zone='z', kind='route', cells=['##..', '....'], walls=['bb  ', '    '])
    assert stand(hedge, [[0, 0], [1, 0]]) == ['hedge'] * len(stand(hedge, [[0, 0], [1, 0]])) and asked == [], 'a hedge stays a plant'
    shore = dict(zone='z', kind='route', cells=['~#..', '....'], walls=[' w  ', '    '])
    assert stand(shore, [[1, 0]]) == ['pieces/boulder.glb'] and asked == ['r004d0101'], 'a stone on land beside water is the land\'s rock'
    # a boulder touching a cliff, and one two wide and three deep: each one rock, never a plant
    field = dict(zone='z', kind='route', cells=['.....', '.###.', '.##..', '.##..', '.....'], walls=['     ', ' wwr ', ' ww  ', ' ww  ', '     '],
                 boulders=[[1, 1, 2, 3]], heights=[[31] * 5] * 5)
    out, _, taken = make_zone.mounds(field, 'town', Pieces(), lambda line: None)
    assert [(p['model'], p['at'][0], p['at'][2], p['scale']) for p in out] == [('pieces/boulder.glb', 2.0, 2.5, [2.0, 2.0, 3.0])]
    assert taken == {(x, z) for x in (1, 2) for z in (1, 2, 3)}


def test_the_grey_boulder_is_a_cave_s():
    assert make_zone.land_boulder(dict(kind='cave', walls=['r'])) == 'r023d0101'
    assert make_zone.land_boulder(dict(kind='route')) == 'r023d0101', 'a place of Let\'s Go\'s keeps its own mountain (Route 23)'
    assert make_zone.land_boulder(dict(kind='route', walls=['r'])) == 'r004d0101'


def test_a_lift_wears_the_wall_of_the_room_behind_its_door_and_another_room_keeps_its_kind_s(monkeypatch):
    asked = []
    monkeypatch.setattr(make_zone, 'room_wear', lambda romfs, world, work, row: asked.append(row) or ('donor', 3, 2.0) if row['from'] == 't_shop' else None)
    zones = {'x_elevator': {'doors': [{'to': 't_shop'}]}, 't_shop': {'source': {'room': 't_shop'}, 'doors': []},
             'y_elevator': {'doors': [{'to': 't_bare'}]}, 't_bare': {'source': {'room': 't_bare'}, 'doors': []}, 'z_elevator': {'doors': []}}
    dress = dict(room_wall='own', edges={})
    assert make_zone.lift_dress('', '', '', 'x_elevator', zones, dress) == dict(room_wall=('donor', 3, 2.0), edges={})
    assert asked == [{'from': 't_shop', 'material': 'wall'}] and dress['room_wall'] == 'own'      # the kind's own row is not written over
    for name in ('y_elevator', 'z_elevator', 't_shop'):      # a donor with no such wall, no donor at all, no lift
        assert make_zone.lift_dress('', '', '', name, zones, dress) is dress


def test_a_material_s_own_mip_bias_is_written(tmp_path):
    """Let's Go's ground is read two mip levels sharper than the screen asks (MipMapBias -2); none said, none written."""
    def said_of(values):
        model = dict(textures=['wall'], materials=[dict(name='wall', shader='FieldGroundShader01', maps=[('GroundTex01', 0)], switches={},
                     values=values, colors={})], groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
        settings = [dict(name='wall', shader='FieldGroundShader01', switches={}, values=values, colors={}, render={},
                         maps=[dict(slot='GroundTex01', picture='wall', sampler={})])]
        tex = folder(tmp_path / 'tex', wall=(200, 200, 150, 255))
        j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
        return j['materials'][0]['extras']['lg'].get('mip_bias')
    assert said_of({'MipMapBias': -2}) == -2
    assert said_of({'MipMapBias': 0}) is None and said_of({}) is None


def test_only_makes_the_named_places_again_though_their_records_hold_them(tmp_path, monkeypatch, capsys):
    """A mend of the maker's code changes nothing a record knows of: naming a place drops its record, and no other place is made."""
    model, settings, boxes = made_up()
    reads = []
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: reads.append(source) or (model, settings, folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    monkeypatch.setenv('FIRERED_LETSGO_ROMFS', 'no romfs')
    (tmp_path / 'zones').mkdir()
    for name, box in boxes.items():
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(origin=list(box[:2]), width=box[2], height=box[3], source=dict(pack='made/up'))))
    assert make_zone.main([str(tmp_path)]) == 0
    other = (tmp_path / '.made' / 'A.json').stat().st_mtime_ns
    capsys.readouterr()
    assert make_zone.main([str(tmp_path), '--only', 'B']) == 0 and len(reads) == 2      # read again for B alone
    assert make_zone.main([str(tmp_path), '--only', 'B']) == 0 and len(reads) == 3      # and again: its record goes first
    assert (tmp_path / '.made' / 'A.json').stat().st_mtime_ns == other and (tmp_path / '.made' / 'B.json').is_file()
    assert make_zone.main([str(tmp_path), '--only']) == 2 and make_zone.main([str(tmp_path), '--only', ',']) == 2


def test_a_place_with_laid_grass_and_a_gate_makes_both(tmp_path, monkeypatch):
    """The grass's piece is chosen under a name of its own: the gate after it is still made from the zone's model (none for an added place)."""
    given = []
    monkeypatch.setattr(make_zone, 'made_gate', lambda gate, zone, model, materials, pictures, world: given.append(model) or ([], set()))

    class Pieces:
        def piece(self, model, opens=False):
            return 'pieces/grass.glb', set(), []

    zone = dict(zone='meadow', kind='route', cells=['...'], heights=[[0, 0, 0]])
    make_zone.make_things([('grass', [1, 0]), ('gate', dict(cells=[[2, 0]], make='barrier'))], zone, None, None, None, Pieces(), str(tmp_path), lambda line: None)
    assert given == [None]


def test_no_doorway_stands_on_a_way_between_two_places_under_the_sky():
    """Out of doors the dark doorway has no wall round it: from behind it was a white slab in the middle of the route."""
    zone = dict(zone='isle', kind='route', cells=['.' * 8] * 8, doors=[dict(id='isle:door:0', cells=[[3, 6]], dir='south', to='far'),
                                                                        dict(id='isle:door:1', cells=[[1, 3]], dir='west', to='cave')])

    class Doors:
        def doorway(self):
            return 'pieces/frame.glb', set(), 0.1
    rows = make_zone.buildings(zone, {'isle': zone, 'far': dict(kind='town'), 'cave': dict(kind='cave')}, Doors())[0]
    assert [r['way'] for r in rows] == ['isle:door:1']


def test_under_the_sky_no_doorway_stands_on_a_way_that_leads_south():
    """It opens north, so the camera, which looks north, saw its back: a white block in front of the player at the Safari entrance."""
    ways = [dict(id='p:door:0', cells=[[3, 6], [4, 6]], dir='south', to='gate'), dict(id='p:door:1', cells=[[3, 1]], dir='north', to='gate')]

    class Doors:
        def building(self, *wanted):
            return None

        def doorway(self):
            return 'pieces/frame.glb', set(), 0.1
    for kind in ('route', 'town'):
        zone = dict(zone='p', kind=kind, cells=['.' * 8] * 8, doors=ways)
        assert [r['way'] for r in make_zone.buildings(zone, {'p': zone, 'gate': dict(kind='room')}, Doors())[0]] == ['p:door:1'], kind


def test_a_thing_stands_on_no_walked_cell_in_front_of_it(tmp_path, monkeypatch):
    """FireRed lets the front of its furniture be walked: a thing laid over those cells stood round the player."""
    table = {'furnished': {'a_room': [{'cells': [1, 1, 2, 3], 'from': 'r', 'part': 'desk'}, {'cells': [4, 2, 1, 1], 'from': 'r', 'part': 'desk'},
                                      {'cells': [0, 2, 1, 2], 'from': 'r', 'part': 'desk'}]}}
    (tmp_path / 'dress.json').write_text(json.dumps(table))
    monkeypatch.setattr(make_zone, 'DRESS', str(tmp_path / 'dress.json'))

    class Desks(make_zone.Pieces):
        def part(self, zone, part):
            self.size['desk'] = [2.0, 3.0]
            return 'desk', set(), 0, True
    cells = ['......', '.##...', '.##...', '......', '......']
    rows, _, taken = make_zone.furnished(dict(zone='a_room', width=6, height=5, cells=cells), Desks('', str(tmp_path), str(tmp_path)), print)
    assert rows[0]['at'] == [2.0, 0.0, 2.0] and rows[0]['scale'] == [1.0, 1, round(2 / 3, 4)] and taken == {(1, 1), (2, 1), (1, 2), (2, 2)}
    assert rows[1]['at'] == [4.5, 0.0, 2.5]      # one that stands wholly on walked floor stays where it is named
    assert rows[2]['at'] == [0.5, 0.0, 3.0]      # and so does one with no shut cells behind (a stair, a seat)


def test_a_place_whose_record_is_2_0_0_s_is_made_again(tmp_path, monkeypatch):
    model, settings, boxes = made_up()
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    (tmp_path / 'zones').mkdir()
    for name, box in boxes.items():
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(origin=list(box[:2]), width=box[2], height=box[3], source=dict(pack='made/up'))))
    world, now = str(tmp_path), make_zone.MADE
    monkeypatch.setattr(make_zone, 'MADE', 54)      # as 2.0.0's maker recorded it
    assert make_zone.make_world('no romfs', world, world, log=lambda line: None) == ['A', 'B']
    monkeypatch.setattr(make_zone, 'MADE', now)
    assert make_zone.make_world('no romfs', world, world, log=lambda line: None) == ['A', 'B']


def test_a_cliff_over_water_sinks_its_grass_fringe_under_the_sea():
    """A cliff length carries a fringe of grass at its foot, made to meet a lawn: it stood out of the sea, which lies 0.12 under the ground, as
    torn green strips (Navel Rock's pier). However high the face, the fringe stretched with it lies under the sheet."""
    for side in (1.0, 1.31, 1.8):
        sink = make_zone.foot_sink(side, 1.0, True)
        assert 0.17 * (side - make_zone.TOP_UNDER + sink) - sink <= -0.12 + 1e-3, side
    assert make_zone.foot_sink(1.0, 1.0, False) == make_zone.FOOT_SINK


def test_a_layer_s_ledge_on_flat_ground_is_marked_and_wears_the_lip(tmp_path, monkeypatch):
    """Cerulean's one-way ledge: FireRed hops there, Let's Go's ground is flat. The layer's `ledges` row is the zone's own ledge mark and a
    lip turned to the low side; where Let's Go's ground already steps down it is left alone."""
    edge = lambda name, length: dict(model='pieces/%s.glb' % name, length=length, top=0, lift=0.0, line=True)
    town = dict(floor={}, wall='pieces/tree.glb', edges=dict(f=edge('fence', 2), l=edge('lip', 1)))
    monkeypatch.setattr(make_zone, 'kind_dress', lambda romfs, world, work, kind: (town, set()))
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(ledges=[dict(cell=[1, 2], way='south'), dict(cell=[5, 2], way='south')])))
    heights = [[100 if x > 3 and z < 2 else 50 for x in range(9)] for z in range(5)]
    pieces = make_zone.Pieces('no romfs', str(tmp_path), str(tmp_path))
    zone = dict(zone='z', kind='town', source=dict(pack='made/up'), cells=['.' * 9] * 5, heights=heights)
    asked = make_zone.asked_of(str(tmp_path), 'z')
    assert make_zone.ledged(zone, asked) == ['.' * 9, '.' * 9, '.v.......', '.' * 9, '.' * 9]
    made, _ = make_zone.make_things(asked, zone, None, None, None, pieces, str(tmp_path), lambda line: None)
    assert [(r['model'], r['at'][0], r['turn']) for r in made] == [('pieces/lip.glb', 1.5, 0)]


def test_an_asked_step_in_a_cave_is_drawn_as_a_drop(tmp_path, monkeypatch):
    """A one-way step a layer asks in a cave (`ledges`, no hop of the map's own): the cell is marked and wears the cave's own rock lip."""
    edge = lambda name, length: dict(model='pieces/%s.glb' % name, length=length, top=0, lift=0.0)
    town = dict(floor={}, wall='pieces/tree.glb', edges=dict(l=edge('lip', 1), c=edge('rocklip', 1)))
    monkeypatch.setattr(make_zone, 'kind_dress', lambda romfs, world, work, kind: (town, set()))
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(ledges=[dict(cell=[1, 2], way='west')])))
    pieces = make_zone.Pieces('no romfs', str(tmp_path), str(tmp_path))
    zone = dict(zone='z', kind='cave', source=dict(pack='made/up'), cells=['.' * 9] * 5, heights=[[0] * 9 for _ in range(5)])
    asked = make_zone.asked_of(str(tmp_path), 'z')
    assert make_zone.ledged(zone, asked)[2] == '.<.......'
    made, _ = make_zone.make_things(asked, zone, None, None, None, pieces, str(tmp_path), lambda line: None)
    assert [(r['model'], r['turn'] % 360) for r in made] == [('pieces/rocklip.glb', 270)], made


def test_two_workers_may_write_the_same_file_of_the_world(tmp_path):
    """Places are made side by side and share pictures and pieces by name: one worker's half-written or open file is no other's fault."""
    into = tmp_path / 'pieces' / 'a.glb'
    into.parent.mkdir()
    with open(str(into) + '.part', 'wb'):      # another worker's own, still open
        make_zone.write(str(into), b'piece')
    assert into.read_bytes() == b'piece'
    with open(into, 'rb'):      # another worker reads it while this one writes the same bytes
        make_zone.write(str(into), b'piece')
    assert into.read_bytes() == b'piece' and [p.name for p in into.parent.glob('a.glb*') if p.name != 'a.glb.part'] == ['a.glb']


def test_a_piece_another_worker_is_just_replacing_stops_no_place(tmp_path, monkeypatch):
    """Two places make one piece at once: Windows refuses the second worker's replace AND its read while the first's file is coming in (12-25:
    two places left unmade on a player's Setup). The writer asks again; a file already there with these bytes is not written a second time."""
    import builtins
    into = tmp_path / 'pieces' / 'a.glb'
    into.parent.mkdir()
    refused = {'replace': 1, 'read': 2}
    real_open, real_replace, replaced = builtins.open, os.replace, []

    def busy_open(file, mode='r', *a, **k):
        if str(file) == str(into) and mode == 'rb' and refused['read']:
            refused['read'] -= 1
            raise PermissionError(13, 'Permission denied', str(file))
        return real_open(file, mode, *a, **k)

    def busy_replace(a, b):
        if refused['replace']:      # the other worker's lands as this one is refused
            refused['replace'] -= 1
            with real_open(b, 'wb') as f:
                f.write(b'piece')
            raise PermissionError(13, 'Permission denied', str(a), None, str(b))
        replaced.append(b)
        real_replace(a, b)

    monkeypatch.setattr(builtins, 'open', busy_open)
    monkeypatch.setattr(os, 'replace', busy_replace)
    make_zone.write(str(into), b'piece')
    make_zone.write(str(into), b'piece')
    monkeypatch.undo()
    assert into.read_bytes() == b'piece' and replaced == [] and [p.name for p in into.parent.iterdir()] == ['a.glb'] and refused == {'replace': 0, 'read': 0}
    make_zone.write(str(into), b'other bytes')
    assert into.read_bytes() == b'other bytes'


def made_up_reads():
    """A worker's setup for the test below: the made-up source in place of Let's Go's files (a worker process sees no monkeypatch)."""
    model, settings, _ = made_up()
    tex = os.environ['FR3D_TEST_WORLD_TEX']
    make_zone.read_source = lambda romfs, source, work: (model, settings, tex)


def test_places_made_side_by_side_are_the_same_files_as_one_by_one(tmp_path, monkeypatch):
    _, _, boxes = made_up()
    tex = folder(tmp_path / 'tex', brick=(1, 2, 3, 255))
    monkeypatch.setenv('FR3D_TEST_WORLD_TEX', str(tex))
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    monkeypatch.setattr(make_zone, 'read_source', make_zone.read_source)      # made_up_reads puts it back after the one-worker run
    got = []
    for workers in (1, 2):
        world = tmp_path / ('world%d' % workers)
        (world / 'zones').mkdir(parents=True)
        for area in ('one', 'two', 'three'):      # three areas, each its own source: three units
            for name, box in boxes.items():
                zone = dict(origin=list(box[:2]), width=box[2], height=box[3], area=area, source=dict(pack='made/' + area))
                (world / 'zones' / (area + name + '.json')).write_text(json.dumps(zone))
        if workers == 1:
            made_up_reads()
        ticks, said = [], []
        made = make_zone.make_world('no romfs', str(world), str(tmp_path / ('work%d' % workers)), log=said.append, tick=lambda done, of: ticks.append((done, of)),
                                    workers=workers, setup=made_up_reads)
        assert ticks == [(i + 1, 6) for i in range(6)]
        got.append((sorted(made), sorted(said), {str(p.relative_to(world)): p.read_bytes() for p in sorted(world.rglob('*')) if p.is_file()}))
    assert len(got[0][0]) == 6 and got[0] == got[1]


def test_a_shut_cell_deep_inside_a_room_stands_as_a_block_and_the_rooms_outside_stays_bare():
    """The Rocket Warehouse's black strips: a shut cell with no floor beside it, inside the room, took no piece at all. It stands as the
    wall's block; the shut cells of the room's outline that nothing touches stay bare."""
    cells = ['########', '#......#', '#.###..#', '#.###..#', '#.###..#', '#......#', '########', '########']
    zone = dict(zone='z', kind='room', cells=cells, width=8, height=8)
    out = make_zone.dressed(zone, dict(floor=dict(ground='floor.glb'), wall='wall.glb'))
    blocks = {(int(r['at'][0]), int(r['at'][2])) for r in out if r['model'] == 'wall.glb'}
    assert (3, 3) in blocks, 'the middle of a thick wall'
    assert not any(y == 7 for x, y in blocks), 'past the walls'


def test_a_low_block_against_a_rooms_north_wall_still_has_the_wall_behind_it():
    """BUG-147b0868, the Prize Room: the cells behind the middle of the counter stood as a low block with no wall behind it, a black square."""
    cells = ['#########', '#..###..#', '#.......#', '#.......#', '#########']
    quads = make_zone.made_rooms.walls(cells, 2.36, 26)
    behind = {cell for cell, _, corners, way in quads if way == (0, 0, 1) and {p[2] for p, _ in corners} == {2.0}
              and max(p[1] for p, _ in corners) == 2.36}
    assert {(3, 1), (4, 1), (5, 1)} <= behind, behind
    field = make_zone.made_rooms.field(cells, (), 2.36, 26)
    assert {field[x, 1] for x in (3, 4, 5)} == {('wall', 2.36)}, 'a cell of the north wall is that wall, whole'
    # a low block with a passage north of it is no part of the outer wall: nothing is raised behind it
    cells = ['#########', '#.......#', '#..###..#', '#.......#', '#########']
    assert not [c for c, _, corners, way in make_zone.made_rooms.walls(cells, 2.36, 26)
                if c in ((3, 2), (4, 2), (5, 2)) and way == (0, 0, 1) and {p[2] for p, _ in corners} == {2.0}
                and max(p[1] for p, _ in corners) > 1]


def test_a_change_of_the_made_walls_number_makes_only_added_rooms_again(monkeypatch):
    """One part of the maker has its own number: a mend of the walls made by rule costs the added rooms alone, not every place."""
    zones = dict(added=dict(zone='added', kind='room', cells=['#']), theirs=dict(zone='theirs', kind='room', source=dict(pack='a/b')),
                 town=dict(zone='town', kind='town', cells=['.']))
    before = {name: make_zone.record_of(zone, []) for name, zone in zones.items()}
    monkeypatch.setattr(make_zone, 'ROOMS', make_zone.ROOMS + 1)
    changed = [name for name, zone in zones.items() if make_zone.record_of(zone, []) != before[name]]
    assert changed == ['added'], changed


def test_a_change_of_the_added_places_number_makes_only_the_places_lets_go_lacks_again(monkeypatch):
    """A mend of the made ground or of an added place's dress costs the added places alone."""
    zones = dict(added=dict(zone='added', kind='route', cells=['.']), theirs=dict(zone='theirs', kind='route', source=dict(pack='a/b')))
    before = {name: make_zone.record_of(zone, []) for name, zone in zones.items()}
    monkeypatch.setattr(make_zone, 'ADDED', make_zone.ADDED + 1)
    assert [name for name, zone in zones.items() if make_zone.record_of(zone, []) != before[name]] == ['added']


def test_the_gate_house_on_fire_reds_plan_has_a_floor_under_every_way_and_a_wall_between_them():
    """Route 16's gate house: two ways that never join, on FireRed's 13 by 18 cells. Every walked cell has a floor, and every shut cell
    between the ways stands as a wall block, none left a black gap."""
    walk = {(x, z) for z in (2, 3, 4, 5, 8, 10, 11, 12, 13, 14) for x in range(1, 12)}
    walk |= {(x, z) for z in (15,) for x in (8, 9)} | {(x, z) for z in (16, 17) for x in (1, 2, 3, 4, 5, 6, 8, 9)}
    cells = [''.join('.' if (x, z) in walk else '#' for x in range(13)) for z in range(18)]
    zone = dict(zone='route16_gate_1f', kind='room', tileset='GenericBuilding2', cells=cells, width=13, height=18)
    out = make_zone.dressed(zone, dict(floor=dict(ground='floor.glb'), wall='wall.glb'))
    at = lambda model: {(int(r['at'][0]), int(r['at'][2])) for r in out if r['model'] == model}
    assert at('floor.glb') == walk
    assert {(x, z) for z in (1, 6, 7, 9) for x in range(1, 12)} <= at('wall.glb')


def test_a_rooms_floor_that_ends_over_water_has_a_quay_face_under_its_edge():
    """A harbour room's floor stands above its water and nothing closed the step: black gaps between the walkway and the water. The wall's
    block stands sunk under each floor cell at the water, its top under the floor tile; a floor cell away from the water takes none."""
    zone = dict(zone='z', kind='room', cells=['...', '...', '~~~'], heights=[[31] * 3, [31] * 3, [0] * 3], width=3, height=3)
    out = make_zone.dressed(zone, dict(floor=dict(ground='floor.glb'), wall='wall.glb'))
    under = sorted((int(r['at'][0]), int(r['at'][2]), r['at'][1]) for r in out if r['model'] == 'wall.glb')
    assert under == [(x, 1, round(0.31 - 1.22, 4)) for x in range(3)], under


def test_a_run_that_goes_on_skips_an_added_room_and_an_added_place_that_are_unchanged(tmp_path, monkeypatch):
    """The numbers of the maker's parts (ROOMS, ADDED) are 0: the records are as before them, so a run over a made world with one added room
    and one added place makes neither again; a changed number makes its own alone, run to its end."""
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    (tmp_path / 'zones').mkdir()
    zone = dict(origin=[0, 0], width=4, height=3, cells=['####', '#..#', '####'], floor_kinds={'f': 'ground'}, floor=['....', '.ff.', '....'])
    for name, kind in (('house', 'room'), ('yard', None)):
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone, zone=name, **(dict(kind=kind) if kind else {}))))
    run = lambda: make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None)
    assert sorted(run()) == ['house', 'yard']
    at = lambda: [(tmp_path / 'models' / (name + '.json')).stat().st_mtime_ns for name in ('house', 'yard')]
    first = at()
    assert run() == [] and at() == first
    monkeypatch.setattr(make_zone, 'ROOMS', make_zone.ROOMS + 1)
    assert run() == ['house'] and at()[1] == first[1]
    monkeypatch.setattr(make_zone, 'ADDED', make_zone.ADDED + 1)
    assert sorted(run()) == ['house', 'yard']


def test_a_run_that_goes_on_makes_a_place_again_when_what_dresses_it_changed(tmp_path, monkeypatch):
    """A change of dress.json reaches the places it dresses: a whole run kept the Tanoby chambers, their zone files unchanged. A record
    from before dresses were noted is taken as it is, and notes today's."""
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    (tmp_path / 'zones').mkdir()
    zone = dict(origin=[0, 0], width=4, height=3, cells=['####', '#..#', '####'], floor_kinds={'f': 'ground'}, floor=['....', '.ff.', '....'])
    for name, kind in (('house', 'room'), ('yard', 'town')):
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone, zone=name, kind=kind)))
    run = lambda: make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None)
    assert sorted(run()) == ['house', 'yard']
    record = tmp_path / '.made' / 'house.json'
    got = json.loads(record.read_text())
    got['made'] = got['made'][0]      # as a run before dresses were noted wrote it
    record.write_text(json.dumps(got))
    assert run() == [] and len(json.loads(record.read_text())['made']) == 4
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    table['kinds']['room'] = dict(table['kinds']['room'], note='changed')
    (tmp_path / 'dress.json').write_text(json.dumps(table))
    monkeypatch.setattr(make_zone, 'DRESS', str(tmp_path / 'dress.json'))
    assert run() == ['house']
    assert run() == []


def test_a_thing_named_by_a_word_is_one_thing_however_many_the_model_holds(tmp_path, monkeypatch):
    """A model holds two signs far apart and the word names both: cut together they were 9 cells wide, shrunk to a ninth to fit a
    cell, and every sign by rule was a white speck on the road."""
    corners = [(0, 0, 0), (100, 0, 0), (0, 80, 20), (100, 80, 20), (900, 0, 700), (1000, 0, 700), (900, 80, 700)]
    data = b''.join(struct.pack('<3f2f4B', x, y, z, 0.25, 0.75, 1, 0, 0, 0) for x, y, z in corners)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=11, fmt=3, count=4)]
    model = dict(textures=['wood'], materials=[dict(name='sign', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0), dict(bone=1, mesh=1)],
                 bones=[dict(part(), name='signboard_keiziban_001'), dict(part(), name='signboard_keiziban_002')],
                 meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2, 1, 3, 2])], attrs=attrs, data=data),
                         dict(polys=[dict(material=0, faces=[4, 5, 6])], attrs=attrs, data=data)])
    settings = [dict(name='sign', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='wood', sampler={})])]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, folder(tmp_path / 'tex', wood=(120, 80, 40, 255))))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'r004d0101.json').write_text(json.dumps(dict(source=dict(town='r004d0101'))))
    zone = dict(zone='B', cells=['...', '...'])
    pieces = make_zone.Pieces('romfs', str(tmp_path), str(tmp_path))
    out, _ = make_zone.make_things([('act', dict(cell=[1, 1], behavior=0x87))], zone, None, None, None, pieces, str(tmp_path), lambda *a: None)
    sign, = out
    assert sign['scale'] == [1, 1, 1], 'one sign fits its cell at its own size'


def test_a_sign_s_board_is_not_stood_in_a_planter_while_the_cell_beside_keeps_one(tmp_path):
    """Viridian's Pokemon Center: FireRed's sign is two cells, and one of them fell on Let's Go's flower box: a board stood in it. The sign
    stands on its clear cell alone; both cells still read (the layers' rows are not touched). A sign of one cell keeps its board."""
    rows = [dict(cell=[2, 8], behavior=0x87), dict(cell=[3, 8], behavior=0x87), dict(cell=[9, 8], behavior=0x87), dict(cell=[5, 5], behavior=0x86)]
    assert make_zone.made_furniture.unstood(rows, {(2, 8), (9, 8), (5, 5)}) == {((2, 8), 0x87)}
    assert make_zone.made_furniture.unstood(rows, {(2, 8), (3, 8)}) == set()      # both planted: nowhere better, they stay
    (tmp_path / 'pieces').mkdir()
    for name, material in (('flower', 'flower03_com'), ('bench', 'roadbench')):
        body = json.dumps(dict(materials=[dict(name=material)])).encode()
        (tmp_path / 'pieces' / (name + '.glb')).write_bytes(struct.pack('<4sIIII', b'glTF', 2, 20 + len(body), len(body), 0x4E4F534A) + body)
    scene = [dict(model='pieces/flower.glb', at=[2.5, 0.0, 8.5]), dict(model='pieces/bench.glb', at=[3.5, 0.0, 8.5])]
    face = lambda name, x, z: (0, [(x, 0, z), (x + 1, 0, z), (x, 0, z + 1)])
    model = dict(materials=[dict(name='plant01_area02'), dict(name='roadstone01')])
    faces = [(0, [(6, 0, 4), (7, 0, 4), (6, 0, 5)]), (1, [(1, 0, 1), (2, 0, 1), (1, 0, 2)])]
    assert make_zone.planted_cells(scene, str(tmp_path), model, faces) == {(2, 8), (6, 4)}


def test_a_sign_whose_cell_a_building_reaches_into_stands_before_the_wall():
    """Viridian's Center: its front reaches past the middle of FireRed's sign cell, and the board stood inside the wall with one post out."""
    model = dict(materials=[dict(name='bldg_pc_wall01_com'), dict(name='bldg_pc_floor01_com'), dict(name='rock01')])
    wall = lambda m, z, low=3.5, top=5.5: (m, [(4, low, z), (6, low, z), (4, top, z)])
    assert make_zone.before_wall([wall(0, 8.86)], model, 4, 8, 3.5) == 8.96
    assert make_zone.before_wall([wall(0, 8.95)], model, 4, 8, 3.5) == 9.0      # never past its own cell
    for faces in ([wall(0, 8.3)], [wall(2, 8.86)], [wall(1, 8.86, 3.5, 3.5)], [wall(0, 9.6)]):      # behind the middle, no building, a floor, another cell
        assert make_zone.before_wall(faces, model, 4, 8, 3.5) is None


def shore_place(**more):
    return dict(zone='p', kind='town', cells=['...', '###', '~~~'], walls=['   ', 'rrr', '   '], heights=[[131] * 3, [131] * 3, [0] * 3], **more)


def topped_shore():
    """shore_place() with its rock a flat top a course over a walk at 0.31: the only rock that still has a side."""
    return dict(shore_place(), tops=['   ', 'TTT', '   '], heights=[[31] * 3, [31] * 3, [0] * 3])


SHORE_DRESS = dict(floor={'ground': 'floor'}, wall='wall', edges={'r': dict(model='cliff', length=1, top=1.0, lift=-1)})


def rock_rows(zone, turn=None):
    """(foot, top, stretch) of every cliff length dressed() stands on a made ground, those of `turn` alone when given."""
    rows = [r for r in make_zone.dressed(zone, SHORE_DRESS, set(), set(), ground=False) if r['model'] == 'cliff' and (turn is None or r['turn'] == turn)]
    return [(round(r['at'][1] + r['scale'][1], 3), round(r['at'][1] + 2 * r['scale'][1], 3), r['scale'][1]) for r in rows]


def test_a_bank_takes_no_rock_its_ground_does_not_raise():
    """One Island's pier: the block was taken off a shore cell and its rock stayed, loose pieces on the lawn."""
    assert rock_rows(shore_place(), turn=180) == []


def test_a_bank_s_rock_covers_the_whole_bank_and_sinks_its_fringe_under_the_sea():
    rows = rock_rows(topped_shore(), turn=0)
    assert rows
    for foot, top, stretch in rows:
        assert foot < 0 and top == round(1.31 - make_zone.TOP_UNDER, 3), (foot, top)
        assert 0.17 * stretch + foot <= -0.12 + 1e-3, 'the grass fringe lies under the sheet'


STEPS = dict(zone='p', kind='town', cells=['...', '#.#', '~.~'], walls=['   ', 'r r', '   '], floor=['ggg', 'gxg', 'gkg'],
             floor_kinds={'g': 'grass', 'x': 'stairs', 'k': 'plank'}, heights=[[131] * 3, [131, 81, 131], [0, 31, 0]])


def test_a_tall_bank_takes_the_cut_made_for_it_not_a_low_one_drawn_long():
    """One Island's pier: a 1.71 face wore a 1.0 cliff stretched 1.7 times, and its two lips read as rows of long dark teeth."""
    edge = dict(SHORE_DRESS['edges']['r'], raised={'cliff': ('raised', -1)}, heights={'cliff': 1.0, 'raised': 2.0})
    dress = dict(SHORE_DRESS, edges={'r': edge})
    rows = [r for r in make_zone.dressed(topped_shore(), dress, set(), set(), ground=False) if r['model'] in ('cliff', 'raised') and r['turn'] == 0]
    assert rows and {r['model'] for r in rows} == {'raised'}
    assert all(0.75 <= r['scale'][1] <= make_zone.RAISE for r in rows)


def test_a_moored_thing_is_stood_against_the_last_walked_cell_of_its_pier(tmp_path, monkeypatch):
    """Vermilion's harbour: the ship stood where Let's Go has its own dock, 0.69 of a cell of open water off the pier's end."""
    cells = ['~~#...#~~'] * 5 + ['~~~~~~~~~'] * 4

    def hull(x0, x1, z0, z1):      # its waterline, its rounded end a cell nearer than its side away from the pier
        return lambda data, at=(0, 0, 0), turn=0, scale=(1, 1, 1): [('h', [(x0 + at[0], 0.0, z1 + at[2]), (x1 + at[0], 0.0, z1 + at[2]), (4.0 + at[0], 0.0, z0 + at[2])])]

    class Pieces:
        world = str(tmp_path)

        def piece(self, model, opens=False):
            (tmp_path / 'ship').write_bytes(b'')
            return 'ship', set(), []
    zone = dict(zone='h', cells=cells, spots=[dict(id='o', kind='object', model='ship', cell=[1, 7], at=[0.5, -0.5, 7.5])])
    monkeypatch.setattr(make_zone, 'made_triangles', hull(-1.0, 7.0, -1.8, 1.0))      # its end at z 5.7, the pier's at 5
    placed, _ = make_zone.place(zone, Pieces(), print)
    assert placed[0]['at'] == [0.5, -1.5, 6.8], 'and its underside is under the water'
    for width, near in ((8.0, -0.4), (8.0, -3.0), (1.0, -1.8)):      # under the deck already, far off it on purpose, and a small thing
        monkeypatch.setattr(make_zone, 'made_triangles', hull(3.0 if width == 1.0 else -1.0, 4.0 if width == 1.0 else 7.0, near, 1.0))
        assert make_zone.place(zone, Pieces(), print)[0][0]['at'] == [0.5, -1.5 if width >= make_zone.MOORED else -0.5, 7.5], (width, near)


def test_a_water_plant_never_stands_over_a_walked_cell(tmp_path, monkeypatch):
    """Route 24: Let's Go's tall water plant stood beside its own bridge; FireRed's is a column nearer, and the clump hung over the rail."""
    cells = ['~~~..~~'] * 5

    def clump(data, at=(0, 0, 0), turn=0, scale=(1, 1, 1)):      # 1.2 cells across, about its middle
        return [('p', [(at[0] - 0.6, 1.0, at[2] - 0.6), (at[0] + 0.6, 1.0, at[2] - 0.6), (at[0], -2.0, at[2] + 0.6)])]
    monkeypatch.setattr(make_zone, 'made_triangles', clump)

    class Pieces:
        world = str(tmp_path)

        def piece(self, model, opens=False):
            (tmp_path / 'plant').write_bytes(b'')
            return 'plant', set(), []

    def placed(*spots, rows=cells):
        zone = dict(zone='z', cells=rows, spots=[dict(id='p%d' % n, kind='plant', model='g', cell=[int(at[0]), int(at[2])], at=at) for n, at in enumerate(spots)])
        return [p['at'] for p in make_zone.place(zone, Pieces(), print)[0]]
    assert placed([2.6, -0.5, 2.5]) == [[2.4, -0.5, 2.5]]      # 0.2 over column 3: that far back
    assert placed([5.4, -0.5, 2.5]) == [[5.6, -0.5, 2.5]]      # the other side
    assert placed([1.5, -0.5, 2.5]) == [[1.5, -0.5, 2.5]]      # clear of it
    assert placed([2.5, -0.5, 2.5], rows=['~.~..~~'] * 5) == []      # no water wide enough for it: left out


def test_a_grass_card_takes_the_lawns_second_picture_by_the_same_blend_picture_as_the_ground(tmp_path):
    """The lawns showed rows of flat dark leaves: Let's Go lays its second grass over a grass card by the lawn's own blend picture."""
    data = b''
    for x, z in ((100, 100), (200, 100), (100, 200)):
        data += struct.pack('<3f2f4f', x, 0, z, 0.25, 0.75, 255.0, 255.0, 255.0, 255.0)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=7, fmt=0, count=4)]
    slots = (('TextureMap01', 'grass'), ('TextureMap02', 'grass2'), ('green_blend', 'noise'))
    made = []
    for names in (slots, slots[:2], (slots[0], ('TextureMap02', 'cut'), slots[2])):      # all three; no blend picture; the second is a shape
        model = dict(textures=[n for _, n in names], groups=[dict(bone=0, mesh=0)], bones=[part()],
                     materials=[dict(name='tuft', shader='FieldGrassShader02', maps=[(s, i) for i, (s, _) in enumerate(names)], switches={}, values={}, colors={})],
                     meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
        settings = [dict(name='tuft', shader='FieldGrassShader02', switches={}, values={}, colors={}, render={},
                         maps=[dict(slot=s, picture=p, sampler={}) for s, p in names])]
        where = str(len(made))
        tex = folder(tmp_path / ('tex' + where), grass=(40, 140, 40, 255), grass2=(90, 160, 40, 255), noise=(128, 128, 128, 255), cut=(255, 255, 255, 128))
        j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / ('world' + where)), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
        made.append([j['materials'][p['material']]['extras']['lg'].get('mix') for p in j['meshes'][0]['primitives']])
    assert made == [[1], [None], [None]]


def test_past_an_open_edge_stand_the_border_s_own_pieces_level():
    zone = dict(zone='t', kind='town', width=2, height=2, cells=['..', '..'], heights=[[100, 100], [100, 100]], joins=[], border='tttt', walls=['  ', '  '])
    dress = dict(floor={'ground': 'pieces/floor.glb'}, wall='pieces/tree.glb')
    placed_, sea = make_zone.carried(zone, set(), 'pieces/floor.glb', {}, dress)
    trees = [p for p in placed_ if p['model'] == 'pieces/tree.glb']
    assert any(p['at'] == [-21.5, 1.0, 0.5] for p in trees) and {p['at'][1] for p in trees} == {1.0} and not sea
    assert not [p for p in trees if 0 < p['at'][0] < 2 and 0 < p['at'][2] < 2]
    assert any(p['at'] == [-0.5, 1.0, 0.5] and p['model'] == 'pieces/floor.glb' for p in placed_)      # ground under the trees
    placed_, sea = make_zone.carried(dict(zone, border='~~~~'), set(), 'pieces/floor.glb', {}, dress)
    assert placed_ == [] and sea == ['north', 'south', 'west', 'east']


def test_the_lawn_past_an_open_edge_is_one_ground_with_the_zone_s_own(monkeypatch, tmp_path):
    """Pattern Bush showed a straight seam where its floor ended: past it lay tiles of a cell each, whose pictures start anew in every one, so the
    lawn's two layers met out of step (BUG-5e1a7bfc). The zone's own maker lays it, its pictures by the place in the zone."""
    made = []
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, wear, donor, rim=(): made.append((shapes, wear, donor)) or 'model')
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='pieces/plate.glb', at=[0, 0, 0]), {'pieces/plate.glb'}))
    zone = dict(zone='t', kind='route', width=2, height=2, cells=['..', '..'], heights=[[100, 100], [100, 100]], joins=[], border='tttt', walls=['  ', '  '])
    donor = ('its model', 'settings', 'pictures')
    dress = dict(floor={'ground': 'pieces/floor.glb'}, wall='pieces/tree.glb', ground=[(donor, {'grass': 'lawn'})])
    placed_, _ = make_zone.carried(zone, set(), 'pieces/floor.glb', {}, dress, world=str(tmp_path))
    assert not [p for p in placed_ if p['model'] == 'pieces/floor.glb'], 'a tile of its own pictures past the edge'
    assert [p for p in placed_ if p['model'] == 'pieces/plate.glb' and p['dress'] == make_zone.FLOOR]
    (shapes, wear, model), = made
    assert wear == {'grass': 'lawn'} and model == 'its model'
    assert [(2, 1.0, 0), (2, 1.0, 1), (3, 1.0, 1), (3, 1.0, 0)] in [[tuple(p) for p in q] for q in shapes['grass']], 'from the edge itself'


def test_a_cave_s_course_stands_on_the_back_line_of_its_slope():
    """D-1665: the cut is stood by its top line, half a cell back into the rock, so its foot comes down at the cell's edge; a door side stays, but the
    camera's side of a way leans like its neighbours (BUG-5e1a7bee: standing alone it left a wedge of rock before a ladder)."""
    zone = dict(zone='den', kind='cave', width=4, height=2, cells=['....', '####'], heights=[[0] * 4] * 2, walls=['    ', 'rrrr'])
    edge = dict(model='pieces/long.glb', length=2, top=1.0, lengths={2: [('pieces/long.glb', 0.0)], 1: [('pieces/one.glb', 0.0)]}, corner=None)
    dress = dict(floor={'cave': 'pieces/floor.glb'}, wall='pieces/block.glb', edges={'r': edge}, rock=True)
    stood = lambda z: {p['at'][2] for p in make_zone.dressed(z, dress, ground=False) if p['model'] != 'pieces/floor.glb' and p['turn'] == 180 and 0 < p['at'][0] < 4 and p['at'][2] < 2}      # the first course
    assert stood(zone) == {1.35}      # 0.15 proud of the made slope, or only its bulges show
    assert stood(dict(zone, doors=[dict(cells=[[0, 0]])])) == {1.35}


def test_a_cave_s_made_ground_wears_the_course_s_own_top_and_its_pit(tmp_path, monkeypatch):
    model = dict(materials=[dict(name='cliff001_01_x')])
    monkeypatch.setattr(make_zone, 'edge_source', lambda romfs, world, work, asked: (model, {}, None, None) if asked.get('material') else None)
    monkeypatch.setattr(make_zone, 'material_of', lambda model, name: 0)
    monkeypatch.setattr(make_zone, 'worn_of', lambda world, model, settings, texdir, found: ('rock', 7, 0.5))
    monkeypatch.setattr(make_zone, 'triangles', lambda model, origin: [])
    monkeypatch.setattr(make_zone, 'let_go', lambda source: None)
    monkeypatch.setattr(make_zone.made_land, 'sample', lambda model, wanted: (0, 'its rows') if wanted(model['materials'][0]) else None)
    monkeypatch.setattr(make_zone, 'kind_ground', lambda *a: [])
    monkeypatch.setattr(make_zone.made_ice, 'step_edge', lambda: (None, {}, None))
    monkeypatch.setattr(make_zone, 'Pictures', lambda world, folder: None)
    worn = {role: w for donor, wear in make_zone.ground_wear('r', str(tmp_path), 'w', dict(rock=dict(material='cliff001_01'), **{'from': 'a', 'floor': 'f'}), {}) for role, w in wear.items()}
    assert worn['lid'] == (7, 'its rows', 0.5) and worn['wall'] == (7, None, 0.5) and worn['pit'] == (7, None, 0.5)


def test_a_cave_s_lid_wears_the_course_s_upper_ground_not_its_foot_s(tmp_path, monkeypatch):
    """Let's Go's flat tops and lips wear `..._grd004`, the foot `..._grd002`: the foot's picture, the more used one, made the lid dark
    beside a pale lip."""
    model = dict(materials=[dict(name='cliff001_01_grd002'), dict(name='cliff001_01_grd004'), dict(name='greenblend01')])
    wall = [(0, 0, 0), (1, 0, 0), (1, 1, 0)]
    flat = lambda y: [(0, y, 0), (1, y, 1), (1, y, 0)]
    monkeypatch.setattr(make_zone, 'triangles', lambda model, origin: [(0, wall, None)] * 3 + [(1, flat(1), None), (2, flat(0), None)] * 1)
    monkeypatch.setattr(make_zone, 'edge_source', lambda romfs, world, work, asked: (model, {}, None, None) if asked.get('material') else None)
    monkeypatch.setattr(make_zone, 'let_go', lambda source: None)
    monkeypatch.setattr(make_zone.made_land, 'sample', lambda model, wanted: next((None, m['name']) for m in model['materials'] if wanted(m)))
    monkeypatch.setattr(make_zone, 'kind_ground', lambda *a: [])
    monkeypatch.setattr(make_zone.made_ice, 'step_edge', lambda: (None, {}, None))
    monkeypatch.setattr(make_zone, 'worn_of', lambda world, model, settings, texdir, found: ('rock', found, 0.5))
    monkeypatch.setattr(make_zone, 'repeat_of', lambda triangles, material: 0.25)
    monkeypatch.setattr(make_zone, 'Pictures', lambda world, folder: None)
    worn = {role: w for donor, wear in make_zone.ground_wear('r', str(tmp_path), 'w', dict(rock=dict(material='cliff001_01'), **{'from': 'a', 'floor': 'f'}), {}) for role, w in wear.items()}
    assert worn['lid'] == (1, 'cliff001_01_grd004', 0.25) and worn['wall'][0] == worn['pit'][0] == worn['shore'][0] == 0


def test_a_room_with_no_cut_named_still_has_full_walls_and_a_black_lid(tmp_path):
    """D-1665: a harbour hall and a gate have a wall material and no cut: their outline stood as blocks 1.2 high."""
    model, settings, _ = made_up()
    (tmp_path / 'pieces').mkdir()
    donor = (dict(textures=model['textures'], materials=model['materials']), settings, make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', brick=(90, 60, 40, 255))))
    zone = dict(zone='quay', kind='room', cells=['#####', '#...#', '#...#', '#####'])
    pieces, files, walled = make_zone.room_walls(str(tmp_path), zone, dict(room_wall=(donor, 0, 1.0)), zone['cells'])
    heights = [{round(c[1], 3) for _, three in make_zone.made_triangles((tmp_path / p['model']).read_bytes()) for c in three} for p in pieces]
    assert max(heights[0]) == 3.0 and heights[-1] == {3.0, -0.3} and {p['model'] for p in pieces} <= files


def test_a_made_cave_with_a_ladder_a_flight_and_a_second_dress_is_made_to_its_end(tmp_path, monkeypatch):
    """D-1665 through the maker's own place step and the second dress: the walls and what stands stay Let's Go's, the floor is the set's."""
    import sinnoh_dress
    from test_sinnoh_dress import MESHES, piece
    names = ('greenblend01_com', 'cliff001_01_x', 'ladder001_r023d01', 'cliff002_01_r020d01_grd004')      # the last: the kind's block
    maps = [('Texture01', 0)]
    model = dict(textures=['rock'], materials=[dict(name=n, shader='FieldObjectShader', maps=maps, switches={}, values={}, colors={}) for n in names],
                 groups=[dict(bone=0, mesh=i) for i in range(4)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200))) for _ in names])
    for i, m in enumerate(model['meshes']):
        m['polys'][0]['material'] = i
    settings = [dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='rock', sampler={})]) for n in names]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, folder(tmp_path / 'tex', rock=(90, 80, 70, 255))))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'zones' / 'r010d0101.json').write_text(json.dumps(dict(zone='r010d0101', origin=[0, 0], width=4, height=4, source=dict(pack='made/up'))))
    (tmp_path / 'zones' / 'cavern.json').write_text(json.dumps(dict(zone='cavern', kind='cave', tileset='cave', origin=[0, 0], width=5, height=6,
        cells=['#####', '#...#', '#.###', '#.###', '#...#', '#####'], heights=[[100] * 5, [100] * 5, [75] * 5, [25] * 5, [0] * 5, [0] * 5],
        floor=['ggggg', 'gggLg', 'gxggg', 'gxggg', 'ggggg', 'ggggg'], floor_kinds={'g': 'cave', 'x': 'stairs', 'L': 'ladder'})))
    (tmp_path / 'layers' / 'cavern.json').write_text(json.dumps(dict(dress2=dict(set='ruin_hall', grade='B'))))
    said = []
    assert 'cavern' in make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=said.append), said
    scene = lambda bundle: ([piece('P_D_004_Floor_01_1F_02', 1)], MESHES.__getitem__, lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255)))
    assert sinnoh_dress.make(str(tmp_path), 'cavern', scene, said.append), said
    left = json.loads((tmp_path / 'models' / 'cavern.json').read_text())['pieces']
    worn_by = {name for p in left for name in box_of(tmp_path / p['model'])[1]}
    assert worn_by == {'cliff001_01_x', 'ladder001_r023d01', 'cliff002_01_r020d01_grd004'}, (worn_by, said)      # the floor alone left (BUG-5e1a7bf0)


def test_a_cave_s_corner_cut_is_not_buried_in_the_slope():
    """The corner cut leans from its cell's edges to the middle already: moved back with the straight cuts it lay inside the slope, and a one-cell
    east or west face was the smooth made one."""
    zone = dict(zone='den', kind='cave', width=3, height=2, cells=['.##', '...'], heights=[[0] * 3] * 2, walls=[' rr', '   '])
    edge = dict(model='pieces/long.glb', length=2, top=1.0, lengths={2: [('pieces/long.glb', 0.0)], 1: [('pieces/one.glb', 0.0)]}, corner=('pieces/corner.glb', 0.0))
    dress = dict(floor={'cave': 'pieces/floor.glb'}, wall='pieces/block.glb', edges={'r': edge}, rock=True)
    stood = lambda z: [(p['at'][0], p['at'][2], p['turn']) for p in make_zone.dressed(z, dress, ground=False) if p['model'] == 'pieces/corner.glb' and 0 < p['at'][0] < 2 and p['at'][2] < 1]
    assert stood(zone) == [(1.4, 0.6, 270)]      # a tenth proud of the slope, as a straight cut is proud


def test_no_bush_stands_on_a_house_front_at_a_pier_s_head():
    zone = dict(zone='z', kind='town', width=5, height=2, cells=['~...~', '~###~'], walls=['     ', ' hhh '], heights=[[31] * 5, [31] * 5], floor=['gkkkg', 'ggggg'],
                floor_kinds={'g': 'grass', 'k': 'plank'})
    dress = dict(floor={'grass': 'pieces/floor.glb'}, wall='pieces/bush.glb')
    assert not [p for p in make_zone.dressed(zone, dress, ground=False) if p['model'] == 'pieces/bush.glb']
    assert [p for p in make_zone.dressed(dict(zone, floor=['ggggg'] * 2), dress, ground=False) if p['model'] == 'pieces/bush.glb']


def rock_drawn(tmp_path, across, rise):
    """A rock of four faces that meet in one top, `across` units wide and `rise` high, of FieldRockShader, made into a zone: its pictures."""
    maps = [('GroundTex01', 'soil'), ('Rock_tex', 'stone')]
    tmp_path.mkdir()
    a, b = 100.0, 100.0 + across
    top = ((a + b) / 2, rise, (a + b) / 2)
    foot = [(a, 0.0, a), (b, 0.0, a), (b, 0.0, b), (a, 0.0, b)]
    data = b''.join(struct.pack('<3f3f2f4B', *p, 0.0, 1.0, 0.0, 0.25, 0.75, 255, 255, 255, 255) for p in foot + [top])
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=7, fmt=3, count=4)]
    source = dict(name='m', shader='FieldRockShader', maps=[(slot, k) for k, (slot, _) in enumerate(maps)], switches={}, values={}, colors={})
    faces = [v for k in range(4) for v in (k, 4, (k + 1) % 4)]
    model = dict(textures=[n for _, n in maps], materials=[source], groups=[dict(bone=0, mesh=0)], bones=[part()],
                 meshes=[dict(polys=[dict(material=0, faces=faces)], attrs=attrs, data=data)])
    settings = [dict(name='m', shader='FieldRockShader', switches={}, values={}, colors={}, render={},
                     maps=[dict(slot=slot, picture=name, sampler={}) for slot, name in maps])]
    pictures = make_zone.Pictures(str(tmp_path / 'world'), folder(tmp_path / 'tex', soil=(200, 150, 70, 255), stone=(180, 170, 120, 255)))
    j, _ = read(make_zone.zone_glb(model, settings, pictures, 'A', {'A': (0, 0, 40, 40)})[0])
    return [first_picture(j, j['materials'][p['material']]) for p in j['meshes'][0]['primitives']]


def test_a_loose_rock_is_stone_all_over_and_a_broad_rock_floor_keeps_its_ground(tmp_path):
    """Route 4's boulders were flat orange: every face that looks up wore the ground's soil, and a small rock is nearly all such faces. Let's Go's
    loose rocks are their own stone."""
    assert rock_drawn(tmp_path / 'boulder', 100.0, 35.0) == ['stone']
    assert rock_drawn(tmp_path / 'floor', 3000.0, 35.0) == ['soil']
    assert rock_drawn(tmp_path / 'patch', 100.0, 5.0) == ['soil'], 'a small flat piece is ground, no rock'


def test_a_sheet_of_ground_that_is_one_layer_keeps_its_own_pictures(tmp_path):
    """BUG-1d1559bc again (stamps 01:12): a ground drawn whole needs nothing under it, yet the sheet over Mt. Moon's floor was swapped for the
    floor's material, laid by the sheet's own coordinates: hard squares of another mottle over the floor, and the sheet's own soil gone."""
    data = b''
    for y in (0.0, 0.5):
        for x, z, u in ((100, 100, 0.1), (300, 100, 0.3), (100, 300, 0.1)):
            x, z = (x, z) if not y else (x // 2 + 60, z // 2 + 60)
            data += struct.pack('<3f2f2f2f4f', x, y, z, 0.25, 0.75, 9.0, 9.0, u, 0.2, 255.0, 255.0, 255.0, 255.0)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2), dict(type=5, fmt=0, count=2), dict(type=7, fmt=0, count=4)]
    slots = ('GrassTex01', 'GrassTex02', 'GroundTex01', 'GroundTex02', 'GrassBlendTex', 'BlendTex')
    names = ('grass', 'grass2', 'soil', 'soil2', 'cloud', 'holes', 'track')
    of = {'floor': list(zip(slots, (0, 1, 2, 3, 4, 5))), 'sheet': list(zip(slots, (0, 1, 6, 3, 4, 5)))}
    model = dict(textures=list(names), materials=[dict(name=n, shader='FieldGroundShader01', maps=m, switches={}, values={'UV_tex02': 2}, colors={}) for n, m in of.items()],
                 groups=[dict(bone=0, mesh=0)], bones=[part()],
                 meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2]), dict(material=1, faces=[3, 4, 5])], attrs=attrs, data=data)])
    settings = [dict(name=n, shader='FieldGroundShader01', switches={}, values={'UV_tex02': 2}, colors={}, render={},
                     maps=[dict(slot=s, picture=names[k], sampler={}) for s, k in m]) for n, m in of.items()]
    tex = folder(tmp_path / 'tex', **{n: (30 * i + 20, 140, 40, 255) for i, n in enumerate(names)})
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    made = [j['materials'][p['material']] for p in j['meshes'][0]['primitives']]
    assert not [m['name'] for m in made if m['name'].endswith('_under')]
    assert [m['extras']['lg']['mix'] for m in made] == [6, 6]
    assert made[0]['extras']['lg']['tex'] != made[1]['extras']['lg']['tex']


# the widths (cells, the wider ground extent) of the donors made_furniture.FROM names, as pieces.part() measured them in Let's Go's rooms
DONOR_WIDTHS = {('t001r0101', 'bm_shelf05'): 0.69, ('t001r0201', 'shelf05_1'): 0.76, ('t008r0201', 'showcase_01'): 1.02, ('r003pc01', 'com_pc_map_01'): 1.52, ('t001r0301', 'whiteboard'): 2.23,
                ('t001r0201', 'bm_picture01'): 0.79, ('r005r0101', 'machine05_01'): 0.59, ('t003r0101', 'display_screen'): 0.56, ('t007r0401', 'poster02'): 0.99,
                ('r012r0101', 'teaset01_01'): 0.3, ('r002g0101', 'dustbox01'): 0.45, ('r002r0101', 'cup01_01'): 0.3, ('r025r0101', 'toolbox_bottom'): 0.49,
                ('r012r0101', 'cutting_board'): 0.42, ('t009gym01', 'tv01'): 1.14, ('r012r0101', 'kitchenset'): 0.34, ('r004d0101', 'signboard_keiziban'): 0.95}
AT_OWN_SIZE = {0x85, 0x8E, 0x93}      # FireRed's map and whiteboard: laid at their own size (below)


def test_no_piece_of_firered_s_furniture_is_shrunk_under_eight_tenths_of_its_size():
    """A donor over 1.25 cells wide was scaled to 1 over its width: a showcase at a third, a shelf at a quarter (the owner's sunk PC was one)."""
    from world import made_furniture
    wide = {hex(b): v for b, v in made_furniture.FROM.items() if v != 'pc' and b not in AT_OWN_SIZE and DONOR_WIDTHS.get(v, 9) > 1.25}
    assert wide == {}


@pytest.mark.parametrize('behavior, span, donor, at', [
    (0x85, 1, 'com_pc_map_01', 1.5), (0x85, 2, 'com_pc_map_01', 2.0),
    (0x93, 2, 'whiteboard', 2.0), (0x8E, 3, 'whiteboard', 2.5),
    (0x93, 1, 'whiteboard', 1.5), (0x85, 1, 'com_pc_map_01', 1.5)])
def test_a_map_and_a_wide_board_hang_at_their_own_size_on_the_middle_of_their_cells(behavior, span, donor, at):
    """The region map and the board are never shrunk to a cell, nor traded for a smaller piece (D-1786)."""
    widths = {'com_pc_map_01': 1.52, 'whiteboard': 2.23}

    class Fake:
        low, size, wide = {}, {}, {}

        def part(self, zone, word, one=False):
            return word, [], widths[word], True

    zone = {'zone': 'made', 'cells': ['#####', '.....'], 'heights': [[0] * 5] * 2}
    asked = [('act', {'cell': [1 + i, 0], 'behavior': behavior}) for i in range(span)]
    out, _ = make_zone.make_things(asked, zone, None, None, None, Fake(), 'nowhere', print)
    assert [(p['model'], p['at'][0], p['scale']) for p in out] == [(donor, at, [1, 1, 1])]


def test_water_outside_every_zone_s_box_goes_to_the_nearest_zone():
    """Cerulean's inlet: Let's Go's sea lay there, in no zone's box, so no zone drew it and the cliff stood over sky."""
    def zone(x, z, w, h, pack='a/one', kind='town'):
        return dict(origin=[x, z], width=w, height=h, kind=kind, source=dict(pack=pack))
    zones = dict(left=zone(0, 0, 4, 4), right=zone(8, 0, 4, 4, 'a/two', 'route'), room=zone(0, 0, 99, 99, 'a/three', 'room'), far=zone(0, 0, 99, 99, 'b/one'))
    cells = lambda name: [(x, z) for x0, z0, w, h in make_zone.water_boxes(zones, name, 2) for x in range(x0, x0 + w) for z in range(z0, z0 + h)]
    left, right = cells('left'), cells('right')
    assert len(left) == len(set(left)) and len(right) == len(set(right)) and not set(left) & set(right), 'no water twice'
    assert set(left) | set(right) == {(x, z) for x in range(-2, 14) for z in range(-2, 6)}, 'none of it left out'
    assert make_zone.water_boxes(zones, 'left', 2)[0] == (0, 0, 4, 4)
    assert (5, 1) in left and (6, 1) in right


def test_the_cell_under_the_computer_is_shut_with_nothing_more_drawn():
    """The desk is what stands there: no wall block beside it."""
    class Fake:
        made = {}

        def __getattr__(self, name):
            raise AssertionError('something is made on the cell: ' + name)

    zone = {'zone': 'made', 'kind': 'room', 'cells': ['..'], 'heights': [[0, 0]]}
    assert make_zone.made_blocked([{'cell': [1, 0], 'what': 'under the computer'}], zone, Fake(), print) == ([], set())


def test_the_machine_the_layers_ask_for_stands_with_what_it_says_of_the_heal(tmp_path):
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps({'healer': [5, 2]}), encoding='utf-8')
    asked = make_zone.asked_of(str(tmp_path), 'z')
    assert asked == [('healer', [5, 2])]

    class Pieces:
        def piece(self, name, parts=None):
            assert (name, parts) == ('pc_machine.gfbmdl', None)
            return 'pieces/m.glb', ['textures/m.png'], []

        def heal(self):
            return {'balls': [1]}
    rows, files = make_zone.make_things(asked, dict(zone='z'), None, None, None, Pieces(), str(tmp_path), None)
    assert rows == [dict(model='pieces/m.glb', at=[6.0, 0.0, 2.5], turn=0, scale=[1, 1, 1], heal={'balls': [1]})]
    assert files == {'pieces/m.glb', 'textures/m.png'}



def test_a_stair_is_as_wide_as_its_flight(monkeypatch):
    """The donor's stair is two cells wide with a cheek past each side: on a flight of two it stood 2.4 wide, into the rock."""
    cheeks = [(0, 0, [], 0, 0, 0, [(-0.2, 0, 0), (2.2, 0, 1)])]
    monkeypatch.setattr(make_zone, 'edge_source', lambda *a: ('model', None, None, None))
    monkeypatch.setattr(make_zone.made_edges, 'faced', lambda *a: cheeks)
    monkeypatch.setattr(make_zone.made_edges, 'clipped', lambda model, faces, axes, cuts: (cuts[0][1], cuts[1][1]))
    monkeypatch.setattr(make_zone, 'edge_model', lambda world, from_, found: ('%r %r %r' % (found[0][0], found[0][1], found[1][0]), set(), 0.0))
    monkeypatch.setattr(make_zone, 'let_go', lambda source: None)
    cuts, _ = make_zone.cliff_cuts(None, None, None, dict(stair=dict(material='m', **{'from': 'x'})))
    zone = dict(kind='route', cells=['..', '..', '..'], heights=[[81, 81], [56, 56], [31, 31]], floor=['gg', 'ss', 'gg'],
                floor_kinds={'g': 'grass', 's': 'stairs'})
    spans = []
    for piece in make_zone.stair_pieces(zone, cuts):
        a, b, middle = map(float, piece['model'].split())
        spans.append((round(piece['at'][0] + a - middle, 4), round(piece['at'][0] + b - middle, 4)))
    assert sorted(spans) == [(0.0, 1.0), (1.0, 2.0)], spans


@pytest.mark.parametrize('trunk, crown, big', [('leaf', 'leaf', True), ('trunk', 'crown', False)])
def test_a_forest_of_one_material_cuts_one_tree_in_two_sizes(tmp_path, monkeypatch, trunk, crown, big):
    """A small fir 1.5 cells wide and a big one 3.5 wide from the same cut; a dress of two materials keeps the one size."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        entry = dict(json.load(f)['kinds']['forest'], tree=dict(trunk=trunk, crown=crown))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / (entry['from'] + '.json')).write_text(json.dumps(dict(source=dict(pack='made/up'))))
    few = tmp_path / 'dress.json'
    few.write_text(json.dumps(dict(made=['forest'], kinds=dict(forest=entry))))
    model = dict(materials=[dict(name=n, maps=[], values={}) for n in (entry['floor'], trunk, crown)], textures=[])
    monkeypatch.setattr(make_zone, 'DRESS', str(few))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, [], str(tmp_path)))
    monkeypatch.setattr(make_zone, 'Pictures', lambda world, texdir: None)
    monkeypatch.setattr(make_zone, 'triangles', lambda *a: [])
    monkeypatch.setattr(make_zone, 'repeat_of', lambda *a: 1.0)
    monkeypatch.setattr(make_zone.made_gates, 'parts', lambda kind, n: [(0, None)])
    monkeypatch.setattr(make_zone.made_gates, 'built', lambda kind, blocks, textures, materials: blocks[0][0])
    monkeypatch.setattr(make_zone, 'zone_glb', lambda built, *a: (repr(built).encode(), []))
    monkeypatch.setattr(make_zone, 'write', lambda path, data: None)
    monkeypatch.setattr(make_zone, 'worn', lambda data: set())
    monkeypatch.setattr(make_zone, 'one_tree', lambda *a: (dict(whole=True), (0, 0), 1.0))
    monkeypatch.setattr(make_zone, 'footprint', lambda tree: 4.7)
    dress, _ = make_zone.kind_dress('romfs', str(tmp_path), str(tmp_path), 'forest')
    assert dress['wall_scale'] == round(1.5 / 4.7, 4) and dress['wall_lift'] == round(-1.0 * dress['wall_scale'], 4)
    if big:
        assert dress['wall_big'] == dict(scale=round(3.5 / 4.7, 4), lift=round(-1.0 * round(3.5 / 4.7, 4), 4))
    else:
        assert 'wall_big' not in dress


def forest_stood(rows):
    """(the cells with a big tree, the cells with a small one) of a place drawn as rows: '#' a tree cell, '.' open."""
    zone = dict(cells=[r for r in rows], walls=[''.join('t' if c == '#' else ' ' for c in r) for r in rows])
    dress = dict(floor=dict(ground='g'), wall='tree', wall_scale=0.3, wall_lift=0.0, wall_big=dict(scale=0.7, lift=0.0))
    stood = [p for p in make_zone.dressed(zone, dress, ground=False) if p['model'] == 'tree']
    assert {p['scale'][0] for p in stood} <= {0.3, 0.7}
    return tuple(sorted((int(p['at'][0]), int(p['at'][2])) for p in stood if p['scale'][0] == s) for s in (0.7, 0.3))


def test_a_wide_wood_stands_big_firs_and_a_thin_one_small():
    assert forest_stood(['.###.'] * 9) == ([(2, 0), (2, 3), (2, 6), (2, 8)], [])
    big, small = forest_stood(['.##.'] * 4)
    assert big == [] and len(small) == 8


def test_every_tree_cell_holds_a_trunk_or_stands_beside_a_big_one():
    rows = ['............',
            '.#####......',
            '.#####...#..',
            '.#####......',
            '.#####......',
            '.#####......',
            '............',
            '.#..........',
            '.#..........',
            '.#..........',
            '.######.....',
            '............']
    big, small = forest_stood(rows)
    tree = {(x, z) for z, r in enumerate(rows) for x, c in enumerate(r) if c == '#'}
    near = lambda a, b: max(abs(a[0] - b[0]), abs(a[1] - b[1])) <= 1
    assert big and small and (9, 2) in small
    assert all(c in big or c in small or any(near(c, b) for b in big) for c in tree), 'every tree cell is filled'
    assert all((b[0] + dx, b[1] + dz) in tree for b in big for dx in (-1, 0, 1) for dz in (-1, 0, 1)), 'no big crown leans over a walk'
    assert not any(a != b and near(a, b) for a in big for b in big)


def test_the_forests_setup_row_names_every_place_of_a_kind_cut_from_one_material():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    row = os.path.join(os.path.dirname(make_zone.DRESS), '..', '..', '..', '..', 'installer', 'recipes', 'letsgo_world', 'forest-trees.json')
    with open(row, encoding='utf-8') as f:
        areas = json.load(f)['areas']
    firs = {k for k, v in table['kinds'].items() if 'tree' in v and v['tree']['trunk'] == v['tree']['crown']}
    assert sorted(areas) == sorted(place for place, kind in table['places'].items() if kind in firs)


def test_a_sign_is_cut_as_long_as_let_s_go_s_sign_and_stood_whole_on_its_cell():
    """One Island's lab sign was the left half of Pallet's: its board is 1.6 cells wide and one cell's length was cut from it. Two cells are cut
    (the whole board) and a sign on one cell stands at half the run."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        sign = json.load(f)['edges']['s']
    assert sign['length'] == 2
    assert make_zone.made_edges.through({(3, 4)}, sign['length']) == [((3.5, 4.5), 0, 0.5)]


def test_no_block_is_drawn_where_the_dock_s_truck_lies():
    """The truck's own ground was drawn as two wall blocks: one flat pale box inside the truck."""
    rows = [{'cell': [44, 8], 'what': 'truck'}, {'cell': [45, 8], 'what': 'truck'}]
    assert make_zone.made_blocked(rows, {'zone': 't'}, None, None) == ([], set())


def test_a_glow_read_by_the_second_coordinates_says_so_to_the_game(tmp_path, monkeypatch):
    """Victory Road's columns: Emission_UV 1, a round soft spot placed by the model's second coordinates. Read by the first it lit every
    loose block's whole top orange, as if the blocks hung lit in the air."""
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2)]
    data = b''.join(struct.pack('<3f4f', x, 0, z, 0, 0, 0.25, 0.25) for x, z in ((100, 100), (200, 100), (100, 200)))
    names = ('second', 'first')
    model = dict(textures=['wood'], materials=[dict(name=n, shader='FieldObjectShader_Emission', maps=[('Texture01', 0)], switches={}, values={}, colors={}) for n in names],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=i, faces=[0, 1, 2]) for i in range(2)], attrs=attrs, data=data)])
    maps = [dict(slot=slot, picture='wood', sampler={}) for slot in ('Texture01', 'EmissionMap')]
    settings = [dict(name=n, shader='FieldObjectShader_Emission', switches={}, values=dict(Emission_UV=uv), colors=dict(EmissionColor=[1.0, 0.24, 0.0]), render={}, maps=maps)
                for n, uv in (('second', 1), ('first', 0))]
    tex = folder(tmp_path / 'tex', wood=(90, 60, 30, 255))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, tex))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'z.json').write_text(json.dumps(dict(zone='z', origin=[0, 0], width=6, height=6, source=dict(pack='made/up'), spots=[])))
    said = []
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append) == ['z'], said
    j, _ = read((world / 'models' / 'z.glb').read_bytes())
    out = {m['name']: m for m in j['materials']}
    assert out['second']['emissiveTexture'].get('texCoord') == 1
    assert 'texCoord' not in out['first']['emissiveTexture']
    assert all('TEXCOORD_1' in p['attributes'] for p in j['meshes'][0]['primitives'])


def test_a_shut_cell_where_firered_s_sign_stands_gets_a_signboard_and_no_tree(tmp_path):
    """Vermilion's gym sign: the layer shuts its cell as a tree does, and a full fir stood there, over the cut tree's cell and in front of the
    person behind. FireRed has a sign there: Pallet's signboard is made, as for every sign that answers."""
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'T.json').write_text(json.dumps(dict(cells={'sign:10,24': [3, 4], 'npc:1': [6, 6]},
                                                               blocked=[dict(cell=[3, 4], what='tree'), dict(cell=[5, 4], what='tree')])))
    asked = make_zone.asked_of(str(tmp_path), 'T')
    assert [(what, row['cell']) for what, row in asked] == [('act', [3, 4]), ('blocked', [5, 4])]
    assert asked[0][1]['behavior'] == 0x87


def test_a_row_of_shut_trees_across_open_ground_is_a_barrier_and_a_tree_alone_stays():
    rows = [dict(cell=[x, 14], what='tree') for x in (7, 8, 9)] + [dict(cell=[x, z], what='tree') for x, z in ((20, 3), (21, 4))]
    alone, fence = dict(cell=[30, 30], what='tree'), dict(cell=[1, 13], what='fence')
    cells, rest = make_zone.ruled_trees(rows + [alone, fence], dict(kind='route'))
    assert cells == [(7, 14), (8, 14), (9, 14), (20, 3), (21, 4)]
    assert rest == [alone, fence]
    assert make_zone.ruled_trees(rows, dict(kind='forest')) == ([], rows), 'a forest is trees'


def test_a_corner_cut_too_low_for_its_side_leaves_the_two_sides_their_lengths():
    """A corner half a course high would be stretched past FITS on a side one course high: no piece at all stood at the corner."""
    zone = dict(zone='z', kind='cave', width=3, height=3, cells=['##.', '##.', '...'], walls=['rr ', 'rr ', '   '])
    edge = dict(lengths={1: [('len1', 0)]}, corner=('cnr', 0), heights={'len1': 1.0, 'cnr': 0.5}, top=1.0, length=1, model='len1', boxed=True)
    letters = {(x, z): 'r' for x in (0, 1) for z in (0, 1)}
    rows = make_zone.rock_on_sides(zone, dict(edges=dict(r=edge)), edge, 'r', letters, ())
    assert not [r for r in rows if r['model'] == 'cnr']
    assert [r for r in rows if r['turn'] == 0 and 1 < r['at'][0] < 2 and 1 < r['at'][2] < 2], 'the corner cell s south side'
    assert [r for r in rows if r['turn'] == 90 and 1 < r['at'][0] < 2 and 1 < r['at'][2] < 2], 'and its east side'


def test_a_flight_s_stair_stands_over_the_slope_the_ground_lays_under_it():
    """The stair lay 0.01 over the slope and 0.93 of a cell deep: the lawn of the slope showed through at every step's back and between the
    cells as green stripes (the Sevii flights)."""
    zone = dict(kind='route', cells=['.', '.', '.'], heights=[[81], [56], [31]], floor=['g', 's', 'g'], floor_kinds={'g': 'grass', 's': 'stairs'})
    cuts = {part: ('s', 0.0) for part in ('narrow_left', 'narrow_right')}
    piece = make_zone.stair_pieces(zone, cuts)[0]
    deep = piece['scale'][2]
    middle, rise = make_zone.made_ground.flights(zone)[0, 1]
    assert abs(0.93 * deep - 1.0) < 0.01, 'from one end of its cell to the other'
    for z, y in ((-0.185, 0.32), (0.14, 0.155), (0.465, 0.0)):      # the back corner of each tread of Let's Go's stair, and its foot
        line = middle - rise * z * deep
        assert piece['at'][1] + y >= line - 1e-6, (z, y)


def test_a_slanted_barrier_reads_as_one_line():
    """Route 16 west and Cerulean south: a line that runs slantwise fell into short pieces in stair steps."""
    got = make_zone.lengths([[43, 23], [44, 24], [45, 25]], slanted=True)
    assert [(at, turn) for at, turn, _, _ in got] == [((44.0, 24.0), 315), ((45.0, 25.0), 315)]
    got = make_zone.lengths([[3, 19], [4, 20], [4, 21], [3, 22]], slanted=True)
    assert sorted((turn, length) for _, turn, length, _ in got) == [(45, 1.4142), (90, 2), (315, 1.4142)]
    assert [turn for _, turn, _, _ in make_zone.lengths([[1, 1], [3, 3]], slanted=True)] == [0, 0]
    assert len(make_zone.lengths([[43, 23], [44, 24]])) == 2, "a shutter stays cell by cell"


def test_a_barrier_of_ours_stops_at_lets_go_s_fence():
    """Cerulean row 39 ran straight through Let's Go's white fence, and Route 16's last piece into it."""
    fence = lambda x0, x1, z0, z1: [(x0, -0.5, z0), (x1, 0.2, z0), (x1, 0.2, z1)]
    across = [fence(30.6, 30.7, 38.0, 41.0)]      # north to south, through the run's last cell
    assert make_zone.clear_of_fences((28.5, 39.5), 0, 5, -0.5, across) == ((28.25, 39.5), 4.5)
    assert make_zone.clear_of_fences((28.5, 39.5), 0, 5, -0.5, []) == ((28.5, 39.5), 5)
    along = [fence(26.0, 31.0, 39.45, 39.55)]
    assert make_zone.clear_of_fences((28.5, 39.5), 0, 5, -0.5, along) is None, "Let's Go's fence shuts the line already"
    beside = [fence(26.0, 31.0, 40.4, 40.5)]
    assert make_zone.clear_of_fences((28.5, 39.5), 0, 5, -0.5, beside) == ((28.5, 39.5), 5)
    slant = make_zone.clear_of_fences((11.0, 8.0), 315, 1.4142, 0.0, [[(11.3, 0.0, 7.0), (11.4, 0.9, 9.0), (11.4, 0.9, 7.0)]])
    assert slant and slant[1] < 1.2 and slant[0][0] < 11.0, slant


def test_a_flight_that_climbs_a_whole_cell_in_one_wears_a_stair_as_high():
    """Bond Bridge: the stair is half a cell high, and on a climb of one the slope's lawn stood open above it."""
    zone = dict(kind='route', cells=['.', '.', '.'], heights=[[131], [81], [31]], floor=['g', 's', 'g'], floor_kinds={'g': 'grass', 's': 'stairs'})
    cuts = {part: ('s', 0.0) for part in ('narrow_left', 'narrow_right')}
    piece = make_zone.stair_pieces(zone, cuts)[0]
    assert piece['scale'][1] == 2.0
    assert abs(piece['at'][1] - (0.31 + make_zone.STAIR_PROUD)) < 1e-6 and piece['at'][1] + 0.5 * piece['scale'][1] >= 1.31


def test_memorial_pillar_keeps_its_pillar_in_its_cells_with_sand_round_it(tmp_path, monkeypatch):
    """The pillar asked its stone by the material name's beginning (`searock`) where this rule took whole names only: no piece, and its cells
    stood empty on the sand. A made-up Memorial Pillar: path cells all round the pillar's own, and a source whose stone is `searock02_com`."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'road019.json').write_text(json.dumps(dict(source={'pack': 'x'})))
    tex = folder(tmp_path / 'tex', ice=(150, 190, 230, 255))
    colours = {}
    model = dict(textures=['ice'], materials=[dict(name='searock02_com', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors=colours)],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((0, 0), (100, 0), (0, 100)))])
    settings = [dict(name='searock02_com', shader='FieldObjectShader', switches={}, values={}, colors=colours, render={},
                     maps=[dict(slot='Texture01', picture='ice', sampler={})])]
    monkeypatch.setattr(make_zone, 'read_source', lambda *a: (model, settings, tex))
    pieces = make_zone.Pieces('', str(tmp_path), str(tmp_path))
    with open(make_zone.DRESS, encoding='utf-8') as f:
        row = json.load(f)['furnished']['memorial_pillar'][0]
    x, z, w, d = row['cells']
    cells = [''.join('#' if x <= cx < x + w and z <= cz < z + d else '.' for cx in range(x + w + 3)) for cz in range(z + d + 3)]
    said = []
    for of in (row['of'], ['road019', 'searock']):      # the table's own ask, and a name by its beginning
        assert pieces.worn_rule(row['rule'], *of), of
    out, _, taken = make_zone.furnished(dict(zone='memorial_pillar', width=len(cells[0]), height=len(cells), cells=cells), pieces, said.append)
    assert not said and [r['at'] for r in out] == [[x + w / 2, 0.0, z + d / 2]]
    assert taken == {(cx, cz) for cx in range(x, x + w) for cz in range(z, z + d)}


def test_a_red_flower_cell_holds_a_flower_patch_about_the_cells_size():
    """Let's Go's patch is 0.37 of a cell and lay as a few specks where FireRed draws a bush that fills its cell; its foot stays on the ground."""
    zone = dict(zone='path', kind='route', cells=['...', '...', '...'], flowers=[(1, 1)])
    lift = -3.5535      # the piece's own lift: its vertices stand 3.5675 above its origin
    out = make_zone.dressed(zone, dict(floor={'ground': 'pieces/g.glb'}, flower=('pieces/f.glb', lift)), ground=False)
    row = next(r for r in out if r['model'] == 'pieces/f.glb')
    assert row['scale'] == [2.4, 2.4, 2.4]
    assert abs(row['at'][1] + 2.4 * (0.014 - lift) - 0.014) < 1e-3


def test_a_gate_a_sleeper_shuts_has_no_piece():
    """The cells a sleeping Snorlax lies on till the flute are a gate of `make: none`: nothing is stood on them, and no door's model."""
    class Pieces:
        def piece(self, *a, **k):
            raise AssertionError('no model is asked for')

    assert make_zone.gate_pieces(dict(cells=[[14, 70]], make='none'), dict(zone='road012'), Pieces(), print) == ([], set())


def test_a_town_s_wood_stands_one_tree_to_each_of_fire_red_s_two_by_two():
    """Two Island (30..39,13..14): five of FireRed's firs, each two cells by two, stood as twenty trees in two rows before the camera."""
    zone = dict(zone='isle', kind='town', cells=['......', '######', '######', '......'], walls=['      ', 'tttttt', 'tttttt', '      '])
    out = make_zone.dressed(zone, dict(floor={'ground': 'g'}, wall='w', wall_scale=0.75), ground=False)
    assert sorted((r['at'][0], r['at'][2], r['scale'][0]) for r in out if r['model'] == 'w') == [(1.0, 2.0, 1.0), (3.0, 2.0, 1.0), (5.0, 2.0, 1.0)]      # side by side their crowns meet (BUG-5e1a7c00)
    one = dict(zone='isle', kind='town', cells=['...', '###', '...'], walls=['   ', 'ttt', '   '])
    out = make_zone.dressed(one, dict(floor={'ground': 'g'}, wall='w', wall_scale=0.75), ground=False)
    assert sorted(r['at'][0] for r in out if r['model'] == 'w') == [0.5, 1.5, 2.5], 'a line one deep keeps a tree a cell'


def test_dotted_hole_stands_pale_as_fire_red_s_does():
    """FireRed draws it in Navel Rock's tiles but in pale grey stone: by the tiles' cave set its floor was Cerulean Cave's dark blue-green."""
    for floor in ('1f', 'b1f', 'b4f', 'sapphire_room'):
        zone = dict(kind='cave', zone='dotted_hole_' + floor, tileset='navel_rock')
        assert make_zone.dress_kind(zone) == 'cave_dotted', floor
    assert make_zone.dress_kind(dict(kind='cave', zone='navel_rock_1f', tileset='navel_rock')) == 'cave_navel'


def test_the_trunk_row_under_a_town_s_two_by_two_is_the_same_tree():
    """Two Island (30..39,13..15): FireRed's one row of firs is three rows of tiles (crown, middle, base); the base stood as a second rank of firs before the camera."""
    stood = lambda rows: sorted((r['at'][0], r['at'][2]) for r in make_zone.dressed(
        dict(zone='isle', kind='town', cells=rows, walls=[''.join('t' if c == '#' else ' ' for c in r) for r in rows]),
        dict(floor={'ground': 'g'}, wall='w', wall_scale=0.75), ground=False) if r['model'] == 'w')
    assert stood(['....', '####', '####', '####', '....']) == [(1.0, 3.0), (3.0, 3.0)]
    # five deep: a tree, then a tree with its base
    assert stood(['..', '##', '##', '##', '##', '##', '..']) == [(1.0, 2.0), (1.0, 5.0)]


def test_a_tanoby_chamber_stands_in_the_pokemon_tower_s_stone_not_a_cave():
    """D-1760: FireRed's seven chambers are cut stone blocks on pale paving; they were dressed as a cave, each block a near-black cave wall."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    chambers = ['tanoby_ruins_%s_chamber' % n for n in ('dilford', 'liptoo', 'monean', 'rixy', 'scufib', 'viapois', 'weepth')]
    assert [make_zone.dress_kind(dict(zone=n, kind='cave', tileset='tanoby_ruins')) for n in chambers] == ['room_tanoby'] * 7
    entry = table['kinds']['room_tanoby']
    assert 'room_tanoby' in table['made'] and entry['from'] == 't005r0303'
    assert entry['floor'] == 'floor01_t005r03_ref' and entry['wall'].endswith('_t005r03')
    assert 'rock' not in entry, 'a cut rock piece has no top: seen from above each free block was a black hole'
    assert make_zone.dress_kind(dict(zone='altering_cave', kind='cave', tileset='rock_tunnel')) == 'cave_altering', 'a natural cave stays one, in its own tones'


def test_a_sea_rock_is_one_whole_rock_of_the_sea_s_in_each_block_and_single_cell():
    """One Island's harbour: the sea rocks were two corners of a side with no back and no top, flat torn shards lying on the water."""
    class Pieces:
        def sea_rock(self, zone, material):
            assert (zone, material) == ('road019', 'searock')
            return 'pieces/sea.glb', {'pictures/stone.ktx2'}, 2.0, -1.2

    zone = dict(zone='isle', cells=['~~~~~~~', '~##~~#~', '~##~~#~', '~~~~~~~'], searocks=[[1, 1], [2, 1], [1, 2], [2, 2], [5, 1], [5, 2]])
    dress = dict(edges=dict(w=dict(model='pieces/side.glb', length=1, top=0)))      # as kind_dress() makes it: the donor's name is the table's
    rows, files = make_zone.sea_rocks(zone, dress, Pieces(), lambda line: None)
    assert [(r['at'], r['scale']) for r in rows] == [([2.0, 0.0, 2.0], [1.0] * 3), ([5.5, 0.0, 1.5], [0.5] * 3), ([5.5, 0.0, 2.5], [0.5] * 3)]
    assert all(r['model'] == 'pieces/sea.glb' and r['dress'] is True for r in rows) and files == {'pieces/sea.glb', 'pictures/stone.ktx2'}
    assert make_zone.sea_rocks(dict(zone, searocks=[]), dress, Pieces(), print) == ([], set())


def test_a_sea_rock_s_ring_is_read_from_the_area_s_sea_model_and_not_from_the_rock_s_own(tmp_path, monkeypatch):
    """BUG-5e1a7bd0, seen wrong: the donor zone's model holds no water, so no ring was found. Let's Go keeps the sea, its foam rings with
    it, in the area's own sea model, its water at -0.5."""
    face = lambda x, z, y: (0, 0, [0, 1, 2], [[x, y, z], [x + 0.3, y, z], [x, y, z + 0.3]])
    rock = dict(materials=[dict(name='searock', shader='FieldObjectShader')], groups=['rock'], meshes=[])
    sea = dict(materials=[dict(name='sea', shader='FieldWaterShader01'), dict(name='wave', shader='FieldWaterShader02')], groups=['sea'], meshes=[])
    faces = dict(rock=[(0, 0, [0, 1, 2], [[0.0, 0.0, 0.0], [2.0, 1.0, 0.0], [0.0, 0.0, 2.0]])], sea0=[face(1.0, 1.0, -0.5), face(9.0, 9.0, -2.0)],
                 sea1=[face(2.0, 0.5, -0.3), face(7.0, 0.0, -0.3)])
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'road019.json').write_text(json.dumps(dict(source=dict(pack='area02/road019_00'))), encoding='utf-8')
    read = lambda romfs, source, work: ({'area02/road019_00': rock, 'area02/sea_00': sea}[source['pack']], source['pack'], 'textures')
    monkeypatch.setattr(make_zone, 'read_source', read)
    monkeypatch.setattr(make_zone, 'runs_of', lambda model, groups, material=None: (faces['rock' if groups == ['rock'] else 'sea%d' % material], [{0}]))
    monkeypatch.setattr(make_zone, 'whole_rock', lambda fs, runs: 0)
    monkeypatch.setattr(make_zone, 'material_of', lambda model, name: 0)
    monkeypatch.setattr(make_zone, 'alone', lambda model, fs, run: ([fs[n] for n in sorted(run)], None, -1.0))
    cut = []
    monkeypatch.setattr(make_zone, 'zone_glb', lambda model, materials, pictures, zone, boxes: (cut.append((materials, model)) or str(len(cut)).encode(), []))
    monkeypatch.setattr(make_zone, 'Pictures', lambda world, texdir: None)
    monkeypatch.setattr(make_zone, 'worn', lambda data: set())
    pieces = make_zone.Pieces.__new__(make_zone.Pieces)
    pieces.made, pieces.world, pieces.romfs, pieces.work = {}, str(tmp_path), 'romfs', str(tmp_path)
    uri, _, wide, _, ring = pieces.sea_rock('road019', 'searock')
    assert wide == 2.0 and ring[0] != uri and ring[2] == -0.5
    assert cut[1] == ('area02/sea_00', [faces['sea1'][0]]), 'the ring round this rock, in the sea model\'s own materials'


def test_a_sea_rock_and_its_ring_stand_with_let_s_go_s_waterline_on_our_water():
    """The ring is at the water: the rock and it are lifted so that the donor's water is at this cell's."""
    class Pieces:
        def sea_rock(self, zone, material):
            return 'pieces/sea.glb', {'pictures/stone.ktx2'}, 2.0, -1.2, ('pieces/ring.glb', {'pictures/foam.ktx2'}, -0.5)

    zone = dict(zone='isle', cells=['~~~~', '~##~', '~~~~'], heights=[[0] * 4] * 3, searocks=[[1, 1]])
    dress = dict(edges=dict(w=dict(model='pieces/side.glb', length=1, top=0)))
    rows, files = make_zone.sea_rocks(zone, dress, Pieces(), print)
    # (the water lies 0.12 under its land; a rock of one cell is drawn at half: its donor water, 0.5 down, comes to 0.25 under its origin)
    assert [(r['model'], r['at'], r['scale']) for r in rows] == [('pieces/sea.glb', [1.5, 0.13, 1.5], [0.5] * 3), ('pieces/ring.glb', [1.5, 0.13, 1.5], [0.5] * 3)]
    assert rows[0]['turn'] == rows[1]['turn'] and {'pieces/ring.glb', 'pictures/foam.ktx2'} <= files
    # the ring cut for the rock's size is the one laid (step 8)
    sized = ('pieces/ring.glb', ['pictures/foam.ktx2'], -0.5, {1: 'pieces/ring_single.glb', 2: 'pieces/ring_block.glb'})
    Pieces.sea_rock = lambda self, z, m: ('pieces/sea.glb', ['pictures/stone.ktx2'], 2.0, -1.2, sized)
    rows, files = make_zone.sea_rocks(zone, dress, Pieces(), print)
    assert rows[1]['model'] == 'pieces/ring_single.glb' and 'pieces/ring_single.glb' in files


def test_the_sea_s_whole_rock_is_the_tallest_of_middle_size_by_what_shows_over_the_water():
    face = lambda x0, x1, top: (0, 0, [0, 1, 2], [[x0, -1.0, 0.0], [x1, 0.0, 0.0], [(x0 + x1) / 2, top, (x1 - x0)]])
    faces = [face(0, 0.9, 0.1), face(10, 12.4, 0.5), face(20, 22.2, 0.3), face(30, 34.5, 0.9), face(40, 42.4, -0.1)]
    runs = [{n} for n in range(len(faces))]
    assert make_zone.whole_rock(faces, runs) == 1
    assert make_zone.whole_rock(faces[:1], runs[:1]) is None


def test_a_flooded_cell_under_the_hall_lies_as_low_as_the_sea():
    """One Island: the cells under the harbour's house were made water but kept the pier's height, and a square of lawn stood in the sea."""
    heights = [[0, 0, 0, 0], [0, 31, 31, 0], [0, 31, 31, 0]]
    laid = dict(cells=['~~~~', '~~~~', '~~~~'], heights=heights, floor=['gggg', 'g  g', 'g  g'])
    got = make_zone.sunk(laid, {(1, 1), (2, 1), (1, 2), (2, 2)})
    assert got['heights'] == [[0] * 4] * 3 and got['floor'] == ['gggg'] * 3
    assert heights[1][1] == 31, 'the zone itself is not changed'


def test_the_ferry_house_stands_at_the_water_s_height_and_not_at_the_pier_s():
    cells = ['~~~~~...~~~~~'] * 4 + ['~~~~~###~~~~~'] + ['~~~~~~~~~~~~~'] * 6
    heights = [[31 if c in '.#' else 0 for c in row] for row in cells]
    zone = dict(zone='isle', kind='town', width=13, height=11, cells=cells, heights=heights, doors=[dict(id='isle:door:0', cells=[[6, 3]], to='isle_harbor', dir='south')])

    class Houses:
        def building(self, source, to, *cut):
            return 'pieces/house.glb', set(), (-2.0, -3.0, 3.0, 1.0), 0.0, None

        def piece(self, *a, **k):
            return None
    rows, _, _ = make_zone.buildings(zone, {'isle': zone, 'isle_harbor': dict(kind='room')}, Houses())
    assert rows[0]['at'][1] == round(-make_zone.FERRY_SINK * rows[0]['scale'][1], 4), 'from the sea (0), not from the pier (0.31)'


def test_a_run_naming_two_of_four_places_with_rocks_in_the_sea_leaves_nothing_walked_over_nothing(tmp_path, monkeypatch):
    """The first run of named places after the whole sea rocks: the made dress has no donor's name, so every place with a rock in the sea was
    refused (KeyError: 'from'), its walked cells stood over nothing and the run changed nothing."""
    from world import bare

    model, settings, _ = made_up()
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings), folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    plain = make_zone.plain_dress

    def dress(world):
        made, files = plain(world)
        return dict(made, edges=dict(w=dict(model=made['wall'], length=1, top=0, lift=0.0))), files

    monkeypatch.setattr(make_zone, 'kind_dress', lambda *how: None)
    monkeypatch.setattr(make_zone, 'plain_dress', dress)
    monkeypatch.setattr(make_zone.Pieces, 'sea_rock', lambda self, zone, material: (plain(self.world)[0]['wall'], set(), 2.0, 0.0))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    for name in 'abcd':
        zone = dict(zone=name, kind='town', tileset='t', origin=[0, 0], width=5, height=2, cells=['.....', '.##..'], searocks=[[1, 1], [2, 1]])
        (world / 'zones' / (name + '.json')).write_text(json.dumps(zone))
    said = []
    make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append, only=['a', 'b'])
    assert not [line for line in said if 'refused' in line], said
    assert bare.report(str(world), said.append, only=['a', 'b']) == {}
    assert sorted(f.name for f in (world / 'models').iterdir()) == ['a.json', 'b.json']

def test_a_seated_person_s_spot_is_no_thing_of_the_zone_s_model(tmp_path, monkeypatch):
    """The stands' people stop no map: the spot says who sits there, under a key nothing makes a piece of."""
    monkeypatch.syspath_prepend(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    from world import spots
    row = {'at': (100.0, 0.0, 100.0), 'yaw': 90.0, 'scale': (1, 1, 1), 'strings': ['chairwait01'], 'mark': None, 'who': (1, 77)}
    seats = spots.spots('A', {1: [row]}, (0, 0), 4, 4, models={77: 'tr0065_00_oldf'})
    assert seats[0]['sits'] == 'tr0065_00_oldf'
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: None, folder(tmp_path / 'tex')))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'A.json').write_text(json.dumps(dict(origin=[0, 0], width=4, height=4, spots=seats)))
    said = []
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    assert make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append) == [], 'no thing is named, so there is nothing to make'
    assert not any('refused' in line for line in said), said


@pytest.mark.parametrize('rock, read', [(dict(top=1.0), True), (dict(top=0, foot=0), False), (dict(), False)])
def test_a_cave_s_made_ground_reads_the_rows_of_its_rock_s_course(tmp_path, monkeypatch, rock, read):
    """reports/cave-walls-design-1225.md step 1: four rows from the foot to the crest; a room's wall holds none."""
    import test_cliff_rule
    model = test_cliff_rule.made_donor(skirt=0.0)      # (a course that dips under its foot holds no row in its one triangle pair)
    monkeypatch.setattr(make_zone, 'edge_source', lambda romfs, world, work, asked: (model, {}, None, lambda bone, point, direction=False: point if direction else [c / 100 for c in point]) if asked.get('material') else None)
    monkeypatch.setattr(make_zone, 'material_of', lambda model, name: 0)
    monkeypatch.setattr(make_zone, 'worn_of', lambda world, model, settings, texdir, found: ('rock', 0, 0.5))
    monkeypatch.setattr(make_zone, 'triangles', lambda model, origin: [])
    monkeypatch.setattr(make_zone, 'top_of', lambda model, name: None)
    monkeypatch.setattr(make_zone, 'let_go', lambda source: None)
    monkeypatch.setattr(make_zone.made_land, 'sample', lambda model, wanted: None)
    monkeypatch.setattr(make_zone, 'kind_ground', lambda *a: [])
    monkeypatch.setattr(make_zone, 'Pictures', lambda world, folder: None)
    entry = dict(rock=dict(material='cliff03_com', **rock), **{'from': 'a', 'floor': 'f'})
    worn = {role: w for donor, wear in make_zone.ground_wear('r', str(tmp_path), 'w', entry, {}) for role, w in wear.items()}
    assert ('course_cave' in worn) == read
    if read:
        rows = worn['course_cave'][1]['whole']['rows']
        assert [r['up'] for r in rows] == [0.0, 0.37, 0.9, 1.0]
        assert rows[0]['back'] == 0.0 and abs(rows[-1]['back'] - 0.5) < 0.02


def test_a_cave_with_a_course_stands_no_cut_of_its_rock():
    zone = dict(zone='z', kind='cave', width=9, height=4, cells=['#' * 9] * 3 + ['.' * 9], heights=[[0] * 9] * 4)
    edge = dict(model='cliff', length=1, top=1.0, lengths={n: [('cliff%d' % n, 0)] for n in (4, 2, 1)}, heights={})
    dress = dict(floor={'ground': 'floor'}, wall='wall', edges={'r': edge})
    stood = lambda ground: [p for p in make_zone.dressed(zone, dict(dress, ground=ground), ground=False) if p['model'].startswith('cliff')]
    assert stood([]), 'no course read: the cuts stand as before'
    assert stood([(None, {'course_cave': (None, {}, 1.0)})]) == []


def test_rock_stands_on_a_cave_s_tops_far_from_a_walk(tmp_path):
    """Design 12-25 step 6: the kind's own boulder on one shut cell in five three steps and more from any walk, sunk 0.1 in its top."""
    class Pieces:
        low = {}

        def boulder(self, zone, which, skin=None, small=False):
            return 'pieces/b%d.glb' % (which % 2), set(), 2.0, False

        def part(self, zone, word):
            return 'pieces/%s.glb' % word[-10:], set(), 2.0, False
    zone = dict(zone='z', kind='cave', cells=['.' + '#' * 11] + ['#' * 12] * 11)
    tops = {'r': 1.0}
    rows, files = make_zone.top_rocks(zone, 'cave', Pieces(), tops, {(5, 5)})
    # the one open cell is the corner: x + z steps from it; three steps (an odd sum) take none, farther in x and z are both even
    far = [(x, z) for z in range(12) for x in range(12) if x + z > 3 and not x % 2 and not z % 2 and (x, z) != (5, 5)]
    assert sorted((int(r['at'][0]), int(r['at'][2])) for r in rows) == sorted(far)
    half = make_zone.made_ground.surface(zone, tops)
    assert all(r['at'][1] == round(half[2 * int(r['at'][0]), 2 * int(r['at'][2])][0] - 0.1, 4) and r['scale'] == [0.5] * 3 for r in rows)
    assert {r['turn'] for r in rows} <= {0, 90, 180, 270} and {r['model'] for r in rows} == files == {'pieces/b0.glb', 'pieces/b1.glb'}
    assert make_zone.top_rocks(dict(zone, kind='route'), 'cave', Pieces(), tops, set()) == ([], set())
    rows, _ = make_zone.top_rocks(zone, 'cave_seafoam', Pieces(), tops, set())
    assert rows and all('iwa' in r['model'] for r in rows)


def test_no_boulder_stands_on_a_summit_s_flank():
    class Pieces:
        low = {}

        def boulder(self, source, n, skin=None, small=False):
            return 'pieces/b.glb', set(), 2.0, False

        def part(self, source, name):
            return 'pieces/b.glb', set(), 2.0, False
    zone = dict(zone='z', kind='cave', sky=True, cells=['#' * 9] * 5 + ['.' * 9] + ['#' * 9] * 5)
    rows, _ = make_zone.top_rocks(zone, 'cave', Pieces(), {'r': 1.0}, set())
    assert rows and all(r['at'][2] < 5 for r in rows), 'north of the floor alone'


def test_a_thick_cave_wall_carries_boulders_along_its_middle():
    class Pieces:
        low = {}

        def boulder(self, source, n, skin=None, small=False):
            return 'pieces/b.glb', set(), 2.0, False

        def part(self, source, name):
            return 'pieces/b.glb', set(), 2.0, False
    zone = dict(zone='z', kind='cave', cells=['.' * 9] + ['#' * 9] * 5 + ['.' * 9])
    rows, _ = make_zone.top_rocks(zone, 'cave', Pieces(), {'r': 1.0}, set())
    assert 4 <= sum(int(r['at'][2]) == 3 for r in rows) <= 5 and all(int(r['at'][2]) == 3 for r in rows)
    zone = dict(zone='z', kind='cave', cells=['.' * 14] + ['.' + '#' * 12 + '.'] * 12 + ['.' * 14])
    rows, _ = make_zone.top_rocks(zone, 'cave', Pieces(), {'r': 1.0}, set())
    assert rows and all(3 <= r['at'][0] - 0.5 <= 10 and 3 <= r['at'][2] - 0.5 <= 10 for r in rows)


def test_a_cave_s_rock_row_is_one_of_let_s_go_s_rocks_not_a_block():
    """Cerulean Cave 2F: the rocks round a thing FireRed keeps behind rocks stood as nine plain boxes."""
    asked = []

    class Pieces:
        low = {}

        def boulder(self, source, n, skin=None, small=False):
            asked.append(source)
            return 'pieces/b.glb', set(), 1.0, False

        def part(self, source, name):
            asked.append(source)
            return 'pieces/b.glb', set(), 1.0, False
    zone = dict(zone='t004d0102', kind='cave', source=dict(pack='t004d01/t004d0102_00'), cells=['...'] * 3, heights=[[0] * 3] * 3)
    out, _ = make_zone.made_blocked([dict(cell=[1, 1], what='rock')], zone, Pieces(), print)
    assert asked and [r['model'] for r in out] == ['pieces/b.glb']


def test_a_cave_course_s_crest_wears_the_top_s_own_rim(tmp_path):
    """The donor's foot material up to the seam, the upper one above it with the rim at the crest: the piece's rim layer is the upper one's."""
    names = ('cliff_grd002', 'cliff_grd004')
    slots = ('CliffTex01', 'GroundTex01', 'BorderTex')
    pictures = [n + '_' + s for n in names for s in slots]
    materials = [dict(name=n, shader='FieldCliffShader01', maps=[(s, 3 * i + k) for k, s in enumerate(slots)], switches={}, values={}, colors={})
                 for i, n in enumerate(names)]
    settings = [dict(name=n, shader='FieldCliffShader01', switches={}, values={}, colors={}, render={},
                     maps=[dict(slot=s, picture=n + '_' + s, sampler={}) for s in slots]) for n in names]
    rows = [dict(up=u, back=u * 0.5, up_value=u, fringe=(1.0, 0.5) if u >= 0.9 else None, colour=(255, 255, 255, 255), material=m)
            for u, m in ((0.0, 0), (0.37, 0), (0.9, 1), (1.0, 1))]
    zone = dict(zone='z', kind='cave', cells=['######', '#....#', '######'])
    shapes = make_zone.made_ground.faces(zone, {'r': 1.0}, lambda role: 'cave')
    wear = {'course_cave': (None, {'whole': dict(high=1.0, rows=rows, material=0, rate=1.0, donor='d')}, 1.0)}
    model = make_zone.made_ground.model_of({'course_cave': shapes['course_cave']}, wear, dict(textures=pictures, materials=materials))
    tex = folder(tmp_path / 'tex', **{p: (90, 90, 90, 255) for p in pictures})
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (-9, -9, 30, 30)})[0])
    drawn = {j['materials'][p['material']]['name'] for mesh in j['meshes'] for p in mesh['primitives']}
    assert any(n.startswith('edge_cliff_grd004') for n in drawn) and not any(n.startswith('edge_cliff_grd002') for n in drawn), drawn


def test_a_thing_made_by_rule_is_held_by_the_cells_it_takes(tmp_path):
    # A part cut from Let's Go says its own size; a thing made by rule says none, and asking it stopped the whole place.
    class Rows(make_zone.Pieces):
        def worn_rule(self, kind, zone, material, length=1):
            return 'spike', set(), 0, True
    solid = {}
    rows, _, _ = make_zone.furnished(dict(zone='icefall_cave_1f', width=30, height=30, cells=['#' * 30] * 30), Rows('', str(tmp_path), str(tmp_path)), print, solid)
    assert rows and solid == {i: (1, 1) for i in range(len(rows))}


def test_a_room_holding_one_of_every_kind_of_thing_is_made_to_its_end(tmp_path, monkeypatch):
    """A made-up added room with a part cut from Let's Go, every thing we make by rule, a thing in a donor's material, a wall thing, a
    sunk one, and what a layer asks to stand: the whole maker runs over it with no place refused."""
    model, settings, _ = made_up()
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings), folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    plain = make_zone.plain_dress
    monkeypatch.setattr(make_zone, 'kind_dress', lambda *how: None)

    class Parts(make_zone.Pieces):
        def part(self, zone, word, one=False):
            uri = plain(self.world)[0]['wall']
            self.low[uri], self.size[uri] = 0.0, (1.0, 1.0)
            return uri, set(), 0, False

        def worn_rule(self, kind, zone, material, length=1):
            return plain(self.world)[0]['wall'], set(), 0, True

    monkeypatch.setattr(make_zone, 'Pieces', Parts)
    kinds = sorted({row['rule'] for rows in json.load(open(make_zone.DRESS, encoding='utf-8'))['furnished'].values() if isinstance(rows, list) for row in rows if 'rule' in row and 'of' not in row})      # ('of': in a donor's material, below)
    rows = [dict(cells=[1 + 2 * i, 1, 1, 1], rule=kind) for i, kind in enumerate(kinds)]
    rows += [dict(cells=[1, 3, 1, 1], rule='pillar', of=['donor', 'stone']), dict(cells=[3, 3, 2, 1], **{'from': 'donor', 'part': 'desk'}),
             dict(cells=[6, 3, 1, 1], wall=True, **{'from': 'donor', 'part': 'map'}), dict(cells=[8, 3, 1, 1], sunk=True, **{'from': 'donor', 'part': 'stair'})]
    width = max(30, 2 * len(kinds) + 4)
    cells = ['#' * width if z in (0, 1, 3) else '.' * width for z in range(8)]
    (tmp_path / 'dress.json').write_text(json.dumps(dict(json.load(open(make_zone.DRESS, encoding='utf-8')), furnished=dict(a_room=rows))))
    monkeypatch.setattr(make_zone, 'DRESS', str(tmp_path / 'dress.json'))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    (world / 'layers').mkdir()
    zone = dict(zone='a_room', kind='room', tileset='t', origin=[0, 0], width=width, height=8, cells=cells, heights=[[0] * width for _ in range(8)],
                doors=[dict(id='d', cells=[[2, 7]])])
    (world / 'zones' / 'a_room.json').write_text(json.dumps(zone))
    layer = dict(cells={'npc:1': [4, 5], 'item:2': [6, 5], 'sign:7,2': [7, 1]}, stands=[[9, 5]], pc=dict(cell=[11, 1]), healer=[13, 1],
                 blocked=[dict(cell=[7, 1], what='sign'), dict(cell=[14, 5], what='tree')], grass=[[16, 5]], doors_made=[dict(cell=[2, 7], to='out')],
                 acts=[dict(cell=[18, 1], behavior=sorted(make_zone.made_furniture.SIGNS)[0])])
    (world / 'layers' / 'a_room.json').write_text(json.dumps(layer))
    said = []
    make_zone.make_world('no romfs', str(world), str(tmp_path), log=said.append, only=['a_room'])
    assert not [line for line in said if 'refused' in line], said
    assert (world / 'models' / 'a_room.json').is_file(), said


def test_every_thing_made_by_rule_has_a_colour():
    """Every form `made_gates.parts` can shape comes out of made_gates.own in colours of ours, whether or not a row gives it a donor's."""
    import inspect
    said = inspect.getsource(made_gates.parts)
    kinds = {kind for line in re.findall(r'kind (?:==|in) \(?([^)\n:]+)', said) for kind in re.findall(r"'(\w+)'", line)}
    assert {'ice_spike', 'pillar', 'rug', 'statue', 'dress_wall', 'kerb'} <= kinds
    bare = {kind: sorted({name for name, _ in made_gates.parts(kind, 1)} - set(made_gates.OWN) - {'hole_soft', 'mark_face', 'way_shade'}) for kind in kinds | set(made_gates.KINDS)}
    assert not {kind: names for kind, names in bare.items() if names}


def test_a_rows_condition_is_said_on_a_placed_things_spot():
    from world import spots
    row = lambda mark: dict(at=(150.0, 0.0, 150.0), yaw=0.0, scale=(1, 1, 1), strings=['a/cover.gfbmdl'], size=None, mark=mark)
    made = spots.spots('A', {2: [row(0x79bd8028d246642b), row(spots.NONE), row(None)]}, (0, 0), 4, 4)
    assert [s.get('conditioned') for s in made] == [True, None, None]


def test_a_model_fades_away_when_its_own_clip_ends_with_no_alpha(tmp_path, monkeypatch):
    anm = tmp_path / 'bin' / 'field' / 'model' / 'anm'
    anm.mkdir(parents=True)
    for name in ('cover', 'glow', 'ball_s'):
        (anm / (name + '.gfbanm')).write_bytes(name.encode())
    keys = {'cover': [[0, 1.0], [5, 0.0]], 'glow': [[0, 0.0], [5, 1.0]], 'ball_s': [[0, 1.0], [5, 0.0]]}
    monkeypatch.setattr(make_zone.material_anim, 'decode', lambda data: dict(materials=dict(m=dict(OnGameAlpha=dict(keys=keys[data.decode()])))))
    assert [make_zone.fades_away(str(tmp_path), n + '.gfbmdl') for n in ('cover', 'glow', 'ball', 'gone')] == [True, False, False, False]


def test_a_cover_over_walked_cells_stands_lifted_and_one_over_walls_stays(tmp_path, monkeypatch):
    # Viridian Gym's darkness covers: Let's Go fades them away once its own condition holds; FireRed lets the player walk under them.
    monkeypatch.setattr(make_zone, 'fades_away', lambda romfs, name: name == 'cover.gfbmdl')
    monkeypatch.setattr(make_zone, 'made_triangles', lambda data, at=(0, 0, 0), turn=0, scale=(1, 1, 1): [
        ('s', [(at[0], 0, at[2]), (at[0] + 2.8, 0, at[2]), (at[0], 3.2, at[2] - 4.5)])])

    class Pieces:
        romfs, world = 'r', str(tmp_path)

        def piece(self, name, parts=None, opens=False):
            return 'pieces/p.glb', set(), 0

    (tmp_path / 'pieces').mkdir()
    (tmp_path / 'pieces' / 'p.glb').write_bytes(b'')
    cells = ['..##....'] * 6 + ['########'] * 6
    spot = lambda n, x, z, model='cover.gfbmdl', conditioned=True: dict(id='A:object:%d' % n, kind='object', cell=[x, z], at=[x + 0.1, 0.12, z], model=model,
                                                                        **({'conditioned': True} if conditioned else {}))
    zone = dict(zone='A', cells=cells, spots=[spot(0, 0, 5), spot(1, 4, 11), spot(2, 0, 5, conditioned=False), spot(3, 0, 5, model='desk.gfbmdl'),
                                              spot(4, 0, 5)])
    said = []
    rows, _ = make_zone.place(zone, Pieces(), said.append, shut={'A:object:4': [[0, 4]]})
    assert [r['at'] for r in rows] == [[4.1, 0.12, 11], [0.1, 0.12, 5], [0.1, 0.12, 5], [0.1, 0.12, 5]]
    assert rows[-1]['gate'] == [[0, 4]]        # a shut way FireRed's own script holds keeps its cover
    assert [line for line in said if 'lifted' in line] == ['world: A: cover.gfbmdl stands lifted (A:object:0)']


def _quad(material, x0, z0, x1, z1, y):
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)
    return [(material, [a, b, c], None), (material, [a, c, d], None)]


def test_a_town_whose_floor_names_no_sea_takes_its_water_from_the_sheet_it_draws():
    # Cinnabar Island and Fuchsia had no water cell at all: nothing to surf or fish in
    zone = dict(zone='town009', kind='town', width=5, height=3, joins=[], floor_kinds={'a': 'ground'},
                cells=['#####', '##..#', '.....'], floor=['aaaaa'] * 3, heights=[[0] * 5 for _ in range(3)])
    model = dict(materials=[dict(shader='FieldWaterShader'), dict(shader='FieldGroundShader')])
    faces = (_quad(0, 0, 1, 2, 2, 0.47) +          # a pond beside the walk, its bed under it
             _quad(1, 0, 1, 2, 2, 0.0) +
             _quad(1, 0, 3, 5, 4, -0.2) +          # past the box: a row of beach, then two of sea
             _quad(0, 0, 3, 5, 6, -0.5))
    out = make_zone.drawn_water(zone, faces, model)
    assert out['cells'] == ['#####', '~~..#', '.....', '.....', '~~~~~', '~~~~~']
    assert out['height'] == 6
    assert out['heights'][1][0] == 47 and out['heights'][3] == [-20] * 5 and out['heights'][5] == [-50] * 5
    assert out['floor_kinds']['b'] == 'sea' and out['floor'][4] == 'bbbbb' and out['floor'][3] == 'aaaaa'
    # a town that has water of its own, a route, and a side with a way out are left as they are
    assert make_zone.drawn_water(out, faces, model) == out
    assert make_zone.drawn_water(dict(zone, kind='route'), faces, model) == dict(zone, kind='route')
    south = dict(zone, joins=[dict(to='road019', side='south', offset=[0, 3])])
    assert make_zone.drawn_water(south, faces, model)['height'] == 3


def test_nothing_is_drawn_on_the_water_shut_behind_the_rocks():
    zone = dict(zone='road020', kind='route', cells=['~' * 4] * 2)
    out, files = make_zone.made_blocked([dict(cell=[x, 1], what='water behind the rocks') for x in range(4)], zone, None, print)
    assert not out and not files


def test_every_sea_cell_the_layers_shut_with_rock_has_a_sea_rock_drawn_on_it():
    """A cave's only way is kept by rocks in open water (layers/parted.py): a player sees each, never a wall of nothing. A whole rock each:
    the sea rock's side pieces have no back and no top and lay on the water as torn grey shells (One Island's harbour)."""
    cells = [(1, 1), (2, 2), (3, 3), (3, 4), (3, 5), (6, 1), (7, 1), (8, 1), (10, 4)]      # a slant, a column, a run, one alone

    class Pieces:
        made = {('dress', 'town'): ({'edges': {'w': {'model': 'pieces/side.glb', 'length': 2}}}, set())}
        low = {}

        def sea_rock(self, zone, material):
            return 'pieces/sea.glb', {'pictures/stone.ktx2'}, 2.0, -1.2

    zone = dict(zone='road020', kind='route', cells=['~' * 12] * 7)
    out, files = make_zone.made_blocked([dict(cell=list(c), what='rock') for c in cells], zone, Pieces(), print)
    assert {r['model'] for r in out} == {'pieces/sea.glb'} and 'pictures/stone.ktx2' in files
    assert sorted((int(r['at'][0]), int(r['at'][2])) for r in out) == sorted(cells)


def test_a_tree_row_on_paving_is_the_city_s_own_fence_and_on_grass_stays_a_tree():
    class Pieces:
        made, low = {('dress', 'town'): (dict(wall='tree', edges=dict(f=dict(model='rail', length=1, top=0))), set())}, {}

        def piece(self, *a, **k):
            return None
    zone = dict(zone='z', kind='town', cells=['....'], floor=['aabb'], floor_kinds={'a': 'tile', 'b': 'grass'})
    made, _ = make_zone.made_blocked([dict(cell=[0, 0], what='tree'), dict(cell=[3, 0], what='tree')], zone, Pieces(), print)
    assert sorted(p['model'] for p in made) == ['rail', 'tree']


def test_the_sea_under_a_harbour_hall_is_water_for_its_sheet_too():
    """One Island: the ground under the hall was sunk as sea but the sheet was made from cells that still called it land: green strips of
    sunk lawn round the hull."""
    cells = ['~~~~...~~~~', '~~~~.#.~~~~', '~~~~###~~~~', '~~~~~~~~~~~']
    zone = dict(zone='isle', kind='town', cells=cells, doors=[dict(cells=[[5, 0]], to='isle_harbor', dir='south')],
                heights=[[100] * 11 if z == 0 else [0] * 11 for z in range(4)])
    wet = make_zone.halls_wet(zone)
    assert wet['cells'] == ['~~~~...~~~~', '~~~~.~.~~~~', '~~~~~~~~~~~', '~~~~~~~~~~~']
    assert zone['cells'] == cells and make_zone.halls_wet(dict(zone, doors=[])) == dict(zone, doors=[])


def test_the_sea_under_a_harbour_hall_reaches_into_the_next_place_south():
    """One Island's ferry house stands two cells past the town's edge, and Treasure Beach's rocks came up through its deck."""
    town = dict(zone='isle', kind='town', width=9, height=3, cells=['~~~~.~~~~', '~~~~.~~~~', '~~~~###~~'],
                doors=[dict(cells=[[4, 1]], to='isle_harbor', dir='south')], joins=[dict(to='beach', side='south', offset=[0, 3])])
    beach = dict(zone='beach', kind='route', width=9, height=4, cells=['~~~~###~~'] * 4, walls=['    www  '] * 4, searocks=[[4, 0], [8, 0]], joins=[])
    zones = dict(isle=town, beach=beach)
    make_zone.hall_over(zones)
    under = {tuple(c) for c in zones['beach']['hall_over']}
    assert under == {(x, z) for x in range(3, 8) for z in range(0, 3)}, under
    assert under <= make_zone.harbour_feet(zones['beach'])
    # the hall's own cells in both places are a deck at the door's height (0 where no place says heights)
    assert zones['isle']['hall_deck'] == [[x, 2, 0] for x in (4, 5, 6)]
    assert sorted(map(tuple, zones['beach']['hall_deck'])) == [(x, z, 0) for x in (4, 5, 6) for z in (0, 1, 2)]

    class Pieces:
        def sea_rock(self, zone, material):
            return 'pieces/sea.glb', set(), 2.0, -1.2

    rows, _ = make_zone.sea_rocks(zones['beach'], dict(edges=dict(w={})), Pieces(), print)
    assert [(int(r['at'][0]), int(r['at'][2])) for r in rows] == [(8, 0)]
    assert make_zone.made_blocked([dict(cell=[4, 1], what='rock')], zones['beach'], Pieces(), print) == ([], set())


def test_a_shut_cell_of_a_place_of_let_s_go_s_wears_that_place_s_own_wall(monkeypatch):
    """Seafoam's cubes wore Mt. Moon's wall and the S.S. Anne's pier Oak's lab's (BUG-5e1a7b72, BUG-3a6e2412): a set of a place the block
    does not stand in."""
    class Pieces:
        world = work = romfs = None
        made = {('dress', k): (dict(wall='pieces/%s.glb' % k), set()) for k in ('cave', 'room', 'town')}

        def worn_rule(self, kind, zone, material, length=1):
            return 'pieces/%s-%s.glb' % (zone, material), {'a.png'}, 1.0, False

        def piece(self, what):
            return None
    models = dict(seafoam={'tenjo_01': 900, 'cliff001_own': 500, 'cliff002_own': 200}, pier={'bm_combg': 900, 'tile_own': 30, 'sea_own': 10},
                  house={'floor_own': 900, 'wall01_own': 100})
    models['gym'] = {'seat_own': 900, 'parts_own': 100}
    monkeypatch.setattr(make_zone, 'material_faces', lambda world, name: models.get(name, {}))
    monkeypatch.setattr(make_zone, 'upright_faces', lambda world, name: {'gym': {'seat_own': 80.0, 'parts_own': 160.0}}.get(name, {}))
    wanted = dict(seafoam=('cave', 'cliff001_own'), pier=('room', 'tile_own'), house=('room', 'wall01_own'), gym=('room', 'parts_own'))
    for name, (kind, material) in wanted.items():
        for source in (dict(pack='p'), dict(room='r/r_00')):
            zone = dict(zone=name, kind=kind, cells=['.....', '..#..', '.....'], source=source)
            # (a cave's WALL and ROCK rows are Let's Go's own boulders, design 12-25, D-1891, and Cerulean Cave's nine boxes of 12-26: what
            # still takes a block there wears the place's own)
            rows, files = make_zone.made_blocked([dict(cell=[2, 1], what='made_rock' if kind == 'cave' else 'wall')], zone, Pieces(), print)
            assert [r['model'] for r in rows] == ['pieces/%s-%s.glb' % (name, material)] and 'a.png' in files, name
    made = dict(zone='path', kind='route', cells=['.....', '..#..', '.....'])
    rows, _ = make_zone.made_blocked([dict(cell=[2, 1], what='wall')], made, Pieces(), print)
    assert [r['model'] for r in rows] == ['pieces/town.glb'], 'in the open the town is hedged: no cave wall'
    Pieces.made[('dress', 'cave_seafoam')] = (dict(wall='pieces/ice.glb'), set())
    made = dict(zone='icefall_cave_b1f', kind='cave', tileset='seafoam_islands', cells=['.....', '..#..', '.....'])
    rows, _ = make_zone.made_blocked([dict(cell=[2, 1], what='wall')], made, Pieces(), print)
    assert [r['model'] for r in rows] == ['pieces/ice.glb'], "a made cave wears the nearest kind by FireRed's tileset"


@pytest.mark.skipif(not os.environ.get('FIRERED_MADE_WORLD'), reason='FIRERED_MADE_WORLD names no made world')
def test_no_made_place_falls_to_a_set_nobody_named():
    """Over every place of a made world: a place of Let's Go's has a material of its own; a room made for FireRed's is never given the
    plain room's (Oak's lab's) for want of a row."""
    world = os.environ['FIRERED_MADE_WORLD']
    with open(os.path.join(world, 'index.json'), encoding='utf-8') as f:
        names = json.load(f)['zones']
    wrong = []
    for name in names:
        with open(os.path.join(world, 'zones', name + '.json'), encoding='utf-8') as f:
            zone = json.load(f)
        if zone.get('source'):
            if not make_zone.own_material(world, name):
                wrong.append((name, 'no material of its own'))
        elif zone.get('kind') == 'room' and make_zone.dress_kind(zone) == 'room':
            wrong.append((name, 'the plain room'))
    assert not wrong, wrong


def test_a_current_s_sheet_tells_its_own_rate():
    """Seafoam's lowest floor: a sheet whose numbers are not the sea family's carries its rate, by the moment its model's family sheet gives."""
    still = dict(name='sea_com1', values=dict(tex01_U=-1.50875, tex01_V=-1.50875, tex02_U=-1.0058334, tex02_V=-1.0058334, tex03_U=1.0058334, tex03_V=1.0058334))
    stream = dict(name='sea_com2', values=dict(tex01_V=-10.058333, tex02_V=-5.0291667, tex03_V=-9.0525))
    got = make_zone.current_rates([still, stream])
    assert list(got) == ['sea_com2'] and max(abs(a - b) for a, b in zip(got['sea_com2'], (0, -0.25, 0, -0.125, 0, -0.225))) < 0.001
    assert make_zone.current_rates([dict(name='sea_com1', values={})]) == {} and make_zone.current_rates([still]) == {}
    assert make_zone.sister_of(dict(pack='r020d01/r020d0105_1_00')) == dict(pack='r020d01/r020d0105_2_00')
    assert make_zone.sister_of(dict(pack='area09/t006r0301_00')) is None


def test_no_made_room_wears_the_plain_room_s_set_unless_let_s_go_s_own_wall_is_read_for_it():
    """The plain set is Oak's lab's bare mint wall (BUG-147b0868, BUG-29bbbc05). (A lift wears its building's: made_rooms.donor.)"""
    rooms = dict(celadon_prize_room='game_corner', two_island_game_corner='game_corner', route16_gate_1f='generic_building_2',
                 three_island_house1='lab', resort_gorgeous_house='museum', one_island_center='pokemon_center', one_island_harbor='island_harbor',
                 four_island_lorelei_house='safari_zone_building', safari_center_rest_house='safari_zone_building',
                 safari_secret_house='safari_zone_building', seven_island_house_room1='seafoam_islands', rocket_warehouse='silph_co',
                 trainer_tower_lobby='trainer_tower', trainer_tower_1f='trainer_tower')
    for name, tileset in rooms.items():
        assert make_zone.dress_kind(dict(zone=name, kind='room', tileset=tileset)) != 'room', name


def test_a_piece_a_layer_stands_by_our_rule_says_it_is_ours():
    rows = [dict(model='pieces/fir.glb'), dict(model='pieces/wall.glb', dress='wall'), dict(model='pieces/tile.glb', dress=True)]
    assert make_zone.by_our_rule(rows) == [dict(model='pieces/fir.glb', ours=True), rows[1], rows[2]]


def test_a_rock_of_the_sea_s_letter_on_a_lawn_is_a_boulder():
    """Memorial Pillar (BUG-4fde4428): FireRed rocks on the lawn carried the shore's letter and stood as the sea rock's half shells, alone or
    against the lawn's edge."""
    lawn = dict(kind='town', cells=['.....', '##...', '.....', '..#..', '.....'], walls=['     ', 'rw   ', '     ', '  w  ', '     '])
    assert sorted((x, z) for _, x, z, _ in make_zone.boulder_blocks(lawn)) == [(1, 1), (2, 3)]
    shore = dict(kind='town', cells=['.....', '..#~.', '.....'], walls=['     ', '  w  ', '     '])
    assert [(x, z) for _, x, z, _ in make_zone.boulder_blocks(shore)] == [], 'beside water it stays the shore\'s'


def test_a_place_made_anew_drops_the_old_second_dress_s_model(tmp_path):
    """Mt. Ember's two item balls lay under Brilliant Diamond's floor of an earlier make: the model stayed, drawn over the new ground."""
    models = tmp_path / 'models'
    models.mkdir()
    for file in ('mt_ember.glb', 'mt_ember.letsgo.json', 'mt_ember.json', 'mt_ember_summit.glb'):
        (models / file).write_bytes(b'x')
    make_zone.forget_kept(str(tmp_path), 'mt_ember')
    assert sorted(os.listdir(models)) == ['mt_ember.json', 'mt_ember_summit.glb']


def test_a_place_made_anew_drops_the_second_dress_s_old_model(tmp_path):
    """The Tanoby chambers left the second dress, and an updated install drew its old ruin room over the new made ground."""
    models = tmp_path / 'models'
    models.mkdir()
    for file in ('tanoby_key.glb', 'tanoby_key.letsgo.json', 'tanoby_key.json', 'tanoby_key_b.glb'):
        (models / file).write_bytes(b'x')
    make_zone.forget_kept(str(tmp_path), 'tanoby_key')
    assert sorted(os.listdir(models)) == ['tanoby_key.json', 'tanoby_key_b.glb']

def test_a_block_of_our_shape_is_tinted_as_the_faces_it_takes_its_wall_from():
    """BUG-5e1a7b72: Let's Go's cliff is dark by its vertex colours; our cave block had none and stood pale, a flat cube on the ice."""
    def vertex(normal, colour):
        return struct.pack('<6f4B', 0, 0, 0, *normal, *colour)
    data = b''.join([vertex((0, 1, 0), (100, 120, 140, 255))] * 3 + [vertex((1, 0, 0), (40, 70, 110, 255))] * 3)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=7, fmt=8, count=4)]
    source = dict(groups=[dict(mesh=0)], meshes=[dict(attrs=attrs, data=data, polys=[dict(material=0, faces=[0, 1, 2, 3, 4, 5])])])
    top, side = make_zone.face_colours(source, 0)
    assert (top, side) == ((100, 120, 140, 255), (40, 70, 110, 255))
    block = make_zone.made_gates.built('dress_wall', [(0, (-0.5, 0.5, 0, 1.2, -0.5, 0.5), (0, 0, 1, 1))], [], [], colours=(top, side))
    n, cols = make_zone.gf2glb.decode_vertices(block['meshes'][0])
    assert {tuple(cols[7][v]) for v in range(n) if cols[1][v][1] > 0.8} == {top}
    assert {tuple(cols[7][v]) for v in range(n) if cols[1][v][1] < 0.3} == {side}


def test_what_hangs_in_a_room_hangs_on_its_walls_south_face():
    """The Prize Room's poster row: its cells are in the wall, two rows thick there; the thing hung 1.06, inside it."""
    cells = ['#########', '#########', '#.......#']
    assert make_zone.south_face(cells, 4, 1) == 2 and make_zone.south_face(cells, 4, 2) == 2


def test_no_wall_block_stands_in_a_made_room(tmp_path):
    """Every shut cell of a room is drawn by the walls' rule, so none is left for a block and a skirt."""
    model, settings, _ = made_up()
    (tmp_path / 'pieces').mkdir()
    donor = (dict(textures=model['textures'], materials=model['materials']), settings, make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', brick=(90, 60, 40, 255))))
    zone = dict(zone='maze', kind='room', cells=['#######', '#.....#', '#.###.#', '#.###.#', '#.....#', '#######'])
    _, _, walled = make_zone.room_walls(str(tmp_path), zone, dict(room_wall=(donor, 0, 1.0)), zone['cells'])
    assert walled == {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c == '#'}


def test_a_made_wall_s_top_is_capped_with_the_top_edge_of_its_picture_not_its_whole_face():
    """BUG-20759543 (seen wrong 17:07, Hideout B4F): the block's top wore the wall's whole picture, stripe and black skirting."""
    block = make_zone.made_gates.built('dress_wall', [(0, (-2.0, 2.0, 0, 1.2, -0.5, 0.5), (0.0, 0.0, 2.0, 1.0))], [], [])
    n, cols = make_zone.gf2glb.decode_vertices(block['meshes'][0])
    top = [(cols[0][v], cols[3][v]) for v in range(n) if cols[1][v][1] > 0.8]
    assert len(top) == 4 and all(0.0 <= round(uv[1], 4) <= 0.1 for _, uv in top), top      # (its crown: Mansion 2F, 18:04)
    west, east = min(p[0] for p, _ in top), max(p[0] for p, _ in top)
    assert {round(uv[0], 4) for p, uv in top if p[0] == west} == {0.0} and {round(uv[0], 4) for p, uv in top if p[0] == east} == {2.0}
    front = [cols[3][v][1] for v in range(n) if cols[1][v][2] > 0.8]
    assert min(front) == 0.0 and max(front) == 1.0, 'the sides keep the whole picture'


def test_a_block_s_top_takes_the_floor_s_tint_not_the_black_under_the_cliff_s_mask():
    """Seafoam B4F (seen wrong 16:27): the block's material draws its own tops black, its sides (41,72,107); the floor is (126,151,167). The
    ceiling has more corners than either and is no floor."""
    def vertex(normal, colour):
        return struct.pack('<6f4B', 0, 0, 0, *normal, *colour)
    groups = (((0, 1, 0), (0, 0, 0, 255), 6, 0), ((1, 0, 0), (41, 72, 107, 255), 3, 0), ((0, 1, 0), (126, 151, 167, 255), 9, 1),
              ((0, 1, 0), (65, 104, 153, 255), 30, 2))
    data, polys, at = b'', [], 0
    for normal, colour, n, material in groups:
        data += vertex(normal, colour) * n
        polys.append(dict(material=material, faces=list(range(at, at + n))))
        at += n
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=7, fmt=8, count=4)]
    source = dict(materials=[dict(name='cliff001_01_grd002_01'), dict(name='cliff001_01_grd004_02'), dict(name='tenjo_01')],
                  groups=[dict(mesh=0)], meshes=[dict(attrs=attrs, data=data, polys=polys)])
    assert make_zone.face_colours(source, 0) == ((126, 151, 167, 255), (41, 72, 107, 255))


def test_a_room_s_glass_stands_before_its_wall_as_its_other_things_do():
    """BUG-893e1a13, Lavender house 2: the glass shelf is a part of the room's `_trans` model, and the town map was hung into it."""
    model = dict(groups=[dict(bone=0, mesh=0)], bones=[dict(part(), name='room_trans')], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
    assert len(list(make_zone.furniture_faces(model, [0, 0]))) == 1


def test_a_sign_s_cell_that_a_quiz_desk_or_let_s_go_s_own_thing_shuts_is_no_signboard(tmp_path):
    """Cinnabar's quiz machines are signs to FireRed: each stood as a town's signboard, and no desk was made."""
    layer = dict(cells={'sign:22,10': [1, 1], 'sign:23,10': [2, 1], 'sign:3,1': [4, 1], 'sign:9,9': [5, 1]},
                 blocked=[dict(cell=[1, 1], what=make_zone.QUIZ_DESK_ROW), dict(cell=[2, 1], what=make_zone.QUIZ_DESK_ROW),
                          dict(cell=[4, 1], what=make_zone.THEIRS), dict(cell=[5, 1], what='tree')])
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(layer))
    asked = make_zone.asked_of(str(tmp_path), 'z')
    assert [a['cell'] for what, a in asked if what == 'act'] == [[5, 1]], asked
    assert [a['cell'] for what, a in asked if what == 'blocked'] == [[1, 1], [2, 1], [4, 1]], asked


def test_a_white_boulder_s_picture_is_paler_than_the_floor_it_stands_on(tmp_path, monkeypatch):
    """BUG-5e1a7c4c: FireRed's white rock is 1.125 times its floor; ours wore Pewter's cliff with no gain, 0.69 of it."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    named = table['kinds']['cave_navel']['lone']['skin']
    assert named == table['kinds']['cave_seafoam']['stone']['skin']
    (tmp_path / 'world/zones').mkdir(parents=True)
    (tmp_path / 'world/zones/town003.json').write_text(json.dumps(dict(source=dict(pack='a/town003'))))
    donor = folder(tmp_path / 'pewter', cliff01_01_area03=(114, 117, 122, 255), rock01_02_area03=(113, 113, 113, 255))
    over = [name for row in table['skins'][named] for name in row['over']]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (None, None, donor))
    light = lambda c: 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]

    def painted(skin, where):
        cave = folder(tmp_path / where, **{name: (10, 20, 60, 255) for name in over + ['cliff001_01_t004d01']})
        make_zone.skinned('romfs', str(tmp_path / 'world'), str(tmp_path), cave, skin)
        return lambda name: make_zone.Image.open(os.path.join(cave, name + '.png')).getpixel((0, 0))
    at = painted(named, 'white')
    ground = [light(at(n)) for n in over if not n.startswith('cliff')]
    for n in (1, 2, 3, 4):
        rock = light(at('cliff002_%02d_t004d01' % n))
        assert rock >= 217.7 and rock >= 1.125 * max(ground), (n, rock, max(ground))
    at = painted('pale', 'grey')      # the slate boulders and the walls
    assert at('cliff002_03_t004d01') == (114, 117, 122, 255) and at('cliff001_01_t004d01') == (176, 176, 167, 255)
    # every place that names a skin for a boulder is of tiles FireRed draws pale: Navel Rock's, and Rock Tunnel's in Altering Cave
    for kind, dress in table['kinds'].items():
        if dress.get('lone', {}).get('skin') in ('white', 'pale'):
            assert kind == table['cave_sets']['navel_rock']
        if dress.get('stone', {}).get('skin') in ('white', 'pale'):
            assert dress['stone']['sets'] == (['rock_tunnel'] if kind == 'cave' else ['navel_rock'])      # and Altering Cave's, pale too


def test_a_boulder_on_firered_s_slate_keeps_its_grey_and_every_other_goes_white():
    """BUG-5e1a7c4c: Navel Rock's base is slate and its heaps are dark in FireRed."""
    asked = []

    class Pieces:
        low = {}

        def boulder(self, zone, which, skin=None, small=False):
            asked.append(skin)
            return 'pieces/%s.glb' % skin, [], 1.0, False

        def by_rule(self, kind):
            return kind, [], 0, True

        def triangles(self, uri):
            return [[(-0.4, 0.0, -0.4), (0.4, 1.2, 0.0), (-0.4, 0.0, 0.4)]]

    cells = ['#######', '#.....#', '#.#.#.#', '#.....#', '#######']
    zone = dict(zone='navel_rock_base', kind='cave', tileset='navel_rock', cells=cells, slate=[[2, 2]])
    rows, _, _ = make_zone.mounds(zone, 'cave_navel', Pieces(), lambda line: None)
    worn = {(int(r['at'][0]), int(r['at'][2])): r['model'] for r in rows}
    assert worn == {(2, 2): 'pieces/pale.glb', (4, 2): 'pieces/white.glb'}, worn
    deep = ['#' * 12] * 10 + ['.' * 12]
    zone = dict(zone='navel_rock_base', kind='cave', tileset='navel_rock', cells=deep, width=12, height=11)
    rows, _ = make_zone.top_rocks(zone, 'cave_navel', Pieces(), {}, set())
    cells = [(int(r['at'][0]), int(r['at'][2])) for r in rows]
    assert len(cells) >= 2
    zone['slate'] = [list(cells[0])]
    rows, _ = make_zone.top_rocks(zone, 'cave_navel', Pieces(), {}, set())
    assert [r['model'] for r in rows][:2] == ['pieces/pale.glb', 'pieces/white.glb'], rows[:2]


def test_navel_rock_wears_the_cave_s_pieces_under_a_grey_stone_s_picture(tmp_path, monkeypatch):
    """FireRed's Navel Rock is pale stone; Cerulean Cave's dress is dark blue with a mossy floor. The shapes stay, the pictures are changed."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    kind, cerulean = table['kinds']['cave_navel'], table['kinds']['cave_cerulean']
    assert kind['skin'] == kind['rock']['skin'] == kind['lone']['slate'] == 'pale' and kind['lone']['skin'] == 'white'
    assert {k: v for k, v in kind['rock'].items() if k not in ('skin', 'slate')} == cerulean['rock']
    for d in ('world/zones', 'cave', 'grey'):
        (tmp_path / d).mkdir(parents=True)
    (tmp_path / 'world/zones/town003.json').write_text(json.dumps(dict(source=dict(pack='a/town003'))))
    make_zone.Image.new('RGBA', (2, 2), (100, 110, 120, 255)).save(tmp_path / 'grey/rock01_02_area03.png')
    for name in ('cliff001_01_t004d01', 'grass001_t004d01', 'kept'):
        make_zone.Image.new('RGBA', (2, 2), (10, 20, 60, 255)).save(tmp_path / ('cave/%s.png' % name))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (None, None, str(tmp_path / 'grey')))
    make_zone.skinned('romfs', str(tmp_path / 'world'), str(tmp_path), str(tmp_path / 'cave'), 'pale')
    at = lambda name: make_zone.Image.open(tmp_path / ('cave/%s.png' % name)).getpixel((0, 0))
    assert at('grass001_t004d01') == (150, 165, 180, 255)
    assert at('cliff001_01_t004d01') == (10, 20, 60, 255), 'the world has no picture for the cliff here: it stays'
    assert at('kept') == (10, 20, 60, 255)


def test_grass_on_a_mountain_lies_on_let_s_go_s_lawn_and_stands_its_tufts(monkeypatch):
    """Mt. Ember: FireRed's grass cells wore the mountain dress's floor (grey cave stone); then, on the reading that they are grass on bare stone,
    the place's brown ground, and the tufts stood on bare earth. FireRed's own tiles draw them as green lawn (only its paths are bare): they wear
    the routes' lawn."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    entry = table['kinds']['mountain']
    assert entry['tuft']['from'] == 'road003'
    assert entry['lawn'] == dict(zip(('from', 'material'), (table['kinds']['route']['from'], table['kinds']['route']['floor'])))
    lawn = dict(materials=[dict(name='grass01_com_soil01_com')])
    monkeypatch.setattr(make_zone, 'edge_source', lambda r, w, k, asked: (lawn, 'settings', 'textures') if asked.get('material') == entry['lawn']['material'] else None)
    monkeypatch.setattr(make_zone, 'kind_ground', lambda *a: [('brown', {'rock': (3, None, 1.0)})])
    monkeypatch.setattr(make_zone, 'material_of', lambda model, name: 0 if model is lawn and name == entry['lawn']['material'] else None)
    monkeypatch.setattr(make_zone, 'worn_of', lambda world, model, settings, texdir, found: ('green', 7, 0.5))
    monkeypatch.setattr(make_zone, 'let_go', lambda source: None)
    monkeypatch.setattr(make_zone.made_land, 'sample', lambda model, wanted: ('uv', 'rows'))
    worn = make_zone.ground_wear('romfs', 'world', 'work', entry, dict(edges={}))
    assert [(d, w['grass']) for d, w in worn if 'grass' in w] == [('green', (7, 'rows', 0.5))]
    zone = dict(zone='isle', kind='route', cells=['.....'], floor=['rgggr'], floor_kinds={'g': 'grass', 'r': 'rock'})
    out = make_zone.dressed(zone, dict(floor={'ground': 'g'}, wall='w', tuft=('t', 0.01)), ground=False)
    assert sorted(int(r['at'][0]) for r in out if r['model'] == 't') == [1, 1, 2, 2, 3, 3]


def test_a_wall_of_ours_wears_what_stands_upright_beside_it_at_wall_height(monkeypatch, tmp_path):
    """BUG-20759543, seen wrong 18:04: Mansion 2F took the room's commonest wall picture, Seafoam B1F the cliff's flat ground by its name,
    the condo's roof the grass cliff far below."""
    import numpy as np
    (tmp_path / 'models').mkdir()
    (tmp_path / 'models' / 'z.glb').write_bytes(b'')
    def upright(x, y0, y1, n=1):
        return np.array([[(x, y0, 2.0), (x + 1, y0, 2.0), (x + 1, y1, 2.0)]] * n, float)
    flat = np.array([[(0, 1.0, 0), (9, 1.0, 0), (9, 1.0, 9)]], float)
    parts = [('cliff_ground', flat), ('cliff_far', upright(40, 0, 1, 9)), ('cliff_low', upright(3, -3, -1, 9)), ('rooftop01', upright(3, 0, 1, 2)), ('lamp', upright(3, 0, 1))]
    monkeypatch.setattr(make_zone.unseen, 'parts', lambda path: parts)
    assert make_zone.beside_material(str(tmp_path), 'z', [(3, 1), (4, 1)], 0.0) == 'rooftop01'
    assert make_zone.beside_material(str(tmp_path), 'z', [(20, 1)], 0.0) is None, 'nothing beside it: the old choice'


def test_the_tower_s_floor_is_a_floor_and_the_counters_are_let_s_go_s():
    """The tower's floor wore a strip of the gym's trim and read as a flight of steps; four rest houses and the Prize Room's ends
    were bare plain blocks."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    assert table['kinds']['room_gym']['floor'] == 'floor01_01_t009gym'
    # the Game Corner's long counters were pressed to a fifth: the Mart's own stand in lengths (test_furnished_sizes.py)
    # (a rest house's counter is made_rooms' own since its counter cells are read one by one: no row)
    for room, counters in (('celadon_prize_room', 5),):
        rows = table['furnished'][room]
        assert not [r for r in rows if r.get('rule') == 'counter'], room
        assert sum(r.get('part') == 'counter_01' for r in rows) == counters, room


def test_the_secret_house_s_computers_stand_on_desks():
    """FireRed draws desks under them; the computer's piece alone begins at the height of a desk top and hung in the air."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        rows = json.load(f)['furnished']['safari_secret_house']
    cells = lambda part: [r['cells'] for r in rows if r.get('part') == part]
    assert cells('pc01_') and cells('bm_desk02_1') == cells('pc01_')



def test_a_room_s_light_on_the_floor_ends_where_its_floor_ends(monkeypatch):
    """The Mansion's window light reached past the front wall and lay over the dark outside; a wall's own light stays."""
    monkeypatch.setattr(make_zone, 'is_light_patch', lambda path: path.endswith('beam.png'))
    u = make_zone.UNITS
    corners = [(0, 0, 2), (2, 0, 2), (2, 0, 5), (0, 0, 5), (0, 0, 5), (2, 0, 5), (2, 2, 5), (0, 2, 5)]
    data = b''.join(struct.pack('<3f', x * u, y * u, z * u) for x, y, z in corners)
    mesh = dict(attrs=[dict(type=0, fmt=0, count=3)], data=data,
                polys=[dict(material=0, faces=[0, 1, 2, 0, 2, 3]), dict(material=0, faces=[4, 5, 6, 4, 6, 7])])
    model = dict(bones=[made_gates.BONE], meshes=[mesh], groups=[dict(bone=0, mesh=0)],
                 materials=[dict(name='light01', shader='FieldObjectShader')])
    settings = [dict(values={'BlendMode': 5}, maps=[dict(slot='Texture01', picture='beam')])]
    out = make_zone.lights_ended(model, settings, 'pictures', {0: 4, 1: 5})      # a door's carpet: that column's floor goes on
    reach = lambda poly, m: max(make_zone.gf2glb.decoded(m)[1][0][v][2] / u for v in poly['faces'])
    drawn = [(p, out['meshes'][g['mesh']]) for g in out['groups'] for p in out['meshes'][g['mesh']]['polys']]
    west = lambda p, m: min(make_zone.gf2glb.decoded(m)[1][0][v][0] / u for v in p['faces'])
    assert {(west(p, m), reach(p, m)) for p, m in drawn if max(make_zone.gf2glb.decoded(m)[1][0][v][1] for v in p['faces']) == 0} == {(0.0, 4.0), (1.0, 5.0)}
    assert max(reach(p, m) for p, m in drawn) == 5.0
    assert make_zone.lights_ended(model, settings, 'pictures', {0: 6, 1: 6}) is model



def test_a_ferry_house_finds_the_water_past_the_pier_s_end_cells_and_hides_no_more_than_shins():
    """One Island's hall has walked cells beside it, not water: it stood a pier's step high, and its red roof covered RED on the pier."""
    cells = ['~~~~~...~~~~~'] * 4 + ['~~~~.###.~~~~'] + ['~~~~~~~~~~~~~'] * 6
    heights = [[31 if c in '.#' else 0 for c in row] for row in cells]
    zone = dict(zone='isle', kind='town', width=13, height=11, cells=cells, heights=heights, doors=[dict(id='isle:door:0', cells=[[6, 3]], to='isle_harbor', dir='south')])

    class Houses:
        def building(self, source, to, *cut):
            return 'pieces/house.glb', set(), (-2.0, -3.0, 3.0, 1.0), 0.0, None

        def piece(self, *a, **k):
            return None
    rows, _, _ = make_zone.buildings(zone, {'isle': zone, 'isle_harbor': dict(kind='room')}, Houses())
    assert rows[0]['at'][1] == round(-make_zone.FERRY_SINK * rows[0]['scale'][1], 4), 'from the sea (0)'
    # Let's Go's house is 4.2 high and its north side at the door: from a pier cell 0.31 up, looking 32 degrees down, its ridge a cell
    # and more south stays under the knee
    ridge = rows[0]['at'][1] + 4.2 * rows[0]['scale'][1]
    assert ridge <= 0.31 + 0.5 + 0.625 * 1.3


def test_no_stand_is_made_for_a_thing_that_lies_on_the_room_s_own_table(tmp_path, monkeypatch):
    """Oak's lab: the layers shut the cell a ball is drawn in; Let's Go's table already stands under the ball, so no second one is made."""
    top = [(14.6, 0.52, 11.0), (16.4, 0.52, 11.0), (16.4, 0.52, 12.0), (14.6, 0.52, 12.0)]
    table = [(0, (top[0], top[1], top[2]), ((0, 0), (1, 0), (1, 1))), (0, (top[0], top[2], top[3]), ((0, 0), (1, 1), (0, 1)))]
    monkeypatch.setattr(make_zone, 'triangles', lambda model, origin: table)
    monkeypatch.setattr(make_zone.stand, 'stand', lambda *a: None)
    monkeypatch.setattr(make_zone, 'zone_glb', lambda *a, **k: (b'piece', None))
    monkeypatch.setattr(make_zone, 'worn', lambda data: set())
    (tmp_path / 'layers').mkdir()
    zone = dict(zone='t001r0301', origin=[0, 0], cells=['.' * 20] * 20, heights=[[0] * 20] * 20)

    def made(point):
        (tmp_path / 'layers' / 't001r0301.json').write_text(json.dumps(dict(shown={'npc:5': point})), encoding='utf-8')
        return make_zone.make_things([('stand', [14, 11])], zone, {'materials': []}, None, None, None, str(tmp_path), None)[0]

    assert made([14.85, 0.52, 11.51]) == []
    assert [p['at'] for p in made([14.3, 0.52, 11.51])] == [[14.5, 0.0, 11.5]]      # off the table: the thing still gets one


def test_a_box_of_ours_wears_no_cliff_or_rock_blend(monkeypatch, tmp_path):
    """A cliff's or a rock's look lives in its mesh: on a box it drew one flat tone."""
    import numpy as np
    (tmp_path / 'models').mkdir()
    shaders = {'cliff_a': 'FieldCliffShader02', 'rooftop01': 'FieldObjectShader_room'}
    j = json.dumps({'materials': [{'name': n, 'extras': {'lg': {'shader': s}}} for n, s in shaders.items()]}).encode()
    j += b' ' * (-len(j) % 4)
    (tmp_path / 'models' / 'z.glb').write_bytes(struct.pack('<4sII', b'glTF', 2, 20 + len(j)) + struct.pack('<I4s', len(j), b'JSON') + j)
    wall = lambda n: np.array([[(3, 0, 2.0), (4, 0, 2.0), (4, 1, 2.0)]] * n, float)
    parts = [('cliff_a', wall(9)), ('rooftop01', wall(2))]
    monkeypatch.setattr(make_zone.unseen, 'parts', lambda path: parts)
    assert make_zone.beside_material(str(tmp_path), 'z', [(3, 1), (4, 1)], 0.0) == 'rooftop01'
    del parts[1]
    assert make_zone.beside_material(str(tmp_path), 'z', [(3, 1), (4, 1)], 0.0) is None
    monkeypatch.setattr(make_zone, 'material_faces', lambda world, name: {'cliff_a': 90, 'wall_b': 3, 'rock_c': 80})
    assert make_zone.own_material(str(tmp_path), 'z') == 'wall_b'


def test_a_wall_of_ours_in_a_cave_is_the_cave_s_own_boulders():
    """A box of five flat faces cannot be a cave's rock: each cell takes one of the family's own boulders, the two in turn."""
    class Pieces:
        world, made, low = '', {}, {}

        def worn_rule(self, *a, **k):
            raise AssertionError('no box in a cave')

        def part(self, zone, word, one=False):
            names = {'r020d0101_00_iwa_08_001': ('a.glb', 1.4), 'r020d0101_00_iwa_03_028': ('b.glb', 0.7)}
            uri, wide = names[word]
            return uri, [], wide, False
    zone = dict(zone='r020d0102', kind='cave', source=dict(pack='x'), cells=['......'] * 6, heights=[[0] * 6 for _ in range(6)])
    rows = [dict(cell=[2, z], what='wall') for z in (1, 2, 3, 4)]
    out, _ = make_zone.made_blocked(rows, zone, Pieces(), print)
    assert [(r['model'], r['at'][0], r['at'][2], r['scale'][0], r['turn']) for r in out] == [
        ('b.glb', 2.5, 1.5, 1, 270), ('a.glb', 2.5, 2.5, 0.7143, 0), ('b.glb', 2.5, 3.5, 1, 90), ('a.glb', 2.5, 4.5, 0.7143, 180)]


def test_the_plain_patch_of_a_picture_holds_none_of_the_spot_painted_on_it():
    picture = Image.new('RGB', (64, 64), (80, 180, 170))
    for x in range(64):
        for y in range(64):
            if (x - 20) ** 2 + (y - 20) ** 2 < 100 or (x - 48) ** 2 + (y - 52) ** 2 < 100:
                picture.putpixel((x, y), (90, 215, 150))
    u, v = make_zone.plain_patch(picture, 0.25)
    assert picture.crop((round(u * 64), round(v * 64), round(u * 64) + 16, round(v * 64) + 16)).getcolors() == [(256, (80, 180, 170))]


def test_a_thing_with_nothing_beside_it_to_copy_gets_a_low_stand_of_our_own(tmp_path, monkeypatch):
    """The Ruby's cave and a bare room have no table to make a second of: the stand is a low stone block."""
    monkeypatch.setattr(make_zone, 'triangles', lambda model, origin: [])
    (tmp_path / 'layers').mkdir()
    zone = dict(zone='z', origin=[0, 0], cells=['.' * 5] * 5, heights=[[0] * 5] * 5)

    class Pieces:
        def by_rule(self, kind, length=1):
            assert kind == 'plinth'
            return 'pieces/plinth.glb', set()
    out, files = make_zone.make_things([('stand', [2, 3])], zone, {'materials': []}, None, None, Pieces(), str(tmp_path), print)[:2]
    assert [(p['model'], p['at']) for p in out] == [('pieces/plinth.glb', [2.5, 0.0, 3.5])] and files == {'pieces/plinth.glb'}
    assert [b for _, b in make_zone.made_gates.parts('plinth', 1)][0][3] <= 0.5, 'low: the thing on it is seen'


def test_a_wall_on_a_ledge_s_rim_over_water_is_a_rock_or_nothing_never_a_block(tmp_path):
    """BUG-5e1a7b72: Let's Go's ledge is seen there by its drop; where its own rock stands for the wall, the rock stays."""
    (tmp_path / 'models').mkdir()

    class Pieces:
        world = str(tmp_path)

        def boulder(self, zone, which, skin=None, small=False):
            return ('pieces/rock.glb', set(), 1.0, True) if zone == 'r010d0101' else None

        def part(self, zone, word, one=False):
            return 'pieces/rock.glb', set(), 1.0, True

        def worn_rule(self, *a, **k):
            raise AssertionError('a block: %r' % (a,))

        def piece(self, *a):
            raise AssertionError('a block: %r' % (a,))
        low = {}
    row = [dict(cell=[1, 1], what='wall', rim=True)]
    cave = dict(zone='r010d0101', kind='cave', source=dict(room='x'), cells=['...'] * 3)
    out, _ = make_zone.made_blocked(row, cave, Pieces(), print)
    assert [r['model'] for r in out] == ['pieces/rock.glb'], 'the rock stays'
    out, files = make_zone.made_blocked(row, dict(cave, source={}), Pieces(), print)
    assert out == [] and not files


def test_the_tower_lobby_s_statues_are_let_s_go_s_own():
    """Three plain stone boxes stood where Let's Go has a statue of its own (its room of t011r0501; Silph's holds none): no row lays our box figure."""
    with open(os.path.join(os.path.dirname(__file__), 'dress.json'), encoding='utf-8') as f:
        furnished = json.load(f)['furnished']
    assert not [z for z, rows in furnished.items() if isinstance(rows, list) and any(r.get('rule') == 'statue' for r in rows)]
    # two, on the counter (FireRed's third at (15,9) is a white post: its one design), read from their tiles
    lobby = [r for r in tiled((0x2A8, [(7, 8)]), (0x2AA, [(10, 8)]), (0x2B9, [(15, 9)])) if 'statue' in str(r.get('part'))]
    assert [(r['cells'], r['from']) for r in lobby] == [([7, 8, 2, 1], 't011r0501'), ([10, 8, 2, 1], 't011r0501')]


def test_a_harbour_hall_is_fire_red_s_whole_shut_block_followed_over_the_south_join():
    """One Island: one row of the hall lies in the town and two in Treasure Beach: together 5 by 3, and no rock beside them is the hall's."""
    town = dict(zone='isle', width=9, height=3, cells=['~~~~.~~~~', '~~~~.~~~~', '~~.###.~~'],
                doors=[dict(cells=[[4, 1]], to='isle_harbor', dir='south')], joins=[dict(to='beach', side='south', offset=[0, 3])])
    beach = dict(zone='beach', width=9, height=4, cells=['#~#####~~', '~~#####~~', '~~~~~~~~~', '~~#~~~~~~'], joins=[])
    got = make_zone.hall_block(dict(isle=town, beach=beach), town, town['doors'][0])
    assert got == dict(isle={(x, 2) for x in range(2, 7)}, beach={(x, z) for x in range(2, 7) for z in (0, 1)})
    lone = dict(town, joins=[])
    assert make_zone.hall_block(dict(isle=lone), lone, lone['doors'][0]) == dict(isle={(x, 2) for x in range(2, 7)})


def test_no_rock_or_wall_piece_stands_on_a_harbour_hall_s_deck():
    """The deck is planks: no sea rock comes up through it and no wall letter of FireRed's hall stays for a piece to stand by."""
    town = dict(zone='isle', kind='town', width=9, height=3, cells=['~~~~.~~~~', '~~~~.~~~~', '~~~~###~~'], walls=['         '] * 2 + ['    www  '],
                searocks=[[5, 2], [8, 0]], doors=[dict(cells=[[4, 1]], to='isle_harbor', dir='south')], joins=[])
    zones = dict(isle=town)
    make_zone.hall_over(zones)
    assert zones['isle']['searocks'] == [[8, 0]] and zones['isle']['walls'][2] == '         '
    assert town['walls'][2] == '    www  ', 'the zone read is not changed'


def test_a_worker_of_a_run_on_several_processes_lays_the_harbour_hall_too(tmp_path):
    """One Island, Five Island, Birth Island: a world run on several processes read its zones anew in each worker, without the hall's marks, so
    no hall was a deck: the ferry house's frame lay on the water, and Treasure Beach's lawn and rocks stood through the house."""
    town = dict(zone='isle', kind='town', width=9, height=3, cells=['~~~~.~~~~', '~~~~.~~~~', '~~~~###~~'],
                doors=[dict(cells=[[4, 1]], to='isle_harbor', dir='south')], joins=[])
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'isle.json').write_text(json.dumps(town))
    worker = make_zone.Maker(None, str(tmp_path), str(tmp_path), {}, {}, None)
    assert worker.zones['isle'].get('hall_deck') == [[x, 2, 0] for x in (4, 5, 6)]


def test_a_way_down_takes_let_s_go_s_short_ladder_and_a_way_up_its_tall_one(tmp_path, monkeypatch):
    """A down ladder was the donor's up ladder sunk by the pit: posts 2.2 cells over the hole at Navel Rock. Let's Go's own stand 0.47 over it."""
    def upright(x, high):
        data, faces = b'', []
        for a, b, c in [((x, 0, 0), (x + 80, 0, 0), (x, high, 0))] * (2 if high < 200 else 1):
            for point in (a, b, c):
                faces.append(len(faces))
                data += struct.pack('<3f2f', *point, 0.25, 0.75)
        return dict(polys=[dict(material=0, faces=faces)], attrs=[dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)], data=data)
    model = dict(materials=[dict(name='ladder001_x')], meshes=[upright(0, 147), upright(1000, 322)], groups=[dict(bone=0, mesh=0), dict(bone=0, mesh=1)],
                 bones=[part()])
    monkeypatch.setattr(make_zone, 'edge_source', lambda *a: (model, {}, 'tex', lambda bone, point, normal=False: point[:3]))
    monkeypatch.setattr(make_zone, 'let_go', lambda source: None)

    def stands(self, cut, materials, texdir):
        ys = [c[1] for _, corners, _ in make_zone.triangles(cut, (0, 0)) for c in corners]
        uri = 'pieces/%d.glb' % round((max(ys) - min(ys)) * 100)
        self.tall[uri] = max(ys) - min(ys)
        return uri, set(), 0, False
    monkeypatch.setattr(make_zone.Pieces, '_stands', stands)
    pieces = make_zone.Pieces('r', str(tmp_path), 'w')
    assert pieces.ladder('a', down=True)[0] == 'pieces/147.glb'
    assert pieces.ladder('a', down=False)[0] == 'pieces/322.glb'
    model['groups'] = model['groups'][1:]
    assert pieces.ladder('b', down=True) is None, 'a donor with no short ladder gives none, so the next donor is asked'


def test_a_donor_with_no_ladder_of_the_kind_wanted_leaves_it_to_the_cave_that_holds_it():
    """Navel Rock's donor holds only the tall ladder, and so does Victory Road: a way down takes it from a cave that stands one in a hole."""
    asked = []

    class Pieces(make_zone.Pieces):
        def ladder(self, zone, down=False):
            asked.append((zone, down))
            return None if zone == 't004d0103' else zone
    pieces = Pieces('r', 'w', 'w')
    assert (pieces.way_ladder('t004d0103', True), pieces.way_ladder('t004d0103', False)) == ('r010d0101', 'r023d0101')
    assert asked == [('t004d0103', True), ('r010d0101', True), ('t004d0103', False), ('r023d0101', False)]


def test_the_tower_floors_posts_are_one_a_cell_and_no_column_of_three_boxes():
    """The six on each floor were our square pillar, then one statue for three cells: FireRed draws 18 short posts, one a cell."""
    with open(os.path.join(os.path.dirname(__file__), 'dress.json'), encoding='utf-8') as f:
        furnished = json.load(f)['furnished']
    assert not [z for z, rows in furnished.items() if isinstance(rows, list) and any(r.get('rule') == 'column' for r in rows) and z.startswith('trainer_tower')]
    tiles = [[0x281] * 18 for _ in range(17)]
    cells = [(x, z) for x in (3, 9, 15) for z in (10, 11, 12, 14, 15, 16)]
    for x, z in cells:
        tiles[z][x] = 0x388
    got = made_tiled.of_tiles(tiles, 'trainer_tower')
    assert sorted((x, z) for x, z, _, _ in got['posts']) == sorted(cells) and not got['rows']


def test_no_room_hangs_the_game_corner_s_torn_poster():
    """The Game Corner's poster_03 and poster_04 are a poster torn to white scraps (their picture's cell is mostly clear): a room of ours takes
    one of the whole ones."""
    rooms = json.loads((Path(make_zone.__file__).parent / 'dress.json').read_text(encoding='utf-8'))
    hung = []

    def walk(node, at):
        if isinstance(node, dict):
            if node.get('from') == 't007r0601' and str(node.get('part', '')).startswith('poster_'):
                hung.append((at, node['part']))
            for key, value in node.items():
                walk(value, key)
        elif isinstance(node, list):
            for value in node:
                walk(value, at)

    walk(rooms, '')
    assert hung and not [h for h in hung if h[1] in ('poster_03', 'poster_04')], hung


def test_the_stone_a_gem_lies_on_is_a_flat_square_socket(tmp_path):
    """FireRed draws Ruby's and Sapphire's stone as a flat square with a hole in it; Let's Go's `stone2` is a pointed rock."""
    asked = []

    class Pieces:
        def part(self, *a, **k):
            raise AssertionError('no rock of Let\'s Go\'s')

        def by_rule(self, kind, length=1):
            asked.append(kind)
            return 'pieces/%s.glb' % kind, set(), 0, True
    (tmp_path / 'layers').mkdir()
    zone = dict(zone='z', origin=[0, 0], cells=['.' * 5] * 5, heights=[[0] * 5] * 5)
    out, _ = make_zone.make_things([('stand:stone_stand', [2, 3])], zone, {'materials': []}, None, None, Pieces(), str(tmp_path), print)[:2]
    assert asked == ['stone_socket'] and [p['at'] for p in out] == [[2.5, 0.0, 3.5]], (asked, out)
    boxes = made_gates.parts('stone_socket', 1)
    named = lambda name: [b for n, b in boxes if n == name]
    tone = lambda name: sum(made_gates.OWN[name][:3])
    side, frame, stone, light, hole = (named('socket_' + n) for n in ('side', 'frame', 'stone', 'light', 'hole'))
    x0, x1, y0, y1, z0, z1 = side[0]
    assert 0.2 <= y1 <= 0.35 and y0 == 0.0 and x1 - x0 == z1 - z0 >= 0.6, 'a block one sees the side of: %s' % side
    # BUG-5e1a7c10, the second look: a dark edge all round the top, a lighter diamond round the hole, the sides darker than the top
    assert {(b[0], b[1], b[4], b[5]) for b in frame} and min(b[0] for b in frame) == x0 and max(b[1] for b in frame) == x1 and min(b[4] for b in frame) == z0 and max(b[5] for b in frame) == z1
    assert tone('socket_frame') < tone('socket_stone') * 0.6 and tone('socket_side') < tone('socket_stone') and tone('socket_light') > tone('socket_stone') + 100
    reach_axis = max(max(abs(b[0]), abs(b[1])) for b in light if b[4] <= 0.0 <= b[5])
    reach_side = max(max(abs(b[0]), abs(b[1])) for b in light if abs((b[4] + b[5]) / 2) == max(abs((c[4] + c[5]) / 2) for c in light))
    assert reach_axis > reach_side + 0.05, 'a diamond: widest across its middle (%s, %s)' % (reach_axis, reach_side)
    assert hole and all(b[1] - b[0] < 0.25 and b[3] > max(c[3] for c in light) for b in hole), hole
    assert tone('socket_hole') < tone('socket_stone') / 2


@pytest.mark.parametrize("kind", ["round_table", "table", "display_stand"])
def test_a_thing_s_stand_of_a_named_kind_is_let_s_go_s_piece_of_it(kind, tmp_path):
    asked = []

    class Pieces:
        def part(self, zone, word, one=False):
            asked.append((zone, word, one))
            return 'pieces/%s.glb' % kind, set(), 1.0, False
    (tmp_path / 'layers').mkdir()
    zone = dict(zone='z', origin=[0, 0], cells=['.' * 5] * 5, heights=[[0] * 5] * 5)
    out, files = make_zone.make_things([('stand:' + kind, [2, 3])], zone, {'materials': []}, None, None, Pieces(), str(tmp_path), print)[:2]
    assert [(p['model'], p['at']) for p in out] == [('pieces/%s.glb' % kind, [2.5, 0.0, 3.5])] and asked == [make_zone.STANDS[kind] + (True,)]


def test_a_stand_row_s_kind_goes_with_its_ask_and_its_cell_stays_the_place_s_own(tmp_path):
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps({'zone': 'z', 'blocked': [{'cell': [2, 1], 'what': make_zone.LIES_ON, 'piece': 'table'}]}))
    assert ('stand:table', [2, 1]) in make_zone.asked_of(str(tmp_path), 'z')
    assert make_zone.busy_of(str(tmp_path), 'z') == {(2, 1)}


@pytest.mark.parametrize('name, mode', [('disp_sha', 'BLEND'), ('glass_case', 'MASK')])
def test_the_healing_screens_pane_is_blended_and_no_other_faint_pane(tmp_path, name, mode):
    """The Center's screen wears a pane of dots whose corners are three tenths there (BlendMode 5): cut at half it drew nothing. The
    pane is taken by its material's name: no other faint pane changes."""
    shader = 'FieldObjectShader_Emission'
    switches, values = {'DiscardEnable': True}, {'BlendMode': 5}
    data = b''.join(struct.pack('<3f4B2f', x, y, 0.0, 204, 255, 253, 76, 0.25, 0.75) for x, y in ((100, 100), (200, 100), (100, 200)))
    pane = dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=[dict(type=0, fmt=0, count=3), dict(type=7, fmt=3, count=4), dict(type=3, fmt=0, count=2)], data=data)
    model = dict(textures=['dots'], materials=[dict(name=name, shader=shader, maps=[('Texture01', 0)], switches=switches, values=values, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[pane])
    settings = [dict(name=name, shader=shader, switches=switches, values=values, colors={}, render={}, maps=[dict(slot='Texture01', picture='dots', sampler={})])]
    tex = folder(tmp_path / 'tex', dots=(239, 240, 239, 255))
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    assert j['materials'][0]['alphaMode'] == mode


@pytest.mark.parametrize('name', ['ball_sha', 'disp_sha', 'glass_case'])
def test_the_healing_machines_ball_and_pane_hand_the_game_their_own_figures_uncut(tmp_path, name):
    """The ball's program adds a rim to its picture and mixes that by its emission; the pane's lays a streak by the eye's direction. Both
    figures go to the game as the file has them (a strength over 1 is not cut), for those two materials by name and for no other."""
    shader = 'FieldObjectShader_Emission'
    slots = {'ball_sha': ['HighlightMap', 'Texture01', 'EmissionMap'], 'disp_sha': ['HighlightMap', 'Reflection_tex', 'Texture01'],
             'glass_case': ['HighlightMap', 'Reflection_tex', 'Texture01', 'EmissionMap']}[name]
    values = {'Emissive_Intensity': 1.3, 'Reflection_Level': 0.7, 'Reflection_tex_size': 1.2}
    colors = {'EmissionColor': [1.0, 0.4, 0.0], 'RimColor': [0.7, 0.1, 0.1]}
    data = b''.join(struct.pack('<3f4B2f', x, y, 0.0, 204, 255, 253, 255, 0.25, 0.75) for x, y in ((100, 100), (200, 100), (100, 200)))
    mesh = dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=[dict(type=0, fmt=0, count=3), dict(type=7, fmt=3, count=4), dict(type=3, fmt=0, count=2)], data=data)
    pictures = [slot.lower() for slot in slots]
    model = dict(textures=pictures, materials=[dict(name=name, shader=shader, maps=[(slot, i) for i, slot in enumerate(slots)], switches={}, values=values, colors=colors)],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh])
    settings = [dict(name=name, shader=shader, switches={}, values=values, colors=colors, render={}, maps=[dict(slot=slot, picture=slot.lower(), sampler={}) for slot in slots])]
    tex = folder(tmp_path / 'tex', **{p: (10 + 20 * i, 240, 239, 255) for i, p in enumerate(pictures)})
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    lg = j['materials'][0]['extras']['lg']
    assert lg.get('ball') == ([1.3, 1.0, 0.4, 0.0] if name == 'ball_sha' else None)
    assert lg.get('pane') == ([0.7, 1.2] if name == 'disp_sha' else None)
    base = j['materials'][0]['pbrMetallicRoughness']['baseColorTexture']['index']
    if name == 'ball_sha':      # the rim's mask
        assert lg['tex'][5] >= 0 and lg['tex'][5] != base
    if name == 'disp_sha':      # the streak and its mask
        assert lg['tex'][1] >= 0 and lg['tex'][5] >= 0 and len({lg['tex'][1], lg['tex'][5], base}) == 3


@pytest.mark.parametrize('switch', [True, False])
def test_reading_the_panes_streak_from_the_top_is_said_by_a_switch_of_its_own(tmp_path, monkeypatch, switch):
    """Which way up the streak's picture is read is our own reading, not the file's: the maker says it, and one switch takes it back."""
    monkeypatch.setattr(make_zone, 'STREAK_FROM_TOP', switch, raising=False)
    shader = 'FieldObjectShader_Emission'
    slots = ['HighlightMap', 'Reflection_tex', 'Texture01']
    data = b''.join(struct.pack('<3f4B2f', x, y, 0.0, 204, 255, 253, 255, 0.25, 0.75) for x, y in ((100, 100), (200, 100), (100, 200)))
    mesh = dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=[dict(type=0, fmt=0, count=3), dict(type=7, fmt=3, count=4), dict(type=3, fmt=0, count=2)], data=data)
    model = dict(textures=[s.lower() for s in slots], materials=[dict(name='disp_sha', shader=shader, maps=[(s, i) for i, s in enumerate(slots)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh])
    settings = [dict(name='disp_sha', shader=shader, switches={}, values={}, colors={}, render={}, maps=[dict(slot=s, picture=s.lower(), sampler={}) for s in slots])]
    tex = folder(tmp_path / 'tex', **{s.lower(): (10 + 20 * i, 240, 239, 255) for i, s in enumerate(slots)})
    j, _ = read(make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path / 'world'), tex), 'piece', {'piece': (0, 0, 4, 4)})[0])
    assert j['materials'][0]['extras']['lg'].get('streak_from_top') == (1 if switch else None)


def test_the_trainer_tower_s_computers_stand_on_a_counter():
    """A thing that FireRed sets on its counter has a counter under it: the records console's cell, and the one west of it, are counter."""
    tiles = [[0x281] * 19 for _ in range(17)]
    tiles[10][8] = 0x2F0
    got = made_tiled.of_tiles(tiles, 'trainer_tower')
    assert [(r['part'], r['cells'], r['on']) for r in got['rows']] == [('pc01_', [8, 10, 1, 1], 'counter')]
    assert {(7, 10), (8, 10)} <= got['counters']


def test_no_fir_grows_out_of_a_harbour_hall_s_deck():
    """The hall's shut cells lose FireRed's wall letter (they are the pier), and a shut cell with no letter took the place's own wall
    piece: five firs through One Island's ferry house, in Treasure Beach."""
    beach = dict(zone='beach', kind='route', cells=['#####', '~~~~~'], walls=['     ', '     '], hall_deck=[[x, 0, 0] for x in (1, 2, 3)])
    out = make_zone.dressed(beach, dict(floor={'grass': 'g.glb'}, wall='fir.glb'))
    assert sorted(int(p['at'][0]) for p in out if p['model'] == 'fir.glb') == [0, 4], out


def test_a_folder_with_no_clips_says_the_heals_screen_slides_nothing(tmp_path, capsys):
    # A copy of Let's Go without bin/field/model/anm: the world is made, and the loss is said.
    assert make_zone.screen_tracks(str(tmp_path)) is None
    assert 'bin/field/model/anm' in capsys.readouterr().out
    (tmp_path / 'bin' / 'field' / 'model' / 'anm').mkdir(parents=True)
    assert make_zone.screen_tracks(str(tmp_path)) is None
    assert capsys.readouterr().out == ''


def test_a_third_switch_is_a_copy_of_the_zone_s_own_plate_standing_on_its_floor(tmp_path, monkeypatch):
    """Victory Road 2F (21,25) has no plate of Let's Go's near: a block of ours wearing the plate's picture showed the whole sheet, a flat
    grey square (BUG-5e1a7ba8). The plate itself is cut from the zone's model, its foot on the switch's floor."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'z.json').write_text(json.dumps(dict(source={'pack': 'x'})))
    tex = folder(tmp_path / 'tex', steel=(120, 130, 140, 255))
    named = lambda name: dict(name=name, shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})
    plate = mesh(((100, 100), (150, 100), (100, 150)))
    plate['polys'][0]['material'] = 1
    far = mesh(((900, 900), (950, 900), (900, 950)))
    far['polys'][0]['material'] = 1
    model = dict(textures=['steel'], materials=[named('wall'), named('switch01_a')], bones=[part((0, 200, 0))],
                 groups=[dict(bone=0, mesh=0), dict(bone=0, mesh=1), dict(bone=0, mesh=2)], meshes=[mesh(((0, 0), (900, 0), (0, 900))), plate, far])
    settings = [dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='steel', sampler={})])
                for n in ('wall', 'switch01_a')]
    monkeypatch.setattr(make_zone, 'read_source', lambda *a: (model, settings, tex))
    pieces = make_zone.Pieces('', str(tmp_path), str(tmp_path))
    made = pieces.plate('z')
    box, names = box_of(tmp_path / made[0])
    assert names == ['switch01_a'] and box[1] - box[0] == pytest.approx(0.5)      # one plate, its own size: not the far one, not a cell's sheet
    zone = dict(zone='z', origin=[0, 0], width=4, height=3, cells=['####', '#..#', '####'], heights=[[0] * 4, [0, 100, 0, 0], [0] * 4])
    out, _ = make_zone.make_things([('act', dict(cell=[1, 1], behavior=0x20))], zone, None, [], None, pieces, str(tmp_path), lambda *a: None)
    stood = next(p for p in out if p['model'] == made[0])
    assert stood['at'][1] + box[2] == pytest.approx(1.0)      # its foot on the cell's floor


def test_a_tanoby_chamber_has_fire_red_s_sandy_floor_and_jade_stone(tmp_path, monkeypatch):
    """BUG-5e1a7bb9: it wore Pokemon Tower's own pictures, a bright green grid and near-black blocks."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    assert table['kinds']['room_tanoby']['skin'] == 'tanoby'
    rows = {row.get('new') or row['over'][0]: row for row in table['skins']['tanoby']}
    assert set(rows) == {'floor01_t005r03', 'wall01_t005r03', 'walltop_tanoby', 'sill_tanoby'}
    entry = table['kinds']['room_tanoby']
    assert (entry['top'], entry['sill']) == ('walltop_tanoby', 'sill_tanoby') and 'cap' not in entry, 'the walls\' tops are the wall\'s own stone, paler'
    face, top = rows['wall01_t005r03']['gain'], rows['walltop_tanoby']['gain']
    assert all(t / f >= 1.4 for t, f in zip(top, face)), 'pale on top, dark in front, as FireRed draws them'
    assert all(g * high < 255 for g, high in zip(top, (181, 235, 231))), "no channel of the top clips: the source's highest, a colour"
    world, theirs, out = tmp_path / 'world', tmp_path / 'theirs', tmp_path / 'out'
    for folder in (world / 'zones', theirs, out):
        folder.mkdir(parents=True)
    for row in rows.values():
        (world / 'zones' / (row['from'] + '.json')).write_text(json.dumps(dict(source=dict(pack=row['from']))))
        Image.new('RGBA', (2, 2), (200, 200, 200, 255)).save(theirs / (row['picture'] + '.png'))
    for name in ('floor01_t005r03', 'wall01_t005r03'):
        Image.new('RGBA', (2, 2), (0, 0, 0, 255)).save(out / (name + '.png'))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (None, None, str(theirs)))
    make_zone.skinned('romfs', str(world), str(tmp_path), str(out), 'tanoby')
    assert Image.open(out / 'floor01_t005r03.png').getpixel((0, 0)) == (200, 200, 200, 255)
    assert Image.open(out / 'wall01_t005r03.png').getpixel((0, 0)) == (142, 116, 124, 255), 'one gain a colour'
    assert Image.open(out / 'walltop_tanoby.png').getpixel((0, 0)) == (238, 182, 176, 255)


def test_a_way_out_has_no_plant_on_or_past_it_and_the_path_runs_on_to_it():
    """Bond Bridge's way into Berry Forest: two round bushes across it and the path ending short of it (BUG-5e1a7bc4)."""
    zone = dict(zone='z', kind='route', cells=['####', '....', '....'], walls=['bbbb', '    ', '    '], floor=['    ', 'gggg', 'gppg'],
                floor_kinds={'g': 'grass', 'p': 'path'}, doors=[dict(cells=[[1, 1], [2, 1]], dir='north', to='w')])
    assert make_zone.way_cells(zone) == {(1, 1), (2, 1), (1, 0), (2, 0)}
    assert make_zone.way_open(zone)['floor'] == ['    ', 'gppg', 'gppg'] and zone['floor'][1] == 'gggg'
    house = dict(zone, doors=[dict(cells=[[1, 1]], dir=None, to='house')])
    assert make_zone.way_cells(house) == set() and make_zone.way_open(house) is house, 'a house door is no way out'
    dress = dict(floor=dict(g='pieces/f.glb', p='pieces/p.glb'), wall='pieces/block.glb', edges=dict(b=dict(model='pieces/bush.glb', length=1, top=0)))
    stood = make_zone.dressed(zone, dress, ground=False)
    plants = sorted(int(p['at'][0]) for p in stood if p['model'] in ('pieces/bush.glb', 'pieces/block.glb'))
    assert plants and set(plants) == {0, 3}, (plants, stood)


@pytest.mark.parametrize('south, stands', [(3, 'low'), (8, 'tall')])
def test_a_house_that_hides_a_door_south_of_it_is_let_s_go_s_one_storey_house(tmp_path, south, stands):
    """Seven Island: the two-storey house 3 cells south of the Center's door hid the door and the Center's lower half from play's camera, and the
    Center read as sunk into the ground. One 8 cells south hides nothing of it."""
    import numpy as np

    def box(tall):      # a house's north wall, top and south wall, cells about its door cell's middle: z from -3.5 to 0
        quad = lambda a, b, c, d: [[a, b, c], [a, c, d]]
        return np.array(quad([-2.6, 0, -3.5], [2.6, 0, -3.5], [2.6, tall, -3.5], [-2.6, tall, -3.5]) +
                        quad([-2.6, tall, -3.5], [2.6, tall, -3.5], [2.6, tall, 0], [-2.6, tall, 0]) +
                        quad([-2.6, 0, 0], [2.6, 0, 0], [2.6, tall, 0], [-2.6, tall, 0]), float)

    class Houses:
        def building(self, source, to, *cut):
            with open(make_zone.DRESS, encoding='utf-8') as f:
                low = json.load(f)['buildings']['house_low']
            name = 'low' if (source, to) == (low['from'], low['door']) else 'tall'
            return 'pieces/%s.glb' % name, set(), (-2.5, -3.0, 2.5, 0.5), 0.0, None

        def triangles(self, uri):
            return [box(4.2 if 'tall' in uri else 2.4)]

        def piece(self, *a, **k):
            return None

        def doorway(self, *a):
            return None
    door_z = 2
    house_z = door_z + south + 4      # the house's door cell: its north wall `south` cells from the other door
    cells = ['#' * 9] * (house_z + 2)      # nothing walked: the house keeps its full size
    zone = dict(zone='isle', kind='town', width=9, height=len(cells), cells=cells,
                doors=[dict(id='isle:door:0', cells=[[4, house_z]], to='isle_house'), dict(id='isle:door:1', cells=[[4, door_z]], to='isle_pc01')])
    zones = {'isle': zone, 'isle_house': dict(kind='room'), 'isle_pc01': dict(kind='room')}
    rows, _, _ = make_zone.buildings(zone, zones, Houses())
    house = next(row for row in rows if row.get('house') == 'isle:door:0')
    assert house['model'] == 'pieces/%s.glb' % stands
    assert house['at'][0] == 4.5      # its own door cell and plot


def test_a_cave_gate_stands_in_the_rock_and_is_dark_inside():
    """Three Isle Port and Kindle Road: the grey gate stood free before the rock, lawn ran on inside it and a ledge's end showed in the dark.
    Let's Go's own gate stands with its back in the cliff; FireRed draws a hole in the rock face."""
    cells = ['#' * 9] * 4 + ['####.####'] + ['.' * 9] * 2
    zone = dict(zone='isle', kind='route', width=9, height=7, cells=cells, walls=['r' * 9] * 4 + ['rrrr rrrr'] + [' ' * 9] * 2,
                doors=[dict(id='isle:door:0', cells=[[4, 4]], to='isle_cave')])

    class Gates:
        def building(self, source, to, *cut):
            return 'pieces/gate.glb', set(), (-2.16, -3.16, 2.16, 0.72), 0.0, None

        def doorway(self, *a, black=False, dim=1.0):
            # (the shade asked, not flat black: Let's Go's own opening is a dark teal the path fades into)
            return 'pieces/%s.glb' % ('dark' if dim == make_zone.GATE_SHADE and not black else 'pale'), {'pictures/dark.ktx2'}, -1.05

        def piece(self, *a, **k):
            return None
    rows, files, taken = make_zone.buildings(zone, {'isle': zone, 'isle_cave': dict(kind='cave')}, Gates())
    assert not [c for c in taken if c[1] <= 2] and (4, 3) in taken and (2, 4) in taken      # the rock closes over its back
    assert zone['mouths'] == [[4, 4]]      # the rock about it stands as tall as the gate
    dark = next(r for r in rows if r['model'] == 'pieces/dark.glb')
    middle, depth = dark['at'][0], dark['scale'][2] * 1.02
    assert middle == pytest.approx(4.5) and 1.6 < dark['scale'][0] < 1.77      # on the door cell, not past the gate's posts
    gate = next(r for r in rows if r['model'] == 'pieces/gate.glb')
    assert gate['at'][0] == pytest.approx(4.5 + make_zone.GATE_EAST * gate['scale'][0]) and dark['at'][0] == pytest.approx(4.5 + (make_zone.GATE_EAST + make_zone.GATE_MOUTH[0]) * gate['scale'][0])
    # dark from the arch inwards: a box whose mouth stood at the gate's front was a pale frame out of the gateway (BUG-5e1a7bc5)
    front, arch = dark['at'][2] + depth / 2, gate['at'][2] + make_zone.GATE_MOUTH[4] * gate['scale'][0]
    assert front == pytest.approx(arch, abs=1e-3) and make_zone.GATE_MOUTH[4] <= -1.25 and depth >= 0.9
    assert 'pictures/dark.ktx2' in files


def test_no_grass_tuft_stands_on_a_ledge_of_rock():
    """Mt. Ember's far terrace: a jump ledge comes with the grass letter wherever it lies, and a row of loose blades lay on the bare ground
    (BUG-5e1a7bd1). The ground under it is rock (made_ground.shut_ground); what grows on it follows."""
    zone = dict(zone='z', kind='route', cells=['...', 'vvv', '...'], floor=['rrr', 'ggg', 'rrr'], floor_kinds=dict(r='rock', g='grass'))
    dress = dict(floor=dict(rock='rock', grass='lawn'), wall='wall', tuft=('tuft', 0.0))
    assert not [p for p in make_zone.dressed(zone, dress) if p['model'] == 'tuft']
    lawn = dict(zone, floor=['ggg'] * 3)
    assert len([p for p in make_zone.dressed(lawn, dress) if p['model'] == 'tuft']) == 18, "a ledge in a lawn keeps them"


def test_let_s_go_s_doorway_is_shaded_by_its_second_picture(tmp_path):
    """The piece's first picture is pale grey; its second, on the second coordinates, says where no light reaches. Without it the doorway stood
    as a pale slab at Mt. Ember, and a cave gate would have held a pale box."""
    mask = Image.new('L', (4, 1), 0)
    mask.putpixel((0, 0), 255)      # dark inside at u 0, lit at the opening
    mask.save(tmp_path / 'doorway02.png')
    colours, second = struct.pack('<8f', 1, 1, 1, 1, 0.5, 0.25, 1, 0), struct.pack('<4f', 0.05, 1.0, 0.7, 1.0)
    said = json.dumps(dict(asset=dict(version='2.0'), meshes=[dict(primitives=[dict(attributes=dict(COLOR_0=0, TEXCOORD_1=1), material=0)])],
                           materials=[dict(extras=dict(lg_world=dict(maps=[dict(slot='LightMask_uv1', name='doorway02')])))],
                           bufferViews=[dict(buffer=0, byteOffset=0, byteLength=32), dict(buffer=0, byteOffset=32, byteLength=16)],
                           accessors=[dict(bufferView=0, componentType=5126, count=2, type='VEC4'), dict(bufferView=1, componentType=5126, count=2, type='VEC2')])).encode()
    said += b' ' * (-len(said) % 4)
    body = colours + second
    glb = struct.pack('<4sII', b'glTF', 2, 28 + len(said) + len(body)) + struct.pack('<I4s', len(said), b'JSON') + said + struct.pack('<I4s', len(body), b'BIN\0') + body
    got = make_zone.shaded_by_mask(glb, str(tmp_path))
    assert struct.unpack('<8f', got[-48:-16]) == (0, 0, 0, 1, 0.5, 0.25, 1, 0) and got[:-48] == glb[:-48] and got[-16:] == glb[-16:]
    dim = make_zone.shaded_by_mask(glb, str(tmp_path), dim=0.5)      # a cave's mouth: the same fall of light, at the rock's shade
    assert struct.unpack('<8f', dim[-48:-16]) == (0, 0, 0, 1, 0.25, 0.125, 0.5, 0)
    black = make_zone.shaded_by_mask(glb, str(tmp_path), black=True)      # a cave's mouth: no corner of it lit
    assert struct.unpack('<8f', black[-48:-16]) == (0, 0, 0, 1, 0, 0, 0, 0) and black[-16:] == glb[-16:]


def test_trainer_tower_s_floor_marks_are_balls_not_mats():
    """FireRed draws three Poke Balls on the lobby's floor; they were plain red mats (BUG-5e1a7b85)."""
    tiles = [[0, 0, 0], [0, 0x2D3, 0]]
    assert [r['rule'] for r in made_tiled.of_tiles(tiles, 'trainer_tower')['rows']] == ['ball_mark']
    parts = made_gates.parts('ball_mark', 1)
    assert all(y1 <= 0.02 for _, (x0, x1, _, y1, z0, z1) in parts), 'flat'
    assert 'ball_mark' in make_zone.FLAT and max(x1 for _, (_, x1, _, _, _, z1) in parts) - min(x0 for _, (x0, *_) in parts) > 0.9
    ball = made_gates.ball_picture()      # round with a smooth edge, not steps of strips: clear corners, the halves and the band
    assert ball.getpixel((3, 3))[3] == 0 and any(0 < a < 255 for a in ball.getchannel('A').getdata())
    assert ball.getpixel((128, 40))[:3] == made_gates.MARK['top'] and ball.getpixel((128, 215))[:3] == made_gates.MARK['low'] and ball.getpixel((30, 128))[:3] == made_gates.MARK['band']


def test_lorelei_s_house_has_an_orange_floor():
    """FireRed floors her house orange; the lodge's floor is green tiles (BUG-5e1a7b85). It wears the lodge's dress with the Center's peach floor."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    kind = make_zone.dress_kind(dict(zone='four_island_lorelei_house', kind='room', tileset='safari_zone_building'))
    row, lodge = table['kinds'][kind], table['kinds']['room_lodge']
    assert kind in table['made'] and dict(row, skin=None) == dict(lodge, skin=None), 'walls and counter stay the lodge\'s'
    assert make_zone.dress_kind(dict(zone='three_island_house1', kind='room', tileset='house')) == 'room_lodge', 'the other houses keep it'


def test_lorelei_s_floor_piece_wears_the_center_s_peach_tiles(tmp_path, monkeypatch):
    """Her floor stayed the lodge's green tiles: the skin was laid over the floor's MATERIAL's name, and its picture has another
    (floor03_s001r01); the picture it named was the peach floor's white shading layer (BUG-5e1a7b85)."""
    from PIL import Image
    theirs, texdir, world = tmp_path / 'theirs', tmp_path / 'lodge', tmp_path / 'world'
    for folder in (theirs, texdir, world / 'zones'):
        folder.mkdir(parents=True)
    with open(make_zone.DRESS, encoding='utf-8') as f:
        source = json.load(f)['kinds']['room_center']['from']
    (world / 'zones' / (source + '.json')).write_text(json.dumps(dict(source=dict(room='r'))))
    Image.new('RGBA', (4, 4), (254, 190, 134, 255)).save(theirs / 'floor02_com_pc.png')      # the tiles
    Image.new('RGBA', (4, 4), (255, 250, 240, 255)).save(theirs / 'floor04_com_pc.png')      # their shading layer
    Image.new('RGBA', (4, 4), (170, 215, 150, 255)).save(texdir / 'floor03_s001r01.png')     # what the lodge's floor wears
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, src, work: (None, None, str(theirs)))
    make_zone.skinned('romfs', str(world), str(tmp_path), str(texdir), 'peach')
    assert Image.open(texdir / 'floor03_s001r01.png').convert('RGB').getpixel((0, 0)) == (254, 190, 134)


def test_lorelei_s_house_has_her_bed_cabinet_drawers_and_bookcase():
    """FireRed's three pieces on her wall were five of one locker-like shelf, and she had no bed (BUG-5e1a7b85)."""
    rows = [r for r in make_zone.furniture_rows(dict(zone='four_island_lorelei_house')) if 'part' in r]
    by_cell = {(x, z): r['part'] for r in rows for x in range(r['cells'][0], r['cells'][0] + r['cells'][2]) for z in range(r['cells'][1], r['cells'][1] + r['cells'][3])}
    named = [by_cell.get(c) for c in ((3, 1), (8, 1), (9, 1), (1, 2))]
    assert None not in named and len(set(named)) == 4 and 'bed' in by_cell[(1, 2)], named
    asked = [('act', dict(cell=[x, 1], behavior=b)) for x, b in ((3, 0x89), (8, 0x8B), (9, 0x81), (5, 0x97))] + [('pc', [2, 2])]
    left = make_zone.given_way(dict(zone='four_island_lorelei_house'), asked)
    assert left == asked[3:], 'a named piece stands alone on its cells; every other thing stays'
    said = {(r['part'] if 'part' in r else r['rule'], tuple(r['cells'])) for r in make_zone.furniture_rows(dict(zone='four_island_lorelei_house'))}
    assert ('bm_shelf01', (9, 1, 2, 1)) in said, "her bookcase is Let's Go's with books in it, not an empty steel case"
    assert {('rug', (3, 3, 6, 4)), ('rug', (4, 7, 1, 1))} <= said, "FireRed's rug under the table and its mat at the door"

    class Pieces:      # the drawers and the case at their own sizes, as the game's files have them
        low = {}
        size = {'shelf05_1': (0.76, 0.69), 'bm_shelf01': (1.82, 0.60)}

        def part(self, zone, part, **kw):
            return part, set(), self.size[part][0], False
    pair = [r for r in make_zone.furniture_rows(dict(zone='four_island_lorelei_house')) if r.get('part') in Pieces.size]
    zone = dict(zone='four_island_lorelei_house', cells=['###########'] * 2 + ['...........'])
    real, make_zone.furniture_rows = make_zone.furniture_rows, lambda z: pair
    try:
        out, _, _ = make_zone.furnished(zone, Pieces(), print)
    finally:
        make_zone.furniture_rows = real
    ends = {p['model']: (p['at'][0] - Pieces.size[p['model']][0] / 2, p['at'][0] + Pieces.size[p['model']][0] / 2) for p in out}
    assert abs(ends['bm_shelf01'][0] - ends['shelf05_1'][1]) < 0.03, 'no gap between her drawers and her bookcase: %s' % ends
def test_the_path_runs_on_to_a_way_out_that_it_passes_by():
    """Green Path's ways into Pattern Bush: the path lay three cells west of the way in, lawn between (BUG-5e1a7bc4)."""
    zone = dict(zone='z', kind='route', cells=['##..##', '#...##', '......', '######'],
                floor=['      ', ' ggg  ', 'pgggg ', '      '], floor_kinds={'g': 'grass', 'p': 'path'},
                doors=[dict(cells=[[3, 0]], dir='north', to='w')])
    got = make_zone.way_open(dict(zone, floor=['   g  ', ' ggg  ', 'pgggg ', '      ']))['floor']
    reached, left = set(), [(3, 0)]
    while left:
        x, z = left.pop()
        if (x, z) not in reached and 0 <= z < len(got) and 0 <= x < len(got[z]) and got[z][x] == 'p':
            reached.add((x, z))
            left += [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
    assert (0, 2) in reached and len(reached) == 6, got      # the way's cell to the path, one cell wide
    far = dict(zone, floor=['   g  '] + [' ggg  ', 'ggggg ', '      '])
    assert make_zone.way_open(far) is far, 'no trodden ground near: nothing is laid'


def test_a_place_that_is_not_made_again_keeps_its_path_to_the_way_out(tmp_path):
    """The reader writes every zone file anew: Bond Bridge's lawn came back across its way into Berry Forest (BUG-5e1a7bc4)."""
    os.makedirs(tmp_path / 'zones')
    zone = dict(zone='z', kind='route', cells=['.', '.'], floor=['g', 'p'], floor_kinds={'g': 'grass', 'p': 'path'},
                doors=[dict(cells=[[0, 0]], dir='north', to='w')])
    make_zone.lay_again(str(tmp_path), 'z', zone, None, None)
    with open(tmp_path / 'zones' / 'z.json', encoding='utf-8') as f:
        assert json.load(f)['floor'] == ['p', 'p']
def test_a_made_top_s_patch_is_cut_from_the_material_s_colour_picture_never_its_toon_table(tmp_path):
    """The Tower's cap material lists its toon tables first and its picture as Texture01: the patch was cut from the shadow table, and the
    roof and the lobby's blocks wore dark bands like stands (BUG-5e1a7b85)."""
    class Seen:
        texdir = str(tmp_path)
    table = Image.new('RGB', (64, 64), (40, 40, 40))      # plain at its top left
    table.save(tmp_path / 'shadowtable.png')
    colour = Image.new('RGB', (64, 64))
    colour.putdata([(200, 200, 200) if x >= 48 and y >= 48 else ((x * 37 + y * 91) % 256,) * 3 for y in range(64) for x in range(64)])
    colour.save(tmp_path / 'frame.png')
    maps = [dict(picture='shadowtable', slot='ShadowToonTable'), dict(picture='frame', slot='Texture01')]
    assert make_zone.counter_patch((('m', [dict(maps=maps)], Seen), 0, 1.0)) == (0.75, 0.75, 0.25)


def test_an_added_sea_rock_takes_the_white_ring_that_lies_round_its_foot_and_no_other():
    """BUG-5e1a7bd0, its second half: the rocks of the added sea places stood in bare water. The ring is the band's faces within reach of
    the rock; a neighbour rock's ring, and the shore's band beyond, stay where they are."""
    face = lambda x, z: (0, 1, [0, 1, 2], [[x, 0.0, z], [x + 0.3, 0.2, z], [x, 0.0, z + 0.3]])
    rock = [[0.0, 0.0, 0.0], [2.0, 1.5, 2.0], [0.0, -1.0, 2.0]]
    band = [face(-0.4, 0.5), face(1.9, 1.9), face(4.0, 1.0), face(1.0, -3.0), face(2.4, 0.5)]
    assert make_zone.ring_round(rock, band) == band[:2]
    assert make_zone.ring_round(rock, []) == []


def test_a_hung_thing_stands_where_the_layer_says_on_the_wall_and_nowhere_else():
    """BUG-893e1a13 (design wall-things-design-1227): the maker looks for nothing, it fits the piece in the layer's rectangle, its back on the face."""
    def box(x0, x1, y0, y1, z0, z1):
        return [[[x0, y0, z0], [x1, y0, z0], [x1, y1, z1]], [[x0, y0, z0], [x1, y1, z1], [x0, y1, z1]]]

    class Pieces:
        low, tall = {}, {}

        def part(self, *args, **kw):
            return 'map', set(), 1.52, True

        def by_rule(self, *args):
            return 'phone', set(), 0, True

        def triangles(self, uri):
            return box(-0.76, 0.76, 0.0, 1.31, 0.0, 0.07)
    zone = dict(zone='house', cells=['#########'] * 2 + ['.........'], heights=[[0] * 9] * 3)
    asked = [('act', {'cell': [8, 1], 'behavior': 0x85, 'hang': [7.35, 8.6, 1.46, 2.54, 1.5], 'from': [8, 2]})]
    out, _ = make_zone.make_things(asked, zone, None, None, None, Pieces(), 'nowhere', print)
    assert [(p['turn'], p['scale'][0]) for p in out] == [(0, 0.8224)], out
    x, y, z = out[0]['at']
    assert abs(x - 7.975) < 1e-3 and abs(y - 1.46) < 1e-3 and abs(z - 1.5) < 1e-3


def test_a_telephone_with_no_wall_near_stands_on_the_top_of_its_cell():
    tris = [[[3.0, 0.65, 1.0], [5.0, 0.65, 1.0], [5.0, 0.65, 2.0]], [[3.0, 0.65, 1.0], [5.0, 0.65, 2.0], [3.0, 0.65, 2.0]]]
    assert make_zone.top_at(tris, 3, 1, 0.0) == 0.65 and make_zone.top_at(tris, 6, 1, 0.0) == 0.0


def test_a_way_in_between_firs_goes_dark_towards_the_edge_of_the_map(tmp_path):
    """Bond Bridge's way into Berry Forest (BUG-5e1a7bc4): FireRed shades the ground between the two firs; ours was bare lawn."""
    walls = ['tttttt', 'tt??tt', 'ttbbtt', 'tt  tt', 't    t']
    zone = dict(zone='z', kind='route', walls=walls, heights=[[100] * 6] * 5,
                doors=[dict(cells=[[2, 3], [3, 3]], dir='north', to='w'), dict(cells=[[1, 4]], dir='south', to='v')])

    class Shades:
        def by_rule(self, kind, length=1):
            return 'pieces/%s%d.glb' % (kind, length), {'pictures/dark.ktx2'}, 0, True
    rows, files = make_zone.way_shades(zone, Shades())
    assert [(r['model'], r['at'], r['turn'], r['scale']) for r in rows] == [('pieces/way_shade5.glb', [3.0, 1.02, 1.25], 0, [1, 1, round(4.5 / 3.5, 4)])], rows
    assert files == {'pieces/way_shade5.glb', 'pictures/dark.ktx2'}
    assert make_zone.way_shades(dict(zone, tileset='berry_forest'), Shades()) == ([], set()), 'out of the wood the path is bright'
    model, settings, folder = make_zone.made_gates.own('way_shade', 5)
    assert make_zone.shade_picture(os.path.join(folder, 'way_shade.png'))
    data, missing = make_zone.zone_glb(model, settings, make_zone.Pictures(str(tmp_path), folder), 'piece', {'piece': (0, 0, 1, 1)})
    assert not missing and b'"BLEND"' in data.replace(b' ', b'')


def test_a_way_in_is_one_tree_wide_and_its_dark_has_no_hard_edge():
    """Green Path's ways into Pattern Bush: the cells beside the gap were no trees, so the dark lay as a mat on open lawn (BUG-5e1a7bc4)."""
    cells = ['######', '######', '##..##', '......']
    walls = ['t????t', 't????t', 'tt  tt', '      ']
    zone = dict(zone='z', kind='route', cells=cells, walls=walls, doors=[dict(cells=[[2, 2], [3, 2]], dir='north', to='w')])
    got = make_zone.way_flanked(zone)
    assert got['walls'] == ['tt??tt', 'tt??tt', 'tt  tt', '      '], got['walls']
    assert make_zone.way_flanked(got) is got and zone['walls'] == walls
    far = dict(zone, walls=['t????t', 't????t', 't   ?t', '      '])
    assert make_zone.way_flanked(far) is far, 'a way between no trees is left'

    band = make_zone.made_gates.shade_band()
    alpha, (w, h) = band.getchannel('A'), band.size
    assert all(alpha.getpixel((x, y)) == 0 for x in range(w) for y in (0, h - 1)), 'no edge at the sides'
    assert alpha.getpixel((w - 1, h // 2)) == 0 and alpha.getpixel((0, h // 2)) == 0, 'nothing at either end: the shade runs in under the crowns'


def test_a_patch_of_a_picture_the_game_turns_is_written_turned(tmp_path):
    """The Tower's posts (BUG-5e1a7b85): the counter's orange lies at the top of its picture, and the game reads an object shader's v from
    the foot, so the ring sampled the grey strip at the bottom."""
    colour = Image.new('RGB', (64, 64), (200, 200, 200))
    colour.paste((230, 100, 80), (0, 0, 64, 32))
    colour.save(tmp_path / 'counter.png')

    class Seen:
        texdir = str(tmp_path)
    maps = [dict(picture='counter', slot='Texture01')]

    def patch(shader):
        return make_zone.counter_patch((('m', [dict(shader=shader, maps=maps)], Seen), 0, 1.0), lambda picture, side: (0.0, 0.0))
    (u, v, side), (tu, tv, _) = patch('FieldCliffShader'), patch('FieldObjectShader_Emission')
    assert v + side <= 0.5 and (tu, tv) == (u, 1.0 - v - side)


def test_the_ground_under_a_cave_s_grass_is_no_leaves():
    """Seafoam's paler squares (BUG-5e1a7bdf): shadowtable02_t is a tree's shade outdoors and a cave's floor here."""
    ground = [dict(slot='GroundTex01', picture='grd002')]
    assert make_zone.scenery_kinds.is_foliage('shadowtable02_t')
    assert not make_zone.leaves('shadowtable02_t', ground)
    assert make_zone.leaves('shadowtable02_t', [dict(slot='ShadowToonTable', picture='x')])


def test_a_hung_thing_is_fitted_from_the_piece_s_own_file_as_the_game_s_world_holds_it(tmp_path):
    """BUG-893e1a13: the run stopped at Silph 7F ("truth value of an array"): a piece's triangles are read part by part, each part an array, and
    the test above handed the step a flat list. Here the piece is a made .glb on disk, read by Pieces' own reader."""
    points = [(-0.16, 0.0, 0.0), (0.16, 0.0, 0.0), (0.16, 0.4, 0.07), (-0.16, 0.4, 0.07)]
    order = [0, 1, 2, 0, 2, 3]
    binary = b''.join(struct.pack('<3f', *p) for p in points) + struct.pack('<6H', *order)
    head = {'asset': {'version': '2.0'}, 'buffers': [{'byteLength': len(binary)}],
            'bufferViews': [{'buffer': 0, 'byteLength': 48}, {'buffer': 0, 'byteOffset': 48, 'byteLength': 12}],
            'accessors': [{'bufferView': 0, 'componentType': 5126, 'count': 4, 'type': 'VEC3'}, {'bufferView': 1, 'componentType': 5123, 'count': 6, 'type': 'SCALAR'}],
            'meshes': [{'primitives': [{'attributes': {'POSITION': 0}, 'indices': 1}]}], 'nodes': [{'mesh': 0}]}
    text = json.dumps(head).encode()
    text += b' ' * (-len(text) % 4)
    (tmp_path / 'phone.glb').write_bytes(struct.pack('<3I', 0x46546C67, 2, 28 + len(text) + len(binary)) + struct.pack('<2I', len(text), 0x4E4F534A) + text
                                        + struct.pack('<2I', len(binary), 0x004E4942) + binary)

    class Pieces(make_zone.Pieces):
        def __init__(self):
            self.world, self.low, self.tall = str(tmp_path), {}, {}

        def by_rule(self, *args):
            return 'phone.glb', set(), 0, True
    zone = dict(zone='floor', cells=['#########'] * 2 + ['.........'], heights=[[0] * 9] * 3)
    asked = [('act', {'cell': [4, 1], 'behavior': 0x96, 'hang': [4.34, 4.66, 0.55, 0.95, 1.5], 'from': [4, 2]})]
    out, _ = make_zone.make_things(asked, zone, None, None, None, Pieces(), str(tmp_path), print)
    assert [(p['turn'], p['scale'][0]) for p in out] == [(0, 1.0)], out
    x, y, z = out[0]['at']
    assert abs(x - 4.5) < 1e-3 and abs(y - 0.55) < 1e-3 and abs(z - 1.5) < 1e-3, out
    json.dumps(out)


def test_no_rock_stands_on_a_fall_s_cells():
    """Ember Spa: a boulder hung in the great fall (BUG-5e1a7be2); its shut cells are water."""
    class Pieces:
        low = {}

        def boulder(self, zone, which, skin=None, small=False):
            return 'pieces/b.glb', set(), 2.0, False

        def part(self, zone, word):
            return 'pieces/p.glb', set(), 2.0, False
    zone = dict(zone='z', kind='cave', cells=['.' + '#' * 11] + ['#' * 12] * 11)
    rows, _ = make_zone.top_rocks(zone, 'cave', Pieces(), {'r': 1.0}, set())
    fall = (int(rows[0]['at'][0]), int(rows[0]['at'][2]))
    again, _ = make_zone.top_rocks(dict(zone, fall_shut=[list(fall)]), 'cave', Pieces(), {'r': 1.0}, set())
    assert len(again) == len(rows) - 1 and fall not in {(int(r['at'][0]), int(r['at'][2])) for r in again}


def test_a_house_s_front_beside_its_door_takes_no_fir():
    """One Island's Center: a fir stood before its window (BUG-5e1a7be1)."""
    zone = dict(zone='z', kind='town', walls=['tthh ?htt'], doors=[dict(cells=[[4, 0]], dir=None, to='z_center')])
    assert make_zone.house_fronts(zone)['walls'] == ['tthh hhtt']
    assert make_zone.house_fronts(dict(zone, walls=['tthh ??tt']))['walls'] == ['tthh ??tt']
    assert make_zone.house_fronts(dict(zone, doors=[dict(cells=[[4, 0]], dir='south', to='z')]))['walls'] == ['tthh ?htt']


def test_a_skinned_room_s_walls_and_their_top_wear_the_skin_too(tmp_path, monkeypatch):
    """The Tanoby chambers' wall tops were no paler than their faces: only the floor wore the skin (BUG-5e1a7bb9)."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'z.json').write_text(json.dumps(dict(source=dict(pack='made/up'))))
    few = tmp_path / 'dress.json'
    few.write_text(json.dumps(dict(made=['room'], skins=dict(s=[]), kinds=dict(room={'from': 'z', 'skin': 's', 'floor': 'f', 'wall': 'w', 'cap': 'c'}))))
    monkeypatch.setattr(make_zone, 'DRESS', str(few))
    model = dict(materials=[dict(name=n) for n in ('f', 'w', 'c')], textures=[])
    asked = []
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, [], str(tmp_path)))
    monkeypatch.setattr(make_zone, 'room_wear', lambda romfs, world, work, row: asked.append(row))
    monkeypatch.setattr(make_zone, 'Pictures', lambda world, texdir: None)
    monkeypatch.setattr(make_zone, 'triangles', lambda *a: [])
    monkeypatch.setattr(make_zone, 'repeat_of', lambda *a: 1.0)
    monkeypatch.setattr(make_zone.made_gates, 'parts', lambda kind, n: [(0, None)])
    monkeypatch.setattr(make_zone.made_gates, 'built', lambda kind, blocks, textures, materials, **_: blocks[0][0])
    monkeypatch.setattr(make_zone, 'zone_glb', lambda built, *a: (b'm', []))
    monkeypatch.setattr(make_zone, 'write', lambda path, data: None)
    monkeypatch.setattr(make_zone, 'worn', lambda data: set())
    make_zone.kind_dress('romfs', str(tmp_path), str(tmp_path), 'room')
    assert [(row['material'], row.get('skin')) for row in asked[:2]] == [('w', 's'), ('c', 's')]


def gap_map(**more):
    """Bond Bridge's way into Berry Forest (BUG-5e1a7bc4): the row before the trees is the closing fir's foot, FireRed's dark below it."""
    walls = ['tttttttttt', 'tttttttttt', 'tttt??tttt', 'ttttbbtttt', 'tttt  tttt', 'tt      tt', 'tt      tt'] + ['tttttttttt'] * 4
    cells = ['##########'] * 4 + ['####..####', '##......##', '##......##'] + ['##########'] * 4
    return dict(dict(zone='z', kind='route', walls=walls, cells=cells, doors=[dict(cells=[[4, 4], [5, 4]], dir='north', to='w')]), **more)


FIR = dict(floor={'ground': 'g'}, wall='w', wall_scale=0.6, wall_lift=-1.8, wall_profile=[(0.0, 0.3), (1.2, 1.25), (3.2, 1.25), (3.6, 0.45), (4.15, 0.0)], pitch=32)


class _Shades:
    def by_rule(self, kind, length=1):
        return 'pieces/%s%d.glb' % (kind, length), set(), 0, True


def _firs(zone):
    return [r for r in make_zone.dressed(zone, FIR, ground=False) if r['model'] == 'w']


def test_the_row_behind_a_way_s_dark_is_the_foot_of_the_fir_that_closes_it():
    zone = make_zone.way_flanked(gap_map())
    assert zone['walls'][2] == 'tttttttttt', zone['walls']
    assert make_zone.way_cleared(zone) == {(4, 4), (5, 4), (4, 3), (5, 3)}
    at = [(r['at'][0], r['at'][2]) for r in _firs(zone)]
    assert (5.0, 2.5) in at and (5.0, 1.0) not in at, at
    assert not [a for a in at if 4 < a[0] < 6 and 3 <= a[1] < 5], at
    far = dict(zone='z', kind='route', walls=['t????t', 't????t', 'tt  tt', '      '], cells=['######', '######', '##..##', '......'],
               doors=[dict(cells=[[2, 2], [3, 2]], dir='north', to='w')])
    assert make_zone.way_flanked(far)['walls'][0] == 'tt??tt'


def test_the_firs_at_a_way_between_trees_fill_their_blocks_and_touch_the_dark():
    firs = _firs(make_zone.way_open(gap_map()))
    mouth = {(r['at'][0], r['at'][2]) for r in firs if abs(r['scale'][0] - 0.8) < 0.001}
    assert {(5.0, 2.5), (3.0, 4.5), (7.0, 4.5)} <= mouth, mouth
    for r in firs:
        size = r['scale'][0]
        if (r['at'][0], r['at'][2]) in mouth:
            assert abs(r['at'][1] - -1.8 * size / 0.6) < 0.001, r
    assert all(abs(r['scale'][0] - 0.6) < 0.001 for r in firs if (r['at'][0], r['at'][2]) not in mouth and r['at'][2] < 7)
    crowns = [(r['at'][0], r['at'][2], 1.25 * r['scale'][0]) for r in firs]
    assert any(z + r >= 2.95 and x - r <= 4.0 and x + r >= 6.0 for x, z, r in crowns), crowns


def test_a_kind_s_dress_says_how_wide_its_tree_is_at_each_height(monkeypatch):
    box = lambda half, lo, hi: [(0, [(dx, y, dz) for dx in (-half, half) for y in (lo, hi) for dz in (-half, half)][i:i + 3], None) for i in (0, 3)]
    tris = box(1.0, 0.0, 1.0) + box(0.25, 1.0, 2.0) + [(0, [(1.0, 0.5, 1.0), (-1.0, 0.0, -1.0), (0.0, 2.0, 0.0)], None)]
    monkeypatch.setattr(make_zone, 'triangles', lambda model, origin: tris)
    profile = make_zone.tree_profile(None, (0.0, 0.0))
    assert len(profile) >= 8 and [y for y, _ in profile] == sorted(y for y, _ in profile) and profile[-1][0] == 2.0, profile
    assert abs(profile[0][1] - math.hypot(1, 1)) < 0.001 and profile[-1][1] <= math.hypot(1, 1)


def test_no_tree_stands_between_the_camera_and_who_walks_a_way_between_trees():
    """The named check: from play's camera, south and 32 degrees down, nobody on the six walked cells of the way is behind a fir."""
    floors = lambda x, z: 0.0
    zone = make_zone.way_open(gap_map())
    walked = [(x, z) for x in (4, 5) for z in (4, 5, 6)]
    firs = _firs(zone)
    for cell in walked:
        assert not make_zone.hides(firs, FIR['wall_profile'], 32, cell, floors), cell
    near = [r for r in firs if r['at'][2] >= 7 and 3 < r['at'][0] < 7]
    assert near and all(0.18 <= r['scale'][0] < 0.6 for r in near), near
    assert [r for r in firs if r['at'][0] == 1.0 and r['at'][2] >= 7]      # beside the walk: a full wood's firs may fill their blocks (BUG-5e1a7c00)
    cells = ['##########'] * 4 + ['####..####', '##......##', '##......##', '##########'] + ['..........'] * 3
    walls = gap_map()['walls'][:8] + ['          '] * 3
    low = make_zone.way_open(gap_map(cells=cells, walls=walls))
    assert not [r for r in _firs(low) if 4 <= r['at'][0] <= 6 and 7 <= r['at'][2] < 8], _firs(low)


def test_the_cell_over_the_records_console_is_counter():
    """The lobby's counter runs on under the console's screen (FireRed's tile 0x2E8): it was made a low wall, a bare grey square in the
    counter's red top (BUG-5e1a7b85)."""
    tiles = [[0, 0, 0], [0, 0x2E8, 0], [0, 0x2F0, 0]]
    assert {(1, 1), (1, 2), (0, 2)} == make_zone.made_tiled.of_tiles(tiles, 'trainer_tower')['counters']


def test_a_floor_tile_s_picture_runs_on_from_cell_to_cell():
    """BUG-5e1a7bfc: Let's Go's forest floor goes over three cells, and each cell of the ring past Pattern Bush began it anew: a grid of
    squares in the lawn. A tile for each place in the picture, its corners worded as the made ground words them (across, then down)."""
    block = (-0.5, 0.5, -0.02, 0.0, -0.5, 0.5)
    shaped = make_zone.made_gates.built('dress_floor', [(0, block, (0.0, 0.0, 1 / 3, 1 / 3))], ['t'], [dict(name='grass')])
    tiles = make_zone.floor_phases(shaped, 1 / 3)
    assert len(tiles) == 9

    def edge(tile, x=None, z=None):
        data = tile['meshes'][0]['data']
        got = set()
        for v in struct.iter_unpack('<8f', bytes(data)):
            px, _, pz, _, ny, _, u, w = v
            if ny > 0.5 and (x is None or px / 100 == pytest.approx(x)) and (z is None or pz / 100 == pytest.approx(z)):
                got.add((round(pz / 100 if x is not None else px / 100, 3), round(u % 1, 3) % 1, round(w % 1, 3) % 1))
        return got
    for i in range(4):
        assert edge(tiles[i % 3], x=0.5) == edge(tiles[(i + 1) % 3], x=-0.5) and edge(tiles[i % 3 * 3], z=0.5) == edge(tiles[(i + 1) % 3 * 3], z=-0.5)
    assert make_zone.floor_phases(shaped, 1.0) == [] and make_zone.floor_phases(shaped, 0.29) == []


def test_the_floor_s_rows_take_the_tile_of_their_cell():
    nine = ['p%d' % n for n in range(9)]
    dress = dict(floor=dict(ground='p0'), floor_phases={'p0': nine})
    rows = [dict(model='p0', at=[x + 0.5, 0, z + 0.5]) for x, z in ((0, 0), (1, 0), (0, 1), (5, 4), (-1, -1))] + [dict(model='other', at=[1.5, 0, 1.5])]
    assert [p['model'] for p in make_zone.phased(rows, dress)] == ['p0', 'p1', 'p3', 'p5', 'p8', 'other']
    got = make_zone.dressed(dict(zone='c', kind='room', cells=['...', '...']), dress)
    assert {(int(p['at'][0]), int(p['at'][2]), p['model']) for p in got} == {(x, z, nine[z * 3 + x]) for x in range(3) for z in range(2)}


def test_a_thing_against_a_made_room_s_wall_stands_before_its_face(tmp_path):
    """BUG-5e1a7bf2: a made room's wall is drawn with its face at the south edge of its shut cell, and the 32 bookshelves of eight rooms stood
    at that cell's middle, inside the wall, unseen; a picture hung on the face itself flickered. A thing stands with its back at the face, its
    depth its own model's; a hung one a hair before it."""
    class Pieces:
        low, size = {}, {'pieces/shelf.glb': (1.0, 0.5), 'pieces/card.glb': (1.0, 0.02)}

        def part(self, zone, word, one=False, run=False):
            return ('pieces/card.glb', set(), 1.0, True) if 'screen' in word else ('pieces/shelf.glb', set(), 1.0, False)

        def by_rule(self, kind, length=1):
            return None
    zone = dict(zone='z', kind='room', cells=['####', '####', '....'])
    acts = [('act', dict(cell=[1, 1], behavior=0x81)), ('act', dict(cell=[2, 1], behavior=0x8D))]
    made, _ = make_zone.make_things(acts, zone, None, None, None, Pieces(), str(tmp_path), lambda line: None)
    at = {r['model']: r['at'][2] for r in made}
    assert at['pieces/shelf.glb'] == 2.25 and at['pieces/card.glb'] == 2.02, at
    let_s_go_s, _ = make_zone.make_things(acts[:1], dict(zone, source=dict(pack='made/up')), None, None, None, Pieces(), str(tmp_path), lambda line: None)
    assert let_s_go_s[0]['at'][2] == 1.5, let_s_go_s      # a room of Let's Go's has its own walls
    # a shelf walked round on both sides is no wall: moved to its south face it stood on the walked floor (Celadon's Prize Room)
    island = dict(zone, cells=['....', '####', '....'])
    stood, _ = make_zone.make_things(acts[:1], island, None, None, None, Pieces(), str(tmp_path), lambda line: None)
    assert stood[0]['at'][2] == 1.5, stood


def test_a_thing_on_a_wall_does_not_come_forward_onto_the_person_before_it(tmp_path):
    """BUG-5e1a7bf2: the Prize Room's clerks stand on the cell before the glass cases' wall cells; the cases, brought before the face,
    stood round the clerks' waists. Where a person stands there the thing shows only a little before the face."""
    class Pieces:
        low, size = {}, {'pieces/case.glb': (1.0, 0.9)}

        def part(self, zone, word, one=False, run=False):
            return ('pieces/case.glb', set(), 1.0, False)

        def by_rule(self, kind, length=1):
            return None
    zone = dict(zone='z', kind='room', cells=['####', '####', '....'], spots=[dict(kind='person', cell=[1, 2])])
    acts = [('act', dict(cell=[1, 1], behavior=0x82)), ('act', dict(cell=[3, 1], behavior=0x82))]
    made, _ = make_zone.make_things(acts, zone, None, None, None, Pieces(), str(tmp_path), lambda line: None)
    front = {r['at'][0]: round(r['at'][2] + 0.45 * r['scale'][2], 4) for r in made}
    assert front[1.5] == 2.15 and front[3.5] == 2.9, front      # the person's feet are at 2.5


def test_a_case_with_a_person_before_it_keeps_its_whole_back_before_the_wall(tmp_path):
    """BUG-5e1a7bf2: the Safari Zone North rest house's right bookcase was held back for the man before it until its back board lay
    inside the wall, and the wall showed between its books. The case is made shallower, never set into the wall."""
    class Pieces:
        low, size = {}, {'pieces/case.glb': (1.0, 0.6)}

        def part(self, zone, word, one=False, run=False):
            return ('pieces/case.glb', set(), 1.0, False)

        def by_rule(self, kind, length=1):
            return None
    zone = dict(zone='z', kind='room', cells=['####', '####', '....'], spots=[dict(kind='person', cell=[1, 2])])
    made, _ = make_zone.make_things([('act', dict(cell=[1, 1], behavior=0x82))], zone, None, None, None, Pieces(), str(tmp_path), lambda line: None)
    case = made[0]
    back, front = (round(case['at'][2] + side * 0.3 * case['scale'][2], 4) for side in (-1, 1))
    assert back >= 2.0 and front == 2.15, (back, front)      # the wall's face is at 2.0; the person's feet at 2.5


def test_a_desk_a_row_stands_is_not_given_up_to_the_computer_on_it():
    """BUG-5e1a7bf3: FireRed's computer in a room was left to the room's row (its desk and computer) by the maker of things, and the row was
    left to the computer by the maker of rows: neither stood, and the secret house's two desks were bare floor."""
    zone = dict(zone='safari_secret_house', kind='room', cells=['#' * 13] * 2 + ['.' * 13] * 9)
    held = make_zone.held_by_layers(zone, [('act', dict(cell=[3, 5], behavior=0x97)), ('act', dict(cell=[1, 1], behavior=0x81)), ('pc', [6, 3]),
                                           ('healer', [8, 7])])
    assert held == {(1, 1), (6, 3), (8, 7), (9, 7)}, held


def test_a_telephone_a_small_thing_or_a_folded_picture_takes_no_row_s_cell():
    """R15: a row of dress.json stands aside for an act on its cell, but for the telephone on a desk, the cutting board on a fridge and the
    cells of a picture run that make no piece of their own the act stands no furniture: the desk, the fridge and two pictures were dropped."""
    zone = dict(zone='z', kind='room', cells=['#' * 10] * 2 + ['.' * 10] * 3)
    acts = [('act', dict(cell=[x, 1], behavior=0x94)) for x in (5, 6, 7)]
    acts += [('act', dict(cell=[1, 3], behavior=0x96)), ('act', dict(cell=[2, 3], behavior=0x90)), ('act', dict(cell=[3, 3], behavior=0x81))]
    held = make_zone.held_by_layers(zone, acts)
    assert held == {(5, 1), (3, 3)}, held


def test_three_island_s_kitchen_stands_whole_with_its_front_to_the_room():
    """BUG-5e1a7bf2: FireRed's kitchen answers when read, so the layers' answer took its cells: the room's kitchen row was left out, two bottles
    on trays stood in its place, and the row's turn would have shown the unit's open back (its front is its own +x)."""
    zone = dict(zone='three_island_house1', kind='room', cells=['#' * 11] * 2 + ['.' * 11] * 3)
    asked = [('act', dict(cell=[x, 1], behavior=b)) for x, b in ((8, 0x8A), (9, 0x8A), (10, 0x90))]
    assert not {(8, 1), (9, 1)} & make_zone.held_by_layers(zone, asked)
    assert [a['cell'] for _, a in make_zone.given_way(zone, asked)] == [[10, 1]], 'no piece of its own for the kitchen\'s two cells'
    row, = [r for r in make_zone.furniture_rows(zone) if r.get('part') == 'kitchen01']
    import numpy as np
    front = make_zone.unseen.stood(np.array([1.0, 0.0, 0.0]), dict(row, at=[0, 0, 0]))
    assert np.allclose(front, [0, 0, 1], atol=1e-6), front


def deep_map(**more):
    """gap_map with two more ranks of wood behind: door cells (4, 8) (5, 8), dark row 7, foot row 6."""
    walls = ['tttttttttt'] * 4 + gap_map()['walls']
    cells = ['##########'] * 4 + gap_map()['cells']
    return dict(gap_map(walls=walls, cells=cells, doors=[dict(cells=[[4, 8], [5, 8]], dir='north', to='w')]), **more)


def _covered(zone, x, z):
    return make_zone.covered(_firs(zone), FIR['wall_profile'], 32, (x, z), lambda a, b: 0.0)


def test_the_camera_does_not_see_the_ground_a_crown_shows_over():
    """BUG-5e1a7bc4: at play's 32 degrees a crown shows over the ground north of its foot; the first design judged the plan."""
    fir = [dict(model='w', at=[5.0, -2.4, 2.5], scale=[0.8] * 3)]
    seen = lambda x, z: make_zone.covered(fir, FIR['wall_profile'], 32, (x, z), lambda a, b: 0.0)
    for point in ((5.0, 1.0), (5.0, 2.7), (4.1, 1.3), (4.1, -1.9)):
        assert seen(*point), point
    for point in ((5.0, 2.8), (4.1, 1.5), (3.9, 1.0), (5.0, -3.0)):
        assert not seen(*point), point


def test_the_firs_of_a_way_s_mouth_stand_on_firered_s_feet():
    """BUG-5e1a7bc4: the three firs of a mouth stood half a cell north of FireRed's trunks, and beside the dark no crown showed."""
    feet = [(3.0, 4.5), (7.0, 4.5), (5.0, 2.5)]
    assert make_zone.mouth_feet(make_zone.way_flanked(gap_map())) == feet
    assert make_zone.mouth_feet(make_zone.way_flanked(gap_map(tileset='berry_forest'))) == []
    assert make_zone.mouth_feet(gap_map(doors=[dict(cells=[[4, 4], [5, 4]], dir='south', to='w')])) == []
    assert make_zone.mouth_feet(gap_map(walls=[r.replace('t', 'r') for r in gap_map()['walls']])) == []
    zone = make_zone.way_open(gap_map())
    stood = {(r['at'][0], r['at'][2]): r for r in _firs(zone)}
    for at in feet:
        assert at in stood and abs(stood[at]['scale'][0] - 0.8) < 0.001 and abs(stood[at]['at'][1] - -2.4) < 0.001, (at, sorted(stood))
    assert not {(3.0, 4.0), (7.0, 4.0), (5.0, 2.0)} & set(stood), sorted(stood)
    heights = [[100] * 10 for _ in gap_map()['walls']]
    heights[2][2] = 50
    low = {(r['at'][0], r['at'][2]): r for r in _firs(make_zone.way_open(gap_map(heights=heights)))}
    assert abs(low[3.0, 4.5]['at'][1] - -1.4) < 0.001, low[3.0, 4.5]      # the foot's own cell, not the block's corner
    bare = [r[:2] + ('?' if 2 <= z <= 4 else r[2]) + r[3:] for z, r in enumerate(gap_map()['walls'])]
    assert (3.0, 4.5) in {(r['at'][0], r['at'][2]) for r in _firs(make_zone.way_open(gap_map(walls=bare)))}, 'a foot no block took gets its own fir'
    firs = _firs(zone)
    for k in range(6):
        for x in (3.8, 6.2):      # a crown shows beside the dark at both sides
            assert make_zone.covered(firs, FIR['wall_profile'], 32, (x, 3.0 + k / 10), lambda a, b: 0.0), (x, 3.0 + k / 10)


def test_the_firs_behind_a_way_s_mouth_fill_their_blocks_to_the_edge():
    """BUG-5e1a7bc4: the ranks behind kept the small size, so lawn and sea showed between them."""
    zone = make_zone.way_open(deep_map())
    firs = _firs(zone)
    stood = {(r['at'][0], r['at'][2]): r for r in firs}
    for x in (3.0, 5.0, 7.0):
        for z in (1.0, 3.0):
            assert abs(stood[x, z]['scale'][0] - 0.8) < 0.001 and abs(stood[x, z]['at'][1] - -2.4) < 0.001, stood[x, z]
    assert all(abs(r['scale'][0] - 0.8) < 0.001 for r in firs if r['at'][0] in (1.0, 9.0) and r['at'][2] < 7), firs      # blocks side by side (BUG-5e1a7c00)
    for i in range(17):
        for k in range(51):
            assert _covered(zone, 4.2 + i / 10, k / 10), (4.2 + i / 10, k / 10)      # no ground is seen through the gap


def test_a_way_s_shade_is_a_pool_under_its_firs_with_no_edge():
    """BUG-5e1a7bc4: the dark was asked as a plate with hard sides and a hard far end, and lay as a rectangle on open lawn."""
    band = make_zone.made_gates.shade_band(sides=0.3)
    alpha, (w, h) = band.getchannel('A'), band.size
    dark = make_zone.made_gates.SHADE_DARK
    assert w >= 96 and h >= 80
    at = lambda a, u: alpha.getpixel((round(a / 3.5 * (w - 1)), round(u / 5 * (h - 1))))      # a: cells from the far end, u: from a side
    assert all(alpha.getpixel((x, y)) == 0 for x in range(w) for y in (0, h - 1))
    assert all(alpha.getpixel((x, y)) == 0 for y in range(h) for x in (0, w - 1))
    for a in (1.0, 1.5, 2.0, 2.25):
        assert abs(at(a, 2.5) - dark) <= 2, a
    assert abs(at(3.0, 2.5) - 0.6 * dark) <= 4
    assert 0.25 * at(1.0, 2.5) <= at(0.5, 2.5) <= 0.6 * at(1.0, 2.5)
    assert 0.25 * at(3.0, 2.5) <= at(3.25, 2.5) <= 0.6 * at(3.0, 2.5)
    assert abs(at(1.5, 1.5) - dark) <= 2 and abs(at(1.5, 3.5) - dark) <= 2
    assert 0.4 * dark <= at(1.5, 0.75) <= 0.6 * dark and at(1.5, 1.2) >= 0.8 * dark
    for x in range(w):
        for y in range(h):
            here = alpha.getpixel((x, y))
            assert x == 0 or abs(here - alpha.getpixel((x - 1, y))) <= 0.1 * dark, (x, y)
            assert y == 0 or abs(here - alpha.getpixel((x, y - 1))) <= 0.1 * dark, (x, y)


def test_a_way_s_shade_lies_from_the_door_row_s_middle_to_a_cell_past_the_foot_row():
    rows, _ = make_zone.way_shades(make_zone.way_flanked(gap_map()), _Shades())
    assert [(r['model'], r['at'], r['scale']) for r in rows] == [('pieces/way_shade5.glb', [5.0, 0.02, 2.75], [1, 1, 1])], rows
    walls = list(gap_map()['walls'])
    walls[2:4] = ['tttttttttt', 'tttttttttt']
    rows, _ = make_zone.way_shades(gap_map(walls=walls), _Shades())      # no shut row
    assert [(r['at'], r['scale']) for r in rows] == [([5.0, 0.02, 3.25], [1, 1, round(2.5 / 3.5, 4)])], rows
    assert make_zone.way_shades(make_zone.way_flanked(gap_map(tileset='berry_forest')), _Shades()) == ([], set())


@pytest.mark.parametrize('made', [gap_map, deep_map])
def test_nothing_lit_is_seen_through_or_beside_a_way_s_dark(made):
    """BUG-5e1a7bc4, the named check: the ranks, the three feet and the shade together leave no lit lawn behind or beside the dark."""
    zone = make_zone.way_open(made())
    door = zone['doors'][0]['cells'][0][1]
    (row,), _ = make_zone.way_shades(zone, _Shades())
    band = make_zone.made_gates.shade_band(sides=0.3).getchannel('A')
    wide, long = 5.0, 3.5 * row['scale'][2]
    x0, z0 = row['at'][0] - wide / 2, row['at'][2] - long / 2

    def shade(x, z):
        u, a = (x - x0) / wide, (z - z0) / long
        return band.getpixel((round(a * (band.width - 1)), round(u * (band.height - 1)))) if 0 <= u <= 1 and 0 <= a <= 1 else 0
    least = 0.25 * make_zone.made_gates.SHADE_DARK
    points = [(4.2 + i / 10, door - k / 10) for i in range(17) for k in range(10 * door + 1)]
    points += [(x + i / 10, door - 1 + k / 10) for x in (3.6, 6.0) for i in range(5) for k in range(11)]
    lit = [p for p in points if not _covered(zone, *p) and shade(*p) < least]
    assert not lit, lit[:20]


def test_the_ways_in_are_made_again_in_a_player_s_world():
    root = Path(__file__).resolve().parents[4]
    with open(root / 'installer' / 'recipes' / 'letsgo_world' / 'forest-ways-soft-shade.json', encoding='utf-8') as f:
        row = json.load(f)
    assert row['areas'] == ['bond_bridge', 'green_path'] and row['id'] == 'forest-ways-soft-shade'


def test_a_block_fir_stands_on_the_ground_of_the_row_it_stands_in():
    """Green Path (44, 10): a fir's foot was half a cell under the ground, its height read from its block's north-west cell (BUG-5e1a7c00)."""
    walls = ['      ', '  tt  ', '  tt  ', '  tt  ', '      ', '  tt  ', '  tt  ']
    cells = [''.join('#' if c == 't' else '.' for c in row) for row in walls]
    heights = [[100] * 6 for _ in walls]
    heights[1][2] = heights[5][2] = 50      # the corner cells alone: a three-row block and a two-row one
    firs = {r['at'][2]: r['at'][1] for r in _firs(dict(zone='z', kind='route', walls=walls, cells=cells, heights=heights))}
    assert firs == {3.0: -0.8, 6.0: -0.8}, firs
    heights[1][2] = heights[5][2] = 150      # and none stands over it
    firs = {r['at'][2]: r['at'][1] for r in _firs(dict(zone='z', kind='route', walls=walls, cells=cells, heights=heights))}
    assert firs == {3.0: -0.8, 6.0: -0.8}, firs


def _block_wood(walls, **more):
    cells = [''.join('#' if c == 't' else '.' for c in row) for row in walls]
    return dict(dict(zone='z', kind='route', walls=walls, cells=cells), **more)


def test_block_firs_side_by_side_fill_their_blocks_and_a_tree_alone_keeps_its_size():
    """A WOOD READ AS AN ORCHARD (BUG-5e1a7c00): a fir 1.5 wide on a block 2 wide left a lane of lawn between every two."""
    wood = ['          ', 'tttt  tt  ', 'tttt  tt  ', '          ']
    sizes = {r['at'][0]: r['scale'][0] for r in _firs(_block_wood(wood))}
    assert sizes == {1.0: 0.8, 3.0: 0.8, 7.0: 0.6}, sizes
    tall = ['    ', ' tt ', ' tt ', ' tt ', ' tt ', '    ']
    assert [r['scale'][0] for r in _firs(_block_wood(tall))] == [0.8, 0.8], 'row on row'


def test_a_block_fir_grows_only_where_it_hides_no_walked_cell_the_small_one_leaves_seen(monkeypatch):
    wood = ['      '] * 7 + ['tttttt', 'tttttt']
    zone = _block_wood(wood)
    cells = [(x, z) for z in range(7) for x in range(6)]
    hidden = lambda: {c for c in cells if make_zone.hides(_firs(zone), FIR['wall_profile'], 32, c, lambda a, b: 0.0)}
    now = hidden()
    monkeypatch.setattr(make_zone, 'MOUTH', 1)
    assert now <= hidden(), sorted(now - hidden())


def test_the_rock_past_a_north_edge_stands_as_high_as_the_mountain_beside_it():
    """MT. EMBER (29,9): sky showed at the upper left corner, over the ring past the low part of the north edge, seen from the terrace 7 cells
    up (BUG-5e1a7bc7). The camera looks north, so there the ring takes the highest edge within its view; no other side changes."""
    tops = [0.0] * 20 + [7.0] * 20
    ring = [(5, -1, 'r', 0.0), (8, -2, 'r', 0.0), (30, -1, 'r', 7.0), (-3, -1, 'r', 0.0), (8, -1, '~', 0.0), (-1, 3, 'r', 0.0), (8, 9, 'r', 0.0)]
    got = make_zone.backdrop(ring, tops)
    assert [c[3] for c in got] == [0.0, 7.0, 7.0, 0.0, 0.0, 0.0, 0.0], got
    assert [c[:3] for c in got] == [c[:3] for c in ring]


def test_two_bookshelf_cells_take_one_bookcase_with_books_at_its_own_size(tmp_path):
    """FireRed's bookcases are two cells wide; a steel locker stood on each of their cells (BUG-5e1a7c04). A part is named here by the
    material its picture is (the part's name says nothing: `shelf06` was the locker)."""
    worn = {('t007r0701', 'bm_shelf01'): ('bm_books01_01', 1.82), ('t001r0101', 'bm_shelf05'): ('bm_shelf05_01', 0.69),
            ('t001r0201', 'shelf05_1'): ('bm_shelf05_03', 0.76), ('t008r0101', 'shelf06'): ('bm_shelf15_01', 1.24)}

    class Fake:
        low, size, wide = {}, {}, {}

        def part(self, zone, part, **kw):
            material, wide = worn[zone, part]
            return 'pieces/%s.glb' % material, set(), wide, False

    zone = dict(zone='z', kind='room', cells=['##########', '..........'])
    acts = [('act', dict(cell=[x, 0], behavior=b)) for x, b in ((0, 0x81), (1, 0x81), (2, 0x81), (3, 0x81), (5, 0x81), (7, 0x89), (8, 0x8B), (9, 0xA2))]
    made, _ = make_zone.make_things(acts, zone, None, None, None, Fake(), str(tmp_path), lambda line: None)
    got = [(r['model'][7:-4], r['at'][0], r['scale'][0]) for r in made]
    assert got == [('bm_books01_01', 1.0, 1), ('bm_books01_01', 3.0, 1), ('bm_shelf05_01', 5.5, 1), ('bm_shelf05_01', 7.5, 1),
                   ('bm_shelf05_03', 8.5, 1), ('bm_shelf05_03', 9.5, 1)], got
    from world import made_furniture
    assert ('t008r0101', 'shelf06') not in made_furniture.FROM.values(), 'the locker (bm_shelf15_01) stands for nothing FireRed draws'


def _ring_model(monkeypatch, rings):
    """A made-up sea model: square rings (across, strip) by the band's three rows, v 0.54 at the waterline, 0.15 out, 0.85 in and up."""
    faces, pos, uv = [], [], []
    for n, (across, strip) in enumerate(rings):
        half, x0 = across / 2, 20 * n
        corner = lambda r, y: [[x0 + a * r, y, b * r] for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        rows = [(corner(half, 0.0), 0.54), (corner(half + strip, 0.0), 0.15), (corner(half - 0.1, 0.27), 0.85)]
        if strip:      # the outer corners straight out of their edges' middles, one a side, as a ring's own run beside them
            h, o = half, half + strip
            rows[1] = ([[x0, 0.0, -o], [x0 + o, 0.0, 0.0], [x0, 0.0, o], [x0 - o, 0.0, 0.0]], 0.15)
        ids = []
        for points, v in rows:
            ids.append(range(len(pos), len(pos) + 4))
            pos += points
            uv += [(0.0, v)] * 4
        for k in range(4):
            for tri in ((ids[0][k], ids[0][(k + 1) % 4], ids[1][k]), (ids[0][k], ids[0][(k + 1) % 4], ids[2][k])):
                faces.append((0, 0, list(tri), [pos[i] for i in tri], n))
    mesh = dict(name='band', polys=[])
    model = dict(materials=[dict(name='wave', shader='FieldWaterShader02')], groups=['sea'], meshes=[mesh])
    monkeypatch.setattr(make_zone, 'runs_of', lambda m, groups, material=None: ([f[:4] for f in faces], [{i for i, f in enumerate(faces) if f[4] == n} for n in range(len(rings))]))
    monkeypatch.setattr(make_zone.gf2glb, 'decoded', lambda m: (len(pos), {0: [[c * make_zone.UNITS for c in p] for p in pos], 3: uv}))
    return model, [f[:4] for f in faces], pos


def test_let_s_go_s_ring_widths_are_read_by_rock_size(monkeypatch):
    model, _, _ = _ring_model(monkeypatch, [(1.3, 0.29), (2.75, 0.26), (4.2, 0.34)])
    assert make_zone.ring_widths(model) == {1.3: 0.29, 2.75: 0.26, 4.2: 0.34}


def test_an_added_rock_s_ring_is_as_wide_on_the_water_as_let_s_go_s_rock_of_its_size(monkeypatch):
    """BUG-5e1a7bd0, step 8: our rocks shrank the ring with them: 0.10 m on a single, 0.19 on a block, where Let's Go's wear 0.29 and 0.26."""
    table = {1.3: 0.29, 2.75: 0.26, 4.2: 0.34}
    assert make_zone.strip_of({1.07: 0.16, **table}, 1.17) == 0.29, 'the little rock just under ours is not the measure'
    model, faces, pos = _ring_model(monkeypatch, [(4.1, 0.34)])
    for size, strip in ((0.2862, 0.29), (0.5725, 0.26)):
        assert make_zone.strip_of(table, 4.1 * size) == strip
        got = make_zone.widened(model, faces, range(len(faces)), strip / size)
        moved = [[c / make_zone.UNITS for c in p] for p in got['meshes'][0]['_pos']]
        outer = moved[4:8]
        for p in outer:
            assert abs(math.hypot(p[0], p[2]) - (2.05 + strip / size)) < 1e-6 and p[1] == 0.0, p
        assert moved[:4] == pos[:4] and moved[8:] == pos[8:], 'the waterline row and the row on the stone are unmoved'


def test_a_boulder_stands_without_the_ground_band_round_its_foot():
    """Mt. Ember's summit (BUG-5e1a7c08): each boulder lay on a square of the donor's own ground, a cell wide, on FireRed's floor."""
    band = lambda y0, y1: (0, 0, [], [(0.0, y0, 0.0), (1.0, y0, 0.0), (1.0, y1, 0.0)])
    faces = [band(0.0, 0.12), band(0.12, 0.4), band(0.4, 0.9)]
    assert make_zone.without_skirt(faces, [0, 1, 2]) == [1, 2]


def test_the_path_past_an_open_edge_has_its_leaf_rim_too(monkeypatch, tmp_path):
    """The ground past the edge is the maker's own too (BUG-5e1a7bfc), so its way has the same rim (BUG-5e1a7bc4): half cells, the earth whole
    inside them."""
    made = []
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, wear, donor, rim=(): made.append((shapes, rim)) or 'model')
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='pieces/plate.glb', at=[0, 0, 0]), {'pieces/plate.glb'}))
    zone = dict(zone='t', kind='route', width=2, height=2, cells=['..', '..'], heights=[[100, 100], [100, 100]], floor=['gp', 'gg'],
                floor_kinds={'g': 'grass', 'p': 'path'})
    dress = dict(ground=[(('its model', 'settings', 'pictures'), {'grass': 'lawn', 'path': 'earth'})])
    make_zone.ring_ground(str(tmp_path), zone, dress, [(2, 0, 'path', 1.0), (2, 1, 'grass', 1.0)])
    (shapes, rim), = made
    assert len(shapes['path']) == 4 and len(shapes['grass']) == 1
    assert {(2.0, 1.0), (2.5, 1.0), (3.0, 1.0)} <= set(rim) and (2.5, 0.5) not in rim


def test_a_barrier_between_two_counter_cells_is_the_counter_s_flap_one_part_whole_and_in_its_line():
    """BUG-5e1a7b85: in the Trainer Tower's lobby the room's walls drew their block on the flap's cell and the barrier's posts and rails poked
    up through its top; the block also stood when the flap opened."""
    act = lambda x, z: ('act', dict(cell=[x, z], behavior=make_zone.COUNTER_BEHAVIOUR))
    gate = lambda *cells: ('gate', dict(cells=[list(c) for c in cells], make='barrier', shut=True))
    asked = [act(16, 10), act(18, 10), act(3, 2), gate((17, 10)), gate((4, 2)), gate((8, 8))]
    assert make_zone.flap_cells(asked) == {(17, 10)}, 'counter on both its sides, or it is a barrier'
    (name, block), (lip_name, lip), (line_name, line) = make_zone.made_gates.parts('flap', 1)
    assert block == (-0.5, 0.5, 0.0, make_zone.made_rooms.COUNTER, -0.5, 0.5), "the counter's height, the whole cell, its front in the line"
    own = make_zone.made_gates.OWN
    assert (name, lip_name, line_name) == ('flap_face', 'flap_lip', 'flap_line') and own[name][:3] == (180, 180, 164) and own[line_name][:3] == (205, 82, 65)
    assert lip[4] == -0.5 and lip[2] >= block[3] and min(own[lip_name][:3]) > 225, 'a white lip at the far edge'
    assert 0.2 < line[4] < line[5] < 0.5 and line[5] - line[4] <= 0.08 and line[2] >= block[3], 'a thin red line near the front'


def long_fir(second=9.5, reach=1.0):
    """A made-up fir: a trunk 0.3 wide and 4.0 high at (5.0, 5.0); four boughs at 1.0 to 1.3 high, each two joined faces, out to 1.2
    and on to 2.0; a top of four faces 0.6 wide at 3.0; a second such tree at (`second`, 5.0): a little over two boughs apart, so their ends share no corner. Each face wears the leaf picture from the
    trunk outward."""
    points, faces = [], {0: [], 1: []}

    def face(material, *corners):
        faces[material] += range(len(points), len(points) + 3)
        points.extend(corners)

    for mx in (5.0, second):
        face(0, ((mx - 0.15, 0.0, 5.0), 0), ((mx + 0.15, 0.0, 5.0), 0), ((mx - 0.15, 4.0, 5.0), 0))
        face(0, ((mx + 0.15, 0.0, 5.0), 0), ((mx + 0.15, 4.0, 5.0), 0), ((mx - 0.15, 4.0, 5.0), 0))
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            at = lambda r, y, u: ((mx + dx * r * reach, y, 5.0 + dz * r * reach), u)
            face(1, at(0.1, 1.0, 0.0), at(0.1, 1.3, 0.0), at(1.2, 1.15, 1.0))
            face(1, at(1.2, 1.15, 0.0), at(2.0, 1.0, 1.0), at(2.0, 1.3, 1.0))
        for (ax, az), (bx, bz) in (((1, 0), (0, 1)), ((0, 1), (-1, 0)), ((-1, 0), (0, -1)), ((0, -1), (1, 0))):
            face(1, ((mx, 4.2, 5.0), 0.0), ((mx + 0.6 * ax, 3.0, 5.0 + 0.6 * az), 1.0), ((mx + 0.6 * bx, 3.0, 5.0 + 0.6 * bz), 1.0))
    data = b''.join(struct.pack('<5f', x * 100, y * 100, z * 100, u, 0.5) for (x, y, z), u in points)
    mesh_ = dict(attrs=[dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)], data=data,
                 polys=[dict(material=m, faces=f) for m, f in faces.items()])
    leaf = dict(name='crown', maps=[('Texture01', 0)], values=dict(DiscardValuie=0.6), switches=dict(DiscardEnable=True))
    return dict(textures=['leaf'], materials=[dict(name='trunk', maps=[], values={}, switches={}), leaf], groups=[dict(bone=0, mesh=0)],
                bones=[part()], meshes=[mesh_])


def _crown_faces(tree):
    return sum(len(p['faces']) // 3 for m in tree['meshes'] for p in m['polys'] if p['material'] == 1)


def _leaf(holes=True):
    from PIL import Image
    picture = Image.new('L', (30, 4), 255)
    if holes:
        picture.paste(0, (20, 0, 30, 4))
    return {'crown': (picture, 0.6)}


def test_a_tree_is_cut_with_its_boughs_whole():
    """BOND BRIDGE (BUG-5e1a7c00): the fir was sawn to a pole: every bough lost its outer end."""
    for second in (9.5, 6.4):      # a neighbour's bough that passes over this trunk is still the neighbour's
        tree, (mx, _), _ = make_zone.one_tree(long_fir(second), 'trunk', 'crown')
        assert abs(mx - 5.0) < 1e-6 and _crown_faces(tree) == 12


def test_a_tree_s_seen_width_leaves_out_the_holes_of_its_leaf_picture():
    tree, middle, _ = make_zone.one_tree(long_fir(), 'trunk', 'crown')
    seen = make_zone.tree_seen(tree, middle, _leaf())
    assert len(seen) == 16
    low = [w for h, w in seen if h <= 0.9]
    assert low and max(low) == 0, 'the bare trunk is no crown'
    wide = max(w for _, w in seen)
    assert seen[[w for _, w in seen].index(wide)][0] <= 1.5 and wide < 0.85 * max(w for _, w in make_zone.tree_profile(tree, middle))
    kept = dict(tree, meshes=[dict(tree['meshes'][0], polys=[dict(p, faces=[c for i in range(0, len(p['faces']), 3)
                for t in [p['faces'][i:i + 3]] if max(abs(make_zone.gf2glb.decoded(tree['meshes'][0])[1][0][v][0] / 100 - 5) for v in t) < 1.9 for c in t])
                if p['material'] == 1 else p for p in tree['meshes'][0]['polys']])])
    assert wide > max(w for _, w in make_zone.tree_seen(kept, middle, _leaf())), 'the outer faces are seen'
    assert max(w for _, w in make_zone.tree_seen(tree, middle, _leaf(False))) > wide


def _route_dress(tmp_path, monkeypatch):
    """The route kind's dress of the made-up long fir, and the piece written of it."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    entry = dict({k: v for k, v in table['kinds']['route'].items() if k not in ('edges', 'rock', 'litter', 'cover', 'tuft', 'skin')},
                 tree=dict(trunk='trunk', crown='crown'))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / (entry['from'] + '.json')).write_text(json.dumps(dict(source=dict(pack='made/up'))))
    few = tmp_path / 'dress.json'
    few.write_text(json.dumps(dict(made=['route'], kinds=dict(route=entry), views=table['views'])))
    from PIL import Image
    picture = Image.new('RGBA', (30, 4), (40, 120, 40, 255))
    picture.putalpha(_leaf()['crown'][0])
    picture.save(tmp_path / 'leaf.png')
    fir = long_fir(14.0, reach=2.0)      # wide enough to be drawn smaller, as Route 1's
    model = dict(fir, materials=[dict(name=entry['floor'], maps=[], values={}), *fir['materials']])
    model['meshes'] = [dict(fir['meshes'][0], polys=[dict(p, material=p['material'] + 1) for p in fir['meshes'][0]['polys']])]
    written = []
    monkeypatch.setattr(make_zone, 'DRESS', str(few))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, [], str(tmp_path)))
    monkeypatch.setattr(make_zone, 'Pictures', lambda world, texdir: None)
    monkeypatch.setattr(make_zone, 'triangles', lambda *a: [])
    monkeypatch.setattr(make_zone, 'repeat_of', lambda *a: 1.0)
    monkeypatch.setattr(make_zone.made_gates, 'parts', lambda kind, n: [(0, None)])
    monkeypatch.setattr(make_zone.made_gates, 'built', lambda kind, blocks, textures, materials: blocks[0][0])
    monkeypatch.setattr(make_zone, 'zone_glb', lambda built, *a: (written.append(built), (b'x', []))[1])
    monkeypatch.setattr(make_zone, 'write', lambda path, data: None)
    monkeypatch.setattr(make_zone, 'worn', lambda data: set())
    dress = make_zone.kind_dress(str(tmp_path), str(tmp_path), str(tmp_path), 'route')[0]
    return dress, next(w for w in written if isinstance(w, dict) and 'meshes' in w)


def test_a_tree_alone_is_seen_one_and_a_half_cells_wide_and_a_block_s_two(tmp_path, monkeypatch):
    dress, piece = _route_dress(tmp_path, monkeypatch)
    seen = max(w for _, w in dress['wall_profile'])
    assert dress['wall_seen'] == seen and abs(dress['wall_scale'] * seen - 0.75) < 0.001
    assert sum(len(p['faces']) // 3 for m in piece['meshes'] for p in m['polys'] if len(p['faces']) > 6) == 12
    assert len(dress['wall_profile']) == 16


def test_no_gap_between_neighbouring_crowns_of_a_wood_is_wider_than_let_s_go_s(tmp_path, monkeypatch):
    dress, piece = _route_dress(tmp_path, monkeypatch)
    seen = max(w for _, w in make_zone.tree_seen(piece, (5.0, 5.0), _leaf()))      # what stands, not what the size was reckoned from
    assert abs(seen - dress['wall_seen']) < 1e-3 and make_zone.CROWNS_APART == 0.25
    lay = lambda walls: [r for r in make_zone.dressed(_block_wood(walls), dress, ground=False) if r['model'] == dress['wall']]
    gaps = make_zone.crown_gaps(lay(['tttttttt'] * 6 + ['        '] * 2), seen)
    assert gaps and max(gaps) <= make_zone.CROWNS_APART, gaps
    alone = lay(['tt  tt', 'tt  tt'])
    assert min(make_zone.crown_gaps(alone, seen)) > make_zone.CROWNS_APART and {r['scale'][0] for r in alone} == {dress['wall_scale']}


def test_one_fir_stands_on_a_block_and_none_where_four_meet():
    """Design 3: a whole fir closes the lanes, so no fir is stood where four blocks meet."""
    deep = dict(zone='isle', kind='town', cells=['####'] * 4 + ['....'], walls=['tttt'] * 4 + ['    '])
    for zone in (deep, dict(deep, heights=[[31] * 4, [31] * 4, [81] * 4, [81] * 4, [81] * 4])):
        at = [(r['at'][0], r['at'][2]) for r in make_zone.dressed(zone, dict(floor={'ground': 'g'}, wall='w', wall_scale=0.75), ground=False) if r['model'] == 'w']
        assert (2.0, 2.0) not in at and len(at) == 4, at


def test_a_cover_s_window_is_read_in_the_cells_of_its_zone_wherever_the_zone_lies(tmp_path, monkeypatch):
    """BUG-5e1a7c00: Route 1 lies at [10, -40] in its model, so a window read in the model's own numbers held no clump and no wood wore its feet."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'road001.json').write_text(json.dumps(dict(origin=[10, -40], source={'pack': 'a'})), encoding='utf-8')
    clump = [(None, None, None, [(10.2, 0.0, -39.8), (10.8, 0.5, -39.2), (10.8, 0.0, -39.8)])]
    monkeypatch.setattr(make_zone, 'edge_source', lambda *a: (dict(materials=[dict(name='grass')], groups=[]), {}, str(tmp_path)))
    monkeypatch.setattr(make_zone, 'runs_of', lambda *a: (clump, [{0}]))
    monkeypatch.setattr(make_zone, 'alone', lambda model, faces, run: ({}, (10.5, -39.5), 0.0))
    monkeypatch.setattr(make_zone, 'zone_glb', lambda *a: (b'piece', []))
    monkeypatch.setattr(make_zone, 'shapeless', lambda data: False)
    monkeypatch.setattr(make_zone, 'worn', lambda data: set())
    monkeypatch.setattr(make_zone, 'write', lambda path, data: None)
    monkeypatch.setattr(make_zone, 'let_go', lambda source: None)
    made, files = make_zone.forest_cover(None, str(tmp_path), None, dict({'from': 'road001'}, materials=['grass'], window=[0, 0, 1], low=1.0))
    assert made and list(made['cells']) == [(0, 0)] and files
    assert made['cells'][0, 0][0][2:4] == (0.5, 0.5)


def test_the_rim_of_a_wood_wears_the_ledge_s_clumps_and_no_walked_cell_does():
    cover = dict(period=1, cells={(0, 0): [('clump', 0.0, 0.5, 0.5, 0.3)]})
    dress = dict(floor={'ground': 'g'}, wall='w', wall_scale=0.75, cover=cover)
    zone = _block_wood(['      '] * 2 + ['tttt  '] * 4 + ['      '] * 2)
    at = {(int(r['at'][0]), int(r['at'][2])) for r in make_zone.dressed(zone, dress, ground=False) if r['model'] == 'clump'}
    assert at == {(3, 3), (3, 4), (3, 5), (0, 5), (1, 5), (2, 5)}, sorted(at)
    single = _block_wood(['      '] * 2 + ['tt    '] * 2 + ['      '] * 2)
    assert not [r for r in make_zone.dressed(single, dress, ground=False) if r['model'] == 'clump'], 'a tree alone wears none'


# BUG-5e1a7c00 (design/fir-wood-first-row-design-1231.md): a wood's fir stands with its boughs to the ground
def test_a_kind_s_dress_says_how_far_over_its_foot_a_tree_s_crown_begins(tmp_path, monkeypatch):
    dress = _route_dress(tmp_path, monkeypatch)[0]
    assert dress.get('wall_bare') == 1.0, dress.get('wall_bare')


BARE = dict(FIR, wall_bare=1.0)      # FIR's lift says the piece's lowest point is 3.0; its crown begins 1.0 over it


def _bough(row, ground):
    """How far over the ground the lowest bough of a fir stands."""
    return row['at'][1] + (3.0 + 1.0) * row['scale'][0] - ground


def test_a_wood_s_fir_stands_with_its_boughs_to_the_ground():
    wood = _block_wood(['        ', 'tttt    ', 'tttt    ', 'tttt    ', 'tttt    ', '        '], heights=[[40] * 8] * 6)
    firs = [r for r in make_zone.dressed(wood, BARE, ground=False) if r['model'] == 'w']
    assert len(firs) == 4
    for r in firs:
        assert abs(_bough(r, 0.40) - 0.125) < 1e-3, ('the crown begins %.3f over the ground' % _bough(r, 0.40), r['at'])
    mouth = {(r['at'][0], r['at'][2]): r for r in make_zone.dressed(make_zone.way_open(gap_map()), BARE, ground=False) if r['model'] == 'w'}
    for at in ((3.0, 4.5), (7.0, 4.5), (5.0, 2.5)):
        assert abs(_bough(mouth[at], 0.0) - 0.125) < 1e-3, ('the crown begins %.3f over the ground' % _bough(mouth[at], 0.0), at)


def test_only_the_height_of_a_wood_s_fir_changes_and_a_tree_alone_stands_on_its_foot():
    field = _block_wood(['        ', 'tttt  t ', 'tttt    ', 'ttttt   ', '        ', ' ttt    ', ' ttt    ', '        '], heights=[[40] * 8] * 8)
    for zone, ground in ((make_zone.way_open(gap_map()), 0.0), (field, 0.40)):
        rows = lambda dress, z: [r for r in make_zone.dressed(z, dress, ground=False) if r['model'] == 'w']
        was, now = rows(FIR, zone), rows(BARE, zone)
        assert [(r['at'][0], r['at'][2], r['scale']) for r in was] == [(r['at'][0], r['at'][2], r['scale']) for r in now]
        alone = [n for n, r in enumerate(now) if (r['at'][0], r['at'][2]) == (2.5, 6.0)] if zone is field else []
        for n, (a, b) in enumerate(zip(was, now)):
            if n in alone:
                assert b['at'][1] == a['at'][1], 'a tree alone stands on its foot'
            else:
                assert a['at'][1] - b['at'][1] > 0.2, ('fir %s is lower by %.3f, its crown %.2f up' % (b['at'], a['at'][1] - b['at'][1], _bough(a, ground)))
                assert _bough(b, ground) <= 0.125 + 1e-3, (b['at'], _bough(b, ground))
        if zone is field:
            assert alone and len(now) == 5, "two block firs, two single cells of the wood, the tree alone"
    nameless = {k: v for k, v in field.items() if k != 'zone'}      # the ring past an edge is laid of a field with no name and no way
    rows = lambda dress: [r for r in make_zone.dressed(nameless, dress, ground=False) if r['model'] == 'w']
    assert rows(BARE) == rows(FIR), 'the ring past an edge stands as it did'


def test_the_route_and_the_town_name_route_1_s_clumps():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        kinds = json.load(f)['kinds']
    row = {'from': 'road001', 'materials': ['grass01_com_002', 'grass01_com', 'grass01_com_001'], 'window': [-2, 14, 6], 'low': 1.0}
    assert kinds['route']['cover'] == kinds['town']['cover'] == row
    assert kinds['forest'].get('cover') != row


def test_the_braille_slab_in_the_dotted_hole_s_floor_is_a_flat_slab_and_no_rock():
    """BUG-5e1a7c22: FireRed's braille slab on the platform stood as one of the cave's boulders."""
    class Pieces:
        low = {}

        def part(self, zone, word):
            raise AssertionError('no rock of Let\'s Go\'s on the slab\'s cell')

        def by_rule(self, kind, length=1):
            return 'pieces/%s.glb' % kind, set(), 1.0, False
    zone = dict(zone='dotted_hole_b1f', kind='cave', cells=['#####', '#...#', '#.#.#', '#...#', '#####'], slabs=[[2, 2, 1]])
    rows, files, taken = make_zone.mounds(zone, 'cave_seafoam', Pieces(), lambda line: None)
    assert taken == {(2, 2)} and [r['model'] for r in rows] == ['pieces/braille_slab.glb'] and rows[0]['model'] in files
    assert rows[0]['at'] == [2.5, 0.0, 2.5] and rows[0]['scale'] == [1, 1, 1]
    boxes = made_gates.parts('braille_slab', 1)
    x0, x1, y0, y1, z0, z1 = boxes[0][1]
    assert y0 == 0.0 and y1 <= 0.2 and x1 - x0 >= 0.6 and z1 - z0 >= 0.6, 'a slab lies flat: %s' % (boxes[0],)


def test_a_cave_s_pale_ground_wears_a_stone_of_our_making_paler_than_its_floor(tmp_path):
    """BUG-5e1a7c22: the pale platform and ring wore `sand`, plain brown earth in a cave."""
    (tmp_path / 'zones').mkdir()
    with open(make_zone.DRESS, encoding='utf-8') as f:
        asked = json.load(f)['ground_from']['pale']
    got = make_zone.kind_ground('romfs', str(tmp_path), str(tmp_path), {'from': 'road001', 'floor': 'grass'}, dict(ground_from=dict(pale=asked)))
    [(donor, wear)] = got
    assert list(wear) == ['pale'] and donor[0]['materials'][wear['pale'][0]]['name'] == 'stone_pale'
    r, g, b = made_ice.pale_picture().convert('RGB').resize((1, 1), Image.BOX).getpixel((0, 0))
    assert min(r, g, b) >= 190 and max(r, g, b) - min(r, g, b) < 24, 'a pale stone, no blue and no sand: %s' % ((r, g, b),)


def test_a_braille_slab_stands_at_the_foot_of_its_wall_and_the_wall_stays():
    """BUG-5e1a7c22: the message above the gem. The wall's cell is no floor for it."""
    class Pieces:
        low = {}

        def by_rule(self, kind, length=1):
            return 'pieces/%s.glb' % kind, set(), 1.0, False
    zone = dict(zone='dotted_hole_sapphire_room', kind='cave', cells=['###', '...'], heights=[[0] * 3, [50] * 3], wall_slabs=[[1, 0, 1]])
    rows, files, taken = make_zone.mounds(zone, 'cave_seafoam', Pieces(), lambda line: None)
    assert [(r['model'], r['at']) for r in rows] == [('pieces/wall_braille_sapphire.glb', [1.5, 0.5, 1.0])] and taken == set()
    boxes = made_gates.parts('wall_braille', 1)
    x0, x1, y0, y1, z0, z1 = boxes[0][1]
    assert x1 - x0 >= 0.6 and y1 - y0 >= 0.4 and y0 >= 0.2 and 0 <= z0 < z1 <= 0.1, 'a plate on the face, off the floor: %s' % (boxes[0],)


def test_a_three_cell_braille_plate_is_one_piece_with_yellow_dots_and_floor_under_it():
    """BUG-5e1a7c2a."""
    class Pieces:
        low = {}

        def by_rule(self, kind, length=1):
            return 'pieces/%s%d.glb' % (kind, length), set(), float(length), False
    cells = ['.....', '.###.', '.....']
    zone = dict(zone='mt_ember_ruby_path_b4f', kind='cave', cells=cells, heights=[[0] * 5] * 3, slabs=[[1, 1, 3]],
                floor=['ccccc', 'c   c', 'ccccc'])
    rows, files, taken = make_zone.mounds(zone, 'cave', Pieces(), lambda line: None)
    assert [(r['model'], r['at']) for r in rows] == [('pieces/braille_slab3.glb', [2.5, 0.0, 1.5])] and taken == {(1, 1), (2, 1), (3, 1)}
    assert make_zone.under_boulders(zone)[1] == 'ccccc'
    for kind in ('braille_slab', 'wall_braille'):
        boxes = made_gates.parts(kind, 3)
        plate = boxes[0][1]
        assert 2.6 <= plate[1] - plate[0] <= 3.0, 'one plate over three cells: %s' % (plate,)
        dots = [b for name, b in boxes if name == 'braille_dot']
        assert dots and min(b[0] for b in dots) < -0.8 and max(b[1] for b in dots) > 0.8
    r, g, b = made_gates.OWN['braille_dot'][:3]
    assert r > 180 and g > 140 and b < 130, 'FireRed\'s yellow'


def test_a_braille_plate_is_drawn_as_fire_red_s_tile_his_dots_in_their_places_on_a_pale_plate():
    """BUG-5e1a7c2a: metatiles 350 to 353: one uneven run of yellow dots in rows 8 to 11, a pale plate, no grid and no grey slab."""
    spots = dict(long=[(7, 8), (12, 8), (41, 8), (6, 9), (11, 9), (40, 9), (15, 10), (31, 10), (6, 11), (40, 11)],
                 single=[(7, 8), (9, 8), (6, 9), (8, 9), (7, 10), (9, 10), (6, 11), (8, 11)])
    for kind, length, count, at in (('braille_slab', 3, 56, spots['long']), ('braille_slab', 1, 8, spots['single']),
                                    ('wall_braille', 1, 8, spots['single']), ('wall_braille_sapphire', 1, 7, [(7, 8), (9, 10)])):
        boxes = made_gates.parts(kind, length)
        dots = [b for name, b in boxes if name == 'braille_dot']
        assert len(dots) == count, (kind, length, len(dots))
        lying = kind == 'braille_slab'
        where = {(round((b[0] + length / 2) * 16), round((b[4] + 0.5) * 16) if lying else round((1.05 - b[3]) / 0.05)) for b in dots}
        assert set(at) <= where and {row for _, row in where} == {8, 9, 10, 11}, (kind, sorted(where))
    for name, his in (('braille_plate', (205, 205, 180)), ('braille_dot', (255, 230, 65)), ('braille_lip', (230, 230, 205))):
        assert all(abs(a - b) <= 8 for a, b in zip(made_gates.OWN[name][:3], his)), name
    assert boxes[0][0] == 'braille_plate' and not [n for n, _ in boxes if n.startswith('socket')]


def test_the_lobby_s_flap_wears_the_counter_s_own_front(monkeypatch):
    """BUG-5e1a7b85: it stood flat white-blue in the grey counter."""
    asked = {}
    monkeypatch.setattr(make_zone.made_rooms, 'model_of', lambda quads, number, source: asked.update(quads=quads, number=number) or ('m', 's'))
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='pieces/w.glb'), {'t.png'}))
    flap = dict(model='pieces/own.glb', at=[17.5, 0.0, 10.5], turn=90, scale=[1, 1, 1], gate=[[17, 10]])
    other = dict(model='pieces/o.glb', at=[1, 0, 1], turn=0, scale=[1, 1, 1], gate=[[4, 2]])
    dress = dict(room_counter=(('donor', 's', 'p'), 3, 1.0))
    out, files = make_zone.flap_worn('w', dict(), dress, [flap, other], {(17, 10)})
    assert out == [flap, dict(flap, model='pieces/w.glb', at=[0, 0.0, 0], turn=0), other] and 'pieces/w.glb' in files
    assert asked['number'] == 3 and {(q[1], tuple(q[3])) for q in asked['quads']} == {('counter', (0, 0, 1))}
    assert [max(p[1] for p, _ in q[2]) for q in asked['quads']] == [make_zone.made_rooms.COUNTER]
    assert all(11 < p[2] < 11.01 for q in asked['quads'] for p, _ in q[2])


def test_the_rocket_warehouse_s_crate_stacks_stand_let_s_go_s_crate_on_each_cell():
    """FireRed draws them with two tiles of its Silph Co. rooms (0x99 of the building set, 0x395): no rule read them and the wall stood bare."""
    rows = made_tiled.of_tiles([[0x395, 0x281, 0x99]], 'silph_co')['rows']
    assert [(r['from'], r['part'], r['cells']) for r in rows] == [('t005r0101', 'box01_1', [0, 0, 1, 1]), ('t005r0101', 'box01_1', [2, 0, 1, 1])]


def test_a_walked_cell_under_a_drawn_lawn_is_stood_on_the_lawn(tmp_path, monkeypatch):
    """BUG-5e1a7c3a: Route 23 draws a lawn half a cell over walked cells whose floor is read at 0, so RED walked with no legs (18,33). A
    walked cell's own ground is the top surface over the whole of it; its rounded lip counts, a next cell's lip and a roof do not."""
    import numpy as np
    def flat(x0, x1, y, y1=None):
        y1 = y if y1 is None else y1
        a, b, c, d = (x0, y, 0), (x1, y1, 0), (x1, y1, 1), (x0, y, 1)
        return [[a, b, c], [a, c, d]]
    drawn = [('grass01', flat(0, 6, 0.0)), ('grass01', flat(1, 2, 0.5)), ('grass01', flat(2, 2.4, 0.5)), ('cliff', flat(3, 4, 2.5)),
             ('grass01', flat(4, 5, 0.46, 0.5)), ('tree', flat(5, 6, 0.5))]
    monkeypatch.setattr(make_zone, 'drawn_around', lambda *a: [(m, np.array(t, float)) for m, t in drawn])
    (tmp_path / 'zones').mkdir()
    zone = {'cells': ['.....#'], 'heights': [[0, 0, 0, 0, 0, 0]]}
    said = []
    out = make_zone.stood_on_lawn(str(tmp_path), 'town', zone, said.append)
    assert out['heights'] == [[0, 50, 0, 0, 48, 0]] and zone['heights'] == [[0, 0, 0, 0, 0, 0]]
    assert json.loads((tmp_path / 'zones' / 'town.json').read_text())['heights'] == out['heights']
    assert any('2 walked cells' in line for line in said), said


def test_a_cell_the_layer_opens_is_walked_and_stood_on_its_lawn_and_a_bench_is_no_ground(tmp_path, monkeypatch):
    """BUG-5e1a7c3a, the Safari meadow: the layer opens its pens' cells ('open'), the zone holds them shut, so RED stood in the lawn there. A
    bench over a cell is no ground."""
    import numpy as np
    flat = lambda x0, x1, y: [[(x0, y, 0), (x1, y, 0), (x1, y, 1)], [(x0, y, 0), (x1, y, 1), (x0, y, 1)]]
    drawn = [('grass01', flat(0, 3, 0.0)), ('grass01', flat(1, 2, 0.94)), ('roadbench02', flat(2, 3, 0.5))]
    monkeypatch.setattr(make_zone, 'drawn_around', lambda *a: [(m, np.array(t, float)) for m, t in drawn])
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'meadow.json').write_text(json.dumps({'open': [[1, 0], [2, 0]]}))
    zone = {'cells': ['###'], 'heights': [[0, 0, 0]]}
    assert make_zone.stood_on_lawn(str(tmp_path), 'meadow', zone, lambda line: None)['heights'] == [[0, 94, 0]]


def test_a_mark_lies_on_the_top_of_what_its_cell_is_drawn_with_and_a_run_of_mat_cells_is_one_mat():
    asked = []

    class Pieces:
        low = {}

        def by_rule(self, kind):
            asked.append(kind)
            return 'pieces/%s.glb' % kind, ['pictures/%s.png' % kind], 0, True

    zone = dict(zone='isle', kind='cave', width=6, height=3, cells=['######', '......', '......'], walls=['rrrrrr', '      ', '      '],
                heights=[[0] * 6] * 3)
    marks = [[1, 0, 'snow_lumps'], [1, 2, 'door_mat'], [3, 2, 'door_mat']]
    out, files = make_zone.ground_marks(zone, marks, {'r': 1.0}, Pieces())
    at = {p['model']: (p['at'], p['scale']) for p in out}
    top = make_zone.made_ground.surface(zone, {'r': 1.0})[2, 0][0]
    assert at['pieces/snow_lumps.glb'][0][1] > top - 0.001 and top > 0.5, 'on the rock, not inside it'
    assert at['pieces/door_mat.glb'] == ([2.5, 0.004, 2.5], [3, 1, 1]) and len(out) == 2 and len(files) == 4


def test_every_mark_s_kind_is_a_shape_of_its_own_in_its_own_colours():
    for kind in ('snow_lumps', 'sand_dimples', 'floor_crack', 'door_mat', 'blue_carpet', 'floor_blot'):
        shape = make_zone.made_gates.parts(kind, 1)
        assert shape and all(name in make_zone.made_gates.OWN and box[3] <= 0.3 and -0.5 <= box[0] < box[1] <= 0.5 for name, box in shape), kind


def test_an_exit_mat_outside_the_floor_lies_on_the_door_s_row_and_gives_way_to_a_rug_there():
    """FireRed draws the mat half on the door's row and half below the room, where ours has no floor; a side door's mat runs down its cells."""
    class Pieces:
        def by_rule(self, kind):
            return kind, [], 0, True

    zone = dict(zone='isle', kind='room', width=7, height=4, cells=['.......', '.......', '.......', '#######'])
    mat = lambda z: [(o['at'][0], o['at'][2], o['scale'][0], o['scale'][2]) for o in make_zone.ground_marks(z, [[1, 3, 'door_mat'], [3, 3, 'door_mat']], {}, Pieces())[0]]
    assert mat(zone) == [(2.5, 2.5, 3, 1)]
    assert mat(dict(zone, tiled_rows=[dict(rule='rug', cells=[2, 2, 1, 1])])) == []
    side = make_zone.ground_marks(zone, [[0, 0, 'door_mat'], [0, 2, 'door_mat']], {}, Pieces())[0]
    assert [(o['at'][0], o['at'][2], o['scale']) for o in side] == [(0.5, 1.5, [1, 1, 3])]


def test_a_heap_of_snow_is_round_and_soft_no_side_of_it_upright():
    """BUG-5e1a7c34: FireRed's lumps of snow were pairs of white boxes."""
    model, _, _ = make_zone.made_gates.own('snow_lumps', 1)
    data = model['meshes'][0]['data']
    corners = [struct.unpack_from('<6f', data, at) for at in range(0, len(data), 32)]
    units = make_zone.made_gates.UNITS
    assert all(c[4] > 0.45 for c in corners), 'nothing stands upright: every side slopes'
    assert any(c[4] > 0.999 for c in corners), 'the top is flat-crowned, no sharp edge'
    for piece in [p for p in make_zone.made_gates.parts('snow_lumps', 1) if isinstance(p[1], make_zone.made_gates.Heap)]:
        x0, x1, y0, y1, z0, z1 = piece[1]
        assert x1 - x0 == pytest.approx(z1 - z0), 'round from above'
        rim = [c for c in corners if c[1] == pytest.approx(y0 * units, abs=0.01) and x0 - 0.001 <= c[0] / units <= x1 + 0.001 and z0 - 0.001 <= c[2] / units <= z1 + 0.001]
        out = {round(math.hypot(c[0] / units - (x0 + x1) / 2, c[2] / units - (z0 + z1) / 2), 3) for c in rim}
        assert round((x1 - x0) / 2, 3) in out, 'its foot is a circle'
    for poly in model['meshes'][0]['polys']:      # every face looks the way it is wound
        faces = poly['faces']
        for i in range(0, len(faces), 3):
            a, b, c = (corners[j] for j in faces[i:i + 3])
            u, v = [b[k] - a[k] for k in range(3)], [c[k] - a[k] for k in range(3)]
            cross = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
            assert sum(cross[k] * (a[3 + k] + b[3 + k] + c[3 + k]) for k in range(3)) >= -1e-6


def test_an_exit_mat_does_not_lie_under_the_front_wall_between_two_door_steps():
    """BUG-5e1a7c34, Celadon's prize room: the wall's end between the two steps stood on the mat."""
    class Pieces:
        def by_rule(self, kind):
            return kind, [], 0, True

    zone = dict(zone='prize', kind='room', width=9, height=10, cells=['.........'] * 9 + ['###.#.###'])
    out = make_zone.ground_marks(zone, [[x, z, 'door_mat'] for x, z in ((3, 8), (5, 8), (3, 9), (4, 9), (5, 9))], {}, Pieces())[0]
    assert [(o['at'][0], o['at'][2], o['scale']) for o in out] == [(4.5, 8.5, [3, 1, 1])]


def test_a_gate_s_piece_stands_over_the_cells_it_shuts(tmp_path, monkeypatch):
    """BUG-5e1a7c49: a box beside its cells is moved over them; a leaf on a cell's edge, and a piece over all its cells, stay."""
    (tmp_path / 'p.glb').write_bytes(b'x')
    box = {}
    monkeypatch.setattr(make_zone, 'made_triangles', lambda data, at, turn, scale: [(0, [(at[0] + x, 0.0, at[2] + z) for x in box['x'] for z in box['z']])])
    of = lambda x, z, at, cells: (box.update(x=x, z=z), make_zone.over_cells(str(tmp_path / 'p.glb'), at, 0, [1, 1, 1], cells))[1]
    assert of((-0.48, 0.47), (-1.27, 1.28), [16.5, 1.0, 18.0], [[15, 17], [15, 18]]) == [15.505, 1.0, 17.995]      # one column east
    assert of((-0.48, 0.45), (-1.27, 1.28), [15.5, 1.0, 23.0], [[16, 22], [16, 23]]) == [16.515, 1.0, 22.995]      # one column west
    assert of((0.0, 1.5), (0.0, 0.01), [5.15, 0.0, 5.5], [[4, 6], [5, 6]]) == [4.25, 0.0, 6.495]      # half a cell north
    assert of((-0.05, 0.06), (-1.0, 1.0), [14.0, 0.0, 4.5], [[13, 2], [13, 6]]) == [14.0, 0.0, 4.5]      # a thin leaf on its cell's edge
    assert of((-4.5, 4.5), (-3.5, 4.0), [42.5, 0.0, 38.0], [[42, 39]]) == [42.5, 0.0, 38.0]      # over all its cells
    assert of((0.0, 2.8), (-4.5, 0.0), [0.1, 0.12, 5], [[0, 4]]) == [0.1, 0.12, 5]      # a cover wider than its cell


def test_one_great_tree_of_three_cells_by_two_stands_once():
    """BUG-5e1a7c48, Birth Island's tip: FireRed draws one large tree over three cells by two; a clump of four small ones stood there."""
    zone = dict(zone='z', cells=['.....', '.###.', '.###.', '.....'], walls=['     ', ' ttt ', ' ttt ', '     '])
    dress = dict(floor=dict(ground='g'), wall='tree', wall_scale=0.5, wall_lift=0.0)
    stood = [p for p in make_zone.dressed(zone, dress, ground=False) if p['model'] == 'tree']
    assert [(p['at'], p['scale'][0]) for p in stood] == [([2.5, 0.0, 2.0], 0.5)]
    wide = dict(zone='z', cells=['......', '.####.', '.####.', '......'], walls=['      ', ' tttt ', ' tttt ', '      '])
    assert len([p for p in make_zone.dressed(wide, dress, ground=False) if p['model'] == 'tree']) == 2, 'four wide: two trees of two, as before'


def _trees_of(rows, walls):
    zone = dict(zone='z', cells=rows, walls=walls)
    dress = dict(floor=dict(ground='g'), wall='tree', wall_scale=0.5, wall_lift=0.0)
    return sorted((p['at'], p['scale'][0]) for p in make_zone.dressed(zone, dress, ground=False) if p['model'] == 'tree')


def test_a_lone_tree_drawn_over_three_columns_stands_once():
    """BUG-5e1a7c48: Birth Island's tip has SEVEN tree cells, the crown's tip beside the three by two; four firs stood."""
    rows = ['.....', '.###.', '.###.', '.###.', '.....']
    assert _trees_of(rows, ['     ', ' ttt ', ' ttt ', ' ttt ', '     ']) == [([2.5, 0.0, 3.0], 0.5)]
    tip = ['.....', '..#..', '.###.', '.###.', '.....']
    assert _trees_of(tip, ['     ', '  t  ', ' ttt ', ' ttt ', '     ']) == [([2.5, 0.0, 3.0], 0.5)]


def test_a_lone_pair_one_cell_over_the_other_stands_once():
    assert _trees_of(['...', '.#.', '.#.', '...'], ['   ', ' t ', ' t ', '   ']) == [([1.5, 0.0, 2.0], 0.5)]


def test_blocks_and_woods_keep_their_trees():
    def shape(w, d):
        rows = ['.' * (w + 2)] + ['.' + '#' * w + '.'] * d + ['.' * (w + 2)]
        walls = [' ' * (w + 2)] + [' ' + 't' * w + ' '] * d + [' ' * (w + 2)]
        return [at for at, _ in _trees_of(rows, walls)]
    assert shape(2, 2) == [[2.0, 0.0, 2.0]]
    assert shape(2, 3) == [[2.0, 0.0, 3.0]]
    assert len(shape(4, 2)) == 2
    assert len(shape(2, 4)) == 2
    assert shape(1, 1) == [[1.5, 0.0, 1.5]]


def test_a_window_on_a_gate_s_wall_keeps_clear_of_the_column_painted_in_the_wall():
    """BUG-5e1a7c34: Route 16 gate 1F's right window lay half over the red column of the wall's picture (x 9.10 to 9.57 at the
    donor's 0.482 pictures a cell); it moves within FireRed's two cells, and the left one stays."""
    columns = (0.385, 0.611, 0.482)
    assert make_zone.clear_of_columns(4.0, 0.8, 3, 5, columns) == 4.0
    moved = make_zone.clear_of_columns(9.0, 0.8, 8, 10, columns)
    assert 8.4 <= moved <= 8.7 + 1e-6 and moved + 0.4 <= (4 + 0.385) / 0.482 + 1e-3, moved
    assert make_zone.clear_of_columns(9.0, 1.9, 8, 10, columns) == 9.0      # nowhere to go: it stays


# The real places' own rows (the standing world, 12-28): cells, walls, floor, heights ("." 0, "h" 50, "1" 100, "q" 25, "t" 75) and the layer's marks.
RUBY_B3F = dict(floor_kinds={'x': 'stairs', 'c': 'cave', 'l': 'ladder', 'u': 'ladder_up'},
    cells=['###############################', '###############################', '#####...#.....###.#############', '####....##..##....#############', '#......#.......#....###########', '#.........#.#.####..###########', '######...##..#####........#####', '###################.###......##', '###################.######....#', '###################.######.#.##', '###################.######.#.##', '###################.######.#.##', 'vv###############...#####....##', '#####...............######.####', '###.....###########.######.####', '#####.####################.####', '#####.#####vv#############.####', '####..####################.####', '###....###vv#########......####', '###....############.......#####', '###############################', '###vv##vv######################', '###############################'],
    walls=['rrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr', 'rrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr', 'rrrrr   r     rrr rrrrrrrrrrrrr', 'rrrr    rr  rr    rrrrrrrrrrrrr', 'r      r       r    rrrrrrrrrrr', 'r         r r rrrr  rrrrrrrrrrr', 'rrrrrr   rr  rrrrr        rrrrr', 'rrrrrrrrrrrrrrrrrrr rrr      rr', 'rrrrrrrrrrrrrrrrrrr rrrrrr    r', 'rrrrrrrrrrrrrrrrrrr rrrrrr r rr', 'rrrrrrrrrrrrrrrrrrr rrrrrr r rr', 'rrrrrrrrrrrrrrrrrrr rrrrrr r rr', '  rrrrrrrrrrrrrrr   rrrrr    rr', 'rrrrr               rrrrrr rrrr', 'rrr     rrrrrrrrrrr rrrrrr rrrr', 'rrrrr rrrrrrrrrrrrrrrrrrrr rrrr', 'rrrrr rrrrr  rrrrrrrrrrrrr rrrr', 'rrrr  rrrrrrrrrrrrrrrrrrrr rrrr', 'rrr    rrr  rrrrrrrrr      rrrr', 'rrr    rrrrrrrrrrrr       rrrrr', 'rrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr', 'rrr  rr  rrrrrrrrrrrrrrrrrrrrrr', 'rrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr'],
    floor=['                               ', '                               ', '     ccc ccccc   c             ', '    cccc  cc  cccc             ', ' uccccc ccccccc cccc           ', ' ccccccccc c c    cc           ', '      ccc  cc     cccccccc     ', '                   c   cccccc  ', '                   c      cccc ', '                   c      c c  ', '                   c      c c  ', '                   c      c c  ', 'cc               ccc     cccc  ', '     ccccccccccccccc      c    ', '   ccccc           c      c    ', '     x                    c    ', '     x     cc             c    ', '    cc                    c    ', '   cccc   cc         cccccc    ', '   cclc            ucccccc     ', '                               ', '   cc  cc                      ', '                               '],
    heights=['1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '1111111111111111111111111111111', '11111t11111..111111111111111111', '1111qqq11......1111111111111111', '...............1111111111111111', '................111111111111111', '...............1111111111111111', '...............1111111111111111', '...............1111111111111111', '...............1111111111111111'],
    marks=[(7, 0), (12, 0), (2, 1), (19, 1), (26, 4), (2, 7), (9, 7), (15, 7), (9, 10), (14, 10), (22, 10), (6, 11), (2, 12), (30, 13), (12, 14), (10, 16), (18, 16), (28, 20), (0, 21)])
ICEFALL_1F = dict(floor_kinds={'n': 'thin_ice', 'c': 'cave', 'l': 'ladder', 'u': 'ladder_up'},
    cells=['####################', '####################', '#############..#####', '#######..###....####', '#######...###...####', '#######....###..####', '###.##..######..####', '###..#.#....##...###', '##...#.#.#..###...##', '##...#......###...##', '##...###..##########', '##...###..<..#######', '##...###..<..#######', '##vvv###..<..#######', '##...###.###########', '##........<.....####', '##........<.....####', '##........<.....####', '####################', '####################'],
    walls=['rrrrrrrrrrrrrrrrrrrr', 'rrrrrrrrrrrrrrrrrrrr', 'rrrrrrrrrrrrr  rrrrr', 'rrrrrrr  rrr    rrrr', 'rrrrrrr   rrr   rrrr', 'rrrrrrr    rrr  rrrr', 'rrr rr  rrrrrr  rrrr', 'rrr  r r    rr   rrr', 'rr   r r r  rrr   rr', 'rr   r      rrr   rr', 'rr   rrr  rrrrrrrrrr', 'rr   rrr     rrrrrrr', 'rr   rrr     rrrrrrr', 'rr   rrr     rrrrrrr', 'rr   rrr rrrrrrrrrrr', 'rr              rrrr', 'rr              rrrr', 'rr              rrrr', 'rrrrrrrrrrrrrrrrrrrr', 'rrrrrrrrrrrrrrrrrrrr'],
    floor=['                    ', '                    ', '             cc     ', '       cn   lccc    ', '       ccc   ccc    ', '       cccn   cn    ', '   c  cc      cc    ', '   cc c cccc  ccc   ', '  ucc c c cc   ccc  ', '  ccc ccnncc   cnc  ', '  ccc   nn          ', '  ccc   ccccc       ', '  ccc   ccccl       ', '  ccc   ccccc       ', '  ccc   n           ', '  cccccccccccccc    ', '  cccccccccccccl    ', '  cccccccccccccc    ', '                    ', '                    '],
    heights=['hhhh................', 'hhhh................', 'hhhh................', 'hhhh................', 'hhhhh...............', 'hhhhh...............', 'hhhhh...............', 'hhhhhh..............', 'hhhhhh..............', 'hhhhhh..............', 'hhhhhh....hhhh......', 'hhhhhhh...hhhhh.....', 'hhhhhhh...hhhhhh....', 'hhhhhhh...hhhhhhhhhh', '..........hhhhhhhhhh', '..........hhhhhhhhhh', '..........hhhhhhhhhh', '..........hhhhhhhhhh', '..........hhhhhhhhhh', '..........hhhhhhhhhh'],
    marks=[(5, 0), (8, 1), (10, 1), (18, 1), (3, 2), (10, 2), (1, 3), (19, 3), (19, 4), (14, 10), (17, 10), (15, 11), (16, 11), (19, 13), (10, 18), (18, 18), (7, 19), (14, 19)])


def _real(row, mark):
    heights = [[dict(zip('.qht1', (0, 25, 50, 75, 100)))[c] for c in r] for r in row['heights']]
    zone = dict(zone='z', kind='cave', width=len(row['cells'][0]), height=len(row['cells']), heights=heights,
                **{k: row[k] for k in ('cells', 'walls', 'floor', 'floor_kinds')})
    return zone, [[x, z, mark] for x, z in row['marks']]


def _level(faces, x, z, y):
    """Whether (x, z) lies over a level face at the height y."""
    for face in faces:
        if all(abs(p[1] - y) < 0.03 for p in face):
            inside, n = False, len(face)
            for i in range(n):
                (ax, az), (bx, bz) = (face[i][0], face[i][2]), (face[(i + 1) % n][0], face[(i + 1) % n][2])
                if (az > z) != (bz > z) and x < ax + (z - az) / (bz - az) * (bx - ax):
                    inside = not inside
            if inside:
                return True
    return False


class _Marks:
    def by_rule(self, kind):
        return kind, [], 0, True

    def tilted(self, kind, a, b):
        return (kind, a, b), [], 0, True


def _over(face, x, z):
    """The height of `face` at (x, z), None where the face does not lie there."""
    inside, n = False, len(face)
    for i in range(n):
        (ax, az), (bx, bz) = (face[i][0], face[i][2]), (face[(i + 1) % n][0], face[(i + 1) % n][2])
        if (az > z) != (bz > z) and x < ax + (z - az) / (bz - az) * (bx - ax):
            inside = not inside
    if not inside:
        return None
    at = make_zone.np.array([[p[0], p[2], 1.0] for p in face])
    a, b, c = make_zone.np.linalg.lstsq(at, make_zone.np.array([p[1] for p in face]), rcond=None)[0]
    return a * x + b * z + c


def _hanging(zone, marks, tops):
    """[(x, z)] of the marks with a corner that stands over no ground of its own cell, or above it."""
    faces = [f for fs in make_zone.made_ground.faces(zone, tops).values() for f in fs]
    out = make_zone.ground_marks(zone, marks, tops, _Marks())[0]
    assert len(out) == len(marks), 'no mark is dropped'
    bad = []
    for (cx, cz, mark), piece in zip(sorted(marks, key=lambda m: (m[2], m[0], m[1])), out):
        boxes = [b for _, b in make_zone.made_gates.parts(mark, 1)]
        (x, y, z), (sx, _, sz) = piece['at'], piece['scale']
        a, b = piece['model'][1:] if isinstance(piece['model'], tuple) else (0.0, 0.0)
        for px in (min(q[0] for q in boxes) + 0.01, max(q[1] for q in boxes) - 0.01):
            for pz in (min(q[4] for q in boxes) + 0.01, max(q[5] for q in boxes) - 0.01):
                wx, wz = x + sx * px, z + sz * pz
                corner = y + sx * (a * px + b * pz)
                under = [h for f in faces if all(cx - 0.001 <= p[0] <= cx + 1.001 and cz - 0.001 <= p[2] <= cz + 1.001 for p in f)
                         for h in [_over(f, wx, wz)] if h is not None]
                if not (cx - 0.001 <= wx <= cx + 1.001 and cz - 0.001 <= wz <= cz + 1.001 and any(abs(corner - h) < 0.04 for h in under)):
                    bad.append((cx, cz))
    return sorted(set(bad))


@pytest.mark.parametrize('row, mark', [(RUBY_B3F, 'sand_dimples'), (ICEFALL_1F, 'snow_lumps')])
def test_no_mark_of_a_real_cave_stands_over_nothing(row, mark):
    """BUG-5e1a7c34: not even on a cell with no level ground, where the mark lies along its largest face."""
    zone, marks = _real(row, mark)
    assert _hanging(zone, marks, {'r': 1.0}) == []


@pytest.mark.skipif(not os.environ.get('FIRERED_MADE_WORLD'), reason='FIRERED_MADE_WORLD names no made world')
def test_no_mark_of_any_added_place_stands_over_nothing():
    world, bad = os.environ['FIRERED_MADE_WORLD'], []
    with open(make_zone.DRESS, encoding='utf-8') as f:
        kinds = json.load(f)['kinds']
    for name in sorted(glob.glob(os.path.join(world, 'layers', '*.json'))):
        with open(name, encoding='utf-8') as f:
            marks = [m for m in json.load(f).get('marks', []) if m[2] not in make_zone.STRETCHED_MARKS]
        if not marks:
            continue
        with open(os.path.join(world, 'zones', os.path.basename(name)), encoding='utf-8') as f:
            zone = json.load(f)
        if zone.get('source'):
            continue
        tops = make_zone.made_ground.tops_of(kinds.get(make_zone.dress_kind(zone)) or {})
        bad += [(zone['zone'], c) for c in _hanging(zone, marks, tops)]
    assert bad == []


def _off_level(zone, marks, tops):
    """[(x, z)] of the marks whose piece has a part with no level face of its cell's ground under it."""
    Pieces = _Marks

    faces = [f for fs in make_zone.made_ground.faces(zone, tops).values() for f in fs]
    out = make_zone.ground_marks(zone, marks, tops, Pieces())[0]
    assert len(out) == len(marks), 'no mark is dropped'
    bad = []
    for (cx, cz, mark), piece in zip(sorted(marks, key=lambda m: (m[2], m[0], m[1])), out):
        boxes = [b for _, b in make_zone.made_gates.parts(mark, 1)]
        (x, y, z), (sx, _, sz) = piece['at'], piece['scale']
        x0, x1 = x + sx * min(b[0] for b in boxes), x + sx * max(b[1] for b in boxes)
        z0, z1 = z + sz * min(b[4] for b in boxes), z + sz * max(b[5] for b in boxes)
        assert cx - 0.001 <= x0 and x1 <= cx + 1.001 and cz - 0.001 <= z0 and z1 <= cz + 1.001, ('in its own cell', cx, cz)
        if not all(_level(faces, x0 + (x1 - x0) * (i + 0.5) / 8, z0 + (z1 - z0) * (j + 0.5) / 8, y - 0.004) for i in range(8) for j in range(8)):
            bad.append((cx, cz))
    return bad


@pytest.mark.parametrize('row, mark, ridge', [(RUBY_B3F, 'sand_dimples', [(12, 14)]), (ICEFALL_1F, 'snow_lumps', [(10, 2)])])
def test_every_mark_of_a_real_cave_lies_wholly_on_level_ground(row, mark, ridge):
    """BUG-5e1a7c34: a mark a cell wide at its cell's highest half hung over the rock's rim. `ridge`: the cell has no level face at all
    (its ground runs to an edge), so its mark lies along the largest face there (the test below)."""
    zone, marks = _real(row, mark)
    assert len(marks) >= 18 and _off_level(zone, marks, {'r': 1.0}) == ridge


def test_a_mark_at_a_rock_s_rim_is_shrunk_onto_the_level_top():
    zone = dict(zone='z', kind='cave', width=5, height=4, cells=['.....', '.###.', '.###.', '.....'],
                walls=['     ', ' rrr ', ' rrr ', '     '], heights=[[0] * 5] * 4)
    assert _off_level(zone, [[1, 1, 'sand_dimples'], [2, 2, 'gravel'], [3, 1, 'snow_lumps']], {'r': 1.0}) == []


def test_a_mark_stands_in_from_every_edge_of_its_level_top():
    """BUG-5e1a7c4b: a lump of snow filled its top's level box side to side, its foot at the brink and drawn against the wall above."""
    zone = dict(zone='z', kind='cave', width=5, height=4, cells=['.....', '.###.', '.###.', '.....'],
                walls=['     ', ' rrr ', ' rrr ', '     '], heights=[[0] * 5] * 4)

    class Pieces:
        def by_rule(self, kind):
            return kind, [], 0, True

    made_gates = make_zone.made_gates
    faces = [f for fs in make_zone.made_ground.faces(zone, {'r': 1.0}).values() for f in fs]
    wider = make_zone.MARK_IN - 0.005
    for cell in ((2, 1), (3, 1), (2, 2)):
        row, = make_zone.ground_marks(zone, [[*cell, 'snow_lumps']], {'r': 1.0}, Pieces())[0]
        top = row['at'][1] - 0.004
        for _, box in made_gates.parts('snow_lumps', 1):
            x0, x1, _, _, z0, z1 = box
            cx, cz = row['at'][0] + (x0 + x1) / 2 * row['scale'][0], row['at'][2] + (z0 + z1) / 2 * row['scale'][2]
            out = (x1 - x0) / 2 * row['scale'][0] + wider
            for k in range(32):
                px, pz = cx + out * math.cos(k * math.pi / 16), cz + out * math.sin(k * math.pi / 16)
                assert make_zone.level_at(faces, px, pz, top), (cell, box, px, pz)
    flat, = make_zone.ground_marks(zone, [[2, 1, 'sand_dimples']], {'r': 1.0}, Pieces())[0]
    assert (flat['at'][0], flat['at'][2], flat['scale'][0]) == (2.5, 1.75, 0.5556), 'a flat mark is not drawn in'


def test_a_lump_of_snow_stands_in_a_collar_of_firered_s_outline_and_on_no_flat_disc():
    """BUG-5e1a7c4b: white heaps on white snow, told only by a ring 0.02 wide."""
    made_gates = make_zone.made_gates
    parts = made_gates.parts('snow_lumps', 1)
    assert len(parts) == 6 and all(isinstance(b, made_gates.Heap) for _, b in parts)      # FireRed's three lumps (tiles 0x2CF, 0x2D7)
    bodies, collars = [b for n, b in parts if n == 'snow'], [b for n, b in parts if n == 'snow_rim']
    middle = lambda b: ((b[0] + b[1]) / 2, (b[4] + b[5]) / 2)
    for body, collar in zip(bodies, collars):
        assert middle(collar) == pytest.approx(middle(body)) and collar[1] - collar[0] == pytest.approx(1.3 * (body[1] - body[0]))
        assert collar[3] - collar[2] <= 0.5 * (body[3] - body[2])
    for low, high in ((0, 1), (4, 5)):
        assert -min(b[low] for _, b in parts) == pytest.approx(max(b[high] for _, b in parts), abs=0.005), 'about its own middle'
    _, settings, folder = made_gates.own('snow_lumps', 1)
    assert {s['name'] for s in settings} == {'snow', 'snow_rim'}
    assert Image.open(os.path.join(folder, 'snow_rim.png')).convert('RGB').getpixel((0, 0)) == (123, 180, 230)
    shutil.rmtree(folder)


@pytest.mark.parametrize('mark', ['sand_dimples', 'gravel', 'pale_specks'])
def test_a_flat_mark_is_one_cut_face(mark):
    parts = make_zone.made_gates.parts(mark, 1)
    assert len(parts) == 1 and parts[0][1][2] == parts[0][1][3], 'one flat face, not boxes'
    picture = make_zone.made_gates.SOFT[parts[0][0]]()
    w, h = picture.size
    alphas = [picture.getpixel((x, y))[3] for x, y in ((0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1))]
    assert alphas == [0, 0, 0, 0] and picture.getextrema()[3] == (0, 255), 'cut to its shape, clear corners'


def test_a_heap_s_shade_is_one_flat_cut_disc():
    shades = [b for n, b in make_zone.made_gates.parts('pebble_heap', 1) if n == 'snow_shade']
    assert shades and all(not isinstance(b, make_zone.made_gates.Heap) and b[2] == b[3] for b in shades)
    disc = make_zone.made_gates.SOFT['snow_shade']()
    assert disc.getpixel((0, 0))[3] == 0 and disc.getpixel((disc.width // 2, disc.height // 2))[3] == 255


def _warehouse_tiles():
    """FireRed's tiles of the warehouse's cells (25..28, 19..21): the arrows at (26,20), (27,20) between stop tiles."""
    tiles = [[0] * 30 for _ in range(30)]
    for x, z, number in ((26, 19, 0x28F), (27, 19, 0x28F), (26, 20, 0x2A8), (27, 20, 0x2A8), (26, 21, 0x28F), (27, 21, 0x28F),
                         (2, 8, 0x2A0), (3, 8, 0x2A1), (4, 8, 0x2A9)):
        tiles[z][x] = number
    return tiles


def test_a_spin_arrow_tile_is_laid_by_its_tile_and_turned_its_way():
    """FireRed's arrows spin the player: up, left, down and right, each tile its own turn; no row of dress.json names a cell."""
    rows = made_tiled.of_tiles(_warehouse_tiles(), 'silph_co')['rows']
    turns = {tuple(r['cells'][:2]): r['turn'] for r in rows if r.get('rule') == 'floor_arrow'}
    assert turns == {(2, 8): 0, (3, 8): 90, (26, 20): 180, (27, 20): 180, (4, 8): 270}
    with open(make_zone.DRESS, encoding='utf-8') as f:
        hand = json.load(f)['furnished']
    assert not [1 for rows in hand.values() if isinstance(rows, list) for r in rows if r.get('rule') == 'floor_arrow']


def test_the_warehouse_s_two_scripted_arrows_point_down_till_the_admin_is_beaten_and_up_after(tmp_path):
    """FireRed draws them as down arrows and its script makes them up arrows: ours drew nothing before."""
    class Pieces:
        def by_rule(self, kind):
            return kind, [], 0, True

    tiled = made_tiled.of_tiles(_warehouse_tiles(), 'silph_co')['rows']
    zone = dict(zone='rocket_warehouse', tiled_rows=tiled, heights=[[0] * 30] * 30)
    assert not [r for r in make_zone.furniture_rows(zone) if r.get('rule') == 'floor_arrow' and r['cells'][:2] in ([26, 20], [27, 20])]
    os.makedirs(tmp_path / 'layers')
    (tmp_path / 'layers' / 'rocket_warehouse.json').write_text(json.dumps({'named': [[26, 20, 26, 20], [27, 20, 27, 20]]}), encoding='utf-8')
    rows, _ = make_zone.shown_pieces(zone, str(tmp_path), Pieces())
    seen = sorted((r['removable'], r['turn'], r['shown_when'][0]['set']) for r in rows)
    assert seen == [([26, 20], 0, True), ([26, 20], 180, False), ([27, 20], 0, True), ([27, 20], 180, False)]


# BUG-5e1a7c22, BUG-5e1a7c2c: a cave's ground laid apart is its floor material's second ground, banded inside its own cells
def apart_drawn(tmp_path, monkeypatch, zone):
    """[(roles, wear, rim, band)] of each made piece of `zone`'s ground under a dress whose rows name each role's wear by a word."""
    drawn = []

    def model_of(shapes, wear, donor, rim=(), band=None):
        drawn.append((sorted(shapes), dict(wear), set(rim), band))
    monkeypatch.setattr(make_zone.made_ground, 'model_of', model_of)
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='piece'), set()))
    monkeypatch.setattr(make_zone, 'clear_of_gates', lambda model, zone: model)
    floor = ('floor',)
    wear = {role: role for role in ('cave', 'sand', 'pale', 'apart_sand', 'apart_pale', 'wall', 'lid')}
    make_zone.ground_of_place(str(tmp_path), zone, dict(ground=[(floor, wear)]))
    return drawn


def real_cave(cells, walls, floor, kinds, **more):
    return dict(kind='cave', cells=cells, walls=walls, floor=floor, floor_kinds=kinds, heights=[[0] * len(cells[0]) for _ in cells], **more)


def cell_sides(cells, rim):
    """The sides of the cells of `cells` whose two half middles lie on the outline `rim`, as (cell, (dx, dz))."""
    out = set()
    for x, z in cells:
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            along = lambda t: (x + 0.5 + dx / 2 + t * abs(dz), z + 0.5 + dz / 2 + t * abs(dx))
            if along(-0.25) in rim and along(0.25) in rim:
                out.add(((x, z), (dx, dz)))
    return out


def test_dotted_hole_b1f_s_ring_is_banded_toward_the_floor_and_not_toward_its_plate(tmp_path, monkeypatch):
    zone = real_cave(['#############', '#...........#', '#...........#', '#.........#.#', '#...........#', '#.....#.....#', '#...........#', '#...#.......#',
                      '#...........#', '#...........#', '#############'],
                     ['rrrrrrrrrrrrr', 'r           r', 'r           r', 'r         r r', 'r           r', 'r           r', 'r           r', 'r   r       r',
                      'r           r', 'r           r', 'rrrrrrrrrrrrr'],
                     ['             ', ' cccccoccccc ', ' ccccccccccc ', ' ccccccccc c ', ' cccceeecccc ', ' occce eccco ', ' cccceeecccc ', ' ccc ccccccc ',
                      ' ccccccccccc ', ' cccccoccccc ', '             '], {'c': 'cave', 'o': 'pit', 'e': 'pale'})
    [(roles, wear, rim, band)] = [d for d in apart_drawn(tmp_path, monkeypatch, zone) if 'pale' in d[0]]
    assert roles == ['pale'] and wear['pale'] == 'apart_pale' and band == made_land.CAVE_BAND, (roles, wear, band)
    ring = [(x, z) for x in (5, 6, 7) for z in (4, 5, 6) if (x, z) != (6, 5)]
    outer = {(c, d) for c, d in cell_sides(ring, rim)}
    assert len(outer) == 12 and not [s for s in outer if (s[0][0] + s[1][0], s[0][1] + s[1][1]) == (6, 5)], sorted(outer)
    assert {(5.0, 4.0), (8.0, 4.0), (5.0, 7.0), (8.0, 7.0)} <= rim


def test_lost_cave_room_13_s_sand_is_the_floor_s_second_ground_with_a_band(tmp_path, monkeypatch):
    walls = ['rrrrrrrrrrr', 'rrrrrrrrrrr'] + ['rr       rr'] * 7 + ['rrrrrrrrrrr', 'rrrrrrrrrrr']
    cells = ['###########', '###########'] + ['##.......##'] * 7 + ['###########', '###########']
    floor = ['           ', '           ', '  ccccccc  ', '  ccccccc  ', '  ccssscc  ', '  ccssscc  ', '  ccssscc  ', '  ccccccc  ', '  ccccccc  ',
             '           ', '           ']
    zone = real_cave(cells, walls, floor, {'s': 'sand', 'c': 'cave'}, doors=[dict(cells=[[5, 8]], dir='south')])
    drawn = apart_drawn(tmp_path, monkeypatch, zone)
    [(roles, wear, rim, band)] = [d for d in drawn if 'sand' in d[0]]
    assert roles == ['sand'] and wear['sand'] == 'apart_sand' and band == made_land.CAVE_BAND, (roles, wear, band)
    assert len(cell_sides([(x, z) for x in (4, 5, 6) for z in (4, 5, 6)], rim)) == 12 and {(4.0, 4.0), (7.0, 4.0), (4.0, 7.0), (7.0, 7.0)} <= rim


def test_a_cave_s_commonest_sand_stays_as_it_stands(tmp_path, monkeypatch):
    zone = real_cave(['.....'] * 3, ['     '] * 3, ['sssss', 'sssss', 'ssccs'], {'s': 'sand', 'c': 'cave'}, doors=[dict(cells=[[2, 2]], dir='south')])
    sand = [wear['sand'] for _, wear, _, _ in apart_drawn(tmp_path, monkeypatch, zone) if 'sand' in wear]
    assert sand == ['sand'], sand


def test_sand_in_a_cave_is_the_floor_s_own_second_ground(tmp_path, monkeypatch):
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=5, fmt=0, count=2)]
    data = b''.join(struct.pack('<3f2f2f', x, 0, z, x / 100, z / 100, 0.1, 0.79) for x, z in ((100, 100), (200, 100), (100, 200)))
    maps = [('GrassTex01', 0), ('GroundTex01', 1), ('GroundTex02', 2), ('BlendTex', 3)]
    model = dict(textures=['stone', 'sand', 'sand2', 'holes'], materials=[dict(name='greenblend01_com', shader='FieldGroundShader01', maps=maps, switches={}, values={'UV_tex02': 2}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='greenblend01_com', shader='FieldGroundShader01', switches={}, values={'UV_tex02': 2}, colors={}, render={},
                     maps=[dict(slot=s, picture=p, sampler={}) for s, p in zip(('GrassTex01', 'GroundTex01', 'GroundTex02', 'BlendTex'), ('stone', 'sand', 'sand2', 'holes'))])]
    tex = folder(tmp_path / 'tex', stone=(90, 90, 90, 255), sand=(180, 170, 130, 255), sand2=(160, 150, 120, 255), holes=(255, 255, 255, 128))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'road001.json').write_text(json.dumps(dict(zone='road001', origin=[0, 0], source=dict(pack='made/up'))))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, tex))
    entry = {'from': 'road001', 'floor': 'greenblend01_com', 'rock': {'from': 'road001', 'material': 'none', 'top': 1.0, 'foot': 0}}
    got = make_zone.ground_wear('romfs', str(tmp_path), str(tmp_path), entry, {})
    roles = {role: (donor, w) for donor, wear in got for role, w in wear.items()}
    donor, (number, rows, _) = roles['apart_sand']
    assert donor[0]['materials'][number]['name'] == 'greenblend01_com' and rows[5][1][2] == 1.0 - made_land.CAVE_BAND[1] and 7 in rows
    donor, (number, _, _) = roles['apart_pale']
    pale = donor[0]['materials'][number]
    said = {slot: donor[0]['textures'][at] for slot, at in pale['maps']}
    assert pale['name'].endswith('_pale') and said['GroundTex01'] == said['GroundTex02'] == 'pale_ground' and said['GrassTex01'] == 'stone', said
    assert donor[1][number]['name'].endswith('_pale') and os.path.isfile(os.path.join(tex, 'pale_ground.png'))


def test_navel_rock_s_round_marks_are_one_mark_over_their_two_by_two():
    class Pieces:
        low = {}

        def by_rule(self, kind):
            return 'pieces/%s.glb' % kind, [], 0, True

    zone = dict(zone='hole', kind='cave', width=5, height=4, cells=['.....'] * 4)
    marks = [[x, z, 'floor_blot'] for x in (1, 2) for z in (1, 2)]
    (row,), _ = make_zone.ground_marks(zone, marks, {'r': 1.0}, Pieces())
    assert (row['at'], row['scale']) == ([2.0, 0.004, 2.0], [2, 1, 2])
    (name, _), = make_zone.made_gates.parts('floor_blot', 1)
    alpha = make_zone.made_gates.blot_picture(128).getchannel('A')
    assert name == 'blot_face' and {alpha.getpixel(p) for p in ((0, 0), (127, 0), (0, 127), (127, 127))} == {0}, 'round: clear at the corners'
    # a shade over the floor, not a solid colour (BUG-5e1a7c4c): inside it stands at its own strength, its edge soft
    assert alpha.getpixel((48, 94)) == make_zone.made_gates.BLOT_MIDDLE and sum(alpha.histogram()[20:90]) > 200, 'even inside, its edge soft'


def test_firered_s_white_lumps_stand_pale_the_boulder_as_one_stone_and_the_rubble_as_four_small_ones():
    asked = []

    class Pieces:
        low = {}

        def boulder(self, zone, which, skin=None, small=False):
            asked.append((zone, skin, small))
            return 'pieces/%s.glb' % ('small' if small else 'big'), [], 1.0, False

        def part(self, zone, word):
            return 'pieces/blue.glb', [], 1.0, False

        def by_rule(self, kind):
            return kind, [], 0, True

        def snowed(self, uri, deep, scale):
            return 'snow of ' + uri, [], 0, True

        def triangles(self, uri):
            return [[(-0.4, 0.0, -0.4), (0.4, 1.2, 0.0), (-0.4, 0.0, 0.4)]]

    cells = ['#######', '#.....#', '#.#.#.#', '#.....#', '#..#..#', '#.....#', '#######']
    zone = dict(zone='dotted_hole_b2f', kind='cave', tileset='navel_rock', cells=cells, boulders=[[2, 2, 1, 1], [4, 2, 1, 1]], rubble=[[4, 2]])
    rows, _, taken = make_zone.mounds(zone, 'cave_seafoam', Pieces(), lambda line: None)
    at = lambda x, z: [r for r in rows if (int(r['at'][0]), int(r['at'][2])) == (x, z)]
    assert [r['model'] for r in at(2, 2)] == ['pieces/big.glb'] and at(2, 2)[0]['scale'] == [1, 1, 1]
    assert [r['model'] for r in at(4, 2)] == ['pieces/small.glb'] * 4 and max(r['scale'][0] for r in at(4, 2)) < 0.7
    assert set(asked) == {('t004d0103', 'white', False), ('t004d0103', 'white', True)}
    assert [r['model'] for r in at(3, 4)] == ['pieces/blue.glb'], 'a lone mound FireRed draws no lump on keeps the cave\'s own rock'
    assert {(2, 2), (4, 2), (3, 4)} <= taken
    asked.clear()
    rows, _, _ = make_zone.mounds(dict(zone, zone='icefall_cave_1f', tileset='seafoam_islands'), 'cave_seafoam', Pieces(), lambda line: None)
    assert not asked and {r['model'] for r in rows} == {'pieces/blue.glb', 'snow of pieces/blue.glb'}, "Icefall's lumps stay its own"


def test_a_cave_s_way_up_the_wall_with_the_dark_on_its_cell_is_a_gap():
    """BUG-5e1a7c5c, Icefall Cave (10,21): FireRed draws a black opening in the wall over a warp of the same cave. It is a gap in the
    wall going dark (BUG-5e1a7c82, design cave-way-out-anew): noted for the made ground, no piece stood in it."""
    def cave(floor, north='#'):
        return dict(zone='z', kind='cave', floor_kinds={'c': 'cave', 'l': 'ladder'}, floor=['ccc', 'c%sc' % floor, 'ccc'],
                    cells=['.%s.' % north, '...', '...'], heights=[[0] * 3 for _ in range(3)],
                    doors=[dict(id='z:door:1', cells=[[1, 1]], dir=None, to='z2', face='north')])
    zone = cave('c')
    assert make_zone.cave_ways(zone, None) == ([], set(), set())
    assert [n[:5] for n in zone['notches']] == [[1, 1, 0, -1, 'z:door:1']]
    for other in (cave('l'), cave('c', '.')):      # a ladder, or open floor north of the warp: no gap
        assert make_zone.cave_ways(other, None) == ([], set(), set()) and not other.get('notches')


def test_an_icefall_rock_wears_a_snow_cap_on_its_top(monkeypatch):
    """BUG-5e1a7c4b: FireRed's rocks in Icefall wear snow caps; ours were bare. No other place's rocks do."""
    class Pieces:
        low = {}
        def boulder(self, zone, n, skin=None, small=False):
            return 'rock', [], 1.0, 0
        def part(self, zone, word):
            return 'rock', [], 1.0, 0
        def snowed(self, uri, deep, scale):
            return 'snow of ' + uri, [], 0, True
        def triangles(self, uri):
            return [[(-0.4, 0.0, -0.4), (0.4, 1.2, 0.0), (-0.4, 0.0, 0.4)]]
    monkeypatch.setattr(make_zone, 'land_boulder', lambda zone: 'z')
    zone = dict(zone='icefall_cave_1f', kind='cave', cells=['...', '.#.', '...'], boulders=[[1, 1, 1, 1]], tileset='seafoam_islands')
    rows, _, _ = make_zone.mounds(zone, 'cave_seafoam', Pieces(), print)
    caps = [r for r in rows if r['model'] == 'snow of rock']
    rock, = [r for r in rows if r['model'] == 'rock']
    assert len(caps) == 1 and (caps[0]['at'], caps[0]['turn'], caps[0]['scale']) == (rock['at'], rock['turn'], rock['scale']), rows
    assert not [r for r in make_zone.mounds(dict(zone, zone='navel_rock_1f'), 'cave_seafoam', Pieces(), print)[0] if r['model'] == 'snow of rock']


def test_icefall_s_pointed_ice_is_a_smooth_pale_pillar_not_square_blocks():
    """BUG-5e1a7c4b: three stacks of square blocks in Seafoam's dark rock read as torn shards; FireRed's (0x2A7) is one rounded ice pillar."""
    made = make_zone.made_gates.parts('ice_spike', 1)
    assert {n for n, _ in made} == {'ice', 'snow'}
    normals = [n for _, b in made for ns, _ in b.quads for n in ns]
    assert len({(round(n[0], 2), round(n[2], 2)) for n in normals}) >= 8, 'round about'
    assert any(len(set(ns)) > 1 for _, b in made for ns, _ in b.quads), 'smooth: a facet turns between its corners'
    assert 1.2 <= max(b[3] for _, b in made) <= 1.6 and max(b[1] - b[0] for _, b in made) < 0.8
    with open(make_zone.DRESS, encoding='utf-8') as f:
        furnished = json.load(f)['furnished']
    rows = [r for z in furnished.values() if isinstance(z, list) for r in z if r.get('rule') == 'ice_spike']
    assert rows and not [r for r in rows if 'of' in r]
    model, _, _ = make_zone.made_gates.own('ice_spike', 1)
    assert sum(len(p['faces']) for p in model['meshes'][0]['polys']) == 6 * sum(len(b.quads) for _, b in made)


def test_a_wall_pool_lies_half_round_at_the_wall_with_its_thread_of_water_up_it():
    """BUG-5e1a7c34: Ruby Path's pools: two cells wide, the straight side on the wall (the cells' north edge), water running down above."""
    parts = make_zone.made_gates.parts('wall_pool', 1)
    assert {n for n, _ in parts} == {'pool', 'pool_light'}
    flat = [b for _, b in parts if b[3] <= 0.03]
    assert min(b[0] for b in flat) <= -0.9 and max(b[1] for b in flat) >= 0.9 and min(b[4] for b in flat) >= 0 and max(b[5] for b in flat) <= 0.6
    for name, b in parts:
        if b[3] <= 0.03:      # a smooth half round, no square steps: every corner but the middle lies on the half ellipse of its own ring
            rim = [c for _, four in b.quads for c in four[1:]]
            assert all(abs((x / b[1]) ** 2 + (z / b[5]) ** 2 - 1) < 1e-6 for x, _, z in rim), name
            assert len({round(x, 3) for x, _, _ in rim}) >= 16, name
    assert [b[1] for n, b in parts if n == 'pool_light'] == [0.6], 'the paler ring inside'
    assert [b for _, b in parts if b[3] >= 0.9 and b[5] <= 0.1], 'the thread on the wall'
    class Pieces:
        low = {}
        def by_rule(self, kind, length=1):
            return kind, [], 0, True
    zone = dict(zone='mt_ember_ruby_path_b3f', kind='cave', cells=['####', '....'], wall_pools=[[1, 1]])
    rows, _, _ = make_zone.mounds(zone, 'none', Pieces(), print)
    assert [(r['model'], r['at']) for r in rows] == [('wall_pool', [2.0, 0.0, 1.0])]


def mouth():
    """A way out of Let's Go's form, made up: a floor 2 cells wide and 2 deep at height 0.005 under `bm_comlight`, and one face up each
    side from the floor's edge to height 1.0, half a cell farther out."""
    floor = [((0, 0.5, 0), (200, 0.5, 0), (0, 0.5, 200)), ((200, 0.5, 0), (200, 0.5, 200), (0, 0.5, 200))]
    sides = [((0, 0.5, 0), (-50, 100, 100), (0, 0.5, 200)), ((200, 0.5, 0), (250, 100, 100), (200, 0.5, 200))]
    data = b''.join(struct.pack('<3f2f', *c, 0.25, 0.75) for tri in floor + sides for c in tri)
    rock = dict(attrs=[dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)], data=data, polys=[dict(material=0, faces=list(range(12)))])
    model = dict(textures=['light'], materials=[dict(name='bm_comlight01_01', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[rock])
    settings = [dict(name='bm_comlight01_01', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='light', sampler={})])]
    return model, settings


def test_the_way_out_s_light_keeps_only_the_faces_that_lie_on_the_floor(tmp_path, monkeypatch):
    """BUG-5e1a7c4c: the faces of `bm_comlight` that climb are a skin on Mt. Moon's own mouth; on a flat floor they stood as curls."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'r004d0101.json').write_text(json.dumps(dict(source={'pack': 'x'})))
    tex = folder(tmp_path / 'tex', light=(255, 235, 214, 255))
    model, settings = mouth()
    monkeypatch.setattr(make_zone, 'read_source', lambda *a: (model, settings, tex))
    pieces = make_zone.Pieces('', str(tmp_path), str(tmp_path))
    uri, used, wide, deep = pieces.way_sheet()
    stood = [t.reshape(-1, 3) for t in pieces.triangles(uri) if len(t)]
    corners = [c for t in stood for c in t]
    assert len(corners) == 6, 'the two faces of the floor: %d corners' % len(corners)
    assert max(c[1] for c in corners) - min(c[1] for c in corners) <= 0.001
    assert (wide, deep) == (2.0, 2.0) and used and (tmp_path / uri).is_file()
    assert make_zone.Pieces('', str(tmp_path / 'nothing'), str(tmp_path)).way_sheet() is None


def test_a_round_tree_keeps_the_leaf_cards_that_stand_within_its_crown():
    """SAFARI's round trees were smooth green eggs: the crown's inner shell was cut and the leaf cards round it, further from the trunk than
    half a cell, were left in the forest (BUG-5e1a7c52)."""
    tri = lambda *p: struct.pack('<9f', *[c for q in p for c in q])
    data = (tri((0, 0, 0), (40, 0, 0), (0, 600, 0))                  # the trunk
            + tri((-150, 400, 0), (150, 400, 0), (0, 700, 40))       # the shell, 3 cells wide, reaching to the trunk
            + tri((100, 500, 0), (140, 500, 0), (100, 540, 0))       # a leaf card 0.8 cells out, within the shell
            + tri((400, 500, 0), (440, 500, 0), (400, 540, 0)))      # another tree's card, far outside it
    model = dict(textures=[], materials=[dict(name='trunk'), dict(name='crown')], bones=[part()], groups=[dict(bone=0, mesh=0)],
                 meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2]), dict(material=1, faces=list(range(3, 12)))],
                              attrs=[dict(type=0, fmt=0, count=3)], data=data)])
    tree = make_zone.one_tree(model, 'trunk', 'crown')[0]
    assert [p['faces'] for p in tree['meshes'][0]['polys']] == [[0, 1, 2], [3, 4, 5, 6, 7, 8]]


def test_a_scripted_walk_across_a_lone_tree_is_given_the_tree_s_top():
    """D-2172: DEOXYS is walked down from behind Birth Island's one tree; on the shut cells under its crown it is drawn over the tree's top."""
    rows = ['.....', '.###.', '.###.', '.###.', '.....', '.....', '.....']
    zone = dict(zone='z', cells=rows, walls=['     ', ' ttt ', ' ttt ', ' ttt ', '     ', '     ', '     '])
    cone = [(0.0, 1.5), (3.0, 0.0)]
    dress = dict(floor=dict(ground='g'), wall='tree', wall_scale=0.5, wall_lift=0.0)
    firs = [p for p in make_zone.dressed(zone, dress, ground=False) if p['model'] == 'tree']
    down = lambda x: dict(steps=['down'] * 5, ends=[dict(**{'from': [x, 1], 'to': [x, 6]})])
    assert make_zone.walked_over(zone, [down(2)], firs, cone) == [[2, 2, 150], [2, 3, 150]]
    assert make_zone.walked_over(zone, [down(0)], firs, cone) == []
    assert make_zone.walked_over(zone, [], firs, cone) == []


def test_icefall_s_ice_pebbles_stand_as_five_round_heaps_over_their_two_by_two_cells():
    """BUG-5e1a7c34: a block is one piece; two blocks a cell apart are two."""
    class Pieces:
        low = {}

        def by_rule(self, kind):
            return 'pieces/%s.glb' % kind, [], 0, True

    zone = dict(zone='ice', kind='cave', width=8, height=4, cells=['........'] * 4)
    marks = [[x, z, 'pebble_heap'] for x in (1, 2, 4, 5) for z in (1, 2)]
    rows, _ = make_zone.ground_marks(zone, marks, {'r': 1.0}, Pieces())
    assert [(r['at'][0], r['scale']) for r in rows] == [(2.0, [2, 1, 2]), (5.0, [2, 1, 2])]
    parts = make_zone.made_gates.parts('pebble_heap', 1)
    heaps = [box for name, box in parts if name == 'pebble']
    assert len(heaps) == 5 and all(-0.5 <= box[0] < box[1] <= 0.5 and -0.5 <= box[4] < box[5] <= 0.5 for box in heaps)
    assert all(name in make_zone.made_gates.OWN for name, _ in parts)


def _ring(cx, cz, radius, y):
    return [(cx + radius * math.cos(k * math.pi / 4), y, cz + radius * math.sin(k * math.pi / 4)) for k in range(8)]


def _made_up_rock():
    """An eight-sided rock: a foot, a shoulder, and a head that stands off its middle."""
    rings = [_ring(0, 0, 0.5, 0.0), _ring(0, 0, 0.34, 0.5), _ring(-0.1, -0.08, 0.12, 0.9)]
    out = []
    for low, high in zip(rings, rings[1:]):
        for k in range(8):
            j = (k + 1) % 8
            out += [(low[k], high[k], high[j]), (low[k], high[j], low[j])]
    out += [(rings[-1][k], (-0.1, 1.0, -0.08), rings[-1][(k + 1) % 8]) for k in range(8)]
    return out


def _from_triangle(p, t):
    """The distance from the point `p` to the triangle `t`."""
    a, b, c = (np.array(v, float) for v in t)
    p = np.array(p, float)
    n = np.cross(b - a, c - a)
    n /= np.linalg.norm(n)
    q = p - n * np.dot(p - a, n)
    if all(np.dot(np.cross(v - u, q - u), n) >= -1e-9 for u, v in ((a, b), (b, c), (c, a))):
        return float(np.linalg.norm(p - q))
    return min(float(np.linalg.norm(p - u - (v - u) * max(0.0, min(1.0, np.dot(p - u, v - u) / np.dot(v - u, v - u))))) for u, v in ((a, b), (b, c), (c, a)))


def _stands_over(p, t):
    """Whether the point `p` stands over the triangle `t`, seen from above."""
    signs = [(b[0] - a[0]) * (p[2] - a[2]) - (b[2] - a[2]) * (p[0] - a[0]) for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0]))]
    area = (t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[1][2] - t[0][2]) * (t[2][0] - t[0][0])
    return abs(area) > 1e-9 and (all(v >= -1e-6 for v in signs) or all(v <= 1e-6 for v in signs))


def test_the_snow_on_an_icefall_rock_lies_on_the_rock_all_round(tmp_path):
    """BUG-5e1a7c4b: the snow was one dome for every rock, its rim standing past the rock with air under it: a plate."""
    rock = _made_up_rock()

    class Pieces(make_zone.Pieces):
        def part(self, zone, word):
            return 'pieces/rock.glb', set(), 1.0, False

        def triangles(self, uri):
            return [np.array(rock, float)] if uri == 'pieces/rock.glb' else super().triangles(uri)

    pieces = Pieces(None, str(tmp_path), None)
    zone = dict(zone='icefall_cave_1f', kind='cave', cells=['...', '.#.', '...'], boulders=[[1, 1, 1, 1]], tileset='seafoam_islands')

    def stood(zone):
        rows, _, _ = make_zone.mounds(zone, 'cave_seafoam', pieces, print)
        on = [r for r in rows if r['model'] == 'pieces/rock.glb']
        snow = [r for r in rows if r['model'] != 'pieces/rock.glb']
        assert len(on) == len(snow) == 1 and (snow[0]['at'], snow[0]['turn'], snow[0]['scale']) == (on[0]['at'], on[0]['turn'], on[0]['scale']), rows
        corners = [p for t in pieces.triangles(snow[0]['model']) for p in make_zone.unseen.stood(t, snow[0]).reshape(-1, 3)]
        return make_zone.unseen.stood(np.array(rock, float), on[0]), corners, on[0]['at'][1]

    under, corners, floor = stood(zone)
    far = max(min(_from_triangle(p, t) for t in under) for p in corners)
    assert far <= make_zone.made_gates.SNOW_THICK + 0.005, far
    rim = min(p[1] for p in corners)
    assert all(min(_from_triangle(p, t) for t in under) <= 0.005 for p in corners if p[1] < rim + 0.001), 'the rim lies on the rock'
    assert all(any(_stands_over(p, t) for t in under) for p in corners), 'nothing stands over nothing'
    assert max(p[1] for p in corners) > under[..., 1].max()
    assert rim - floor > 0.6
    _, lower, floor = stood(dict(zone, snow_lumps_on_floor=[[1, 1]]))
    assert min(p[1] for p in lower) - floor < 0.35


def test_a_rock_on_icefall_s_high_ground_wears_snow_down_to_its_foot():
    """BUG-5e1a7c4b: the rocks on the high ground stood bare."""
    asked = []

    class Pieces:
        low = {}

        def part(self, zone, word):
            return 'pieces/%s.glb' % word[-10:], set(), 2.0, False

        def snowed(self, uri, deep, scale):
            asked.append(deep)
            return 'snow of ' + uri, set(), 0, True

    zone = dict(zone='icefall_cave_x', kind='cave', cells=['.' + '#' * 11] + ['#' * 12] * 11)
    rows, _ = make_zone.top_rocks(zone, 'cave_seafoam', Pieces(), {'r': 1.0}, set())
    rocks = [r for r in rows if not r['model'].startswith('snow of ')]
    snow = [r for r in rows if r['model'].startswith('snow of ')]
    assert rocks and len(snow) == len(rocks) and set(asked) == {'lump'}
    assert [(r['model'][8:], r['at'], r['turn'], r['scale']) for r in snow] == [(r['model'], r['at'], r['turn'], r['scale']) for r in rocks]
    assert not [r for r in make_zone.top_rocks(dict(zone, zone='z'), 'cave_seafoam', Pieces(), {'r': 1.0}, set())[0] if r['model'].startswith('snow of ')]


def test_no_rock_of_ours_stands_on_a_cell_firered_draws_a_thing_on():
    """BUG-5e1a7c4b: a rock of ours stood among FireRed's lumps of snow, and on his sand's dimples."""
    class Pieces:
        low = {}

        def part(self, zone, word):
            return 'pieces/%s.glb' % word[-10:], set(), 2.0, False

    zone = dict(zone='z', kind='cave', cells=['.' + '#' * 11] + ['#' * 12] * 11)
    stood = lambda **more: {(int(r['at'][0]), int(r['at'][2])) for r in make_zone.top_rocks(zone, 'cave_seafoam', Pieces(), {'r': 1.0}, set(), **more)[0]}
    free = stood()
    assert (4, 4) in free and stood(marks=[[4, 4, 'sand_dimples']]) == free - {(4, 4)}


def test_a_sitter_s_seat_stays_under_him_and_no_seat_is_moved_into_the_table(tmp_path):
    """Rocket Warehouse (27,4) and (24,3): FireRed's table has a stool west and east, both walked cells. The chair under the sitting man was
    moved off his walked cell into the desk laid on the table, he sat in the air, and the other stood through the desk (BUG-5e1a7c51)."""
    cells = ['######', '#....#', '#....#', '#.##.#', '#.##.#', '#....#', '######']
    zone = dict(zone='z', kind='room', cells=cells, doors=[], spots=[dict(id='z:trainer:0', event='npc:6', cell=[4, 4], facing='west')])
    os.makedirs(tmp_path / 'layers')
    with open(tmp_path / 'layers' / 'z.json', 'w', encoding='utf-8') as f:
        json.dump(dict(cells={'npc:6': [4, 4]}, sits=['npc:6'], seat_sitters=['npc:6']), f)
    desk, west, east = [3.0, 0.0, 4.0], [1.5, 0.0, 3.5], [4.5, 0.0, 4.5]
    room = [dict(model='desk', at=desk, turn=0), dict(model='chair', at=west, turn=0), dict(model='chair', at=east, turn=0)]
    solid = {0: (1.76, 0.94), 1: (0.77, 0.91), 2: (0.77, 0.91)}
    said = []
    out, rows, _ = make_zone.seated(zone, room, solid, str(tmp_path), 'z', said.append)
    assert out[0]['at'] == desk and out[2]['at'] == east, 'the man\'s chair stands under him'
    x, z = out[1]['at'][0], out[1]['at'][2]
    assert abs(x - desk[0]) >= (0.77 + 1.76) / 2 - 0.05 or abs(z - desk[2]) >= (0.91 + 0.94) / 2 - 0.05, ('a seat in the table', (x, z), rows)


def test_the_mountain_s_sand_wears_the_lawn_s_leaf_rim_and_the_second_dress_keeps_it(tmp_path, monkeypatch):
    """BUG-5e1a7c39: the mountain's dress named no sand-under-lawn, so sand and lawn met in one ruled line; and a piece that wears the lawn's
    rim is no floor the second dress takes out."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        kinds = json.load(f)['kinds']
    assert kinds['mountain'].get('beach') == kinds['route']['beach']
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, wear, donor, rim=(): dict(meshes=[], roles=sorted(shapes)))
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model=' '.join(model['roles'])), set()))
    monkeypatch.setattr(make_zone, 'clear_of_gates', lambda model, zone: model)
    zone = dict(kind='route', cells=['..', '..'], floor=['gg', 'ss'], floor_kinds={'g': 'grass', 's': 'sand'}, heights=[[150, 150], [150, 150]])
    dress = dict(ground=[(('floor',), dict(grass='g', sand='s')), (('road',), dict(beach='b'))])
    pieces, _ = make_zone.ground_of_place(str(tmp_path), zone, dress)
    assert {p['model']: p['dress'] for p in pieces}['beach'] is True, pieces


def test_a_ledge_s_end_tile_lays_no_rock():
    """BUG-5e1a7c67: where a ledge turns (Dotted Hole 1F (11,7)) a block of another cave's rock stood on the corner the ledge itself draws."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        kind = json.load(f)['places']['dotted_hole_1f']

    class Pieces:
        made = {('dress', kind): (dict(wall='pieces/rock.glb'), [])}

        def piece(self, name, parts=None, opens=False):
            return None

    # the corner at (1, 1): a ledge facing west over it, one facing south beside it; (3, 3) is plain rock
    zone = dict(zone='dotted_hole_1f', kind='cave', cells=['.<..', '.#vv', '....', '...#'])
    out, _ = make_zone.made_blocked([dict(cell=[1, 1], what='wall'), dict(cell=[3, 3], what='wall')], zone, Pieces(), print)
    assert [p['at'] for p in out] == [[3.5, 0.0, 3.5]], out


# BUG-5e1a7c25 (rule B2): the rim beside a way is the way's own material with the rock top's ground pictures for its lawn, banded soft
def test_a_raised_way_s_rim_wears_the_way_s_material_with_the_rock_s_ground(tmp_path, monkeypatch):
    way_maps = ('GrassTex01', 'GrassTex02', 'GroundTex01', 'GroundTex02', 'BlendTex')
    way = dict(textures=list('abcde'), materials=[dict(name='greenblend01_com', maps=[(slot, n) for n, slot in enumerate(way_maps)], values={'UV_tex02': 2})])
    way_said = [dict(name='greenblend01_com', maps=[dict(slot=slot, picture=p) for slot, p in zip(way_maps, 'abcde')])]
    stone = dict(textures=['soil09_com', 'soil10_com'], materials=[dict(name='cliff04_com_soil09_com', maps=[('GroundTex01', 0), ('GroundTex02', 1)])])
    stone_said = [dict(name='cliff04_com_soil09_com', maps=[dict(slot='GroundTex01', picture='soil09_com'), dict(slot='GroundTex02', picture='soil10_com')])]
    way_tex, stone_tex = folder(tmp_path / 'way'), folder(tmp_path / 'stone', soil09_com=(120, 90, 60, 255), soil10_com=(110, 80, 50, 255))
    rows = {3: 'uv', 5: 'band', 7: ()}
    out = [((way, way_said, make_zone.Pictures(str(tmp_path), way_tex)), {'path': (0, rows, 0.5)}),
           ((stone, stone_said, make_zone.Pictures(str(tmp_path), stone_tex)), {'rock': (0, None, 1.0)})]
    got = {role: (donor, worn) for donor, wear in make_zone.rim_wear(out) for role, worn in wear.items()}
    assert sorted(got) == ['rim_way'], sorted(got)
    donor, (number, theirs, repeat) = got['rim_way']
    said = {slot: donor[0]['textures'][at] for slot, at in donor[0]['materials'][number]['maps']}
    assert (said['GrassTex01'], said['GrassTex02'], said['GroundTex01'], said['BlendTex']) == ('soil09_com', 'soil10_com', 'c', 'e'), said
    assert [m['picture'] for m in donor[1][number]['maps']][:2] == ['soil09_com', 'soil10_com'] and theirs == rows and repeat == 0.5
    assert os.path.isfile(os.path.join(way_tex, 'soil09_com.png')) and os.path.isfile(os.path.join(way_tex, 'soil10_com.png'))
    assert way['materials'][0]['maps'][0] == ('GrassTex01', 0) and len(way['materials']) == 1, 'the way keeps its own material'


def test_the_rim_s_band_lies_inside_its_own_cells_toward_the_way(tmp_path, monkeypatch):
    cells = ['~~~~~', '~#...', '~#...', '~###.', '~~~#.', '~~~#.']
    zone = dict(zone='x', kind='route', cells=cells, heights=[[0 if c == '~' else 81 for c in r] for r in cells],
                walls=[''.join('r' if c == '#' else ' ' for c in r) for r in cells], floor=[''.join('p' if c == '.' else ' ' for c in r) for r in cells],
                floor_kinds={'p': 'path'})
    drawn = []

    def model_of(shapes, wear, donor, rim=(), band=None, own=None):
        drawn.append((shapes, own or {}))
    monkeypatch.setattr(make_zone.made_ground, 'model_of', model_of)
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='piece'), set()))
    monkeypatch.setattr(make_zone, 'clear_of_gates', lambda model, zone: model)
    wear = {role: role for role in ('ground', 'path', 'rock', 'rim_way')}
    make_zone.ground_of_place(str(tmp_path), zone, dict(ground=[(('floor',), wear)]))
    [(shapes, own)] = [d for d in drawn if 'rim_way' in d[0]]
    way = {}
    made_ground.rock_field(made_ground.laid(made_water.under_rocks(zone)), way)
    assert way and set(way.values()) == {'path'}
    cell = lambda q: (int(sum(p[0] for p in q) // len(q)), int(sum(p[2] for p in q) // len(q)))
    assert {cell(q) for q in shapes['rim_way']} <= set(way) and not {cell(q) for q in shapes.get('rock', ())} & set(way), 'the rim leaves the rock role'
    points, band = own['rim_way']
    assert band == made_land.SOFT_BAND and points
    walked = lambda x, z: 0 <= int(z) < len(cells) and 0 <= int(x) < len(cells[0]) and cells[int(z)][int(x)] == '.'
    assert all(any(walked(x + a, z + b) for a in (-0.01, 0.01) for b in (-0.01, 0.01)) for x, z in points), sorted(points)
    q = [(1.0, 0.81, 1.0), (2.0, 0.81, 1.0), (2.0, 0.81, 2.0), (1.0, 0.81, 2.0)]
    edged = [False, True, True, False]      # the way lies east
    rows = [(p, v) for piece, vs in made_ground.rim_pieces(q, edged, band=made_land.SOFT_BAND) for p, v in zip(piece, vs)]
    assert all(1.0 <= p[0] <= 2.0 and 1.0 <= p[2] <= 2.0 for p, _ in rows), 'inside the rim\'s cell'
    assert all(abs(v - (1 - made_land.MASK_SOIL)) < 1e-6 for p, v in rows if p[0] == 2.0), 'the soil whole on the outline'
    assert all(abs(v - (1 - made_land.MASK_GRASS)) < 1e-6 for p, v in rows if p[0] <= 2.0 - made_land.RIM_SOFT + 1e-6), 'the rock whole past the band'


def cave_donors(tmp_path, monkeypatch):
    """(entry, table) of ground_wear: a cave's floor of two grounds (a tunnel's sand its second) and a beach whose sand the table names."""
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=5, fmt=0, count=2)]
    data = b''.join(struct.pack('<3f2f2f', x, 0, z, x / 100, z / 100, 0.1, 0.79) for x, z in ((100, 100), (200, 100), (100, 200)))
    built = {}
    for zone, name, slots in (('road001', 'greenblend01_com', (('GrassTex01', 'stone'), ('GrassTex02', 'stone2'), ('GroundTex01', 'tun'), ('GroundTex02', 'tun2'), ('BlendTex', 'holes'))),
                              ('road020', 'cliff_sand', (('GroundTex01', 'sand01'), ('GroundTex02', 'sand02')))):
        maps = [(s, i) for i, (s, _) in enumerate(slots)]
        model = dict(textures=[p for _, p in slots], materials=[dict(name=name, shader='FieldGroundShader01', maps=maps, switches={}, values={'UV_tex02': 2}, colors={})],
                     groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
        settings = [dict(name=name, shader='FieldGroundShader01', switches={}, values={'UV_tex02': 2}, colors={}, render={}, maps=[dict(slot=s, picture=p, sampler={}) for s, p in slots])]
        tex = folder(tmp_path / zone, **{p: (90 + 10 * i, 90, 90, 255) for i, (_, p) in enumerate(slots)})
        built[zone] = model, settings, tex
        (tmp_path / 'zones').mkdir(exist_ok=True)
        (tmp_path / 'zones' / (zone + '.json')).write_text(json.dumps(dict(zone=zone, origin=[0, 0], source=dict(pack=zone))))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: built[source['pack']])
    entry = {'from': 'road001', 'floor': 'greenblend01_com', 'rock': {'from': 'road001', 'material': 'none', 'top': 1.0, 'foot': 0}}
    return entry, dict(ground_from=dict(sand={'from': 'road020', 'material': 'cliff_sand'}))


def test_a_cave_s_sand_patch_wears_a_sand_of_its_own_never_the_plain_floor_s_ground(tmp_path, monkeypatch):
    """BUG-5e1a7c2c: the sand's material was the plain floor's own."""
    entry, table = cave_donors(tmp_path, monkeypatch)
    roles = {role: (donor, w) for donor, wear in make_zone.ground_wear('romfs', str(tmp_path), str(tmp_path), entry, table) for role, w in wear.items()}
    donor, (number, rows, _) = roles['apart_sand']
    materials = donor[0]['materials']
    said = lambda m: {slot: donor[0]['textures'][at] for slot, at in m['maps']}
    floor = roles['ground'][1][0]
    assert materials[number]['name'] != materials[floor]['name'] and materials[number]['name'].endswith('_sand')
    sand, plain = said(materials[number]), said(materials[floor])
    assert (sand['GroundTex01'], sand['GroundTex02']) == ('sand01', 'sand02') and not {'sand01', 'sand02'} & set(plain.values())
    assert (sand['GrassTex01'], sand['GrassTex02']) == (plain['GrassTex01'], plain['GrassTex02'])
    assert rows[5][1][2] == 1.0 - made_land.CAVE_BAND[1]
    texdir = str(tmp_path / 'road001')
    assert os.path.isfile(os.path.join(texdir, 'sand01.png')) and os.path.isfile(os.path.join(texdir, 'sand02.png'))
    assert roles['apart_sand_own'][1][0] == floor


def test_rock_tunnel_s_tiles_keep_the_floor_s_own_sand_and_every_other_cave_takes_the_table_s(tmp_path, monkeypatch):
    """BUG-5e1a7c2c: FireRed has two sands in caves."""
    zone = real_cave(['.....'] * 5, ['     '] * 5, ['ccccc', 'csssc', 'csssc', 'csssc', 'ccccc'], {'s': 'sand', 'c': 'cave'}, doors=[dict(cells=[[2, 4]], dir='south')])
    wear = {role: role for role in ('cave', 'sand', 'apart_sand', 'apart_sand_own', 'wall', 'lid')}
    for tileset, worn in (('cave', 'apart_sand'), ('rock_tunnel', 'apart_sand_own')):
        drawn = []
        monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, w, donor, rim=(), band=None: drawn.append((sorted(shapes), dict(w), set(rim), band)))
        monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='piece'), set()))
        monkeypatch.setattr(make_zone, 'clear_of_gates', lambda model, zone: model)
        make_zone.ground_of_place(str(tmp_path), dict(zone, tileset=tileset), dict(ground=[(('floor',), wear)], sand_of='rock_tunnel'))
        [(_, got, _, band)] = [d for d in drawn if 'sand' in d[0]]
        assert (got['sand'], band) == (worn, made_land.CAVE_BAND), tileset


def test_a_pale_floor_that_is_most_of_a_cave_is_the_floor_s_second_ground_banded_toward_the_plain_floor(tmp_path, monkeypatch):
    """BUG-5e1a7c22: Ruby Path B4F's pale floor was a flat piece with knife edges."""
    zone = real_cave(['.....'] * 5, ['     '] * 5, ['eeeee', 'eeeee', 'eccce', 'eeeee', 'eeeee'], {'e': 'pale', 'c': 'cave'},
                     doors=[dict(cells=[[2, 4]], dir='south')])
    [(roles, wear, rim, band)] = [d for d in apart_drawn(tmp_path, monkeypatch, zone) if 'pale' in d[0]]
    assert roles == ['pale'] and wear['pale'] == 'apart_pale' and band == made_land.CAVE_BAND, (roles, wear, band)
    ring = [(x, z) for x in range(5) for z in range(5) if zone['floor'][z][x] == 'e']
    assert len(cell_sides(ring, rim)) == 8, sorted(cell_sides(ring, rim))


def made_cave_in_both_dresses(tmp_path, monkeypatch, floor, kinds, cells, tileset):
    """The piece lists of a made cave `floor`, Let's Go's and the second dress's, run through the maker's place step and sinnoh_dress.make."""
    import sinnoh_dress
    from test_sinnoh_dress import MESHES, piece
    ground = (('GrassTex01', 'stone'), ('GrassTex02', 'stone2'), ('GroundTex01', 'tun'), ('GroundTex02', 'tun2'), ('BlendTex', 'holes'))
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=5, fmt=0, count=2)]
    data = b''.join(struct.pack('<3f2f2f', x, 0, z, x / 100, z / 100, 0.1, 0.79) for x, z in ((100, 100), (200, 100), (100, 200)))
    names = ('greenblend01_com', 'cliff001_01_x', 'cliff002_01_r020d01_grd004', 'ladder001_r023d01')
    built = {}
    for zone, materials, slots in (('r010d0101', names, ground), ('road020', ('cliff06_com_sand01_com',), (('GroundTex01', 'sand01'), ('GroundTex02', 'sand02')))):
        pictures = [p for _, p in slots]
        model = dict(textures=pictures, materials=[], groups=[], bones=[part()], meshes=[])
        settings = []
        for i, name in enumerate(materials):
            wears = [(s, pictures.index(p)) for s, p in slots] if i == 0 else [('Texture01', 0)]
            shader = 'FieldGroundShader01' if i == 0 else 'FieldObjectShader'
            values = {'UV_tex02': 2} if i == 0 else {}
            model['materials'].append(dict(name=name, shader=shader, maps=wears, switches={}, values=values, colors={}))
            model['groups'].append(dict(bone=0, mesh=i))
            model['meshes'].append(dict(polys=[dict(material=i, faces=[0, 1, 2])], attrs=attrs, data=data))
            settings.append(dict(name=name, shader=shader, switches={}, values=values, colors={}, render={}, maps=[dict(slot=s, picture=pictures[k], sampler={}) for s, k in wears]))
        built[zone] = model, settings, folder(tmp_path / ('tex_' + zone), **{p: (90 + 12 * k, 90, 70, 255) for k, p in enumerate(pictures)})
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: built[source['pack']])
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    for zone in built:
        (tmp_path / 'zones' / (zone + '.json')).write_text(json.dumps(dict(zone=zone, origin=[0, 0], width=4, height=4, source=dict(pack=zone))))
    wide, deep = len(cells[0]), len(cells)
    (tmp_path / 'zones' / 'cavern.json').write_text(json.dumps(dict(zone='cavern', kind='cave', tileset=tileset, origin=[0, 0], width=wide, height=deep,
        cells=cells, walls=[''.join('r' if c == '#' else ' ' for c in row) for row in cells], heights=[[0] * wide] * deep, floor=floor, floor_kinds=kinds,
        doors=[dict(cells=[[wide // 2, deep - 2]], dir='south')])))
    (tmp_path / 'layers' / 'cavern.json').write_text(json.dumps(dict(dress2=dict(set='ruin_hall', grade='B'))))
    said = []
    assert 'cavern' in make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=said.append), said
    first = json.loads((tmp_path / 'models' / 'cavern.json').read_text())['pieces']
    monkeypatch.setattr(sinnoh_dress, 'EARTH', ())
    scene = lambda bundle: ([piece('P_D_004_Floor_01_1F_02', 1)], MESHES.__getitem__, lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255)))
    done = sinnoh_dress.make(str(tmp_path), 'cavern', scene, said.append)
    assert done or any('pale' in line for line in said), said      # (a pale cave wears no second dress, BUG-5e1a7c4c)
    return first, json.loads((tmp_path / 'models' / 'cavern.json').read_text())['pieces'], said


def apart_floor_pieces(tmp_path, pieces, suffix):
    """[(row, the piece's ground slots' picture names, its cells)] of the floor rows of `pieces` that draw a material whose name ends `suffix`."""
    from test_sinnoh_dress import drawn_cells
    out = []
    for row in pieces:
        j = read((tmp_path / row['model']).read_bytes())[0]
        for i in sorted({p['material'] for mesh_ in j['meshes'] for p in mesh_['primitives']}):
            m = j['materials'][i]
            maps = m.get('extras', {}).get('lg_world', {}).get('maps', [])
            if m.get('name', '').split('|')[0].endswith(suffix) and maps:
                out.append((row, {w['slot']: w['name'] for w in maps}, drawn_cells(str(tmp_path), row)))
    return out


def test_a_made_cave_with_a_sand_patch_is_made_to_its_end_in_both_dresses(tmp_path, monkeypatch):
    """BUG-5e1a7c2c."""
    floor = ['       ', ' ccccc ', ' csssc ', ' csssc ', ' csssc ', ' ccccc ', '       ']
    cells = ['#######'] + ['#.....#'] * 5 + ['#######']
    first, second, said = made_cave_in_both_dresses(tmp_path, monkeypatch, floor, {'c': 'cave', 's': 'sand'}, cells, 'cave')
    for pieces, grass in ((first, 'stone'), (second, 'set_floor')):
        [(_, slots, over)] = apart_floor_pieces(tmp_path, pieces, '_sand')
        assert (slots['GroundTex01'], slots['GroundTex02'], slots['GrassTex01']) == ('sand01', 'sand02', grass), (slots, said)
        assert {(x, z) for x in (2, 3, 4) for z in (2, 3, 4)} <= over


def test_ruby_path_b4f_s_own_rows_are_made_to_their_end_in_both_dresses(tmp_path, monkeypatch):
    """BUG-5e1a7c22: the pale that is most of the place is one second ground of the floor, whole under the plates, in both dresses."""
    cells = ['#####', '#...#', '#.#.#', '#...#', '#####']
    floor = ['     ', ' eee ', ' cec ', ' eee ', '     ']
    first, second, said = made_cave_in_both_dresses(tmp_path, monkeypatch, floor, {'c': 'cave', 'e': 'pale'}, cells, 'cave')
    import made_ice
    band = make_zone.np.asarray(made_ice.pale_picture(made_ice.BAND).convert('RGBA'), float).reshape(-1, 4)[:, :3].mean()
    assert second == first      # a pale cave wears no second dress: its flat sheet of the band was a hard bar (BUG-5e1a7c4c)
    for pieces, grass in ((first, 'band_ground'), (second, 'band_ground')):
        [(row, slots, over)] = apart_floor_pieces(tmp_path, pieces, '_pale_band')
        assert (slots['GroundTex01'], slots['GrassTex01']) == ('pale_ground', grass), (slots, said)
        j = read((tmp_path / row['model']).read_bytes())[0]
        [image] = [i for i in j['images'] if i.get('name') == grass]
        under = make_zone.np.asarray(make_zone.Image.open(os.path.normpath(tmp_path / 'pieces' / image['uri'])) if image['uri'].endswith('.png')
                                     else make_zone.Image.fromarray(make_zone.mips.rgba((tmp_path / 'pieces' / image['uri']).read_bytes())))
        assert abs(under.reshape(-1, under.shape[-1]).mean(0)[:3].mean() - band) < 6, 'FireRed\'s darker band lies under the plates'
        assert {(1, 1), (2, 1), (3, 1), (1, 3), (2, 3), (3, 3)} <= over


def test_no_lone_rock_stands_where_a_cave_s_ledge_turns():
    """BUG-5e1a7c67, Dotted Hole 1F (11,7): a ledge's cells count as open, so its end cell was a lone mound and wore a rock."""
    class Pieces:
        low = {}

        def boulder(self, zone, which, skin=None, small=False):
            return 'pieces/rock.glb', [], 1.0, False

        def part(self, zone, word):
            return 'pieces/rock.glb', [], 1.0, False

    mounds = lambda cells, **more: make_zone.mounds(dict(zone='dotted_hole_1f', kind='cave', cells=cells, **more), 'cave', Pieces(), lambda line: None)
    rows, _, taken = mounds(['.<..', '.#vv', '....'])
    assert rows == [] and taken == set()
    assert len(mounds(['....', '.#..', '....'])[0]) == 1, 'a lone mound with no ledge keeps its rock'
    assert len(mounds(['.<..', '.#vv', '....'], boulders=[[1, 1, 1, 1]])[0]) == 1, "FireRed's own boulder stands"


def test_navel_rock_s_wall_face_is_as_light_as_its_floor(tmp_path, monkeypatch):
    """BUG-5e1a7c4c: the walls wore Pewter's cliff with no gain, 0.69 of their floor; FireRed's white face is 0.99 of its floor."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    kind = table['kinds']['cave_navel']
    named = kind['rock']['skin']
    (tmp_path / 'world/zones').mkdir(parents=True)
    (tmp_path / 'world/zones/town003.json').write_text(json.dumps(dict(source=dict(pack='a/town003'))))
    donor = folder(tmp_path / 'pewter', cliff01_01_area03=(114, 117, 122, 255), rock01_02_area03=(113, 113, 113, 255))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (None, None, donor))
    over = [name for row in table['skins'][named] for name in row['over']]
    cave = folder(tmp_path / 'cave', **{name: (10, 20, 60, 255) for name in over})
    make_zone.skinned('romfs', str(tmp_path / 'world'), str(tmp_path), cave, named)
    at = lambda name: make_zone.Image.open(os.path.join(cave, name + '.png')).getpixel((0, 0))
    light = lambda name: (lambda c: 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2])(at(name))
    ground = [n for n in over if not n.startswith('cliff')]
    for n in (1, 2, 3):
        wall = light('cliff001_%02d_t004d01' % n)
        assert all(0.94 * light(g) <= wall <= 1.05 * light(g) for g in ground), (n, wall, [light(g) for g in ground])
    assert at('cliff002_03_t004d01') == (114, 117, 122, 255)
    assert at(kind['rock']['slate']) == (114, 117, 122, 255)
    white = folder(tmp_path / 'white', cliff002_03_t004d01=(10, 20, 60, 255))
    make_zone.skinned('romfs', str(tmp_path / 'world'), str(tmp_path), white, kind['lone']['skin'])
    assert make_zone.Image.open(os.path.join(white, 'cliff002_03_t004d01.png')).getpixel((0, 0))[0] > at('cliff001_01_t004d01')[0]


def test_a_wall_s_materials_have_a_twin_for_firered_s_slate(monkeypatch):
    """BUG-5e1a7c4c, rule W3: every material of the rock's donor that reads the wall's picture is written once more with the slate's."""
    names = ('cliff_a', 'cliff_b', 'top')
    pictures = ('wall', 'wall', 'grass')
    materials = [dict(name=n, maps=[('CliffTex01', i), ('GroundTex01', 2)]) for i, n in enumerate(names)]
    settings = [dict(name=n, maps=[dict(slot='CliffTex01', picture=p), dict(slot='GroundTex01', picture='grass')]) for n, p in zip(names, pictures)]
    donor = (dict(textures=list(pictures), materials=materials), settings, 'pictures')
    monkeypatch.setattr(make_zone, 'edge_source', lambda r, w, k, asked: ({}, settings, 'textures', None) if 'material' in asked and asked['material'] == 'cliff' else None)
    monkeypatch.setattr(make_zone, 'material_of', lambda model, name: 0)
    monkeypatch.setattr(make_zone, 'worn_of', lambda world, model, settings, texdir, found: (donor, 0, 1.0))
    monkeypatch.setattr(make_zone, 'kind_ground', lambda *a: [])
    monkeypatch.setattr(make_zone, 'let_go', lambda source: None)
    monkeypatch.setattr(make_zone.made_land, 'sample', lambda model, wanted: None)
    monkeypatch.setattr(make_zone.made_edges, 'profile', lambda *a, **k: None)
    monkeypatch.setattr(make_zone, 'top_of', lambda model, name: None)
    model = dict(materials=materials)
    monkeypatch.setattr(make_zone, 'edge_source', lambda r, w, k, asked: (model, settings, 'textures', None) if asked.get('material') == 'cliff' else None)
    rock = {'from': 'x', 'material': 'cliff', 'slate': 'cliff_slate'}
    entry = {'from': 'a', 'floor': 'f', 'rock': rock}
    (worn_donor, wear), = [(d, w) for d, w in make_zone.ground_wear('r', 'w', 'k', entry, {}) if 'wall' in w]
    twins = wear['slate_twins'][0]
    assert sorted(twins) == [0, 1], twins
    again, told = worn_donor[0], worn_donor[1]
    for own, number in twins.items():
        assert told[number]['name'] == names[own] + '_slate'
        said = {m['slot']: m['picture'] for m in told[number]['maps']}
        assert said == {'CliffTex01': 'cliff_slate', 'GroundTex01': 'grass'}
        assert again['textures'][dict(again['materials'][number]['maps'])['CliffTex01']] == 'cliff_slate'
    plain = dict(entry, rock={'from': 'x', 'material': 'cliff'})
    assert not [w for _, w in make_zone.ground_wear('r', 'w', 'k', plain, {}) if 'slate_twins' in w]


def test_firered_s_rubble_is_four_small_stones_of_the_place_s_own_rock():
    """BUG-5e1a7c4c, rule R: only the Dotted Hole's dress laid four stones; every other rubble cell stood as one big boulder."""
    asked = []

    class Pieces:
        low = {}

        def boulder(self, zone, which, skin=None, small=False):
            asked.append((zone, skin, small))
            return 'pieces/rock.glb', [], 1.0, False

        def part(self, zone, word):
            return 'pieces/rock.glb', [], 1.0, False

    cells = ['#######', '#.....#', '#.#.#.#', '#.....#', '#.#...#', '#.....#', '#######']
    for kind, tileset in (('cave_navel', 'navel_rock'), ('cave', 'cave'), ('mountain', 'mt_ember')):
        asked.clear()
        zone = dict(zone='made', kind='cave', tileset=tileset, cells=cells, boulders=[[2, 2, 1, 1], [4, 2, 1, 1], [2, 4, 1, 1]],
                    rubble=[[4, 2], [2, 4]], slate=[[2, 4]])
        rows, _, _ = make_zone.mounds(zone, kind, Pieces(), lambda line: None)
        per = {}
        for r in rows:
            cell = (int(r['at'][0]), int(r['at'][2]))
            per[cell] = per.get(cell, 0) + 1
            assert cell == (2, 2) or r['scale'][0] <= 0.7, r
        assert per == {(2, 2): 1, (4, 2): 4, (2, 4): 4}, (kind, per)
        small = [a for a in asked if a[2]]
        with open(make_zone.DRESS, encoding='utf-8') as f:
            donor = json.load(f)['kinds'][kind]['lone']['from']
        if kind == 'cave_navel':
            assert set(small) == {(donor, 'white', True), (donor, 'pale', True)}, small
        else:
            assert set(small) == {(donor, None, True)}, small
        assert len(small) == 8, small



@pytest.mark.parametrize('kind, donor, wall, wall_mean, brightest, floor_light, tileset', [
    ('cave_seafoam', 'r020d0101', 'cliff001_01_r020d01', (68, 111, 130), 183, 184.1, 'seafoam_islands'),      # Icefall
    ('cave_dotted', 't004d0103', 'cliff001_01_t004d01', (90, 90, 90), 0, 184.1, 'navel_rock'),      # the Dotted Hole, on Seafoam's floor
    ('cave', 'r010d0101', 'cliff001_01_r010d01', (93, 93, 82), 140, 172.7, 'rock_tunnel'),      # Dunsparce Tunnel, on Rock Tunnel's floor
    ('cave', 'r010d0101', 'cliff001_01_r010d01', (93, 93, 82), 140, 172.7, 'cave'),      # Lost Cave
    ('cave_altering', 'r010d0101', 'cliff001_01_r010d01', (93, 93, 82), 140, 172.7, 'rock_tunnel')])
def test_an_added_cave_s_wall_is_within_a_tenth_of_fire_red_s_own_ratio(tmp_path, monkeypatch, kind, donor, wall, wall_mean, brightest, floor_light, tileset):
    """BUG-5e1a7c6d: the Dotted Hole's and Icefall's walls stood at 0.56 of their floor where FireRed's white wall is 0.99 and 0.79."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    rock = table['kinds'][kind]['rock']
    pewter = (114, 117, 122)
    assert rock['material'] == 'cliff001_01' and rock['from'] == donor
    (tmp_path / 'world/zones').mkdir(parents=True)
    for name in ('town003', 'r020d0101', 'r010d0101'):
        (tmp_path / 'world/zones' / (name + '.json')).write_text(json.dumps(dict(source=dict(pack='a/' + name))))
    theirs = folder(tmp_path / 'theirs', cliff01_01_area03=(*pewter, 255), rock01_02_area03=(113, 113, 113, 255), **{wall: (*wall_mean, 255)})
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (None, None, theirs))
    cave = folder(tmp_path / 'cave', **{wall: (*wall_mean, 255)})
    make_zone.skinned('romfs', str(tmp_path / 'world'), str(tmp_path), cave, rock['skin'])
    r, g, b = make_zone.Image.open(os.path.join(cave, wall + '.png')).getpixel((0, 0))[:3]
    ratio = (0.2126 * r + 0.7152 * g + 0.0722 * b) / floor_light
    assert ratio == pytest.approx(table['wall_over_floor'][tileset], abs=0.1), ratio
    if brightest:      # no pixel of the donor's own picture is clipped
        assert all(max(np.ravel(row['gain'])) * brightest <= 255 for row in table['skins'][rock['skin']])


def test_open_snow_stands_no_third_course_over_the_edge_of_a_cave():
    """BUG-5e1a7c4b: where FireRed draws its open snow, and past the map's edge, a third course stood as flat teal plates of bare wall."""
    made = make_zone.made_ground
    cells = ['.' * 9] + ['#' * 9] * 8
    zone = dict(zone='icefall_cave_made', kind='cave', width=9, height=9, cells=cells, heights=[[0] * 9] * 9, walls=['r' * 9] * 9)
    white = [[x, z] for z in range(5, 9) for x in range(9)]
    high = lambda z, at: made.surface(z, {'r': 1.0})[2 * at[0], 2 * at[1]][0]
    assert high(zone, (4, 6)) == 3.0, 'a course FireRed draws a wall on stays'
    snowy = dict(zone, snow_white=white)
    assert high(snowy, (4, 6)) == 2.0 and high(snowy, (4, 8)) == 2.0, 'white: two courses at most'
    half = made.surface(snowy, {'r': 1.0})
    assert max(half[i, 18 + k][0] for i in range(18) for k in (0, 1) if (i, 18 + k) in half) <= high(snowy, (4, 8)), 'past the edge, no step up'
    assert high(dict(zone, zone='made', snow_white=white), (4, 6)) == 3.0, 'no snow, no rule'


def test_a_lump_in_the_snow_stands_on_a_whole_top_never_over_lower_ground():
    """BUG-5e1a7c4b: a lump on a cell with lower ground beside it hung in the air, a flat grey oval its shadow (ICEFALL 1F (11,1))."""
    class Pieces:
        low = {}

        def boulder(self, source, n, skin=None, small=False):
            return 'pieces/b.glb', set(), 2.0, False

        def part(self, source, name):
            return 'pieces/b.glb', set(), 2.0, False

        def snowed(self, uri, deep, scale):
            return 'pieces/s.glb', [], 0, True
    zone = dict(zone='icefall_cave_made', kind='cave', cells=['.' * 14] + ['.' + '#' * 12 + '.'] * 12 + ['.' * 14])
    rows, _ = make_zone.top_rocks(zone, 'cave', Pieces(), {'r': 1.0}, set())
    half = make_zone.made_ground.surface(zone, {'r': 1.0})
    stands = {(int(r['at'][0]), int(r['at'][2])) for r in rows}
    assert stands, 'the whole tops keep their lumps'
    for x, z in stands:
        own = half[2 * x, 2 * z][0]
        assert all(half[2 * a, 2 * b][0] >= own for a, b in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))), (x, z)


def test_fire_red_s_heaps_on_the_ice_are_three_lumps_leaning_together():
    """BUG-5e1a7c4b: tiles 0x2CF and 0x2D7 draw three lumps, a big one over a second and a small one."""
    bodies = [box for name, box in make_zone.made_gates.parts('snow_lumps', 1) if name == 'snow']
    assert len(bodies) == 3
    for k, a in enumerate(bodies):
        for b in bodies[k + 1:]:      # each touches its neighbour or all but
            d = math.hypot((a[0] + a[1] - b[0] - b[1]) / 2, (a[4] + a[5] - b[4] - b[5]) / 2)
            assert d <= ((a[1] - a[0]) + (b[1] - b[0])) / 2 * 1.2


def test_a_worn_patch_is_one_ragged_mark_two_cells_wide_with_a_soft_edge_and_no_hole():
    """BUG-5e1a7c34: FireRed's outline, soft at its edge, nothing cut out of it."""
    parts = make_zone.made_gates.parts('worn_patch', 1)
    assert [n for n, _ in parts] == ['worn']
    x0, x1, _, _, z0, z1 = parts[0][1]
    assert x1 - x0 >= 2.0 and z1 - z0 >= 1.4
    picture = make_zone.made_gates.SOFT['worn']()
    alpha = picture.getchannel('A')
    wide, high = picture.size
    assert {alpha.getpixel((x, y)) for x in range(wide // 4, wide * 3 // 4) for y in range(high // 4, high * 3 // 4)} == {255}
    assert alpha.getpixel((0, 0)) == 0 and any(0 < a < 255 for a in alpha.getdata())

    class Pieces:
        low = {}
        def by_rule(self, kind, length=1):
            return kind, [], 0, True
    zone = dict(zone='tanoby_key', kind='cave', cells=['.....'] * 4, worn_patches=[[1, 1]])
    rows, _, _ = make_zone.mounds(zone, 'none', Pieces(), print)
    assert [(r['model'], r['at']) for r in rows] == [('worn_patch', [2.5, 0.0, 2.25])]


def test_a_pale_cave_s_band_is_fire_red_s_darker_band_in_the_first_dress(tmp_path, monkeypatch):
    """BUG-5e1a7c22: Ruby Path B4F's floor is pale with one darker band; the band wore the kind's own dark floor."""
    zone = real_cave(['.....'] * 3, ['     '] * 3, ['eeeee', 'eccce', 'eeeee'], {'e': 'pale', 'c': 'cave'})
    drawn = []
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, wear, donor, rim=(), band=None: drawn.append((dict(wear), donor)))
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='piece'), set()))
    monkeypatch.setattr(make_zone, 'clear_of_gates', lambda model, zone: model)
    wear = {role: role for role in ('cave', 'pale', 'apart_pale', 'apart_pale_floor', 'wall', 'lid')}
    make_zone.ground_of_place(str(tmp_path), zone, dict(ground=[(('floor',), wear)]))
    [(worn, donor)] = [(w, d) for w, d in drawn if 'cave' in w]
    assert donor['materials'][worn['cave'][0]]['name'] == 'stone_pale', worn
    assert {w.get('pale') for w, _ in drawn} - {None} == {'apart_pale_floor'}
    drawn.clear()      # a pale patch in a cave floor: as it was
    patch = real_cave(['.....'] * 3, ['     '] * 3, ['ccccc', 'cceec', 'ccccc'], {'e': 'pale', 'c': 'cave'})
    make_zone.ground_of_place(str(tmp_path), patch, dict(ground=[(('floor',), wear)]))
    worn = {role: w for part_, _ in drawn for role, w in part_.items()}
    assert worn['cave'] == 'cave' and worn['pale'] == 'apart_pale', worn


def test_the_pale_floor_s_band_is_a_copy_of_the_floor_s_material_with_the_band_as_its_first_ground(tmp_path, monkeypatch):
    """BUG-5e1a7c22: the apart pale stone fades into its material's first ground: there, the darker band, not the donor's own stone."""
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=5, fmt=0, count=2)]
    data = b''.join(struct.pack('<3f2f2f', x, 0, z, x / 100, z / 100, 0.1, 0.79) for x, z in ((100, 100), (200, 100), (100, 200)))
    maps = [('GrassTex01', 0), ('GroundTex01', 1), ('GroundTex02', 2), ('BlendTex', 3)]
    model = dict(textures=['stone', 'sand', 'sand2', 'holes'], materials=[dict(name='greenblend01_com', shader='FieldGroundShader01', maps=maps, switches={}, values={'UV_tex02': 2}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
    settings = [dict(name='greenblend01_com', shader='FieldGroundShader01', switches={}, values={'UV_tex02': 2}, colors={}, render={},
                     maps=[dict(slot=s, picture=p, sampler={}) for s, p in zip(('GrassTex01', 'GroundTex01', 'GroundTex02', 'BlendTex'), ('stone', 'sand', 'sand2', 'holes'))])]
    tex = folder(tmp_path / 'tex', stone=(90, 90, 90, 255), sand=(180, 170, 130, 255), sand2=(160, 150, 120, 255), holes=(255, 255, 255, 128))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'road001.json').write_text(json.dumps(dict(zone='road001', origin=[0, 0], source=dict(pack='made/up'))))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, tex))
    entry = {'from': 'road001', 'floor': 'greenblend01_com', 'rock': {'from': 'road001', 'material': 'none', 'top': 1.0, 'foot': 0}}
    roles = {role: (donor, w) for donor, wear in make_zone.ground_wear('romfs', str(tmp_path), str(tmp_path), entry, {}) for role, w in wear.items()}
    donor, (number, _, _) = roles['apart_pale_floor']
    said = {slot: donor[0]['textures'][at] for slot, at in donor[0]['materials'][number]['maps']}
    assert said['GrassTex01'] == 'band_ground' and said['GroundTex01'] == said['GroundTex02'] == 'pale_ground', said
    assert os.path.isfile(os.path.join(tex, 'band_ground.png'))
    whole, (number_, _, _) = roles['band_floor']
    said = {slot: whole[0]['textures'][at] for slot, at in whole[0]['materials'][number_]['maps']}
    assert said['GrassTex01'] == said['GroundTex01'] == said['GroundTex02'] == 'band_ground', said
    assert whole[0]['materials'][number_]['shader'] == 'FieldGroundShader01'
    donor, (number, _, _) = roles['apart_pale']      # the patch's own material keeps the donor's stone under it
    assert {slot: donor[0]['textures'][at] for slot, at in donor[0]['materials'][number]['maps']}['GrassTex01'] == 'stone'


def sand_glb(tmp_path, name, slot, picture_name, grey, dress):
    """A piece row whose one material names a flat picture of `grey` called `picture_name` in its `slot`."""
    (tmp_path / 'pictures').mkdir(exist_ok=True)
    (tmp_path / 'pieces').mkdir(exist_ok=True)
    folder_ = tmp_path / name
    folder_.mkdir()
    Image.new('RGBA', (8, 8), (grey, grey, grey, 255)).save(folder_ / 'w.png')
    uri = make_zone.Pictures(str(tmp_path), str(folder_)).uri('w', {})
    head = json.dumps(dict(textures=[dict(source=0, sampler=0)], samplers=[{}], images=[dict(uri='../' + uri, mimeType='image/ktx2', name=picture_name)],
                           materials=[dict(extras=dict(lg_world=dict(maps=[dict(slot=slot, texture=0)])))])).encode()
    head += b' ' * (-len(head) % 4)
    (tmp_path / 'pieces' / (name + '.glb')).write_bytes(struct.pack('<4sII', b'glTF', 2, 20 + len(head)) + struct.pack('<I4s', len(head), b'JSON') + head)
    return dict(model='pieces/%s.glb' % name, at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress=dress)


def test_a_sand_floored_cave_s_walls_stand_at_fire_red_s_ratio_of_its_sand(tmp_path):
    """BUG-5e1a7c6d: Tanoby Key's walls stood at half the light of the sand a player sees (0.38 in the first dress)."""
    zone = dict(zone='tanoby_key', kind='cave', tileset='digletts_cave', floor=['sss', 'ssc'], floor_kinds={'s': 'sand', 'c': 'cave'})
    wall = sand_glb(tmp_path, 'wall', 'CliffTex01', 'cliff001', 40, 'wall')
    sand = sand_glb(tmp_path, 'sand', 'GroundTex01', 'sand01_com', 200, make_zone.FLOOR)
    out = make_zone.sand_lit(str(tmp_path), zone, [wall, sand])
    assert out[1] == sand and out[0]['model'] != wall['model']
    j = json.loads((tmp_path / out[0]['model']).read_bytes()[20:][:struct.unpack_from('<I', (tmp_path / out[0]['model']).read_bytes(), 12)[0]])
    with open(tmp_path / 'pieces' / j['images'][j['textures'][0]['source']]['uri'], 'rb') as f:
        got = float(make_zone.mips.rgba(f.read())[..., 0].mean())
    assert abs(got / 200 - 0.794) < 0.02, got
    assert make_zone.sand_lit(str(tmp_path), dict(zone, floor=['ccc', 'ccs']), [wall, sand]) == [wall, sand], 'a floor that is no sand'
    assert make_zone.sand_lit(str(tmp_path), dict(zone, tileset='mt_ember'), [wall, sand]) == [wall, sand], 'no figure of its own'


@pytest.mark.parametrize('name', ['altering_cave', 'lost_cave_room1', 'mt_ember_ruby_path_1f'])
def test_an_added_cave_s_walls_take_fire_red_s_colours_over_its_floor(tmp_path, name):
    """BUG-5e1a7c4c. ALTERING CAVE stood olive over navy where FireRed's wall is pale blue. THE SCALE IS LINEAR LIGHT: each colour's mean of
    the picture, linearised, over the floor picture's. FireRed's ALTERING CAVE: top 1.71 and face about 0.6 of its floor's light."""
    def lit(row):
        data = (tmp_path / row['model']).read_bytes()
        j = json.loads(data[20:][:struct.unpack_from('<I', data, 12)[0]])
        texture = j['materials'][0]['extras']['lg_world']['maps'][0]['texture']
        with open(tmp_path / 'pieces' / j['images'][j['textures'][texture]['source']]['uri'], 'rb') as f:
            pixels = make_zone.mips.rgba(f.read())
        return [float(make_zone.in_light(pixels[..., c]).mean()) for c in range(3)]

    top = sand_glb(tmp_path, 'top', 'GroundTex01', 'grd001', 100, None)
    face = sand_glb(tmp_path, 'face', 'CliffTex01', 'cliff001', 150, 'wall')
    floor = sand_glb(tmp_path, 'floor', 'GrassTex01', 'grd002', 120, make_zone.FLOOR)
    out = make_zone.cave_colours(str(tmp_path), dict(zone=name, kind='cave'), [top, face, floor])
    assert out[2] == floor
    with open(make_zone.DRESS, encoding='utf-8') as f:
        want = json.load(f)['cave_colours'][name]
    for row, kind in ((out[0], 'top'), (out[1], 'face')):
        got = [a / b for a, b in zip(lit(row), lit(floor))]
        assert got == pytest.approx(want[kind], abs=0.1), (kind, got)
    if name == 'altering_cave':
        light = lambda row: sum(w * a / b for w, a, b in zip((0.2126, 0.7152, 0.0722), lit(row), lit(floor)))
        assert light(out[0]) == pytest.approx(1.71, abs=0.1) and light(out[1]) == pytest.approx(0.6, abs=0.1), (light(out[0]), light(out[1]))
    assert make_zone.cave_colours(str(tmp_path), dict(zone='mt_moon_1f', kind='cave'), [top, face, floor]) == [top, face, floor]


def test_a_wall_s_hued_corner_paint_is_not_worn_and_its_grey_shade_is():
    """BUG-5e1a7c4c: ALTERING CAVE's navy foot is the wall model's own corner colours, painted for ROCK TUNNEL."""
    j = dict(meshes=[dict(primitives=[dict(material=0, attributes=dict(COLOR_0=0))])], accessors=[dict(bufferView=0, componentType=5126, count=2, type='VEC4')],
             bufferViews=[dict(buffer=0, byteOffset=0, byteLength=32)])
    chunk = lambda *v: struct.pack('<I4s8f', 32, b'BIN\0', *v)
    rest, painted = make_zone.unpainted(j, chunk(0.36, 0.44, 0.75, 1.0, 0.36, 0.44, 0.75, 0.5), {0})
    assert painted and struct.unpack('<8f', rest[8:]) == (1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5)
    grey = chunk(0.4, 0.4, 0.4, 1.0, 0.9, 0.9, 0.9, 1.0)
    assert make_zone.unpainted(j, grey, {0}) == (grey, False)
    assert make_zone.unpainted(j, chunk(0.36, 0.44, 0.75, 1.0, 0.36, 0.44, 0.75, 1.0), set())[1] is False


def test_a_cave_of_rock_tunnel_s_stones_wears_them_pale_as_fire_red_draws_them():
    """BUG-5e1a7c4c: Altering Cave's rubble and boulders are near black where FireRed draws them as light as its floor (its tiles
    0x282 and 0x283 of secondary/rock_tunnel, 0.93 and 0.97 of the floor's light); a cave of another tileset keeps its own dark rock."""
    class Pieces:
        low = {}

        def __init__(self):
            self.asked = []

        def boulder(self, donor, k, *skin, small=False):
            self.asked.append((donor, *skin))
            return 'pieces/x.glb', [], 1.0, None
    cells = ['#####', '#...#', '#.#.#', '#...#', '#####']
    for tileset, want in (('rock_tunnel', ('t004d0103', 'white')), ('cave', ('r010d0101',))):
        pieces = Pieces()
        make_zone.mounds(dict(zone='a_cave', kind='cave', tileset=tileset, cells=cells, boulders=[[2, 2, 1, 1]], rubble=[[2, 2]]), 'cave', pieces, print)
        assert set(pieces.asked) == {want}, tileset


def test_altering_cave_s_walls_are_fire_red_s_blue_grey():
    """BUG-5e1a7c4c: they stood almost black where FireRed draws light blue-grey."""
    zone = dict(zone='altering_cave', kind='cave', tileset='rock_tunnel')
    assert make_zone.dress_kind(zone) == 'cave_altering'
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    kinds = table['kinds']
    assert {k: v for k, v in kinds['cave_altering'].items() if k not in ('rock', 'stone')} == {k: v for k, v in kinds['cave'].items() if k not in ('rock', 'stone')}
    red, green, blue = table['skins'][kinds['cave_altering']['rock']['skin']][0]['gain']
    assert blue * 82 > green * 93 > red * 93


def test_a_pale_cave_s_whole_band_wears_the_floor_s_own_material_mottled():
    """BUG-5e1a7c4c: Ruby Path B4F's band was one flat grey bar with a hard edge inside it: its middle wore a flat picture under another shader
    than its soft edge."""
    made = make_zone.made_ice
    band = np.asarray(made.band_picture().convert('L'), float)
    flat = np.asarray(made.pale_picture(made.BAND).convert('L'), float)
    assert abs(band.mean() - flat.mean()) < 8 and band.std() > 2 * flat.std(), (band.mean(), flat.mean(), band.std(), flat.std())
    zone = real_cave(['.....'] * 3, ['     '] * 3, ['eeeee', 'eccce', 'eeeee'], {'e': 'pale', 'c': 'cave'})
    ground = (({'materials': []}, [], 'pictures'), (3, None, 1.0))
    chosen, _ = make_zone.banded('.', zone, dict(band_floor=ground, apart_pale_floor=ground, apart_pale='patch', cave='dark'))
    assert chosen['cave'] is ground and chosen['apart_pale'] is ground


def test_altering_cave_s_stones_are_as_light_on_the_screen_as_fire_red_s():
    """BUG-5e1a7c4c: with the white skin its stones showed at 1.75 times the floor's light (the still of 12-31 09:06); FireRed's are 0.95."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    dress = table['kinds']['cave_altering']
    assert dress['stone']['sets'] == ['rock_tunnel']
    theirs, white = table['skins'][dress['stone']['skin']], table['skins']['white']
    assert [r['over'] for r in theirs] == [r['over'] for r in white]
    for mine, was in zip(theirs, white):
        assert np.allclose(np.ravel(mine['gain']) / np.ravel(was['gain']), 0.55, atol=0.02), mine
    assert 'cave_altering' in table['made']


def test_a_heap_beside_a_course_keeps_to_the_ground_that_is_drawn():
    """BUG-5e1a7c4b, Icefall 1F (10,1): the made faces call the whole cell level, the drawn course's slope takes half of it: the small heap
    stood out over the slope. The footprint is taken from the triangles of the ground as drawn."""
    zone = dict(zone='z', kind='cave', cells=['...'] * 3, floor=['ccc'] * 3, floor_kinds={'c': 'cave'}, heights=[[0] * 3 for _ in range(3)])
    class Ground:      # a piece's parts as the maker reads them: arrays, about the piece's own corner
        def triangles(self, uri):
            return [np.array([[(0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (0.5, 0.0, 1.0)], [(0.0, 0.0, 0.0), (0.5, 0.0, 1.0), (0.5, 0.0, 0.0)]])]

    rows = [dict(model='pieces/course.glb', at=[1.0, 0.0, 1.0], turn=0, dress='floor'), dict(model='pieces/other.glb', at=[9.0, 0.0, 9.0])]
    drawn = make_zone.drawn_ground(rows, Ground())
    assert len(drawn) == 2
    out, = make_zone.ground_marks(zone, [[1, 1, 'snow_lumps']], {'r': 1.0}, _Marks(), drawn=drawn)[0]
    boxes = [b for _, b in make_zone.made_gates.parts('snow_lumps', 1)]
    (x, _, _), (sx, _, _) = out['at'], out['scale']
    assert 1.0 - 1e-3 <= x + sx * min(b[0] for b in boxes) and x + sx * max(b[1] for b in boxes) <= 1.5 + 1e-3, (x, sx)


def test_a_cliff_s_sloped_stone_course_wears_the_cliff_picture_where_the_file_lays_it(tmp_path):
    """Mt. Moon 1F's way out: the low stone course beside the light slopes 30 to 40 degrees (normal y 0.75 to 0.87) and was drawn as flat
    soil. The file says what a face wears: a slope has its own side coordinates, a level top the set's no-side mark (u -0.2, v 1)."""
    for side_set, level, cave, want in (((0.5, 0.5), 0.85, True, 'stones'), ((-0.2, 1.0), 0.85, True, 'soil'), ((0.5, 0.125), 1.0, True, 'soil'),
                                        ((0.5, 0.5), 0.85, False, 'soil')):
        data = b''
        for x, z in ((100, 100), (100, 200), (200, 100)):
            data += struct.pack('<3f3f2f2f', x, 0.0, z, 0.0, level, (1 - level * level) ** 0.5, 0.25, 0.75, *side_set)
        attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2)]
        values, maps = dict(Tex01_UV=1), [('CliffTex01', 'stones'), ('GroundTex01', 'soil')]
        source = dict(name='cliff', shader='FieldCliffShader01', maps=[(slot, k) for k, (slot, _) in enumerate(maps)], switches={}, values=values, colors={})
        model = dict(textures=['stones', 'soil'], materials=[source], groups=[dict(bone=0, mesh=0)], bones=[part()],
                     meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=attrs, data=data)])
        settings = [dict(name='cliff', shader='FieldCliffShader01', switches={}, values=values, colors={}, render={},
                         maps=[dict(slot=slot, picture=name, sampler={}) for slot, name in maps])]
        pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', stones=(9, 9, 9, 255), soil=(90, 40, 9, 255)))
        j, rows = read(make_zone.zone_glb(model, settings, pictures, 'A', {'A': (0, 0, 4, 4)}, cave=cave)[0])
        prim, = j['meshes'][0]['primitives']
        laid = rows(prim['attributes']['TEXCOORD_0'])[0]
        assert (laid != (0.25, 0.75)) == (want == 'stones'), (side_set, level, laid)


@pytest.mark.parametrize('name, floor, top, face', [
    ('navel_rock_1f', (170, 170, 170), (215, 215, 213), (167, 167, 159)),
    ('dotted_hole_b1f', (188, 203, 196), (252, 252, 249), (196, 196, 186)),      # over FireRed's own floor: FireRed's own tiles
    ('navel_rock_1f', (196, 188, 203), None, None),      # a floor of another hue: the rock keeps its own, the floor gives its light alone
])
def test_an_added_cave_s_walls_take_the_floor_s_light_and_keep_fire_red_s_hue(tmp_path, name, floor, top, face):
    """BUG-5e1a7c4c: FireRed's neutral rock divided by its blue-green floor and laid on our grey one stood pink in 19 NAVEL ROCK caves."""
    def seen(row):
        data = (tmp_path / row['model']).read_bytes()
        j = json.loads(data[20:][:struct.unpack_from('<I', data, 12)[0]])
        texture = j['materials'][0]['extras']['lg_world']['maps'][0]['texture']
        with open(tmp_path / 'pieces' / j['images'][j['textures'][texture]['source']]['uri'], 'rb') as f:
            pixels = make_zone.mips.rgba(f.read())
        return [int(round(float(pixels[..., c].mean()))) for c in range(3)]

    rows = [sand_glb(tmp_path, 'top', 'GroundTex01', 'grd001', 100, None), sand_glb(tmp_path, 'face', 'CliffTex01', 'cliff001', 150, 'wall')]
    out = make_zone.cave_colours(str(tmp_path), dict(zone=name, kind='cave'), rows, [float(make_zone.in_light(v)) for v in floor])
    if top:
        assert seen(out[0]) == pytest.approx(top, abs=2) and seen(out[1]) == pytest.approx(face, abs=2), (seen(out[0]), seen(out[1]))
    else:
        for row in out:
            r, g, b = seen(row)
            assert abs(r - g) <= 1 and 0 <= g - b <= 12, ('neutral rock stays neutral', r, g, b)


# design/cave-wall-hue-1231.md: the place, our floor there, FireRed's rock by the rule (top, face)
@pytest.mark.parametrize('name, floor, top, face', [
    ('navel_rock_1f', (170, 170, 170), (215, 215, 213), (167, 167, 159)),
    ('dotted_hole_b1f', (169, 198, 221), (245, 245, 242), (191, 191, 182)),
    ('lost_cave_room1', (161, 130, 86), (190, 165, 144), (122, 90, 88)),
    ('mt_ember_ruby_path_1f', (112, 88, 59), (120, 93, 89), (76, 45, 42)),
    ('mt_ember_ruby_path_b4f', (165, 165, 153), (153, 119, 114), (102, 61, 59)),
    ('altering_cave', (154, 152, 123), (168, 194, 197), (103, 122, 122)),
    ('icefall_cave_b1f', (184, 198, 214), (226, 231, 239), (124, 155, 189)),
    ('navel_rock_base', (143, 132, 120), (231, 227, 223), (89, 92, 104)),
    ('mt_ember_summit', (112, 88, 59), (58, 58, 46), (81, 80, 68)),
    ('tanoby_key', (247, 225, 158), (209, 209, 135), None),
])
def test_the_added_caves_rock_by_the_page_s_table(name, floor, top, face):
    with open(make_zone.DRESS, encoding='utf-8') as f:
        want = json.load(f)['cave_colours'][name]
    light = sum(w * float(make_zone.in_light(v)) for w, v in zip((0.2126, 0.7152, 0.0722), floor))
    for kind, seen in (('top', top), ('face', face)):
        if seen:
            got = [want[kind][c] * light for c in range(3)]
            assert max(got) <= 1.0, (name, kind, got)
            assert [float(make_zone.from_light(v)) for v in got] == pytest.approx(seen, abs=2), (name, kind, [float(make_zone.from_light(v)) for v in got])


# D-2377: (the place, the row's mark, its picture's slot, a grey of the brightness ours has there, the colour FireRed's hue gives it)
@pytest.mark.parametrize('name, mark, slot, grey, want', [
    ('navel_rock_1f', 'floor', 'GrassTex01', 170, (160, 173, 167)),
    ('dotted_hole_b1f', 'floor', 'GrassTex02', 194, (183, 198, 191)),
    ('icefall_cave_b1f', None, 'Rock_tex', 149, (121, 152, 186)),
])
def test_an_added_cave_s_floors_and_stones_take_fire_red_s_hue_and_keep_their_brightness(tmp_path, name, mark, slot, grey, want):
    def seen(row):
        data = (tmp_path / row['model']).read_bytes()
        j = json.loads(data[20:][:struct.unpack_from('<I', data, 12)[0]])
        texture = j['materials'][0]['extras']['lg_world']['maps'][0]['texture']
        with open(tmp_path / 'pieces' / j['images'][j['textures'][texture]['source']]['uri'], 'rb') as f:
            pixels = make_zone.mips.rgba(f.read())
        return [int(round(float(pixels[..., c].mean()))) for c in range(3)]

    row = sand_glb(tmp_path, 'one', slot, 'grd001', grey, mark)
    wall = sand_glb(tmp_path, 'wall', 'GroundTex01', 'cliff001', grey, 'wall')
    out = make_zone.cave_hues(str(tmp_path), dict(zone=name, kind='cave'), [row, wall])
    assert seen(out[0]) == pytest.approx(want, abs=3), seen(out[0])
    assert out[1] == wall
    assert make_zone.cave_hues(str(tmp_path), dict(zone='mt_moon_1f', kind='cave'), [row, wall]) == [row, wall]
    files = make_zone.cave_files(str(tmp_path), dict(zone=name, kind='cave'), out)
    assert {r['model'] for r in out} <= files and any(f.startswith('pictures/') for f in files), files
    assert make_zone.cave_files(str(tmp_path), dict(zone='mt_moon_1f', kind='cave'), out) == set()

