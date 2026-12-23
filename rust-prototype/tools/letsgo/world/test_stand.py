"""D-1528: the small stand, made in a cell from the table's own top: no Let's Go data."""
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
    (world / 'layers' / 'lab.json').write_text(json.dumps(dict(made=[dict(what='stand', cell=[3, 1], of=[2, 1]), dict(what='stand', cell=[0, 3], of=[0, 3])])))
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
    assert any('[0, 3]' in line for line in said)      # no table there: said, not made
