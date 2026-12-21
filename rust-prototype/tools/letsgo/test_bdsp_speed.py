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


def test_what_nothing_uses_is_not_made_the_female_looks_the_report_and_the_land_clip(tmp_path, monkeypatch):
    """One recipe row (areas "none"): a new install is made without them, an installed game keeps what it has and makes nothing."""
    monkeypatch.setenv('FR3D_IMPORT_WORKERS', '1')
    (tmp_path / 'models').mkdir()
    cat = tp.catalog()      # kind 153 (odd) has a female look in the table
    assert bi.finish('romfs', str(tmp_path), [153], cat, sys.modules['test_bdsp_parallel'], tp.NO_BALLS, report=False) == 0
    files = sorted(os.listdir(tmp_path / 'models' / 'bd0153'))
    assert files == ['bd0153.glb', 'bd0153_shiny.glb'], files
    assert not (tmp_path / 'bdsp-report.json').exists(), 'the 2 MB report is written only when asked for'
    e = [x for x in json.loads((tmp_path / 'models' / 'slice-models.json').read_text()) if x['bd_key'] == 'bd0153'][0]
    assert 'female_file' not in e and 'female_shiny_file' not in e
    assert 'Land' not in e['clips'] and 'Land' not in e['missing_roles'], e['clips']
    assert 'Idle' in e['clips'] and 'Faint' not in e['clips'] and e['missing_roles'] == ['Faint']
    # asked for, the report is written (the developers' runs)
    out2 = tmp_path / 'again'
    (out2 / 'models').mkdir(parents=True)
    bi.finish('romfs', str(out2), [153], cat, sys.modules['test_bdsp_parallel'], tp.NO_BALLS, report=True)
    assert (out2 / 'bdsp-report.json').exists()


def test_a_run_for_some_kinds_keeps_the_other_entries_and_the_balls_it_is_told_not_to_make(tmp_path, monkeypatch):
    monkeypatch.setenv('FR3D_IMPORT_WORKERS', '1')
    models = tmp_path / 'models'
    models.mkdir()
    cat = tp.catalog()
    mod = sys.modules['test_bdsp_parallel']
    asked = []
    balls = types.SimpleNamespace(BALLS=[], write_balls=lambda romfs, m: (asked.append(1), ([dict(key='ball_safari', source='bdsp')], {}, {}))[1])
    assert bi.finish('romfs', str(tmp_path), [152, 153], cat, mod, balls) == 0
    first = json.loads((models / 'slice-models.json').read_text())
    assert len(asked) == 1 and any(e['key'] == 'ball_safari' for e in first)
    before = {e['key']: e for e in first}
    assert bi.finish('romfs', str(tmp_path), [153], cat, mod, balls, balls=False) == 0
    after = json.loads((models / 'slice-models.json').read_text())
    assert len(asked) == 1, 'no balls were made again'
    assert sorted(e['key'] for e in after) == sorted(before) and {e['key']: e for e in after if e['key'] != 'bayleef' and e['key'] in before} is not None
    assert [e for e in after if e['key'] == 'ball_safari'] and [e for e in after if e.get('dex') == 152] == [e for e in first if e.get('dex') == 152], 'the kinds not asked for are as they were'


def test_a_changed_lets_go_size_rule_changes_brilliant_diamonds_numbers_with_no_game_file_opened(tmp_path, monkeypatch):
    """Review of D-1291, proposal 8 (the coordinator's C): Let's Go's Pokemon made again, Brilliant Diamond's drawn sizes and strides are written again from its
    made models; the numbers equal those a whole make under the changed rule gives, and no game file is read."""
    import import_letsgo_pokemon as lp
    monkeypatch.setenv('FR3D_IMPORT_WORKERS', '1')
    mod = sys.modules['test_bdsp_parallel']
    cat = tp.catalog()
    models = lambda root: json.loads((root / 'models' / 'slice-models.json').read_text())

    def make(root):
        (root / 'models').mkdir(parents=True)
        assert bi.finish('romfs', str(root), [152, 153], cat, mod, tp.NO_BALLS, report=False) == 0
        return models(root)

    old = make(tmp_path / 'old')
    assert all('height' in e and 'stride_speed' in e for e in old)
    reads = []
    monkeypatch.setattr(mod, 'read_kind', lambda *a: reads.append(a))      # a refresh must never open a game file
    assert bi.refresh_numbers(str(tmp_path / 'old')) == 2
    assert models(tmp_path / 'old') == old, 'the same rule: the same numbers a make wrote'
    rule = lambda native: round(min(2.2, max(0.35, native * 2)), 2)
    monkeypatch.setattr(lp, 'drawn_height', rule)
    assert bi.refresh_numbers(str(tmp_path / 'old')) == 2
    refreshed = models(tmp_path / 'old')
    assert [e['height'] for e in refreshed] != [e['height'] for e in old] and reads == []
    monkeypatch.undo()
    monkeypatch.setenv('FR3D_IMPORT_WORKERS', '1')
    monkeypatch.setattr(lp, 'drawn_height', rule)
    assert refreshed == make(tmp_path / 'fresh'), 'the numbers of a whole make under the changed rule'
