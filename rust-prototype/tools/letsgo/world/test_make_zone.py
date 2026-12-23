"""One zone's model on a made-up area of two zones: no Let's Go data."""
import io
import json
import struct

from PIL import Image

import make_zone


def png(colour):
    out = io.BytesIO()
    Image.new('RGBA', (4, 4), colour).save(out, 'PNG')
    return out.getvalue()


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
    model = dict(materials=[dict(shader='FieldObjectShader')], groups=[dict(bone=0, mesh=0)], meshes=[mesh(inside_a, inside_b, beyond_a)], bones=[part()])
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
    pictures = make_zone.Pictures(str(tmp_path), {'brick': png((200, 80, 40, 255))}.get)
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
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: reads.append(source) or (model, settings, {'brick': png((1, 2, 3, 255))}.get))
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
