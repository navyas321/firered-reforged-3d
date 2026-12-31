import json
import struct

import make_zone


def glb(uvs):
    """A .glb of one triangle list whose second coordinates are `uvs`."""
    body = b''.join(struct.pack('<2f', *u) for u in uvs)
    j = dict(accessors=[dict(bufferView=0, componentType=5126, count=len(uvs), type='VEC2')], bufferViews=[dict(buffer=0, byteOffset=0, byteLength=len(body))],
             meshes=[dict(primitives=[dict(attributes=dict(TEXCOORD_1=0))])])
    text = json.dumps(j).encode()
    text += b' ' * (-len(text) % 4)
    return struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(body)) + struct.pack('<II', len(text), 0x4E4F534A) + text + struct.pack('<II', len(body), 0x004E4942) + body


def test_a_clump_that_reads_one_point_of_its_shape_picture_has_no_shape():
    """Pattern Bush and Berry Forest: a flat green polygon with straight edges on the lawn under a fir (BUG-5e1a7bef)."""
    assert make_zone.shapeless(glb([(0.105, 0.969)] * 6))
    assert not make_zone.shapeless(glb([(0.1, 0.9), (0.4, 0.9), (0.4, 0.6)]))


def test_the_forest_s_cover_lays_no_shapeless_clump(tmp_path, monkeypatch):
    """Of the clumps of the window only the one with a shape is written and laid."""
    shaped, flat = glb([(0.1, 0.9), (0.4, 0.9), (0.4, 0.6)]), glb([(0.1, 0.9)] * 3)
    model = dict(materials=[dict(name='grass')], groups=[])
    monkeypatch.setattr(make_zone, 'edge_source', lambda *a: (model, [], 'texdir', None))
    face = lambda x: (0, 0, [], [(x, 0.0, 0.5), (x + 0.5, 0.1, 1.0), (x + 0.2, 0.0, 0.7)])
    monkeypatch.setattr(make_zone, 'runs_of', lambda *a: ([face(0.0), face(1.0)], [[0], [1]]))
    monkeypatch.setattr(make_zone, 'alone', lambda model, faces, run: (run[0], (0.0, 0.0), 0.0))
    monkeypatch.setattr(make_zone, 'zone_glb', lambda cut, *a, **k: ([shaped, flat][cut], []))
    monkeypatch.setattr(make_zone, 'worn', lambda data: set())
    monkeypatch.setattr(make_zone, 'let_go', lambda source: None)
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'z.json').write_text('{}')
    made, files = make_zone.forest_cover('r', str(tmp_path), str(tmp_path), {'from': 'z', 'materials': ['grass'], 'window': [0, 0, 4], 'low': 1.2})
    assert sum(len(v) for v in made['cells'].values()) == 1 and len(files) == 1
