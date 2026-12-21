"""Brilliant Diamond's roaming idle (bd-fliers-field-idle): the field idle is chosen by Let's Go's rule from the made model. Made-up models only.
Run: python -m pytest tools/letsgo/test_bdsp_field_idle.py"""
import json
import os
import struct
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_field_idle as fi
import bdsp_stages as st


def glb(path, lows):
    """A one-triangle model whose node is moved so the lowest vertex of each clip sits at the given height: lows = {clip: y}."""
    blob = b''
    views, accs = [], []

    def add(data, ctype, count, kind, extra=None):
        nonlocal blob
        while len(blob) % 4:
            blob += b'\0'
        views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(data)))
        blob += data
        a = dict(bufferView=len(views) - 1, componentType=ctype, count=count, type=kind)
        a.update(extra or {})
        accs.append(a)
        return len(accs) - 1
    pos = add(np.array([[0, 0, 0], [1, 0, 0], [0, 1, 0]], '<f4').tobytes(), 5126, 3, 'VEC3', dict(min=[0, 0, 0], max=[1, 1, 0]))
    anims = []
    for name, y in lows.items():
        t = add(np.array([0.0, 1.0], '<f4').tobytes(), 5126, 2, 'SCALAR', dict(min=[0.0], max=[1.0]))
        v = add(np.array([[0, y, 0], [0, y, 0]], '<f4').tobytes(), 5126, 2, 'VEC3')
        anims.append(dict(name=name, samplers=[dict(input=t, output=v)], channels=[dict(sampler=0, target=dict(node=0, path='translation'))]))
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, name='body')],
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=pos))])], animations=anims, accessors=accs, bufferViews=views,
             buffers=[dict(byteLength=len(blob))])
    js = json.dumps(j).encode()
    js += b' ' * (-len(js) % 4)
    while len(blob) % 4:
        blob += b'\0'
    total = 12 + 8 + len(js) + 8 + len(blob)
    open(path, 'wb').write(struct.pack('<III', 0x46546C67, 2, total) + struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(blob), 0x004E4942) + blob)


def test_a_field_idle_that_hovers_like_the_walk_is_chosen_and_one_that_sits_on_the_ground_is_not(tmp_path):
    flier = tmp_path / 'flier.glb'
    glb(str(flier), {'Idle': 0.0, 'Walk': 0.5, 'FieldIdle': 0.5})      # hovers in its walk and its field idle; its battle idle is lower
    assert fi.field_idle_of(str(flier)) is True
    floater = tmp_path / 'floater.glb'
    glb(str(floater), {'Idle': 0.5, 'Walk': 0.5, 'FieldIdle': 0.0})    # the field idle sits on the ground while it floats to walk
    assert fi.field_idle_of(str(floater)) is False
    nothing = tmp_path / 'none.glb'
    glb(str(nothing), {'Idle': 0.0, 'Walk': 0.5})
    assert fi.field_idle_of(str(nothing)) is None


def test_the_entry_carries_the_choice_only_where_there_is_one(tmp_path):
    flier = tmp_path / 'f.glb'
    glb(str(flier), {'Idle': 0.0, 'Walk': 0.5, 'FieldIdle': 0.5})
    assert st.field_idle_fields(open(flier, 'rb').read()) == dict(field_idle=True)
    plain = tmp_path / 'p.glb'
    glb(str(plain), {'Idle': 0.0, 'Walk': 0.5})
    assert st.field_idle_fields(open(plain, 'rb').read()) == {}


def test_the_refresh_writes_field_idle_on_made_files_for_a_flier_and_not_for_a_walker_and_twice_changes_nothing(tmp_path, monkeypatch):
    """A row that names "numbers" (bd-fliers-field-idle): the made models are measured again, no game file is opened."""
    import bdsp_import as bi
    monkeypatch.setenv('FR3D_IMPORT_WORKERS', '1')
    assets = tmp_path / 'assets'
    entries = []
    for key, lows in (('flier', {'Idle': 0.0, 'Walk': 0.5, 'FieldIdle': 0.5}), ('walker', {'Idle': 0.5, 'Walk': 0.5, 'FieldIdle': 0.0}), ('plain', {'Idle': 0.0, 'Walk': 0.5})):
        d = assets / 'models' / key
        d.mkdir(parents=True)
        glb(str(d / (key + '.glb')), lows)
        entries.append(dict(key=key, bd_key=key, file='models/%s/%s.glb' % (key, key), source='bdsp', clips=sorted(lows), clip_speed=[0.0, 1.0, 2.0], field_idle=(key == 'walker')))
    entries.append(dict(key='lg', source='letsgo', file='models/lg/lg.glb'))
    (assets / 'models' / 'slice-models.json').write_text(json.dumps(entries))
    import bdsp_measure as bm
    monkeypatch.setattr(bm, 'own_height', lambda path: 1.0)     # the size and stride are not what this tests: the models here are one triangle
    monkeypatch.setattr(st, 'measured_fields', lambda *a, **k: {})
    opened = []
    monkeypatch.setattr(bi, 'read_kind', lambda *a: opened.append(a), raising=False)
    assert bi.refresh_numbers(str(assets)) == 3
    made = {e['key']: e for e in json.loads((assets / 'models' / 'slice-models.json').read_text())}
    assert made['flier']['field_idle'] is True
    assert made['walker']['field_idle'] is False, 'a stale flag is written again from the model'
    assert 'field_idle' not in made['plain'], 'no field idle clip: no flag'
    assert 'field_idle' not in made['lg'] and opened == []
    before = (assets / 'models' / 'slice-models.json').read_text()
    assert bi.refresh_numbers(str(assets)) == 3
    assert (assets / 'models' / 'slice-models.json').read_text() == before, 'idempotent'
