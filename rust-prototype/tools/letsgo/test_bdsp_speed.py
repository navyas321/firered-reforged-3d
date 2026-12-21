"""Small savings of the Brilliant Diamond reader (review of D-1291, proposal 5): the same answers, fewer reads. Made-up files only.
Run: python -m pytest tools/letsgo/test_bdsp_speed.py"""
import json
import os
import sys
import types

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_unity as bu
import bdsp_import as bi
import test_bdsp_parallel as tp


def test_a_files_clip_names_are_read_once_for_all_the_looks_that_lack_a_clip(tmp_path, monkeypatch):
    base = tmp_path / 'Pokemons'
    (base / 'battle').mkdir(parents=True)
    for f in ('pm0201_00_00_a', 'pm0201_01_00_a'):
        (base / 'battle' / f).write_bytes(b'x')
    opened = []

    class Obj:
        def __init__(self, kind, name):
            self.type = types.SimpleNamespace(name=kind)
            self._name = name

        def peek_name(self):
            return self._name

    class Fake:
        def __init__(self, files):
            opened.append(files[0])
            self.env = types.SimpleNamespace(objects=[Obj('AnimationClip', 'pm0201_01_00_ba41_down01'), Obj('Mesh', 'pm0201_01_00_ba41_down01')])

    monkeypatch.setattr(bu, 'Bundles', Fake)
    monkeypatch.setattr(bu, '_CLIP_NAMES', {})
    first = bu.role_clips_elsewhere(str(base), 201, [], ['Faint'], {'pm0201_01_00'})
    again = bu.role_clips_elsewhere(str(base), 201, [], ['Faint'], {'pm0201_01_00'})
    other = bu.role_clips_elsewhere(str(base), 201, [], ['Faint'], {'pm0201_00_00'})
    assert first == again and sorted(first) == ['Faint'] and other == {}, (first, again, other)
    assert len(opened) == 2, 'each of the kind\'s two files is opened once for three looks: %s' % opened


def test_the_list_of_models_is_written_under_a_temporary_name_and_renamed(tmp_path, monkeypatch):
    monkeypatch.setenv('FR3D_IMPORT_WORKERS', '1')
    models = tmp_path / 'models'
    models.mkdir()
    (models / 'slice-models.json').write_text(json.dumps([dict(key='pikachu')]))
    seen = []
    real = os.replace
    monkeypatch.setattr(os, 'replace', lambda a, b: (seen.append((os.path.basename(a), os.path.basename(b))), real(a, b))[1])
    bi.finish('romfs', str(tmp_path), [152], tp.catalog()[:2], sys.modules['test_bdsp_parallel'], tp.NO_BALLS)
    assert ('slice-models.json.tmp', 'slice-models.json') in seen and not (models / 'slice-models.json.tmp').exists()
    assert json.loads((models / 'slice-models.json').read_text())[0]['key'] == 'pikachu'


def test_the_loop_says_each_variant_as_it_is_made_and_the_phases(tmp_path, monkeypatch, capsys):
    monkeypatch.setenv('FR3D_IMPORT_WORKERS', '1')
    (tmp_path / 'models').mkdir()
    bi.finish('romfs', str(tmp_path), [152, 153], tp.catalog()[:4], sys.modules['test_bdsp_parallel'], tp.NO_BALLS)
    lines = [l for l in capsys.readouterr().out.splitlines() if l.startswith('bdsp:')]
    made = [l for l in lines if l.startswith('bdsp: variant ')]
    assert [l.split()[2] for l in made] == ['1/2', '2/2'] and all(': made (' in l for l in made), lines
    assert lines.index('bdsp: 2 variants to make') < lines.index(made[0]) < next(i for i, l in enumerate(lines) if l.startswith('bdsp: balls'))
    assert lines[-1].startswith('bdsp: 2 of 2 models written'), 'the last line stays the one that says the result: Setup takes the last line as the cause'
